//! The typed plan (§15.5): a DAG of steps with argv arrays, undo, idempotency keys and risk;
//! the dry-run that names every enumerated item set; and the compilation of the plan into an
//! M8.5 contract envelope (Skeleton → Resolved → Anchored) — no second execution path.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use codex_contract::{ContractState, Envelope, Mode, Node, NodeKind, Verbosity, plan_hash};

use crate::capability::{Capability, CapabilityState, Registry};
use crate::enumerate::{ItemSet, count_files, enumerate};
use crate::model::{Fields, Goal, Parsed, Postcondition, Question, expand};
use crate::verify::photos_library_count;

/// The operation of one step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepOp {
    /// `mkdir -p` a directory.
    Mkdir,
    /// Provide a missing tool (install, through the chosen manager).
    Ensure,
    /// Move files.
    Move,
    /// Copy files.
    Copy,
    /// Transform a file (csv → json).
    Transform,
    /// Import into a library.
    Import,
    /// Move a file to the trash.
    Trash,
    /// Verify postconditions (evaluated by the engine, not a tool).
    Verify,
    /// Report (the one-line summary).
    Report,
}

impl StepOp {
    /// The op name as written in JSON.
    pub fn name(self) -> &'static str {
        match self {
            StepOp::Mkdir => "mkdir",
            StepOp::Ensure => "ensure",
            StepOp::Move => "move",
            StepOp::Copy => "copy",
            StepOp::Transform => "transform",
            StepOp::Import => "import",
            StepOp::Trash => "trash",
            StepOp::Verify => "verify",
            StepOp::Report => "report",
        }
    }
}

/// The computed risk class of a step or plan (read-only › reversible › destructive).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    /// Reads only.
    ReadOnly,
    /// Can be undone.
    Reversible,
    /// Not fully undoable.
    Destructive,
}

impl Risk {
    /// The name as printed.
    pub fn name(self) -> &'static str {
        match self {
            Risk::ReadOnly => "read-only",
            Risk::Reversible => "reversible",
            Risk::Destructive => "destructive",
        }
    }
}

/// The inverse of one step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoOp {
    /// The tool that performs the inverse.
    pub tool: String,
    /// The inverse argv.
    pub argv: Vec<String>,
    /// One-line description.
    pub description: String,
}

/// One step of the plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// Step id (`s1`, `s2`, …).
    pub id: String,
    /// The op.
    pub op: StepOp,
    /// The binary (None for engine-only steps).
    #[serde(default)]
    pub tool: Option<String>,
    /// The argv array — never a shell string.
    #[serde(default)]
    pub argv: Vec<String>,
    /// Structured arguments (src, out, dir, library, …).
    #[serde(default)]
    pub args: serde_json::Value,
    /// One-line description.
    pub description: String,
    /// The tool's own preview argv when it has one (the engine diff is authoritative).
    #[serde(default)]
    pub dry_run: Option<Vec<String>>,
    /// The inverse, when the step has one.
    #[serde(default)]
    pub undo: Option<UndoOp>,
    /// `<plan>/<step>` — a resend never doubles a write.
    pub idempotency_key: String,
    /// The step's risk class.
    pub risk: Risk,
    /// Whether the step can be undone at all (`false` for an install).
    pub compensable: bool,
    /// Node ids this step depends on.
    #[serde(default)]
    pub depends_on: Vec<String>,
    /// The step to try when this one fails (a branch, not a retry).
    #[serde(default)]
    pub on_fail: Option<String>,
    /// Postconditions evaluated after the step.
    #[serde(default)]
    pub post: Vec<Postcondition>,
}

impl Step {
    /// Whether the step has a tool (it compiles to a contract `tool` node).
    pub fn has_tool(&self) -> bool {
        self.tool.is_some()
            && matches!(
                self.op,
                StepOp::Ensure
                    | StepOp::Mkdir
                    | StepOp::Move
                    | StepOp::Copy
                    | StepOp::Transform
                    | StepOp::Import
                    | StepOp::Trash
            )
    }
}

