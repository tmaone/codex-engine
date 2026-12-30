//! T134 hermetic comp tests: recipe data, user override/extension, bad recipe path, fish/eza
//! surfaces, T133 config layers and component membership on member nodes.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use codex_graph::{Graph, Host, Platform, Recipe, Recipes, SurfaceKind};
use codex_proto::{Cell, CellKind, CellPath, CodexError, DataValue, ErrorCode, Facet, FacetMap};

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    prefix: PathBuf,
    bin_dir: PathBuf,
    fish_bin: PathBuf,
    fish_config: PathBuf,
    function_file: PathBuf,
    completion_file: PathBuf,
    man_file: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let prefix = dir.path().join("prefix");
        let bin_dir = dir.path().join("bin");
        for path in [
            home.join(".config/fish"),
            home.join(".config/fish/functions"),
            home.join(".config/fish/completions"),
            home.join(".cache/fish"),
            home.join(".local/share/fish"),
            prefix.join("etc/fish"),
            prefix.join("share/man/man1"),
            bin_dir.clone(),
        ] {
            fs::create_dir_all(&path).expect("fixture dir");
        }
        let fish_config = home.join(".config/fish/config.fish");
        fs::write(
            &fish_config,
            "# user config\nfish_add_path ~/.local/bin\nset -gx EDITOR vim\nset -gx PATH /usr/local/bin /usr/bin\n",
        )
        .expect("fish config");
        let function_file = home.join(".config/fish/functions/greet.fish");
        fs::write(&function_file, "function greet\n    echo hi\nend\n").expect("function");
        let completion_file = home.join(".config/fish/completions/git.fish");
        fs::write(&completion_file, "complete -c git -a 'status'\n").expect("completion");
        let prefix_config = prefix.join("etc/fish/config.fish");
        fs::write(&prefix_config, "set -gx PACKAGE_DEFAULT 1\n").expect("prefix config");
        let man_file = prefix.join("share/man/man1/fish.1");
        fs::write(&man_file, ".TH fish 1\n").expect("man");
        let fish_bin = bin_dir.join("fish");
        fs::write(&fish_bin, "#!/bin/sh\n").expect("fish bin");
        let mut permissions = fs::metadata(&fish_bin).expect("meta").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&fish_bin, permissions).expect("chmod");
        Self {
            _dir: dir,
            home,
            prefix,
            bin_dir,
            fish_bin,
            fish_config,
            function_file,
            completion_file,
            man_file,
        }
    }

    fn host(&self) -> Host {
        Host::new(Platform::MacOs, &self.home)
            .with_prefix(&self.prefix)
            .with_var("PATH", format!("{}:/usr/bin:/bin", self.bin_dir.display()))
            .with_fish_config(&self.fish_config)
    }
}

fn map_field<'a>(value: &'a DataValue, key: &str) -> &'a DataValue {
    let DataValue::Map(map) = value else {
        panic!("not a map: {value:?}");
    };
    map.get(key)
        .unwrap_or_else(|| panic!("missing key `{key}`"))
}

