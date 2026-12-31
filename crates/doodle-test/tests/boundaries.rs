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
const THEME: &str = "`doodle-theme` and `doodle-controls` cannot depend on each other.";
const ADAPTERS: &str =
    "Only the gallery and dev-dependencies may use `artic-launch`, `artic-winit` or `artic-vello`.";

const RULES: [&str; 8] = [DOWN, SELF, DEV, TEST, TEST_DEPS, ENGINE, THEME, ADAPTERS];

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
    let mut rules = Vec::new();
    let mut in_list = false;
    for line in lines.take_while(|line| !line.starts_with('#')) {
        if let Some(rule) = line.strip_prefix("- ") {
            rules.push(rule);
            in_list = true;
        } else if line.is_empty() {
            in_list = false;
        } else if in_list || line.starts_with("* ") || line.starts_with("+ ") {
            return Err(format!("{DOC}: expected one rule per bullet, found {line}"));
        }
    }
    rules.sort_unstable();
    let mut expected = RULES;
    expected.sort_unstable();
    if rules != expected {
        return Err(format!(
            "{DOC}: dependency rules differ from the boundary test\nexpected {expected:?}\nfound {rules:?}"
        ));
    }
    Ok(layers)
}

struct Edge<'a> {
    to: &'a str,
    kind: &'static str,
}

struct Graph<'a> {
    names: BTreeMap<&'a str, &'a str>,
    members: BTreeSet<&'a str>,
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
        for package in array(metadata, "packages")? {
            let id = field(package, "id")?;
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
        ("doodle-theme", "doodle-controls") | ("doodle-controls", "doodle-theme") => Some(THEME),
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
| 2 | `doodle-controls` | Controls | |
| 3 | `doodle-ui` (library name `doodle`) | Exports | |
| dev | `doodle-test` (unpublished) | Helpers | |
| dev | `doodle-gallery` | App | |

Text outside the table.

{HEADING}

- {rules}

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
    THEME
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