/// The compiled plan for one intent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    /// The plan id (uuidv7).
    pub id: String,
    /// The intent this plan belongs to.
    pub intent_id: String,
    /// The goal class.
    pub goal: Goal,
    /// The plan's risk class.
    pub risk: Risk,
    /// The steps in topological order.
    pub steps: Vec<Step>,
    /// The enumerated item sets the plan rests on.
    pub enumerated: Vec<ItemSet>,
    /// The resolved capabilities (every candidate with its licence).
    pub capabilities: Vec<Capability>,
    /// Reversible defaults assumed.
    pub assumptions: Vec<String>,
    /// Irreversible ambiguities: ask, no plan.
    pub questions: Vec<Question>,
    /// The resolved destination root when there is one.
    #[serde(default)]
    pub destination: Option<String>,
    /// The graph epoch the plan was anchored at.
    pub graph_epoch: u64,
}

impl Plan {
    /// The plan hash (blake3 of the canonical compiled nodes, 16 hex chars).
    pub fn anchor(&self) -> String {
        plan_hash(&compile_nodes(self))
    }
}

/// The contract nodes a plan compiles to (one per tool step).
pub fn compile_nodes(plan: &Plan) -> Vec<Node> {
    plan.steps
        .iter()
        // on-demand runner steps run through `run::execute_with` (the runner argv, not a tool
        // card), so they are not compiled into contract tool nodes
        .filter(|step| step.has_tool() && !crate::run::is_runner_step(step))
        .map(|step| {
            let mut node = Node::new(
                step.id.clone(),
                NodeKind::Tool {
                    card: step.tool.clone().unwrap_or_default(),
                    argv: step.argv.clone(),
                },
            );
            node.depends_on = step.depends_on.clone();
            node.undo = step.undo.as_ref().map(|undo| undo.description.clone());
            node.label = Some(step.description.clone());
            node
        })
        .collect()
}

/// Compile a plan into an M8.5 contract envelope, anchored at the plan hash and graph epoch.
pub fn compile_envelope(plan: &Plan, mode: Mode) -> (Envelope, ContractState) {
    let nodes = compile_nodes(plan);
    let mut envelope = Envelope {
        id: Some(plan.id.clone()),
        idem_key: Some(format!("intent:{}", plan.intent_id)),
        from: "user:intent".to_string(),
        mode,
        verbosity: if plan.steps.iter().any(|s| s.op == StepOp::Transform) {
            Verbosity::Verbose
        } else {
            Verbosity::Report
        },
        ..Envelope::default()
    };
    envelope
        .annotations
        .insert("plan".to_string(), plan.id.clone());
    envelope
        .annotations
        .insert("intent".to_string(), plan.intent_id.clone());
    envelope
        .annotations
        .insert("capability".to_string(), plan.goal.capability().to_string());
    let state = ContractState::Anchored {
        plan_hash: plan_hash(&nodes),
        graph_epoch: plan.graph_epoch,
    };
    envelope.nodes = nodes;
    (envelope, state)
}

/// Build the plan for a parsed intent.
///
/// Returns a plan with an empty `steps` and a question when the intent must be asked about
/// (no items matched, an ambiguity, no implementation for the capability).
pub fn build(
    intent_id: &str,
    parsed: &Parsed,
    home: &Path,
    registry: &Registry,
    now: u64,
    graph_epoch: u64,
) -> Plan {
    let plan_id = uuid::Uuid::now_v7().to_string();
    let mut plan = Plan {
        id: plan_id.clone(),
        intent_id: intent_id.to_string(),
        goal: parsed.fields.goal,
        risk: Risk::ReadOnly,
        steps: Vec::new(),
        enumerated: Vec::new(),
        capabilities: Vec::new(),
        assumptions: parsed.assumptions.clone(),
        questions: parsed.questions.clone(),
        destination: None,
        graph_epoch,
    };
    if parsed.fields.goal == Goal::Install {
        build_install(&mut plan, &parsed.fields, registry);
        plan.risk = plan
            .steps
            .iter()
            .map(|step| step.risk)
            .max()
            .unwrap_or(Risk::ReadOnly);
        return plan;
    }
    let set = enumerate(&parsed.fields.objects, home, now);
    if set.count == 0 {
        plan.questions.push(Question {
            text: format!("no files matched `{}` in {}", set.selector, set.root),
            candidates: vec![format!("widen the window ({})", set.selector)],
        });
        return plan;
    }
    match parsed.fields.goal {
        Goal::Move | Goal::Copy => build_transfer(&mut plan, &parsed.fields, &set, home, registry),
        Goal::Format | Goal::GroupBy | Goal::Index => {
            build_organize(&mut plan, &parsed.fields, &set, home, registry)
        }
        Goal::Import => build_import(&mut plan, &parsed.fields, &set, home, registry),
        Goal::Dedupe => build_dedupe(&mut plan, &parsed.fields, &set, registry),
        Goal::Install => build_install(&mut plan, &parsed.fields, registry),
    }
    plan.risk = plan
        .steps
        .iter()
        .map(|step| step.risk)
        .max()
        .unwrap_or(Risk::ReadOnly);
    plan
}

