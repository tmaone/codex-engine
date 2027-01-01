//! M5.9 surfaces: planes and the value chain, the plane view, discovery cards, the glyph grammar
//! and its safety bans, the 25-theme set, the three-pane viewport and the location cursor.

use std::path::PathBuf;

use codex_graph::env_card::{CardStore, EnvCard, EnvVarDoc, Tier};
use codex_graph::planes::{ChainState, PlaneSet};
use codex_workspace::app::App;
use codex_workspace::cursor::{
    LocationCursor, Notation, is_graph_address, notation_text, parse_notation, resolve_location,
};
use codex_workspace::glyph_tier::{GlyphTest, GlyphTier};
use codex_workspace::glyphs::GlyphProfile;
use codex_workspace::grammar;
use codex_workspace::keys::{Code, Key, Mods};
use codex_workspace::planview::{
    GROUPS, MASK, PlanAction, PlanFocus, PlanView, group_of, is_secret_name, save_staged,
};
use codex_workspace::theme::hex_to_rgb;
use codex_workspace::theme::{Role, Theme, Themes};
use codex_workspace::viewport::{THREE_PANE_MIN_WIDTH, Viewport};
use ratatui::layout::Rect;
use tempfile::TempDir;

fn tmpdir_chain_set() -> PlaneSet {
    // the §10.2 example plus the `user-login` row (§10.1: the launchd dict is its own row)
    let mut set = PlaneSet::standard();
    set.add(
        "system",
        "TMPDIR",
        Some("/var/folders/lv/2k/T/"),
        "confstr(_CS_DARWIN_USER_TEMP_DIR)",
    );
    set.add(
        "user-shell",
        "TMPDIR",
        Some("/Users/mds/tmp"),
        "~/.config/fish/config.fish:12",
    );
    set.add(
        "program",
        "TMPDIR",
        Some("/tmp/codex"),
        "~/codex/config.toml",
    );
    set.add(
        "system",
        "PATH",
        Some("/usr/bin"),
        "confstr(_CS_DEFAULT_PATH)",
    );
    set.add(
        "user-shell",
        "PATH",
        Some("/opt/homebrew/bin:/usr/bin"),
        "~/.config/fish/config.fish:3",
    );
    set.add("program", "EDITOR", Some("hx"), "~/codex/config.toml");
    set.add(
        "program",
        "LANG",
        Some("en_US.UTF-8"),
        "~/codex/config.toml",
    );
    set.add(
        "program",
        "GITHUB_TOKEN",
        Some("placeholder-value"),
        "~/codex/config.toml",
    );
    set
}

fn agent_set() -> PlaneSet {
    let mut set = tmpdir_chain_set();
    set.add(
        "agent:claude",
        "ANTHROPIC_BASE_URL",
        Some("https://example.invalid"),
        "~/.config/codex/agents/claude.env",
    );
    set
}

fn key(code: Code, ctrl: bool) -> Key {
    Key::with(
        code,
        Mods {
            ctrl,
            alt: false,
            shift: false,
        },
    )
}

fn select_row(view: &mut PlanView, id: &str) {
    let index = view
        .rows
        .iter()
        .position(|row| row.id == id)
        .unwrap_or_else(|| panic!("no row {id}"));
    view.selected = index;
}

fn cursor_to_var(view: &mut PlanView, name: &str) {
    view.focus = PlanFocus::Vars;
    let items = view.tree_items();
    let index = items
        .iter()
        .position(
            |item| matches!(item, codex_workspace::planview::TreeItem::Var(row) if row.name == name),
        )
        .unwrap_or_else(|| panic!("no var {name}"));
    view.cursor = index;
}

