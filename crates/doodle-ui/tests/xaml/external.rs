//! Builds a copy of the workspace with the sample app as a member and one
//! test control in each of two crates. The inner Cargo runs must not inherit
//! Cargo and coverage settings meant for this test. The edits rely on the
//! root manifest's `exclude` and `members` lines and on `reachable!(` in
//! `reachable_at_root.rs`.

use serde_json::Value;
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

const APP: &str = "fixtures/xaml";
const OUTER: &[&str] = &[
    "CARGO_MANIFEST_",
    "CARGO_PKG_",
    "CARGO_CRATE_NAME",
    "CARGO_BIN_",
    "CARGO_PRIMARY_PACKAGE",
    "CARGO_TARGET_TMPDIR",
    "CARGO_RUSTC_CURRENT_DIR",
    "CARGO_LLVM_COV",
    "OUT_DIR",
    "LLVM_PROFILE_FILE",
    "__CARGO_LLVM_COV",
];

fn cargo(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO"));
    cmd.current_dir(root);
    for (name, _) in env::vars_os() {
        if OUTER
            .iter()
            .any(|prefix| name.to_string_lossy().starts_with(prefix))
        {
            cmd.env_remove(name);
        }
    }
    if env::var_os("__CARGO_LLVM_COV_RUSTC_WRAPPER").is_some() {
        match env::var_os("__CARGO_LLVM_COV_RUSTC_WRAPPER_PRE_EXISTING") {
            Some(wrapper) => cmd.env("RUSTC_WRAPPER", wrapper),
            None => cmd.env_remove("RUSTC_WRAPPER"),
        };
    }
    cmd
}

fn success(output: &Output) -> &str {
    let stdout = str::from_utf8(&output.stdout).unwrap();
    assert!(
        output.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout
}

fn metadata(cmd: &mut Command) -> Value {
    let output = cmd
        .args(["metadata", "--all-features", "--format-version", "1"])
        .output()
        .expect("read Cargo metadata");
    serde_json::from_str(success(&output)).expect("Cargo metadata is JSON")
}

fn external_ids(metadata: &Value) -> BTreeSet<&str> {
    metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|pkg| !pkg.get("source").unwrap().is_null())
        .map(|pkg| pkg["id"].as_str().unwrap())
        .collect()
}

fn check_dependencies(metadata: &Value, manifest: &Path) {
    let app = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|pkg| Path::new(pkg["manifest_path"].as_str().unwrap()) == manifest)
        .expect("the staged fixture is in the workspace");
    assert_eq!(app["name"], "doodle-xaml-fixture");
    let mut deps: Vec<_> = app["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|dep| {
            assert_eq!(dep.get("rename"), Some(&Value::Null));
            assert_eq!(dep.get("target"), Some(&Value::Null));
            let kind = dep.get("kind").unwrap();
            (
                dep["name"].as_str().unwrap(),
                if kind.is_null() {
                    "normal"
                } else {
                    kind.as_str().unwrap()
                },
            )
        })
        .collect();
    deps.sort_unstable();
    assert_eq!(
        deps,
        [
            ("artic", "build"),
            ("artic", "normal"),
            ("doodle-ui", "build"),
            ("doodle-ui", "normal"),
        ]
    );
}

fn copy_inputs(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        let destination = to.join(entry.file_name());
        if kind.is_file() {
            fs::write(destination, fs::read(entry.path()).unwrap()).unwrap();
        } else if kind.is_dir() && entry.file_name() != "target" {
            copy_inputs(&entry.path(), &destination);
        }
    }
}

fn replace_once(file: &Path, old: &str, new: &str) {
    let source = fs::read_to_string(file).unwrap().replace("\r\n", "\n");
    assert_eq!(source.matches(old).count(), 1, "{}", file.display());
    fs::write(file, source.replace(old, new)).unwrap();
}

fn with_artic(manifest: &str, listed: bool) -> String {
    if listed {
        manifest.to_owned()
    } else {
        format!("{manifest}\n[dependencies.artic]\nworkspace = true\n")
    }
}

fn lists_artic(baseline: &Value, name: &str) -> bool {
    let package = baseline["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|pkg| pkg["name"] == name)
        .expect("the crate is in the original workspace");
    package["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .any(|dep| {
            dep["name"] == "artic"
                && dep["optional"] == false
                && dep.get("kind") == Some(&Value::Null)
                && dep.get("rename") == Some(&Value::Null)
                && dep.get("target") == Some(&Value::Null)
        })
}

#[test]
fn adds_artic_without_a_dependencies_table() {
    let manifest = "[lints]\nworkspace = true\n";
    assert_eq!(
        with_artic(manifest, false),
        "[lints]\nworkspace = true\n\n[dependencies.artic]\nworkspace = true\n"
    );
}

#[test]
fn adds_artic_alongside_other_dependencies() {
    let manifest = "[dependencies]\ndoodle-core.workspace = true\n\n[lints]\nworkspace = true\n";
    assert_eq!(
        with_artic(manifest, false),
        "[dependencies]\ndoodle-core.workspace = true\n\n[lints]\nworkspace = true\n\n[dependencies.artic]\nworkspace = true\n"
    );
}