/// `install <tool>`: one ensure step through the ensure chain (present → on-demand runner →
/// package manager → cannot), or a question when nothing on the host can provide the package.
fn build_install(plan: &mut Plan, fields: &Fields, registry: &Registry) {
    let Some(package) = fields.package.as_deref() else {
        plan.questions.push(Question {
            text: "install needs a package name (e.g. `install rsync`)".to_string(),
            candidates: Vec::new(),
        });
        return;
    };
    let capability = registry.resolve_package(package);
    if capability.state == CapabilityState::Cannot {
        plan.questions.push(Question {
            text: format!(
                "cannot `install {package}` on this host: {}",
                capability.why()
            ),
            candidates: vec!["put an on-demand runner on PATH: nix, uvx or npx".to_string()],
        });
        return;
    }
    ensure_step(plan, &capability, "s");
}

fn next_id(plan: &Plan, prefix: &str) -> String {
    format!("{prefix}{}", plan.steps.len() + 1)
}

fn push_step(plan: &mut Plan, step: Step) {
    plan.steps.push(step);
}

fn base_step(
    plan: &Plan,
    prefix: &str,
    op: StepOp,
    tool: &str,
    argv: Vec<String>,
    description: String,
) -> Step {
    let id = next_id(plan, prefix);
    Step {
        idempotency_key: format!("{}/{id}", plan.id),
        id,
        op,
        tool: Some(tool.to_string()),
        argv,
        args: serde_json::Value::Null,
        description,
        dry_run: None,
        undo: None,
        risk: Risk::Reversible,
        compensable: true,
        depends_on: Vec::new(),
        on_fail: None,
        post: Vec::new(),
    }
}

/// The jq program that turns CSV rows into a JSON array of objects (header row = keys).
/// Quoted commas are out of scope; `mlr --icsv --ojson` is the candidate when jq is absent.
pub const CSV_TO_JSON_JQ: &str = "[inputs | split(\",\")] as $rows | $rows[0] as $h | $rows[1:] | map(select(length > 0) | . as $r | [range(0; ($h | length)) as $i | {key: $h[$i], value: ($r[$i] // \"\")}] | from_entries)";

/// One modelled package manager's install shape (T171): the tool to run, its argv, the dry-run
/// preview argv and the uninstall argv.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagerInstall {
    /// The command to run (`brew`, `nix-env`, `apt-get`, `dnf`, `pacman`).
    pub tool: &'static str,
    /// The install argv (no manager prefix — `tool` is the binary).
    pub argv: Vec<String>,
    /// The manager's own dry-run preview argv, when it has one.
    pub preview: Option<Vec<String>>,
    /// The uninstall argv.
    pub undo: Option<Vec<String>>,
}

