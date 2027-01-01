//! Compares Cargo's resolved dependency graph with the layer table and rules in
//! `docs/architecture.md`. Each rule sentence must match in the document and `RULES`.
//! The engine check follows every dependency kind, including the dev-dependencies
//! of the crates it reaches.
//! Every local crate in the graph must be a workspace member, even if only
//! an outside crate depends on it.
//! A `[patch]` pointing Artic at a local clone fails this test because the
//! clone is a local crate outside the workspace.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::process::Command;

const DOC: &str = "docs/architecture.md";
const TABLE: &str = "| Layer | Crate | Holds | Must not know |";
const HEADING: &str = "## Dependency rules";
const DOWN: &str =
    "Normal, build and dev dependencies between numbered layers point to a lower layer.";
const SELF: &str =
    "A crate may depend on itself only as a dev-dependency to enable features for its own tests.";
const DEV: &str = "A numbered crate may use a dev crate only as a dev-dependency.";
const TEST: &str = "Every dependency on `doodle-test` must be a dev-dependency.";
const TEST_DEPS: &str = "`doodle-test` cannot depend on `doodle-controls` or `doodle-ui`.";
const ENGINE: &str = "`doodle-engine` cannot depend on Artic, directly or indirectly, even in tests. It cannot use `doodle-test`.";
const THEME: &str = "`doodle-controls` may depend on `doodle-theme` only as a dev-dependency.";
const ADAPTERS: &str =
    "Only the gallery and dev-dependencies may use `artic-launch`, `artic-winit` or `artic-vello`.";

const RULES: [&str; 8] = [DOWN, SELF, DEV, TEST, TEST_DEPS, ENGINE, THEME, ADAPTERS];
const RULE_CRATES: [&str; 5] = [
    "doodle-engine",
    "doodle-theme",
    "doodle-controls",
    "doodle-ui",
    "doodle-test",
];

#[derive(Clone, Copy)]
enum Layer {
    Number(u32),
    Dev,
}

fn layers(doc: &str) -> Result<BTreeMap<&str, Layer>, String> {
    let mut lines = doc.lines().map(str::trim);
    if lines.clone().filter(|&line| line == TABLE).count() != 1
        || lines.clone().filter(|&line| line == HEADING).count() != 1
    {
        return Err(format!(
            "{DOC}: expected one layer table and one rules section"
        ));
    }
    lines.find(|&line| line == TABLE);
    if lines.next() != Some("|---|---|---|---|") {
        return Err(format!("{DOC}: invalid layer table separator"));
    }
    let mut layers = BTreeMap::new();
    let mut lines = lines.peekable();
    while let Some(row) = lines.next_if(|line| line.starts_with('|')) {
        let invalid = || format!("{DOC}: invalid layer row {row}");
        let cells = row[1..].strip_suffix('|').ok_or_else(invalid)?;
        let [level, package, holds, _] = cells.split('|').map(str::trim).collect::<Vec<_>>()[..]
        else {
            return Err(invalid());
        };
        let layer = match level {
            "dev" => Layer::Dev,
            n if n.bytes().all(|b| b.is_ascii_digit()) => {
                Layer::Number(n.parse().map_err(|_| invalid())?)
            }
            _ => return Err(invalid()),
        };
        let (name, note) = package
            .strip_prefix('`')
            .and_then(|s| s.split_once('`'))
            .ok_or_else(invalid)?;
        if name.is_empty()
            || holds.is_empty()
            || !matches!(note, "" | " (library name `doodle`)" | " (unpublished)")
            || layers.insert(name, layer).is_some()
        {
            return Err(invalid());
        }
    }
    if layers.is_empty() || lines.find(|&line| line == HEADING).is_none() {
        return Err(format!(
            "{DOC}: expected layers followed by dependency rules"
        ));
    }
    Ok(layers)
}

