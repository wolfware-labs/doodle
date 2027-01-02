//! A second declaration reports both crates and preserves both entries.

use artic_registry::UiType;
use doodle_core::{Semantic, color_keys, control_info, controls, registration_problems, theme_key};
use doodle_registration_fixture::RadialGauge;

theme_key! {
    /// A conflicting needle color.
    pub NEEDLE: "GaugeNeedle" => Semantic::Accent,
}

control_info! {
    RadialGauge, category: "Automation", summary: "Another declaration of the dial.",
    sample: "../src/radial.xaml", theme_keys: [&NEEDLE],
}

#[test]
fn each_conflict_names_both_crates() {
    let fixture = "doodle_registration_fixture";
    let other = module_path!();
    let path = RadialGauge::TYPE_INFO.rust_path;
    let linked: Vec<_> = controls()
        .iter()
        .map(|c| (c.type_info().rust_path, c.module()))
        .collect();
    assert_eq!(linked, [(path, fixture), (path, other)]);
    let keys: Vec<_> = color_keys()
        .iter()
        .map(|k| (k.name(), k.module()))
        .collect();
    assert_eq!(
        keys,
        [
            ("GaugeNeedle", fixture),
            ("GaugeNeedle", other),
            ("GaugeTrack", fixture)
        ]
    );

    let problems = registration_problems();
    let owners: Vec<_> = problems
        .iter()
        .map(|p| (p.crate_name(), p.owner()))
        .collect();
    assert_eq!(
        owners,
        [
            (fixture, "GaugeNeedle"),
            (fixture, path),
            (other, "GaugeNeedle"),
            (other, path)
        ]
    );
    for problem in problems {
        let message = problem.to_string();
        assert!(
            message.contains(&format!("{fixture}, {other}")),
            "{message}"
        );
    }
}