/// The install argv, preview and uninstall argv for one modelled manager (`brew`, `nix` →
/// `nix-env`, `apt`/`apt-get`, `dnf`, `pacman`); `None` for any other manager (its spec argv is
/// used as written). Nothing here installs anything — the plan is a dry-run shape.
pub fn manager_install(manager: &str, package: &str) -> Option<ManagerInstall> {
    let strings = |parts: &[&str]| parts.iter().map(|p| (*p).to_string()).collect::<Vec<_>>();
    match manager {
        "brew" => Some(ManagerInstall {
            tool: "brew",
            argv: vec!["install".to_string(), package.to_string()],
            preview: Some(vec![
                "install".to_string(),
                "-n".to_string(),
                package.to_string(),
            ]),
            undo: Some(vec!["uninstall".to_string(), package.to_string()]),
        }),
        "nix" => Some(ManagerInstall {
            tool: "nix-env",
            argv: vec!["-iA".to_string(), format!("nixpkgs.{package}")],
            preview: Some(vec![
                "--dry-run".to_string(),
                "-iA".to_string(),
                format!("nixpkgs.{package}"),
            ]),
            undo: Some(vec!["-e".to_string(), package.to_string()]),
        }),
        "apt" | "apt-get" => Some(ManagerInstall {
            tool: "apt-get",
            argv: vec!["install".to_string(), package.to_string()],
            preview: Some(vec![
                "install".to_string(),
                "-s".to_string(),
                package.to_string(),
            ]),
            undo: Some(vec!["remove".to_string(), package.to_string()]),
        }),
        "dnf" => Some(ManagerInstall {
            tool: "dnf",
            argv: vec!["install".to_string(), package.to_string()],
            preview: Some(vec![
                "install".to_string(),
                "--assumeno".to_string(),
                package.to_string(),
            ]),
            undo: Some(vec!["remove".to_string(), package.to_string()]),
        }),
        "pacman" => Some(ManagerInstall {
            tool: "pacman",
            argv: vec!["-S".to_string(), package.to_string()],
            preview: Some(vec![
                "-S".to_string(),
                "--print".to_string(),
                package.to_string(),
            ]),
            undo: Some(vec!["-R".to_string(), package.to_string()]),
        }),
        _ => {
            let _ = strings;
            None
        }
    }
}

/// The ensure step for an absent capability, plus the capability list entry.
fn ensure_step(plan: &mut Plan, capability: &Capability, prefix: &str) -> Option<String> {
    plan.capabilities.push(capability.clone());
    if capability.state != CapabilityState::Ensure {
        return None;
    }
    let candidate = capability.chosen()?;
    let install = candidate.install.as_ref()?;
    if install.is_on_demand() {
        // the on-demand runner layer (§15.4): the step runs the tool through `nix run` / `uvx` /
        // `npx` without installing it — the runner is named in the description and is the tool
        let mut step = base_step(
            plan,
            prefix,
            StepOp::Ensure,
            &install.manager,
            install.argv.clone(),
            format!(
                "ensure `{}` on demand via {} ({})",
                candidate.tool, install.manager, install.package
            ),
        );
        step.risk = Risk::Reversible;
        step.compensable = true;
        step.undo = None;
        let id = step.id.clone();
        push_step(plan, step);
        // R29: the ephemeral `nix run` offer is never cached as installed
        if install.is_ephemeral() {
            plan.assumptions.push(format!(
                "ephemeral: `{}` via nix run nixpkgs#{} — never cached as installed",
                candidate.tool, install.package
            ));
        }
        return Some(id);
    }
    // the modelled managers render their own argv, preview and uninstall (T171); an unmodelled
    // manager keeps the spec's argv as written
    let modelled = manager_install(&install.manager, &install.package);
    let tool = modelled
        .as_ref()
        .map(|m| m.tool.to_string())
        .unwrap_or_else(|| install.manager.clone());
    let argv = modelled
        .as_ref()
        .map(|m| m.argv.clone())
        .unwrap_or_else(|| install.argv.clone());
    let mut step = base_step(
        plan,
        prefix,
        StepOp::Ensure,
        &tool,
        argv,
        format!(
            "ensure `{}` via {} install {}",
            candidate.tool, install.manager, install.package
        ),
    );
    // simulated in the dry-run before acting: `brew install -n <pkg>`, `apt-get install -s <pkg>`,
    // `dnf install --assumeno <pkg>`, `pacman -S --print <pkg>`, `nix-env --dry-run -iA …`
    if let Some(preview) = modelled.as_ref().and_then(|m| m.preview.clone()) {
        step.dry_run = Some(preview);
    }
    step.risk = Risk::Reversible;
    step.compensable = false;
    let undo_argv = modelled
        .as_ref()
        .and_then(|m| m.undo.clone())
        .unwrap_or_else(|| vec!["uninstall".to_string(), install.package.clone()]);
    step.undo = Some(UndoOp {
        tool,
        argv: undo_argv,
        description: format!("uninstall `{}`", install.package),
    });
    let id = step.id.clone();
    push_step(plan, step);
    Some(id)
}