fn check_rules(doc: &str) -> Result<(), String> {
    let lines = doc
        .lines()
        .skip_while(|line| line.trim() != HEADING)
        .skip(1)
        .take_while(|line| !line.starts_with("# ") && !line.starts_with("## "));
    let mut rules = Vec::new();
    for line in lines {
        if let Some(rule) = line.strip_prefix("- ") {
            rules.push(rule);
        } else if !line.trim().is_empty() {
            return Err(format!("{DOC}: expected one rule per bullet, found {line}"));
        }
    }
    rules.sort_unstable();
    let mut expected = RULES;
    expected.sort_unstable();
    if rules != expected {
        return Err(format!(
            "{DOC}: dependency rules differ. Change each rule here and in crates/doodle-test/tests/boundaries.rs.\nexpected {expected:?}\nfound {rules:?}"
        ));
    }
    Ok(())
}

struct Edge<'a> {
    to: &'a str,
    kind: &'static str,
}

struct Graph<'a> {
    names: BTreeMap<&'a str, &'a str>,
    members: BTreeSet<&'a str>,
    local: BTreeSet<&'a str>,
    edges: BTreeMap<&'a str, Vec<Edge<'a>>>,
}

fn field<'a>(object: &'a Value, key: &str) -> Result<&'a str, String> {
    object[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing or invalid {key}"))
}

fn array<'a>(object: &'a Value, key: &str) -> Result<&'a [Value], String> {
    object[key]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("missing or invalid {key}"))
}

impl<'a> Graph<'a> {
    fn read(metadata: &'a Value) -> Result<Self, String> {
        let mut names = BTreeMap::new();
        let mut local = BTreeSet::new();
        for package in array(metadata, "packages")? {
            let id = field(package, "id")?;
            if !package["source"].is_string() {
                local.insert(id);
            }
            if names.insert(id, field(package, "name")?).is_some() {
                return Err(format!("duplicate package {id}"));
            }
        }
        let mut members = BTreeSet::new();
        let mut unique = BTreeSet::new();
        for member in array(metadata, "workspace_members")? {
            let id = member.as_str().ok_or("invalid workspace member")?;
            let name = names
                .get(id)
                .ok_or_else(|| format!("unknown workspace member {id}"))?;
            if !members.insert(id) || !unique.insert(name) {
                return Err(format!("duplicate workspace member {name}"));
            }
        }
        let mut edges = BTreeMap::new();
        for node in array(&metadata["resolve"], "nodes")? {
            let id = field(node, "id")?;
            let mut outgoing = Vec::new();
            for dep in array(node, "deps")? {
                let to = field(dep, "pkg")?;
                let kinds = array(dep, "dep_kinds")?;
                if !names.contains_key(to) || kinds.is_empty() {
                    return Err(format!(
                        "unknown package or missing dependency kinds for {id} -> {to}"
                    ));
                }
                for entry in kinds {
                    let kind = match entry.get("kind") {
                        Some(Value::Null) => "normal",
                        Some(Value::String(s)) if s == "build" => "build",
                        Some(Value::String(s)) if s == "dev" => "dev",
                        _ => return Err(format!("invalid dependency kind for {id} -> {to}")),
                    };
                    outgoing.push(Edge { to, kind });
                }
            }
            if edges.insert(id, outgoing).is_some() {
                return Err(format!("duplicate resolved package {id}"));
            }
        }
        if members.is_empty() || !edges.keys().eq(names.keys()) {
            return Err("empty workspace or inconsistent cargo metadata resolution".into());
        }
        Ok(Self {
            names,
            members,
            local,
            edges,
        })
    }

    fn check_engine(&self, engine: &'a str) -> Result<(), String> {
        let mut queue = VecDeque::from([engine]);
        let mut parent = BTreeMap::from([(engine, None)]);
        while let Some(id) = queue.pop_front() {
            let name = self.names[id];
            if matches!(name, "artic" | "doodle-test") || name.starts_with("artic-") {
                let mut steps = Vec::new();
                let mut current = id;
                while let Some((from, kind)) = parent[current] {
                    steps.push(format!(" -{kind}-> {}", self.names[current]));
                    current = from;
                }
                steps.reverse();
                return Err(format!(
                    "doodle-engine{}\n  rule: {ENGINE}\n  table: {DOC}",
                    steps.concat()
                ));
            }
            for edge in &self.edges[id] {
                parent.entry(edge.to).or_insert_with(|| {
                    queue.push_back(edge.to);
                    Some((id, edge.kind))
                });
            }
        }
        Ok(())
    }
}