fn component_names(cell: &Cell) -> Vec<String> {
    let Some(DataValue::List(items)) = cell.facet_value(Facet::Component) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| match item {
            DataValue::Str(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn path_list(value: &DataValue) -> Vec<PathBuf> {
    let DataValue::List(items) = value else {
        panic!("not a list: {value:?}");
    };
    items
        .iter()
        .map(|item| match item {
            DataValue::Path(path) => path.clone(),
            other => panic!("not a path: {other:?}"),
        })
        .collect()
}

#[test]
fn shipped_recipes_parse_and_user_recipes_override_and_extend() {
    let fixture = Fixture::new();
    let host = fixture.host();
    let recipes = Recipes::load(&host).expect("shipped recipes");
    assert!(recipes.names().any(|name| name == "fish"));
    assert!(recipes.names().any(|name| name == "eza"));
    let fish = recipes.get("fish").expect("fish recipe");
    assert_eq!(fish.bins, vec!["fish".to_string()]);
    assert!(fish.config_dirs.contains(&"~/.config/fish".to_string()));
    assert!(fish.config_dirs.contains(&"/etc/fish".to_string()));
    assert!(fish.config_dirs.contains(&"{prefix}/etc/fish".to_string()));
    assert_eq!(fish.functions.len(), 2);
    assert_eq!(fish.env, vec!["FISH_CONFIG".to_string()]);
    assert_eq!(fish.man, vec!["man1/fish.1".to_string()]);

    let user_dir = fixture.home.join(".config/codex/comp");
    fs::create_dir_all(&user_dir).expect("user recipe dir");
    fs::write(
        user_dir.join("fish.toml"),
        "[comp.fish]\nconfig_dirs = [\"~/.config/fish-extra\"]\ncache = \"~/.cache/fish-extra\"\n",
    )
    .expect("user fish recipe");
    fs::write(
        user_dir.join("mytool.toml"),
        "[comp.mytool]\nbins = [\"mytool\"]\ncache = \"~/.cache/mytool\"\n",
    )
    .expect("user mytool recipe");
    fs::create_dir_all(fixture.home.join(".config/fish-extra")).expect("extra config");
    fs::create_dir_all(fixture.home.join(".cache/fish-extra")).expect("extra cache");
    fs::create_dir_all(fixture.home.join(".cache/mytool")).expect("mytool cache");

    let recipes = Recipes::load(&host).expect("user recipes");
    let fish = recipes.get("fish").expect("fish recipe");
    assert!(fish.config_dirs.contains(&"~/.config/fish".to_string()));
    assert!(
        fish.config_dirs
            .contains(&"~/.config/fish-extra".to_string())
    );
    assert_eq!(fish.cache.as_deref(), Some("~/.cache/fish-extra"));
    assert_eq!(fish.bins, vec!["fish".to_string()]);
    assert!(fish.origin.ends_with("fish.toml"));
    assert!(recipes.get("mytool").is_some());

    // A user-defined component computes through the graph.
    let graph = Graph::with_host(host);
    let custom = graph.resolve_str("comp.mytool").expect("comp.mytool");
    assert_eq!(custom.kind, Some(CellKind::Directory));
    let cache = graph
        .resolve_str("comp.mytool.cache")
        .expect("mytool cache");
    assert_eq!(
        cache.value,
        DataValue::List(vec![DataValue::Path(fixture.home.join(".cache/mytool"))])
    );
    assert_eq!(component_names(&custom), vec!["comp.mytool".to_string()]);
}

#[test]
fn bad_recipe_is_an_error_carrying_its_path() {
    let fixture = Fixture::new();
    let user_dir = fixture.home.join(".config/codex/comp");
    fs::create_dir_all(&user_dir).expect("user recipe dir");
    let bad = user_dir.join("broken.toml");
    fs::write(&bad, "[comp.broken]\nbins = \"not a list\"\n").expect("bad recipe");
    let host = fixture.host();
    let err = Recipes::load(&host).expect_err("bad recipe must fail");
    let payload = err.to_payload();
    assert_eq!(payload.code, ErrorCode::Parse);
    assert_eq!(
        payload.path.as_deref(),
        Some(bad.display().to_string().as_str())
    );
    assert!(
        payload.message.contains(&bad.display().to_string()),
        "{}",
        payload.message
    );

    let malformed = user_dir.join("broken.toml");
    fs::write(&malformed, "[comp.broken\nbins = [").expect("malformed");
    let malformed_err = Recipes::load(&host).expect_err("malformed TOML");
    let malformed_payload = malformed_err.to_payload();
    assert_eq!(malformed_payload.code, ErrorCode::Parse);
    assert_eq!(
        malformed_payload.path.as_deref(),
        Some(bad.display().to_string().as_str())
    );
}

#[test]
fn fish_reports_its_six_surfaces_config_layers_and_members() {
    let fixture = Fixture::new();
    let host = fixture.host();
    let graph = Graph::with_host(host);
    let fish = graph.resolve_str("comp.fish").expect("comp.fish");
    assert_eq!(fish.kind, Some(CellKind::Directory));
    assert_eq!(component_names(&fish), vec!["comp.fish".to_string()]);
    assert_eq!(
        fish.facet_value(Facet::ComponentSrc),
        Some(&DataValue::Str("recipe".into()))
    );
    assert!(matches!(
        fish.facet_value(Facet::Incomplete),
        Some(DataValue::Bool(_))
    ));
    assert!(matches!(
        fish.facet_value(Facet::Coverage),
        Some(DataValue::List(_))
    ));
    let DataValue::Map(summary) = &fish.value else {
        panic!("comp.fish value is not a map");
    };
    let surface_names: Vec<&str> = summary.keys().filter(|key| *key != "bins").collect();
    assert_eq!(
        surface_names,
        vec![
            "cache",
            "completions",
            "config",
            "functions",
            "man",
            "state"
        ]
    );
    for (surface, kind) in [
        ("cache", "cache"),
        ("completions", "completions"),
        ("config", "config"),
        ("functions", "functions"),
        ("man", "man"),
        ("state", "state"),
    ] {
        assert_eq!(
            map_field(map_field(&fish.value, surface), "surface_kind"),
            &DataValue::Str(kind.to_string()),
            "{surface}"
        );
        let cell = graph
            .resolve_str(&format!("comp.fish.{surface}"))
            .expect("surface cell");
        assert_eq!(
            cell.facet_value(Facet::Ext),
            Some(&DataValue::Str(kind.to_string())),
            "{surface}"
        );
    }

    let children: Vec<String> = graph
        .children(&"comp.fish".parse().expect("path"))
        .expect("children")
        .iter()
        .map(|cell| cell.path.to_string())
        .collect();
    assert_eq!(
        children,
        vec![
            "comp.fish.bins",
            "comp.fish.cache",
            "comp.fish.completions",
            "comp.fish.config",
            "comp.fish.functions",
            "comp.fish.man",
            "comp.fish.state",
        ]
    );

    let functions = graph.resolve_str("comp.fish.functions").expect("functions");
    assert_eq!(
        path_list(&functions.value),
        vec![fixture.function_file.clone()]
    );
    let completions = graph
        .resolve_str("comp.fish.completions")
        .expect("completions");
    assert_eq!(
        path_list(&completions.value),
        vec![fixture.completion_file.clone()]
    );
    let man = graph.resolve_str("comp.fish.man").expect("man");
    assert_eq!(path_list(&man.value), vec![fixture.man_file.clone()]);

    let config = graph.resolve_str("comp.fish.config").expect("config");
    assert_eq!(
        config.facet_value(Facet::Layer),
        Some(&DataValue::Str("user".into()))
    );
    let Some(DataValue::List(layers)) = config.facet_value(Facet::Layers) else {
        panic!("config has no @layers");
    };
    let names: Vec<&str> = layers
        .iter()
        .map(|entry| match map_field(entry, "layer") {
            DataValue::Str(name) => name.as_str(),
            other => panic!("layer name not string: {other:?}"),
        })
        .collect();
    assert_eq!(names, vec!["package", "admin", "user"]);
    let package = &layers[0];
    assert_eq!(
        map_field(package, "source"),
        &DataValue::Str(fixture.prefix.join("etc/fish").display().to_string())
    );
    assert_eq!(map_field(package, "shadowed"), &DataValue::Bool(true));
    let user = &layers[2];
    assert_eq!(map_field(user, "shadowed"), &DataValue::Bool(false));
    assert_eq!(
        path_list(map_field(user, "value")),
        vec![fixture.fish_config.clone()]
    );

    let member = graph
        .resolve_str("comp.fish.functions.greet")
        .expect("functions member");
    assert_eq!(member.value, DataValue::Path(fixture.function_file.clone()));
    assert_eq!(component_names(&member), vec!["comp.fish".to_string()]);
    assert_eq!(
        member.facet_value(Facet::ComponentSrc),
        Some(&DataValue::Str("recipe".into()))
    );

    let bin = graph.resolve_str("bin.fish").expect("bin.fish");
    assert_eq!(bin.value, DataValue::Path(fixture.fish_bin.clone()));
    assert_eq!(component_names(&bin), vec!["comp.fish".to_string()]);
    let bin_facets = graph
        .facets(
            &"bin.fish".parse().expect("path"),
            &[Facet::Component, Facet::ComponentSrc],
        )
        .expect("bin facets");
    assert_eq!(
        bin_facets.value(Facet::Component),
        Some(&DataValue::List(vec![DataValue::Str("comp.fish".into())]))
    );
    assert_eq!(
        bin_facets.value(Facet::ComponentSrc),
        Some(&DataValue::Str("recipe".into()))
    );

    let fs_path = format!("fs.\"{}\"", fixture.function_file.display());
    let fs_cell = graph.resolve_str(&fs_path).expect("fs member");
    assert_eq!(component_names(&fs_cell), vec!["comp.fish".to_string()]);
}

#[test]
fn env_surface_is_reported_when_the_recipe_variable_is_present() {
    let fixture = Fixture::new();
    let host = fixture
        .host()
        .with_var("FISH_CONFIG", "/tmp/fish/config.fish");
    let graph = Graph::with_host(host);
    let env = graph.resolve_str("comp.fish.env").expect("comp.fish.env");
    assert_eq!(
        env.value,
        DataValue::List(vec![DataValue::Str("FISH_CONFIG".into())])
    );
    assert_eq!(
        env.facet_value(Facet::Ext),
        Some(&DataValue::Str("env".into()))
    );
    let fish = graph.resolve_str("comp.fish").expect("comp.fish");
    assert_eq!(
        map_field(map_field(&fish.value, "env"), "surface_kind"),
        &DataValue::Str("env".into())
    );
}

#[test]
fn config_cells_carry_component_membership() {
    let fixture = Fixture::new();
    let graph = Graph::with_host(fixture.host());
    let mut graph = graph;
    graph.mount(Box::new(FakeConfigResolver));
    let cell = graph
        .resolve_str("config.\"~/.config/fish/config.fish\".EDITOR")
        .expect("config cell");
    assert_eq!(component_names(&cell), vec!["comp.fish".to_string()]);
    assert_eq!(
        cell.facet_value(Facet::ComponentSrc),
        Some(&DataValue::Str("recipe".into()))
    );
}

#[derive(Debug)]
struct FakeConfigResolver;

impl codex_graph::Resolver for FakeConfigResolver {
    fn domain(&self) -> &'static str {
        "config"
    }

    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError> {
        let mut cell = Cell::new(
            path.clone(),
            CellKind::Configuration,
            DataValue::Str("vim".to_string()),
        );
        cell.set_facet(Facet::Value, DataValue::Str("vim".to_string()));
        cell.set_facet(Facet::Kind, CellKind::Configuration.to_value());
        Ok(cell)
    }

    fn children(&self, _path: &CellPath) -> Result<Vec<Cell>, CodexError> {
        Ok(Vec::new())
    }

    fn facets(&self, path: &CellPath, _wanted: &[Facet]) -> Result<FacetMap, CodexError> {
        Ok(self.resolve(path)?.facets)
    }
}

#[test]
fn eza_computes_and_convention_membership_is_marked() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.home.join(".config/eza")).expect("eza config dir");
    let graph = Graph::with_host(fixture.host());
    let eza = graph.resolve_str("comp.eza").expect("comp.eza");
    assert_eq!(eza.kind, Some(CellKind::Directory));
    let config = graph.resolve_str("comp.eza.config").expect("eza config");
    assert_eq!(map_field(&eza.value, "config"), &{
        let mut map = codex_proto::Map::new();
        map.insert("surface_kind", DataValue::Str("config".to_string()));
        map.insert(
            "paths",
            DataValue::List(vec![DataValue::Path(fixture.home.join(".config/eza"))]),
        );
        map.insert("count", DataValue::Int(1));
        map.insert("source", DataValue::Str("convention".to_string()));
        DataValue::Map(map)
    });
    assert_eq!(
        config.facet_value(Facet::ComponentSrc),
        Some(&DataValue::Str("convention".into()))
    );
    assert_eq!(component_names(&config), vec!["comp.eza".to_string()]);
}

#[test]
fn recipe_model_is_data_and_surface_kinds_are_closed() {
    let recipe = Recipe::parse(
        "demo",
        "test:demo",
        "[comp.demo]\nbins = [\"demo\"]\nconfig_dirs = [\"~/.config/demo\"]\ncache = \"~/.cache/demo\"\n",
    )
    .expect("recipe parses");
    assert_eq!(recipe.name, "demo");
    assert_eq!(recipe.bins, vec!["demo".to_string()]);
    let names: Vec<&str> = SurfaceKind::ALL.iter().map(|kind| kind.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "config",
            "data",
            "cache",
            "state",
            "history",
            "completions",
            "functions",
            "man",
            "plist",
            "env"
        ]
    );
    let err =
        Recipe::parse("demo", "test:demo", "[comp.demo]\nbogus = []\n").expect_err("unknown field");
    assert_eq!(err.to_payload().code, ErrorCode::Parse);
    assert!(err.to_payload().message.contains("bogus"));
}