#[test]
fn tmpdir_chain_shows_four_rows_including_user_login_and_user_shell() {
    let set = tmpdir_chain_set();
    let chain = set.chain("TMPDIR");
    let planes: Vec<&str> = chain.iter().map(|row| row.plane.as_str()).collect();
    assert_eq!(
        planes,
        vec!["system", "user-login", "user-shell", "program"],
        "4 rows"
    );
    // system: the OS base reads as inherited with its source
    assert_eq!(chain[0].state, ChainState::Inherited);
    assert_eq!(chain[0].value.as_deref(), Some("/var/folders/lv/2k/T/"));
    assert_eq!(chain[0].source, "confstr(_CS_DARWIN_USER_TEMP_DIR)");
    assert!(!chain[0].effective);
    assert_eq!(chain[0].mark(), "●");
    // user-login: launchd domain dict has no entry — inherits the system value, its own row
    assert_eq!(chain[1].state, ChainState::Inherited);
    assert_eq!(chain[1].source, "inherited");
    assert_eq!(chain[1].value.as_deref(), Some("/var/folders/lv/2k/T/"));
    assert_eq!(chain[1].mark(), "●");
    // user-shell: added a different value (superseded by the program plane → ←)
    assert_eq!(chain[2].state, ChainState::Added);
    assert_eq!(chain[2].value.as_deref(), Some("/Users/mds/tmp"));
    assert_eq!(chain[2].source, "~/.config/fish/config.fish:12");
    assert!(chain[2].is_superseded());
    assert_eq!(chain[2].mark(), "←");
    // program: amended, and it is the effective row
    assert_eq!(chain[3].state, ChainState::Amended);
    assert_eq!(chain[3].value.as_deref(), Some("/tmp/codex"));
    assert_eq!(chain[3].source, "~/codex/config.toml");
    assert!(chain[3].effective);
    assert_eq!(chain[3].mark(), "~");
    assert_eq!(set.effective_value("TMPDIR").as_deref(), Some("/tmp/codex"));
    // user-login vs user-shell are distinct rows even though user-login has no entry
    assert_ne!(chain[1].plane, chain[2].plane);
    assert_eq!(set.inherited_from(&chain, 3).as_deref(), Some("user-shell"));
    // the chain block text carries all four rows
    let view = PlanView::new(
        set,
        CardStore::seed(),
        PathBuf::from("/tmp/root"),
        PathBuf::from("/tmp/root/config.toml"),
    );
    let block = view.chain_block("TMPDIR");
    assert!(
        block[0].contains("env.TMPDIR@chain · 4 rows · effective /tmp/codex"),
        "{}",
        block[0]
    );
    let text = block.join("\n");
    for needle in [
        "system",
        "user-login",
        "user-shell",
        "program",
        "inherited",
        "added",
        "amended",
        "← effective",
    ] {
        assert!(text.contains(needle), "missing {needle} in:\n{text}");
    }
    // unset and identical-value cases
    let mut set = tmpdir_chain_set();
    set.add("program", "EDITOR", None, "~/codex/config.toml");
    let chain = set.chain("EDITOR");
    assert_eq!(chain[3].state, ChainState::Unset);
    assert_eq!(chain[3].mark(), "✕");
    assert_eq!(set.effective_value("EDITOR"), None);
    set.add(
        "user-shell",
        "TMPDIR",
        Some("/var/folders/lv/2k/T/"),
        "~/.config/fish/config.fish:1",
    );
    let chain = set.chain("TMPDIR");
    assert_eq!(
        chain[2].state,
        ChainState::Inherited,
        "an entry equal to the value below is inherited"
    );
}