fn direct_rule(
    from: &str,
    to: &str,
    dev: bool,
    source: Layer,
    target: Option<Layer>,
) -> Option<&'static str> {
    match (from, to) {
        ("doodle-controls", "doodle-theme") if !dev => Some(THEME),
        ("doodle-test", "doodle-controls" | "doodle-ui") => Some(TEST_DEPS),
        (_, "doodle-test") if !dev => Some(TEST),
        (_, "artic-launch" | "artic-winit" | "artic-vello") if from != "doodle-gallery" && !dev => {
            Some(ADAPTERS)
        }
        _ => match (source, target) {
            (Layer::Number(_), Some(Layer::Dev)) if !dev => Some(DEV),
            (Layer::Number(a), Some(Layer::Number(b))) if a <= b => Some(DOWN),
            _ => None,
        },
    }
}

fn check(doc: &str, metadata: &Value) -> Result<(), String> {
    let layers = layers(doc)?;
    check_rules(doc)?;
    for name in RULE_CRATES {
        if !layers.contains_key(name) {
            return Err(format!(
                "{DOC}: the layer table has no row for {name}, which the rules name"
            ));
        }
    }
    let graph = Graph::read(metadata)?;
    for &id in &graph.members {
        let name = graph.names[id];
        if !layers.contains_key(name) {
            return Err(format!("{DOC}: missing layer for {name}"));
        }
    }
    if layers.len() != graph.members.len() {
        return Err(format!(
            "{DOC}: layer table lists crates outside the workspace"
        ));
    }
    for (&id, edges) in &graph.edges {
        for &Edge { to, kind } in edges {
            if graph.local.contains(to) && !graph.members.contains(to) {
                let from = graph.names[id];
                let name = graph.names[to];
                return Err(format!(
                    "{from} -{kind}-> {name}\n  {name} is a local crate outside the workspace"
                ));
            }
        }
    }
    for &id in &graph.members {
        let from = graph.names[id];
        if from == "doodle-engine" {
            graph.check_engine(id)?;
        }
        for &Edge { to, kind } in &graph.edges[id] {
            let name = graph.names[to];
            let rule = if id == to {
                (kind != "dev").then_some(SELF)
            } else {
                let target = graph.members.contains(to).then(|| layers[name]);
                direct_rule(from, name, kind == "dev", layers[from], target)
            };
            if let Some(rule) = rule {
                return Err(format!(
                    "{from} -{kind}-> {name}\n  rule: {rule}\n  table: {DOC}"
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn workspace() {
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--locked",
            "--all-features",
            "--format-version",
            "1",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("run cargo metadata");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata =
        serde_json::from_slice(&output.stdout).expect("cargo metadata must produce JSON");
    if let Err(error) = check(include_str!("../../../docs/architecture.md"), &metadata) {
        panic!("{error}");
    }
}

fn document() -> String {
    let rules = RULES.join("\n- ");
    format!(
        "{TABLE}
|---|---|---|---|
| 0 | `doodle-engine` | Logic | Artic |
| 1 | `doodle-core` | Shared names | |
| 2 | `doodle-theme` | Palettes | |
| 3 | `doodle-controls` | Controls | |
| 4 | `doodle-ui` (library name `doodle`) | Exports | |
| dev | `doodle-test` (unpublished) | Helpers | |
| dev | `doodle-gallery` | App | |

Text outside the table.

{HEADING}

- {rules}

## Changing crates and dependencies

Text outside the rules."
    )
}

fn valid() -> Value {
    serde_json::from_str(include_str!("fixtures/valid.json")).unwrap()
}

#[test]
fn allowed_edges() {
    assert_eq!(check(&document(), &valid()), Ok(()));
}

macro_rules! forbidden {
    ($test:ident, $file:literal, $path:literal, $rule:expr) => {
        #[test]
        fn $test() {
            let input = include_str!(concat!("fixtures/", $file, ".json"));
            let graph = serde_json::from_str(input).unwrap();
            assert_eq!(
                check(&document(), &graph),
                Err(format!("{}\n  rule: {}\n  table: {DOC}", $path, $rule))
            );
        }
    };
}

forbidden!(
    upward_normal,
    "upward-normal",
    "doodle-core -normal-> doodle-controls",
    DOWN
);
forbidden!(
    upward_build,
    "upward-build",
    "doodle-core -build-> doodle-controls",
    DOWN
);
forbidden!(
    upward_dev,
    "upward-dev",
    "doodle-core -dev-> doodle-controls",
    DOWN
);
forbidden!(
    self_normal,
    "self-normal",
    "doodle-ui -normal-> doodle-ui",
    SELF
);
forbidden!(
    engine_artic,
    "engine-artic",
    "doodle-engine -normal-> artic",
    ENGINE
);
forbidden!(
    engine_indirect,
    "engine-indirect",
    "doodle-engine -dev-> bridge -build-> artic-core",
    ENGINE
);
forbidden!(
    engine_test,
    "engine-test",
    "doodle-engine -dev-> doodle-test",
    ENGINE
);
forbidden!(
    theme_controls,
    "theme-controls",
    "doodle-theme -normal-> doodle-controls",
    DOWN
);
forbidden!(
    controls_theme,
    "controls-theme",
    "doodle-controls -normal-> doodle-theme",
    THEME
);
forbidden!(
    controls_winit,
    "controls-winit",
    "doodle-controls -normal-> artic-winit",
    ADAPTERS
);
forbidden!(
    renamed_adapter,
    "renamed-adapter",
    "doodle-controls -build-> artic-vello",
    ADAPTERS
);
forbidden!(
    controls_gallery,
    "controls-gallery",
    "doodle-controls -normal-> doodle-gallery",
    DEV
);
forbidden!(
    controls_test,
    "controls-test",
    "doodle-controls -normal-> doodle-test",
    TEST
);
forbidden!(
    gallery_test,
    "gallery-test",
    "doodle-gallery -build-> doodle-test",
    TEST
);
forbidden!(
    test_ui,
    "test-ui",
    "doodle-test -normal-> doodle-ui",
    TEST_DEPS
);
forbidden!(
    test_controls,
    "test-controls",
    "doodle-test -normal-> doodle-controls",
    TEST_DEPS
);

#[test]
fn unlisted_member() {
    let graph = serde_json::from_str(include_str!("fixtures/unlisted.json")).unwrap();
    assert_eq!(
        check(&document(), &graph),
        Err(format!("{DOC}: missing layer for doodle-extra"))
    );
}

const DEPENDENCY_KINDS: [(Option<&str>, &str); 3] = [
    (None, "normal"),
    (Some("dev"), "dev"),
    (Some("build"), "build"),
];

#[test]
fn local_crate_outside_workspace() {
    for (kind, name) in DEPENDENCY_KINDS {
        let mut graph = valid();
        graph["packages"][7]["source"] = Value::Null;
        graph["resolve"]["nodes"][0]["deps"][0]["dep_kinds"] = json!([{"kind":kind}]);
        assert_eq!(
            check(&document(), &graph),
            Err(format!(
                "doodle-engine -{name}-> article\n  article is a local crate outside the workspace"
            ))
        );
    }
}

#[test]
fn indirect_local_crate_outside_workspace() {
    for (kind, name) in DEPENDENCY_KINDS {
        let mut graph = valid();
        let nodes = &mut graph["resolve"]["nodes"];
        let gallery = nodes[6]["deps"].as_array_mut().unwrap();
        assert_eq!(gallery.pop().unwrap()["pkg"], "p10");
        nodes[9]["deps"] = json!([{"pkg":"p10","dep_kinds":[{"kind":kind}]}]);
        graph["packages"][10]["source"] = Value::Null;
        assert_eq!(
            check(&document(), &graph),
            Err(format!(
                "artic-launch -{name}-> artic-vello\n  artic-vello is a local crate outside the workspace"
            ))
        );
    }
}

#[test]
fn self_build() {
    let mut graph = valid();
    graph["resolve"]["nodes"][4]["deps"][0]["dep_kinds"] = json!([{"kind":"build"}]);
    assert_eq!(
        check(&document(), &graph),
        Err(format!(
            "doodle-ui -build-> doodle-ui\n  rule: {SELF}\n  table: {DOC}"
        ))
    );
}

/// A graph of the crates in the layer table of `doc`, with one dependency.
fn one_edge(doc: &str, from: &str, to: &str, kind: Option<&str>) -> Value {
    let names: Vec<_> = layers(doc).unwrap().into_keys().collect();
    let packages: Vec<_> = names
        .iter()
        .map(|name| json!({"id":name,"name":name}))
        .collect();
    let nodes: Vec<_> = names
        .iter()
        .map(|&name| {
            let deps = if name == from {
                json!([{"pkg":to,"dep_kinds":[{"kind":kind}]}])
            } else {
                json!([])
            };
            json!({"id":name,"deps":deps})
        })
        .collect();
    json!({"packages":packages,"workspace_members":names,"resolve":{"nodes":nodes}})
}

#[test]
fn only_control_tests_may_use_the_theme() {
    let doc = include_str!("../../../docs/architecture.md");
    for (kind, name) in DEPENDENCY_KINDS {
        let theme_rule = (name != "dev").then_some(THEME);
        for (from, to, rule) in [
            ("doodle-controls", "doodle-theme", theme_rule),
            ("doodle-theme", "doodle-controls", Some(DOWN)),
        ] {
            let expected = match rule {
                Some(rule) => Err(format!(
                    "{from} -{name}-> {to}\n  rule: {rule}\n  table: {DOC}"
                )),
                None => Ok(()),
            };
            assert_eq!(check(doc, &one_edge(doc, from, to, kind)), expected);
        }
    }
}

#[test]
fn every_dependency_kind_counts() {
    let mut graph = valid();
    graph["resolve"]["nodes"][3]["deps"][2]["dep_kinds"] = json!([{"kind":"dev"},{"kind":null}]);
    assert_eq!(
        check(&document(), &graph),
        Err(format!(
            "doodle-controls -normal-> artic-winit\n  rule: {ADAPTERS}\n  table: {DOC}"
        ))
    );
}

#[test]
fn same_layer() {
    let doc = document().replace("| 1 | `doodle-core`", "| 0 | `doodle-core`");
    assert_eq!(
        check(&doc, &valid()),
        Err(format!(
            "doodle-core -normal-> doodle-engine\n  rule: {DOWN}\n  table: {DOC}"
        ))
    );
}

#[test]
fn controls_launch() {
    let mut graph = valid();
    let dep = &mut graph["resolve"]["nodes"][3]["deps"][2];
    dep["pkg"] = json!("p9");
    dep["dep_kinds"] = json!([{"kind":null}]);
    assert_eq!(
        check(&document(), &graph),
        Err(format!(
            "doodle-controls -normal-> artic-launch\n  rule: {ADAPTERS}\n  table: {DOC}"
        ))
    );
}

#[test]
fn test_ui_dev() {
    let mut graph = valid();
    graph["resolve"]["nodes"][5]["deps"] = json!([{"pkg":"p4","dep_kinds":[{"kind":"dev"}]}]);
    assert_eq!(
        check(&document(), &graph),
        Err(format!(
            "doodle-test -dev-> doodle-ui\n  rule: {TEST_DEPS}\n  table: {DOC}"
        ))
    );
}

#[test]
fn rules_section_holds_only_rules() {
    let doc = document();
    let indented = format!("  - {SELF}");
    let mut failures = Vec::new();
    for (changed, line) in [
        (
            doc.replace(DOWN, &format!("{DOWN}\n\n1. Extra rule.")),
            "1. Extra rule.",
        ),
        (
            doc.replace(DOWN, &format!("{DOWN}\n\n-\tExtra rule.")),
            "-\tExtra rule.",
        ),
        (
            doc.replace(
                ADAPTERS,
                &format!("{ADAPTERS}\n\n### More rules\n\n- Extra rule."),
            ),
            "### More rules",
        ),
        (
            doc.replace(DOWN, &format!("{DOWN}\n\nExtra rule.")),
            "Extra rule.",
        ),
        (
            doc.replace(&format!("- {SELF}"), &indented),
            indented.as_str(),
        ),
    ] {
        let result = check(&changed, &valid());
        if result != Err(format!("{DOC}: expected one rule per bullet, found {line}")) {
            failures.push((line, result));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn changed_rule_names_both_files() {
    let changed = document().replace(DOWN, "Different rule.");
    let error = check(&changed, &valid()).unwrap_err();
    assert!(error.contains("docs/architecture.md"), "{error}");
    assert!(
        error.contains("crates/doodle-test/tests/boundaries.rs"),
        "{error}"
    );
}

#[test]
fn rules_match_both_ways() {
    for changed in [
        document().replace(HEADING, ""),
        document().replace(DOWN, "Different rule."),
        document().replace(DOWN, &format!("{DOWN}\n  Except in tests.")),
        document().replace(DOWN, &format!("{DOWN}\n* Extra rule.")),
        document().replace(DOWN, &format!("{DOWN}\n- {DOWN}")),
        document().replace(DOWN, &format!("{DOWN}\n- Extra rule.")),
        document().replace(DOWN, &format!("{DOWN}\n\n- Extra rule.")),
        document().replace(&format!("- {SELF}\n"), ""),
    ] {
        assert!(check(&changed, &valid()).is_err(), "{changed}");
    }
}

#[test]
fn rules_need_their_crates() {
    let mut failures = Vec::new();
    for (index, name) in [
        (0, "doodle-engine"),
        (2, "doodle-theme"),
        (3, "doodle-controls"),
        (4, "doodle-ui"),
        (5, "doodle-test"),
    ] {
        let doc = document().replace(&format!("| `{name}`"), "| `doodle-renamed`");
        let mut graph = valid();
        graph["packages"][index]["name"] = json!("doodle-renamed");
        let result = check(&doc, &graph);
        if result
            != Err(format!(
                "{DOC}: the layer table has no row for {name}, which the rules name"
            ))
        {
            failures.push((name, result));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn malformed_table() {
    for changed in [
        document().replace(TABLE, ""),
        document().replace(TABLE, &format!("{TABLE}\n{TABLE}")),
        document().replace("|---|", "|a|"),
        document().replace("| 0 |", "| -1 |"),
        document().replace("| 0 |", "| +1 |"),
        document().replace("| 0 |", "| devs |"),
        document().replace("| 0 |", "| 0 | 1 |"),
        document().replace("| 1 |", "\n| 1 |"),
        document().replace("`doodle-core`", "doodle-core"),
        document().replace("`doodle-core`", "`doodle-test`"),
        document().replace("| 0 |", "| 0 | `extra` | Extra | |\n| 0 |"),
    ] {
        assert!(check(&changed, &valid()).is_err(), "{changed}");
    }
}

#[test]
fn malformed_metadata() {
    for (path, bad) in [
        ("/resolve", Value::Null),
        ("/resolve/nodes", json!([])),
        ("/resolve/nodes/0/id", json!("p1")),
        ("/resolve/nodes/0/id", json!("missing")),
        ("/resolve/nodes/0/deps", Value::Null),
        ("/resolve/nodes/0/deps/0/pkg", json!("missing")),
        ("/resolve/nodes/0/deps/0/dep_kinds", json!([])),
        ("/resolve/nodes/0/deps/0/dep_kinds", json!([{}])),
        ("/resolve/nodes/0/deps/0/dep_kinds/0/kind", json!("normal")),
        ("/workspace_members", json!([])),
        ("/workspace_members/0", json!("unknown")),
        ("/workspace_members/0", json!("p1")),
        ("/packages/1/id", json!("p0")),
        ("/packages/1/name", json!("doodle-engine")),
        ("/packages/1/name", json!("")),
    ] {
        let mut graph = valid();
        *graph.pointer_mut(path).unwrap() = bad.clone();
        assert!(check(&document(), &graph).is_err(), "{path} = {bad}");
    }
}