#[test]
fn leaves_an_existing_artic_dependency_alone() {
    let manifest = "[dependencies]\nartic.workspace = true\n\n[lints]\nworkspace = true\n";
    assert_eq!(with_artic(manifest, true), manifest);
}

#[test]
fn only_a_plain_artic_dependency_in_the_selected_crate_counts() {
    use serde_json::json;

    let plain = json!({
        "name": "artic",
        "optional": false,
        "kind": null,
        "rename": null,
        "target": null,
    });
    let baseline = json!({
        "packages": [
            {"name": "doodle-controls", "dependencies": [plain]},
            {"name": "doodle-theme", "dependencies": [plain]},
        ]
    });
    assert!(lists_artic(&baseline, "doodle-theme"));

    for (field, value) in [
        ("name", json!("artic-core")),
        ("optional", json!(true)),
        ("kind", json!("dev")),
        ("kind", json!("build")),
        ("rename", json!("ui")),
        ("target", json!("cfg(unix)")),
    ] {
        let mut changed = baseline.clone();
        changed["packages"][1]["dependencies"][0][field] = value;
        assert!(!lists_artic(&changed, "doodle-theme"), "{field}");
        assert!(lists_artic(&changed, "doodle-controls"), "{field}");
    }
}

struct Staged {
    root: PathBuf,
    target: PathBuf,
}

impl Staged {
    fn new(original: &Path, baseline: &Value) -> Self {
        let target = PathBuf::from(baseline["target_directory"].as_str().unwrap());
        assert!(target.is_absolute());
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("xaml-{}-{stamp}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let staged = Self { root, target };
        let root = &staged.root;
        for file in ["Cargo.toml", "Cargo.lock"] {
            fs::write(root.join(file), fs::read(original.join(file)).unwrap()).unwrap();
        }
        for dir in ["crates", "fixtures/registrations", APP] {
            copy_inputs(&original.join(dir), &root.join(dir));
        }
        replace_once(
            &root.join("Cargo.toml"),
            "exclude = [\"fixtures/xaml\"]\nmembers = [",
            "members = [\n    \"fixtures/xaml\",",
        );
        for name in ["controls", "theme"] {
            let package = format!("doodle-{name}");
            let member = root.join("crates").join(&package);
            let manifest = member.join("Cargo.toml");
            let text = fs::read_to_string(&manifest).unwrap();
            fs::write(manifest, with_artic(&text, lists_artic(baseline, &package))).unwrap();
            let lib = member.join("src/lib.rs");
            let probe = fs::read_to_string(root.join(APP).join(format!("{name}.rs"))).unwrap();
            let source = fs::read_to_string(&lib).unwrap();
            fs::write(lib, format!("{source}\n{probe}")).unwrap();
        }
        replace_once(
            &root.join("crates/doodle-ui/tests/reachable_at_root.rs"),
            "reachable!(",
            "reachable!(controls::ProbeLamp, theme::ProbeTile, ",
        );
        staged
    }

    fn command(&self) -> Command {
        let mut command = cargo(&self.root);
        command.env("CARGO_TARGET_DIR", &self.target);
        command
    }

    fn test(&self, args: &[&str]) -> Output {
        let mut command = self.command();
        command
            .args(["test", "--offline", "--locked", "-p"])
            .args(args);
        if !cfg!(debug_assertions) {
            command.arg("--release");
        }
        command.output().expect("run the staged tests")
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub(super) fn run() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let baseline = metadata(cargo(workspace).arg("--locked"));
    let staged = Staged::new(workspace, &baseline);
    let graph = metadata(staged.command().arg("--offline"));
    let ids = external_ids(&baseline);
    assert!(
        !ids.is_empty(),
        "expected external packages in the workspace"
    );
    assert_eq!(external_ids(&graph), ids);
    let fixture = staged.root.join(APP);
    check_dependencies(&graph, &fixture.join("Cargo.toml"));
    let registry = staged.test(&["doodle-ui", "--test", "reachable_at_root"]);
    for name in [
        "ui_types_are_at_their_crate_root",
        "defining_crates_have_facade_paths",
    ] {
        assert!(success(&registry).contains(&format!("test {name} ... ok")));
    }
    let app = ["doodle-xaml-fixture"];
    assert!(success(&staged.test(&app)).contains("test one_prefix_builds_both_controls ... ok"));
    copy_inputs(&fixture.join("invalid"), &fixture.join("src/views"));
    let invalid = staged.test(&app);
    assert!(!invalid.status.success());
    let error = String::from_utf8_lossy(&invalid.stderr).replace('\\', "/");
    for message in [
        "src/views/unknown_type.xaml:2:4: error: no type `MissingLamp` in `https://doodleui.dev/ui`",
        "src/views/unknown_namespace.xaml:3:4: error: no namespace `https://doodleui.dev/iu`",
    ] {
        assert!(error.contains(message), "{error}");
    }
}
