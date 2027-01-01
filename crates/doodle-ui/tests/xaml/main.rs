//! Tests Doodle's XAML namespace and Rust paths with a sample app.

mod external;

use artic::view::crate_paths;
use artic::xaml::namespaces;
use doodle::xaml::{add_namespaces, add_paths};

#[test]
fn namespaces_keep_existing_crates_and_add_doodle_once() {
    const URI: &str = "https://doodleui.dev/ui";
    let mut map = namespaces();
    map.alias(URI, &["plant_controls"]);
    let mut expected = map.clone();
    expected.alias(URI, &["doodle_core", "doodle_controls", "doodle_theme"]);

    add_namespaces(&mut map);
    assert_eq!(map, expected);
    add_namespaces(&mut map);
    assert_eq!(map, expected);
}

#[test]
fn paths_keep_existing_mappings_and_add_doodle_once() {
    let mut paths = crate_paths();
    paths.path("plant_controls", "::plant::controls");
    let mut expected = paths.clone();
    expected.path("doodle_core", "::doodle::core");
    expected.path("doodle_controls", "::doodle::controls");
    expected.path("doodle_theme", "::doodle::theme");

    add_paths(&mut paths);
    assert_eq!(paths, expected);
    add_paths(&mut paths);
    assert_eq!(paths, expected);
}

#[test]
fn readme_shows_the_files_the_fixture_compiles() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |file: &str| {
        std::fs::read_to_string(root.join(file))
            .unwrap()
            .replace("\r\n", "\n")
    };
    let readme = format!("\n{}\n", read("README.md"));
    let manifest = format!("\n{}", read("fixtures/xaml/Cargo.toml"));
    let start = manifest.find("\n[dependencies]\n").unwrap() + 1;
    let build = read("fixtures/xaml/build.rs");
    let main = read("fixtures/xaml/src/main.rs");
    let module = &main[main.find("mod probes {\n").unwrap()..];
    let module = &module[..module.find("\n}\n").unwrap() + 3];

    for (language, source) in [
        ("toml", &manifest[start..]),
        ("rust", &build),
        ("rust", module),
    ] {
        let block = format!("\n```{language}\n{source}```\n");
        assert!(readme.contains(&block), "README.md must contain {block}");
    }
    for code in ["let view = probes::build(&mut tree);", "view.lamp"] {
        assert!(main.contains(code), "main.rs must contain {code}");
        assert!(readme.contains(code), "README.md must contain {code}");
    }
}

#[test]
#[ignore = "builds a separate app with valid and invalid views"]
fn external_app() {
    external::run();
}