#[test]
fn editing_a_program_plane_value_stages_and_saves_through_the_gate() {
    let dir = TempDir::new().expect("tempdir");
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "[env]\nTMPDIR = \"/old\"\nEDITOR = \"vi\"\n").expect("write config");
    let mut view = PlanView::new(
        tmpdir_chain_set(),
        CardStore::seed(),
        dir.path().to_path_buf(),
        config.clone(),
    );
    select_row(&mut view, "program");
    let program = view.selected_row().expect("program row");
    assert!(!program.read_only);
    assert_eq!(program.id, "program");
    view.focus = PlanFocus::Vars;
    view.cursor = view
        .tree_items()
        .iter()
        .position(
            |item| matches!(item, codex_workspace::planview::TreeItem::Var(row) if row.name == "TMPDIR"),
        )
        .expect("TMPDIR row");
    // Enter opens the edit modal with the current value
    assert_eq!(view.handle_key(&key(Code::Enter, false)), PlanAction::None);
    let edit = view.edit.clone().expect("edit modal open");
    assert_eq!(edit.var, "TMPDIR");
    assert_eq!(edit.plane, "program");
    assert_eq!(edit.file, config);
    assert_eq!(edit.before, "/tmp/codex");
    assert_eq!(edit.after, "/tmp/codex");
    let modal = view.edit_lines(&edit).join("\n");
    assert!(modal.contains("edit TMPDIR · program plane"), "{modal}");
    assert!(modal.contains("before  /tmp/codex"), "{modal}");
    assert!(modal.contains("write gate root"), "{modal}");
    // type the new value: clear, then the text
    for _ in 0.."".len().max(edit.after.len()) {
        let _ = view.handle_key(&key(Code::Backspace, false));
    }
    for c in "/tmp/codex/tmp".chars() {
        let _ = view.handle_key(&key(Code::Char(c), false));
    }
    // Enter stages it: the file is untouched
    let action = view.handle_key(&key(Code::Enter, false));
    let PlanAction::Stage(staged) = action else {
        panic!("expected Stage, got {action:?}");
    };
    assert_eq!(staged.var, "TMPDIR");
    assert_eq!(staged.plane, "program");
    assert_eq!(staged.cell, "root.env.TMPDIR");
    assert_eq!(staged.value, "/tmp/codex/tmp");
    assert_eq!(view.edit, None);
    assert_eq!(view.staged.len(), 1);
    assert_eq!(
        std::fs::read_to_string(&config).expect("config"),
        "[env]\nTMPDIR = \"/old\"\nEDITOR = \"vi\"\n",
        "staging does not write"
    );
    // Ctrl+S (from the view) commits through the write gate
    let save = view.handle_key(&key(Code::Char('s'), true));
    assert_eq!(save, PlanAction::Save);
    let written =
        save_staged(dir.path(), &view.staged, false, "test").expect("saved through the gate");
    assert_eq!(written, vec![config.clone()]);
    let after = std::fs::read_to_string(&config).expect("config");
    assert!(after.contains("TMPDIR = \"/tmp/codex/tmp\""), "{after}");
    assert!(
        after.contains("EDITOR = \"vi\""),
        "the other key survived: {after}"
    );
    assert!(
        dir.path().join(".codex-state").exists(),
        "the gate state exists"
    );

    // a target outside the root is refused by the gate; consent (allow_outside) saves it
    let outside = TempDir::new().expect("outside");
    let outside_config = outside.path().join("config.toml");
    std::fs::write(&outside_config, "[env]\nTMPDIR = \"/old\"\n").expect("write");
    let staged = codex_workspace::planview::StagedPlaneEdit {
        var: "TMPDIR".to_string(),
        plane: "program".to_string(),
        file: outside_config.clone(),
        cell: "root.env.TMPDIR".to_string(),
        value: "/tmp/codex/x".to_string(),
        before: None,
    };
    let refusal = save_staged(dir.path(), std::slice::from_ref(&staged), false, "test")
        .expect_err("outside-root refusal");
    assert!(!refusal.is_empty());
    assert_eq!(
        std::fs::read_to_string(&outside_config).expect("config"),
        "[env]\nTMPDIR = \"/old\"\n",
        "the refused write changed nothing"
    );
    let mut view2 = PlanView::new(
        tmpdir_chain_set(),
        CardStore::seed(),
        dir.path().to_path_buf(),
        outside_config.clone(),
    );
    view2.edit = Some(codex_workspace::planview::PlaneEdit {
        var: "TMPDIR".to_string(),
        plane: "program".to_string(),
        file: outside_config.clone(),
        before: "/old".to_string(),
        after: "/tmp/codex/x".to_string(),
        secret: false,
        refusal: Some(refusal.clone()),
        consent: false,
    });
    let refused = view2
        .edit_lines(view2.edit.as_ref().expect("edit"))
        .join("\n");
    assert!(refused.contains("✕ refused:"), "{refused}");
    assert!(refused.contains("Ctrl+Y consents"), "{refused}");
    // Ctrl+Y records the consent, then the save with consent succeeds
    let _ = view2.handle_key(&key(Code::Char('y'), true));
    assert!(view2.edit.as_ref().expect("edit").consent);
    save_staged(dir.path(), std::slice::from_ref(&staged), true, "test").expect("consented");
    assert!(
        std::fs::read_to_string(&outside_config)
            .expect("config")
            .contains("TMPDIR = \"/tmp/codex/x\"")
    );
    // a read-only plane refuses to open the modal and says so
    let mut read_only = PlanView::new(
        tmpdir_chain_set(),
        CardStore::seed(),
        dir.path().to_path_buf(),
        config.clone(),
    );
    select_row(&mut read_only, "system");
    read_only.focus = PlanFocus::Vars;
    let message = read_only.handle_key(&key(Code::Enter, false));
    let is_read_only_message =
        matches!(&message, PlanAction::Message(text) if text.contains("read-only"));
    assert!(is_read_only_message, "{message:?}");
    assert!(read_only.edit.is_none());
}