/// Move/copy: mkdir destination → (ensure) → one step per item, each with its inverse.
fn build_transfer(
    plan: &mut Plan,
    fields: &Fields,
    set: &ItemSet,
    home: &Path,
    registry: &Registry,
) {
    plan.enumerated.push(set.clone());
    let destination = match &fields.destination {
        Some(destination) => PathBuf::from(expand(destination, home)),
        None => {
            plan.questions.push(Question {
                text: "no destination named".to_string(),
                candidates: Vec::new(),
            });
            return;
        }
    };
    let destination_text = destination.to_string_lossy().to_string();
    plan.destination = Some(destination_text.clone());

    let capability = registry.resolve(fields.goal.capability());
    if capability.state == CapabilityState::Cannot {
        plan.questions.push(Question {
            text: format!(
                "cannot `{}` on this host: {}",
                fields.goal.capability(),
                capability.why()
            ),
            candidates: Vec::new(),
        });
        return;
    }
    let tool = capability
        .chosen()
        .map(|c| c.tool.clone())
        .unwrap_or_else(|| "mv".to_string());

    // s1: mkdir the destination.
    let mut mkdir = base_step(
        plan,
        "s",
        StepOp::Mkdir,
        "mkdir",
        vec!["-p".to_string(), destination_text.clone()],
        format!("create destination {destination_text}"),
    );
    mkdir.risk = Risk::Reversible;
    mkdir.undo = Some(UndoOp {
        tool: "rmdir".to_string(),
        argv: vec![destination_text.clone()],
        description: "remove the created directory".to_string(),
    });
    let mkdir_id = mkdir.id.clone();
    push_step(plan, mkdir);

    let ensure_id = ensure_step(plan, &capability, "s");

    let verb = if fields.goal == Goal::Copy {
        "-R"
    } else {
        "-f"
    };
    let mut sources = Vec::new();
    for item in &set.items {
        let target = destination.join(&item.name);
        let target_text = target.to_string_lossy().to_string();
        let op = if fields.goal == Goal::Copy {
            StepOp::Copy
        } else {
            StepOp::Move
        };
        let mut step = base_step(
            plan,
            "s",
            op,
            &tool,
            vec![verb.to_string(), item.path.clone(), target_text.clone()],
            format!("{} {} → {}", op.name(), item.name, destination_text),
        );
        step.args = serde_json::json!({"src": item.path, "dst": target_text, "size": item.size});
        step.depends_on = vec![mkdir_id.clone()];
        if let Some(ensure) = &ensure_id {
            step.depends_on.push(ensure.clone());
        }
        step.undo = Some(UndoOp {
            tool: if op == StepOp::Copy { "rm" } else { &tool }.to_string(),
            argv: if op == StepOp::Copy {
                vec!["-f".to_string(), target_text.clone()]
            } else {
                vec!["-f".to_string(), target_text.clone(), item.path.clone()]
            },
            description: if op == StepOp::Copy {
                format!("delete copy {}", target_text)
            } else {
                format!("move {} back to {}", item.name, set.root)
            },
        });
        step.post = Vec::new();
        sources.push(item.path.clone());
        push_step(plan, step);
    }
    let before = count_files(&destination);
    if let Some(last) = plan.steps.last_mut()
        && last.op != StepOp::Mkdir
    {
        last.post = vec![
            Postcondition::CountDelta {
                path: destination_text.clone(),
                from: before,
                delta: set.items.len() as i64,
            },
            Postcondition::Gone { paths: sources },
        ];
    }
}

