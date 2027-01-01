//! Two controls in different crates share a key without a central list.

use std::ptr;

use artic_element::ElementImpl;
use artic_macros::element;
use artic_registry::UiType;
use doodle_core::{Semantic, color_keys, control_info, controls, registration_problems, theme_key};
use doodle_registration_fixture as _;

#[element]
#[derive(Debug)]
struct LinearGauge {}

impl ElementImpl for LinearGauge {}

theme_key! {
    /// A painter can declare a key before any control uses it.
    pub CHART_TICK: "ChartTick" => Semantic::Text,
}

control_info! {
    LinearGauge, category: "Automation", summary: "Shows a value along a track.",
    sample: "linear.xaml", theme_keys: [&doodle_registration_fixture::GAUGE_NEEDLE],
}

#[test]
fn both_crates_register_their_own_controls() {
    let linked = controls();
    assert_eq!(linked.len(), 2);
    let linear = linked[0];
    let radial = linked[1];
    assert_eq!(linear.module(), module_path!());
    assert_eq!(radial.module(), "doodle_registration_fixture");
    assert!(ptr::eq(linear.type_info(), LinearGauge::TYPE_INFO));
    assert!(ptr::eq(
        radial.type_info(),
        doodle_registration_fixture::RadialGauge::TYPE_INFO
    ));
    assert_eq!(linear.sample(), include_str!("linear.xaml"));
    assert_eq!(radial.sample(), include_str!("../src/radial.xaml"));
    assert_eq!(radial.summary(), "Shows a value on a dial.");
    assert_eq!(radial.category(), "Automation");

    let keys = color_keys();
    let names: Vec<_> = keys.iter().map(|key| key.name()).collect();
    assert_eq!(names, ["ChartTick", "GaugeNeedle", "GaugeTrack"]);
    assert!(ptr::eq(keys[0], &CHART_TICK));
    assert_eq!(linear.color_keys().len(), 1);
    assert_eq!(radial.color_keys().len(), 2);
    assert!(ptr::eq(linear.color_keys()[0], keys[1]));
    assert!(ptr::eq(radial.color_keys()[0], keys[1]));
    assert!(ptr::eq(radial.color_keys()[1], keys[2]));
    let problems = registration_problems();
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn radial_angles_match_the_vocabulary() {
    let gauge = doodle_registration_fixture::RadialGauge::default();
    assert_eq!(gauge.start_angle.get(), -135.0);
    assert_eq!(gauge.end_angle.get(), 135.0);
}