#[test]
fn an_agents_env_is_one_sidebar_row_and_secrets_stay_masked() {
    let view = PlanView::new(
        agent_set(),
        CardStore::seed(),
        PathBuf::from("/tmp/root"),
        PathBuf::from("/tmp/root/config.toml"),
    );
    let agents: Vec<_> = view
        .rows
        .iter()
        .filter(|row| row.id.starts_with("agent:"))
        .collect();
    assert_eq!(agents.len(), 1, "one row per agent");
    assert_eq!(agents[0].label, "agent:claude");
    assert_eq!(agents[0].kind, codex_workspace::planview::RowKind::Env);
    assert!(!agents[0].read_only);
    assert!(agents[0].vars >= 1);
    assert_eq!(agents[0].detail, "scoped env file");
    // the sidebar prints the agent row once, and the definitions section has the card rows
    let sidebar = view.sidebar_lines().join("\n");
    assert_eq!(sidebar.matches("agent:claude").count(), 1, "{sidebar}");
    assert!(sidebar.contains("definitions"), "{sidebar}");
    assert!(sidebar.contains("bin:rg"), "{sidebar}");
    assert!(
        sidebar.contains("ro"),
        "read-only planes are marked: {sidebar}"
    );
    // the agent plane's variables include the one it sets
    let mut view = view;
    select_row(&mut view, "agent:claude");
    let names: Vec<String> = view.var_rows().into_iter().map(|row| row.name).collect();
    assert!(
        names.contains(&"ANTHROPIC_BASE_URL".to_string()),
        "{names:?}"
    );
    // secrets are masked everywhere in the view (R103)
    select_row(&mut view, "program");
    let vars = view.var_rows();
    let token = vars
        .iter()
        .find(|row| row.name == "GITHUB_TOKEN")
        .expect("token row");
    assert!(token.secret);
    assert_eq!(token.value, MASK);
    assert!(!token.value.contains("placeholder"));
    assert_eq!(token.group, "secrets");
    assert!(
        is_secret_name("GITHUB_TOKEN")
            && is_secret_name("AWS_SECRET_ACCESS_KEY")
            && is_secret_name("API_KEY")
    );
    assert!(!is_secret_name("PATH") && !is_secret_name("EDITOR"));
    let lines = view.main_lines().join("\n");
    assert!(
        !lines.contains("placeholder-value"),
        "the secret value never reaches the view:\n{lines}"
    );
    assert!(lines.contains(MASK), "{lines}");
    // grouping per §10.6
    assert_eq!(group_of("TMPDIR"), "path & temp");
    assert_eq!(group_of("PATH"), "path & temp");
    assert_eq!(group_of("LANG"), "locale");
    assert_eq!(group_of("XDG_CONFIG_HOME"), "XDG");
    assert_eq!(group_of("SSH_AUTH_SOCK"), "SSH/agent");
    assert_eq!(group_of("HTTPS_PROXY"), "proxy/network");
    assert_eq!(group_of("HOMEBREW_PREFIX"), "package managers");
    assert_eq!(group_of("CARGO_HOME"), "toolchains");
    assert_eq!(group_of("EDITOR"), "editor & pager");
    assert_eq!(group_of("TERM_PROGRAM"), "terminal");
    assert_eq!(group_of("SOMETHING_ELSE"), "other");
    assert_eq!(GROUPS.last().copied(), Some("other"));
    // folding hides a group's rows; Space toggles the fold
    cursor_to_var(&mut view, "TMPDIR");
    let _ = view.handle_key(&key(Code::Char(' '), false));
    let tree = view.tree_items();
    let items = view.tree_items();
    assert!(matches!(
        items.get(view.cursor),
        Some(codex_workspace::planview::TreeItem::Group { .. })
    ));
    assert!(
        items.iter().any(|item| matches!(
            item,
            codex_workspace::planview::TreeItem::Group {
                name: "path & temp",
                folded: true,
                ..
            }
        )),
        "{tree:?}"
    );
    assert!(!items.iter().any(
        |item| matches!(item, codex_workspace::planview::TreeItem::Var(row) if row.name == "TMPDIR")
    ));
    let _ = view.handle_key(&key(Code::Char(' '), false));
    assert!(view.tree_items().iter().any(
        |item| matches!(item, codex_workspace::planview::TreeItem::Var(row) if row.name == "TMPDIR")
    ));
}