/// Index / group / format: mkdir date directories, ensure the formatter, then transform or move.
fn build_organize(
    plan: &mut Plan,
    fields: &Fields,
    set: &ItemSet,
    home: &Path,
    registry: &Registry,
) {
    plan.enumerated.push(set.clone());
    let root = match &fields.objects.root {
        Some(root) => PathBuf::from(expand(root, home)),
        None => set.root.clone().into(),
    };
    let root_text = root.to_string_lossy().to_string();
    let format = fields.constraints.format.clone();
    if let Some(format) = &format
        && format != "json"
    {
        plan.questions.push(Question {
            text: format!("unknown target format `{format}`"),
            candidates: vec!["json".to_string()],
        });
        return;
    }
    let formatter = if format.is_some() {
        let capability = registry.resolve("format.json");
        if capability.state == CapabilityState::Cannot {
            plan.questions.push(Question {
                text: format!("cannot format.json on this host: {}", capability.why()),
                candidates: Vec::new(),
            });
            return;
        }
        Some(capability)
    } else {
        None
    };
    let ensure_id = formatter
        .as_ref()
        .and_then(|capability| ensure_step(plan, capability, "s"));
    if format.is_none() {
        let capability = registry.resolve("group.by");
        plan.capabilities.push(capability);
    }

    let base = if fields.constraints.group_by_day || fields.constraints.chunk_size.is_some() {
        let grouped = root.join("by-day");
        plan.destination = Some(grouped.to_string_lossy().to_string());
        grouped
    } else {
        plan.destination = Some(root_text.clone());
        root.clone()
    };

    let mut made_dirs: Vec<String> = Vec::new();
    let mut outputs: Vec<String> = Vec::new();
    let mut moves: Vec<(String, String)> = Vec::new();
    for (index, item) in set.items.iter().enumerate() {
        let dir = if fields.constraints.group_by_day {
            base.join(&item.date)
        } else {
            base.clone()
        };
        let dir_text = dir.to_string_lossy().to_string();
        if !made_dirs.contains(&dir_text) {
            let mut mkdir = base_step(
                plan,
                "s",
                StepOp::Mkdir,
                "mkdir",
                vec!["-p".to_string(), dir_text.clone()],
                format!("create directory {dir_text}"),
            );
            mkdir.undo = Some(UndoOp {
                tool: "rmdir".to_string(),
                argv: vec![dir_text.clone()],
                description: "remove the created directory".to_string(),
            });
            if let Some(ensure) = &ensure_id {
                mkdir.depends_on = vec![ensure.clone()];
            }
            push_step(plan, mkdir);
            made_dirs.push(dir_text.clone());
        }
        match &formatter {
            Some(capability) => {
                let tool = capability
                    .chosen()
                    .map(|c| c.tool.clone())
                    .unwrap_or_else(|| "jq".to_string());
                let stem = Path::new(&item.name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&item.name);
                let out = dir.join(format!("{stem}.json"));
                let out_text = out.to_string_lossy().to_string();
                let argv = if tool == "jq" {
                    vec![
                        "-n".to_string(),
                        "-R".to_string(),
                        "-c".to_string(),
                        CSV_TO_JSON_JQ.to_string(),
                        item.path.clone(),
                    ]
                } else {
                    vec![
                        "--icsv".to_string(),
                        "--ojson".to_string(),
                        "cat".to_string(),
                        item.path.clone(),
                    ]
                };
                let mut step = base_step(
                    plan,
                    "s",
                    StepOp::Transform,
                    &tool,
                    argv,
                    format!(
                        "{}: {} → {}",
                        format.as_deref().unwrap_or(""),
                        item.name,
                        out_text
                    ),
                );
                step.args = serde_json::json!({
                    "src": item.path,
                    "out": out_text,
                    "format": "json",
                    "day": item.date,
                });
                step.depends_on = vec![format!("s{}", plan.steps.len())];
                if let Some(ensure) = &ensure_id {
                    step.depends_on.push(ensure.clone());
                }
                step.undo = Some(UndoOp {
                    tool: "rm".to_string(),
                    argv: vec!["-f".to_string(), out_text.clone()],
                    description: format!("delete generated {}", out_text),
                });
                outputs.push(out_text);
                push_step(plan, step);
                let _ = index;
            }
            None => {
                let target = dir.join(&item.name);
                let target_text = target.to_string_lossy().to_string();
                let mut step = base_step(
                    plan,
                    "s",
                    StepOp::Move,
                    "mv",
                    vec!["-f".to_string(), item.path.clone(), target_text.clone()],
                    format!("group {} → {}", item.name, dir_text),
                );
                step.args =
                    serde_json::json!({"src": item.path, "dst": target_text, "day": item.date});
                step.undo = Some(UndoOp {
                    tool: "mv".to_string(),
                    argv: vec!["-f".to_string(), target_text.clone(), item.path.clone()],
                    description: format!("move {} back", item.name),
                });
                moves.push((item.path.clone(), target_text.clone()));
                push_step(plan, step);
            }
        }
    }
    if let Some(last) = plan.steps.last_mut() {
        if !outputs.is_empty() {
            last.post = vec![Postcondition::JsonValid {
                paths: outputs.clone(),
            }];
        } else if !moves.is_empty() {
            last.post = vec![Postcondition::Gone {
                paths: moves.iter().map(|(src, _)| src.clone()).collect(),
            }];
        }
    }
}

/// Import: (ensure) → one import step for the enumerated set, verified against the library count.
fn build_import(
    plan: &mut Plan,
    fields: &Fields,
    set: &ItemSet,
    _home: &Path,
    registry: &Registry,
) {
    plan.enumerated.push(set.clone());
    let library = match &fields.destination {
        Some(library) => expand(library, _home),
        None => {
            plan.questions.push(Question {
                text: "no photos library named".to_string(),
                candidates: Vec::new(),
            });
            return;
        }
    };
    let before = photos_library_count(Path::new(&library)).unwrap_or(0);
    let capability = registry.resolve("import.photos");
    plan.capabilities.push(capability.clone());
    if capability.state == CapabilityState::Cannot {
        plan.questions.push(Question {
            text: format!("cannot import.photos on this host: {}", capability.why()),
            candidates: Vec::new(),
        });
        return;
    }
    let tool = capability
        .chosen()
        .map(|c| c.tool.clone())
        .unwrap_or_else(|| "osascript".to_string());
    let count = set.count.to_string();
    let argv = if tool == "osascript" {
        vec![
            "-e".to_string(),
            format!(
                "tell application \"Photos\" to import POSIX file \"{}\"",
                set.root
            ),
        ]
    } else {
        vec![library.clone(), count.clone()]
    };
    let mut step = base_step(
        plan,
        "s",
        StepOp::Import,
        &tool,
        argv,
        format!("import {} into the library", plural_files(set.count)),
    );
    step.args = serde_json::json!({"library": library, "count": set.count});
    step.post = vec![Postcondition::PhotosLibraryCount {
        library,
        before,
        delta: set.count as i64,
    }];
    step.undo = Some(UndoOp {
        tool: tool.clone(),
        argv: vec![library_for_undo(&step), "--undo".to_string()],
        description: "remove the imported items".to_string(),
    });
    push_step(plan, step);
    plan.destination = Some(
        plan.steps[0].args["library"]
            .as_str()
            .unwrap_or("")
            .to_string(),
    );
}

fn library_for_undo(step: &Step) -> String {
    step.args["library"].as_str().unwrap_or("").to_string()
}

fn plural_files(count: usize) -> String {
    if count == 1 {
        "1 file".to_string()
    } else {
        format!("{count} files")
    }
}

/// Dedupe: the disposition is a question until the sentence names one (§15.7).
fn build_dedupe(plan: &mut Plan, fields: &Fields, set: &ItemSet, registry: &Registry) {
    plan.enumerated.push(set.clone());
    let capability = registry.resolve("dedupe.files");
    plan.capabilities.push(capability.clone());
    if capability.state == CapabilityState::Cannot {
        plan.questions.push(Question {
            text: format!("cannot dedupe.files on this host: {}", capability.why()),
            candidates: Vec::new(),
        });
    }
    let _ = fields;
}

/// A preview of one step for the dry-run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepPreview {
    /// The step id.
    pub id: String,
    /// The op name.
    pub op: String,
    /// One-line description.
    pub description: String,
    /// The tool.
    #[serde(default)]
    pub tool: Option<String>,
    /// The argv.
    pub argv: Vec<String>,
    /// The tool's own preview argv when it has one.
    #[serde(default)]
    pub preview: Option<Vec<String>>,
    /// The undo description.
    #[serde(default)]
    pub undo: Option<String>,
    /// The risk class.
    pub risk: Risk,
    /// Whether the step can be undone.
    pub compensable: bool,
}

/// What the dry-run returns: the engine's own diff (authoritative) and every enumerated set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryRun {
    /// The intent text.
    pub intent: String,
    /// The plan id.
    pub plan_id: String,
    /// The plan's risk class.
    pub risk: Risk,
    /// The destination root.
    #[serde(default)]
    pub destination: Option<String>,
    /// The enumerated item sets — every one is named.
    pub enumerated: Vec<ItemSet>,
    /// The steps.
    pub steps: Vec<StepPreview>,
    /// The resolved capabilities.
    pub capabilities: Vec<Capability>,
    /// The assumptions.
    pub assumptions: Vec<String>,
    /// The questions (a non-empty list means: ask, do not execute).
    pub questions: Vec<Question>,
    /// The engine's own diff lines (authoritative).
    pub diff: Vec<String>,
}