#[test]
fn bin_rg_env_card_resolves_with_its_tier_and_the_seed_carries_the_tiers() {
    let store = CardStore::seed();
    let card = store.get("rg").expect("rg card");
    assert_eq!(card.vars.len(), 2);
    assert_eq!(card.tier(), Some(Tier::Documented));
    let doc = card.get("RIPGREP_CONFIG_PATH").expect("entry");
    assert_eq!(doc.ty, "Path");
    assert!(doc.sources.iter().any(|s| s == "man rg ENVIRONMENT"));
    assert_eq!(card.get("RG_PREFIX").expect("entry").tier, Tier::Inferred);
    let lines = store.lines("rg").join("\n");
    assert!(
        lines.contains("bin.rg.env · 2 vars · tier documented"),
        "{lines}"
    );
    assert!(lines.contains("documented · man rg ENVIRONMENT"), "{lines}");
    // the cells: the directory and one env entry
    let dir_cell = store.cell("rg", None).expect("dir cell");
    assert_eq!(dir_cell.kind, Some(codex_proto::CellKind::Directory));
    assert_eq!(
        dir_cell.facet_value(codex_proto::Facet::Tier),
        Some(&codex_proto::DataValue::Int(0))
    );
    assert_eq!(
        dir_cell.facet_value(codex_proto::Facet::Source),
        Some(&codex_proto::DataValue::Str(
            "discovery:documented".to_string()
        ))
    );
    let entry_cell = store
        .cell("rg", Some("RIPGREP_CONFIG_PATH"))
        .expect("entry cell");
    assert_eq!(entry_cell.kind, Some(codex_proto::CellKind::Env));
    match entry_cell.facet_value(codex_proto::Facet::Desc) {
        Some(codex_proto::DataValue::Str(text)) => {
            assert!(text.contains("flag per line"), "{text}")
        }
        other => panic!("no desc: {other:?}"),
    }
    assert_eq!(
        entry_cell.facet_value(codex_proto::Facet::Type),
        Some(&codex_proto::DataValue::Str("Path".to_string()))
    );
    assert_eq!(
        entry_cell.facet_value(codex_proto::Facet::Tier),
        Some(&codex_proto::DataValue::Int(0))
    );
    // tiers: documented › verified › observed › inferred, merged entry keeps the best doc + all
    // sources and the highest tier
    let mut card = EnvCard::new("mybin");
    let var = |name: &str, doc: &str, tier: Tier, source: &str| EnvVarDoc {
        name: name.to_string(),
        doc: doc.to_string(),
        default: None,
        ty: "Str".to_string(),
        values: Vec::new(),
        secret: false,
        tier,
        sources: vec![source.to_string()],
    };
    card.add(var(
        "MY_VAR",
        "observed doc",
        Tier::Observed,
        "runtime observation",
    ));
    card.add(var(
        "MY_VAR",
        "documented doc",
        Tier::Documented,
        "man mybin",
    ));
    card.add(var(
        "MY_VAR",
        "inferred doc",
        Tier::Inferred,
        "prefix guess",
    ));
    let merged = card.get("MY_VAR").expect("merged");
    assert_eq!(merged.tier, Tier::Documented);
    assert_eq!(merged.doc, "documented doc");
    assert_eq!(
        merged.sources,
        vec!["runtime observation", "man mybin", "prefix guess"]
    );
    assert_eq!(card.tier(), Some(Tier::Documented));
    assert!(
        Tier::Documented > Tier::Verified
            && Tier::Verified > Tier::Observed
            && Tier::Observed > Tier::Inferred
    );
    assert_eq!(Tier::from_name("observed"), Some(Tier::Observed));
    assert_eq!(Tier::Observed.cell_tier(), 1);
    // loading cards from a directory (a verified card added to the seed)
    let dir = TempDir::new().expect("tempdir");
    let json = serde_json::json!({
        "binary": "mybin",
        "vars": [{
            "name": "MYBIN_HOME",
            "doc": "Where mybin keeps its data.",
            "ty": "Path",
            "tier": "verified",
            "sources": ["verified on host"]
        }]
    });
    std::fs::write(dir.path().join("mybin.json"), json.to_string()).expect("write card");
    let mut store = CardStore::seed();
    assert_eq!(store.load_dir(dir.path()).expect("load"), 1);
    let card = store.get("mybin").expect("loaded card");
    assert_eq!(card.tier(), Some(Tier::Verified));
    // the view shows the card for a bin row (Enter on the sidebar row opens it)
    let mut view = PlanView::new(
        tmpdir_chain_set(),
        store.clone(),
        dir.path().to_path_buf(),
        dir.path().join("config.toml"),
    );
    select_row(&mut view, "rg");
    let main = view.main_lines().join("\n");
    assert!(main.contains("bin.rg · 2 vars · tier documented"), "{main}");
    assert!(main.contains("RIPGREP_CONFIG_PATH"), "{main}");
    select_row(&mut view, "mybin");
    let main = view.main_lines().join("\n");
    assert!(main.contains("tier verified"), "{main}");
    let _ = view.handle_key(&key(Code::Enter, false));
    assert_eq!(view.chain_open.as_deref(), Some("bin:mybin"));
    // unknown binary → no card, no cells
    assert!(store.get("no-such-bin").is_none());
    assert!(store.cell("no-such-bin", None).is_none());
}