impl DryRun {
    /// The text form: every enumerated item set named with count, bytes, sample and provenance.
    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("intent: {}\n", self.intent));
        out.push_str(&format!(
            "plan {} risk={} destination={}\n",
            self.plan_id,
            self.risk.name(),
            self.destination.as_deref().unwrap_or("-")
        ));
        out.push_str(&format!("enumerated ({} set(s)):\n", self.enumerated.len()));
        for set in &self.enumerated {
            out.push_str(&format!(
                "  - {}: {}; provenance: {}; sample: {}\n",
                set.selector,
                set.summary(),
                if set.provenance.is_empty() {
                    "none".to_string()
                } else {
                    set.provenance.join(", ")
                },
                if set.sample.is_empty() {
                    "-".to_string()
                } else {
                    set.sample.join(", ")
                }
            ));
        }
        out.push_str("steps:\n");
        for step in &self.steps {
            out.push_str(&format!(
                "  {} {} {} [{}] compensable={}\n",
                step.id,
                step.op,
                step.description,
                step.risk.name(),
                step.compensable
            ));
            if let Some(preview) = &step.preview {
                out.push_str(&format!("      preview: {}\n", preview.join(" ")));
            }
            if let Some(undo) = &step.undo {
                out.push_str(&format!("      undo: {undo}\n"));
            }
        }
        for capability in &self.capabilities {
            out.push_str(&format!(
                "capability {}: {}\n",
                capability.capability,
                capability.why()
            ));
            for candidate in &capability.candidates {
                out.push_str(&format!(
                    "  candidate {:<10} licence={:<20} present={}\n",
                    candidate.tool, candidate.licence, candidate.present
                ));
            }
        }
        for assumption in &self.assumptions {
            out.push_str(&format!("assumed: {assumption}\n"));
        }
        for question in &self.questions {
            out.push_str(&format!(
                "question: {} (candidates: {})\n",
                question.text,
                question.candidates.join(", ")
            ));
        }
        out.push_str("diff:\n");
        for line in &self.diff {
            out.push_str(&format!("  {line}\n"));
        }
        out
    }
}

/// Compute the dry-run of a plan (§15.5): the engine's diff plus each tool's own preview.
pub fn dry_run(text: &str, plan: &Plan) -> DryRun {
    let mut diff = Vec::new();
    for set in &plan.enumerated {
        diff.push(format!(
            "enumerated {}: {} ({} bytes) in {}",
            set.selector, set.count, set.bytes, set.root
        ));
    }
    for step in &plan.steps {
        match step.op {
            StepOp::Move | StepOp::Copy => {
                let src = step.args["src"].as_str().unwrap_or("");
                let dst = step.args["dst"].as_str().unwrap_or("");
                diff.push(format!("{} {src} → {dst}", step.op.name()));
            }
            StepOp::Transform => {
                let src = step.args["src"].as_str().unwrap_or("");
                let out = step.args["out"].as_str().unwrap_or("");
                diff.push(format!("transform {src} → {out}"));
            }
            StepOp::Import => {
                diff.push(format!(
                    "import {} into {}",
                    step.args["count"], step.args["library"]
                ));
            }
            StepOp::Ensure => {
                diff.push(format!(
                    "ensure: {} {}",
                    step.tool.as_deref().unwrap_or(""),
                    step.argv.join(" ")
                ));
            }
            StepOp::Mkdir => {
                diff.push(format!(
                    "mkdir {}",
                    step.argv.get(1).cloned().unwrap_or_default()
                ));
            }
            _ => {}
        }
    }
    for step in &plan.steps {
        for post in &step.post {
            diff.push(post.describe());
        }
    }
    DryRun {
        intent: text.to_string(),
        plan_id: plan.id.clone(),
        risk: plan.risk,
        destination: plan.destination.clone(),
        enumerated: plan.enumerated.clone(),
        steps: plan
            .steps
            .iter()
            .map(|step| StepPreview {
                id: step.id.clone(),
                op: step.op.name().to_string(),
                description: step.description.clone(),
                tool: step.tool.clone(),
                argv: step.argv.clone(),
                preview: step.dry_run.clone(),
                undo: step.undo.as_ref().map(|undo| undo.description.clone()),
                risk: step.risk,
                compensable: step.compensable,
            })
            .collect(),
        capabilities: plan.capabilities.clone(),
        assumptions: plan.assumptions.clone(),
        questions: plan.questions.clone(),
        diff,
    }
}