#[test]
fn glyphs_test_catches_missing_braille_and_the_grammar_has_no_banned_glyphs() {
    // a Menlo session: the CPR probe measures the braille sample two cells wide (a fallback font)
    let mut test = GlyphTest::start(GlyphTier::Unicode);
    assert_eq!(test.proposed, GlyphTier::Ascii);
    assert!(!test.braille_missing());
    test.record_width("braille", 2);
    assert!(test.braille_missing());
    let lines = test.missing_lines();
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].contains("braille: missing (width 2 cells)"),
        "{}",
        lines[0]
    );
    assert!(lines[0].contains("→ blocks fallback"), "{}", lines[0]);
    // a present braille glyph (one cell) is not reported; the spinner and evaluating samples too
    let mut ok = GlyphTest::start(GlyphTier::Unicode);
    ok.record_widths(&[("braille", 1), ("spinner", 1), ("evaluating", 1)]);
    assert!(!ok.braille_missing());
    assert!(ok.missing_lines().is_empty());
    let mut both = GlyphTest::start(GlyphTier::Unicode);
    both.record_widths(&[("braille", 2), ("spinner", 1), ("evaluating", 2)]);
    assert_eq!(both.missing.len(), 2);
    assert!(both.braille_missing());
    // the rendered glyphs-test modal shows the missing line and the blocks fallback
    let mut app = App::new();
    app.set_value("state", "ready");
    app.glyph_test = Some(both);
    let text = {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        let mut terminal = Terminal::new(TestBackend::new(100, 40)).expect("terminal");
        terminal.draw(|frame| app.draw(frame)).expect("draw");
        let buffer = terminal.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                if let Some(cell) = buffer.cell(ratatui::layout::Position::new(x, y)) {
                    out.push_str(cell.symbol());
                }
            }
            out.push('\n');
        }
        out
    };
    assert!(text.contains("braille: missing"), "{text}");
    assert!(text.contains("→ blocks fallback"), "{text}");
    // the grammar: every tier audits clean, braille sparkline has a blocks column
    for tier in [GlyphTier::Unicode, GlyphTier::Nerd, GlyphTier::Ascii] {
        let findings = grammar::audit(tier);
        assert!(findings.is_empty(), "{:?}: {findings:?}", tier);
    }
    assert_eq!(grammar::glyph_for("ok", GlyphTier::Unicode), Some("✓"));
    assert_eq!(grammar::glyph_for("warn", GlyphTier::Unicode), Some("!"));
    assert_eq!(grammar::glyph_for("error", GlyphTier::Unicode), Some("✕"));
    assert_eq!(
        grammar::glyph_for("evaluating", GlyphTier::Unicode),
        Some("⠿")
    );
    let sparkline = grammar::grammar_row("sparkline").expect("row");
    assert_eq!(sparkline.unicode, "⣀⣤⣶⣿");
    assert_eq!(sparkline.blocks, "▁▃▅▇");
    assert!(
        grammar::table_lines(GlyphTier::Unicode)
            .iter()
            .any(|line| line.contains("sparkline") && line.contains("▁▃▅▇"))
    );
    // the safety bans: emoji presentation, ZWJ/VS16, enclosed alphanumerics, private use
    assert!(grammar::is_banned('⚠'));
    assert!(grammar::is_banned('⚙'));
    assert!(grammar::is_banned('⚡'));
    assert!(grammar::is_banned('✅'));
    assert!(grammar::is_banned('①'));
    assert!(grammar::is_banned('\u{2160}'));
    assert!(grammar::is_banned('\u{1F600}'));
    assert!(grammar::is_banned('\u{200D}'));
    assert!(grammar::is_banned('\u{FE0F}'));
    assert!(grammar::is_banned('\u{E0B0}'));
    assert!(grammar::is_banned('\u{1F1FA}'));
    assert!(!grammar::is_banned('●'));
    assert!(!grammar::is_banned('✓'));
    assert!(!grammar::is_banned('▦'));
    assert!(!grammar::is_banned('⠿'));
    assert_eq!(grammar::violations("a⚠b").len(), 1);
    assert!(grammar::violations("plain ⠿ ✓").is_empty());
    assert!(grammar::one_codepoint("✓"));
    assert!(!grammar::one_codepoint("⚠️"));
    assert!(
        grammar::PROBE_SAMPLES
            .iter()
            .any(|(name, sample)| *name == "braille" && *sample == "⣿")
    );
}

#[test]
fn the_25_curated_themes_lint_clean_with_a_derived_muted() {
    assert_eq!(Themes::CURATED_IDS.len(), 25);
    assert_eq!(Themes::all().len(), 27);
    for id in Themes::CURATED_IDS {
        let theme = Theme::builtin(id).unwrap_or_else(|| panic!("builtin {id}"));
        assert_eq!(theme.name, id);
        assert!(!theme.is_passthrough(), "{id}");
        let findings = theme.lint();
        assert!(findings.is_empty(), "{id}: {findings:?}");
        // the derived muted rule: never the raw fg and always ≥ 4.5:1 on bg and panel
        assert_ne!(theme.hex(Role::Muted), theme.hex(Role::Text), "{id}");
        assert!(
            theme.contrast(Role::Muted, Role::Bg).expect("hex") >= 4.5,
            "{id} muted on bg"
        );
        assert!(
            theme.contrast(Role::Muted, Role::Panel).expect("hex") >= 4.5,
            "{id} muted on panel"
        );
        assert!(
            theme.contrast(Role::Text, Role::Bg).expect("hex") >= 4.5,
            "{id} text on bg"
        );
        assert!(
            theme.contrast(Role::Border, Role::Bg).expect("hex") >= 3.0,
            "{id} border"
        );
        assert!(!theme.attribution.is_empty(), "{id} attribution");
    }
    // the set covers the rubric's families: the 6 classic dark, 5 neon, 4 minimal, 7 light
    let tron = Theme::builtin("tron-legacy").expect("tron-legacy");
    assert!(
        tron.attribution.contains("CC BY-NC-SA"),
        "{}",
        tron.attribution
    );
    assert_eq!(tron.hex(Role::Bg), Some("#0c141f"));
    let vesper = Theme::builtin("vesper").expect("vesper");
    assert_eq!(vesper.hex(Role::Bg), Some("#101010"));
    assert!(Theme::builtin("synthwave-84").is_some());
    // the seven light themes carry a light bg (luminance > 0.5)
    for id in [
        "flexoki-light",
        "rose-pine-dawn",
        "gruvbox-light",
        "catppuccin-latte",
        "kanagawa-lotus",
        "tokyo-night-day",
        "everforest-light",
    ] {
        let theme = Theme::builtin(id).unwrap_or_else(|| panic!("{id}"));
        let bg = hex_to_rgb(theme.hex(Role::Bg).expect("bg")).expect("rgb");
        let luminance = codex_workspace::theme::luminance(bg);
        assert!(
            luminance > 0.5,
            "{id} should be light, luminance {luminance}"
        );
    }
}

#[test]
fn the_three_pane_viewport_and_the_location_cursor_both_notations() {
    // the 3-pane viewport (R24)
    let viewport = Viewport::three_pane();
    assert!(viewport.is_three_pane());
    let area = Rect::new(0, 0, 120, 30);
    let [sidebar, list, detail] = viewport.rects(area);
    let sidebar = sidebar.expect("sidebar");
    let list = list.expect("list");
    let detail = detail.expect("detail");
    assert_eq!(sidebar.width, codex_workspace::viewport::SIDEBAR_WIDTH);
    assert_eq!(sidebar.x, 0);
    assert_eq!(list.x, sidebar.x + sidebar.width + 1);
    assert_eq!(
        detail.x + detail.width,
        120,
        "the detail pane ends at the right edge"
    );
    assert!(
        list.width >= 24 && detail.width >= 24,
        "{} {}",
        list.width,
        detail.width
    );
    assert_eq!(sidebar.height, 30);
    // narrow terminals collapse to the centre list alone
    let narrow = viewport.rects(Rect::new(0, 0, THREE_PANE_MIN_WIDTH - 1, 24));
    assert_eq!(
        narrow,
        [
            None,
            Some(Rect::new(0, 0, THREE_PANE_MIN_WIDTH - 1, 24)),
            None
        ]
    );
    assert_eq!(Viewport::single().rects(area)[0], None);
    // the view body uses the sidebar column at ≥ 80 columns and stacks below
    let view = PlanView::new(
        tmpdir_chain_set(),
        CardStore::seed(),
        PathBuf::from("/tmp/root"),
        PathBuf::from("/tmp/root/config.toml"),
    );
    let wide = view.view_lines(120).join("\n");
    assert!(wide.contains("system") && wide.contains("│"), "{wide}");
    let narrow = view.view_lines(70).join("\n");
    assert!(!narrow.contains("│"), "stacked below 80 columns:\n{narrow}");

    // the location cursor (§21.20): graph dots and fs slashes
    let home = PathBuf::from("/Users/mds");
    let cwd = PathBuf::from("/Users/mds/codex-engine");
    let fs = LocationCursor::at(&cwd);
    assert_eq!(fs.notation(), Notation::Fs);
    assert!(!fs.has_both());
    assert_eq!(
        fs.prefix(GlyphProfile::Unicode, &home),
        "▸ ~/codex-engine ❯"
    );
    assert_eq!(fs.prefix(GlyphProfile::Ascii, &home), "f ~/codex-engine >");
    let both = LocationCursor::both("sys.devices", &cwd);
    assert_eq!(both.notation(), Notation::Graph);
    assert!(both.has_both());
    assert_eq!(
        both.prefix(GlyphProfile::Unicode, &home),
        "▦ sys.devices · ▸ ~/codex-engine ❯"
    );
    assert_eq!(
        both.prefix(GlyphProfile::Ascii, &home),
        "g sys.devices / f ~/codex-engine >"
    );
    let graph_only = LocationCursor {
        graph: Some("shell.default".to_string()),
        fs: None,
    };
    assert_eq!(
        graph_only.prefix(GlyphProfile::Unicode, &home),
        "▦ shell.default ❯"
    );
    assert_eq!(
        graph_only.loc_segment(GlyphProfile::Unicode, &home),
        "▦ shell.default"
    );
    assert_eq!(
        both.loc_segment(GlyphProfile::Unicode, &home),
        "▦ sys.devices"
    );
    assert_eq!(
        fs.loc_segment(GlyphProfile::Ascii, &home),
        "f:~/codex-engine"
    );
    assert_eq!(
        both.tree_block(GlyphProfile::Unicode, &home, Some(6)),
        vec!["▦ sys.devices  6 children".to_string()]
    );
    assert_eq!(
        fs.tree_block(GlyphProfile::Unicode, &home, None),
        vec!["▸ ~/codex-engine".to_string()]
    );
    assert_eq!(
        fs.tree_block(GlyphProfile::Ascii, &home, None),
        vec!["f ~/codex-engine".to_string()]
    );
    // parse both notations
    assert_eq!(parse_notation("sys.devices"), Some(Notation::Graph));
    assert_eq!(parse_notation("pkg.casks"), Some(Notation::Graph));
    assert_eq!(parse_notation("shell.default"), Some(Notation::Graph));
    assert_eq!(parse_notation("~/codex-engine"), Some(Notation::Fs));
    assert_eq!(parse_notation("/tmp"), Some(Notation::Fs));
    assert_eq!(parse_notation("./a/b"), Some(Notation::Fs));
    assert_eq!(parse_notation("."), Some(Notation::Fs));
    assert_eq!(parse_notation("plain"), Some(Notation::Fs));
    assert_eq!(parse_notation("   "), None);
    assert!(is_graph_address("fn.s"));
    assert!(!is_graph_address("foo/bar.baz"));
    assert!(!is_graph_address("README.md") && !is_graph_address("a..b"));
    // resolve: graph stays a graph location; fs expands ~, ., .. lexically
    let resolved = resolve_location("sys.devices", &cwd, &home).expect("location");
    assert_eq!(resolved.graph.as_deref(), Some("sys.devices"));
    assert_eq!(resolved.fs, None);
    let resolved = resolve_location("~/codex-engine", &cwd, &home).expect("location");
    assert_eq!(resolved.fs, Some(PathBuf::from("/Users/mds/codex-engine")));
    let resolved = resolve_location("../other", &cwd, &home).expect("location");
    assert_eq!(resolved.fs, Some(PathBuf::from("/Users/mds/other")));
    let resolved = resolve_location(".", &cwd, &home).expect("location");
    assert_eq!(resolved.fs, Some(cwd.clone()));
    assert_eq!(
        notation_text(&fs, Some(&home)).as_deref(),
        Some("~/codex-engine")
    );
    assert_eq!(
        notation_text(&both, Some(&home)).as_deref(),
        Some("sys.devices")
    );
}
