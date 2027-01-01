//! A control declared in a crate outside Doodle.

use artic_core::event::Event;
use artic_core::property::Property;
use artic_element::ElementImpl;
use artic_macros::element;
use doodle_core::{DensityGroup, ScaleGroup, Semantic, ValueGroup, control_info, theme_key};

theme_key! {
    /// The needle of a gauge.
    pub GAUGE_NEEDLE: "GaugeNeedle" => Semantic::TextStrong,
    /// The background track of a gauge.
    pub GAUGE_TRACK: "GaugeTrack" => Semantic::Border,
}

/// A dial with the properties and event in Specification 1.
#[element]
#[derive(Debug)]
pub struct RadialGauge {
    #[ui(flatten)]
    scale: ScaleGroup,
    #[ui(flatten)]
    value: ValueGroup,
    #[ui(flatten)]
    density: DensityGroup,
    #[ui]
    unit: Property<String>,
    /// Start of the scale in degrees clockwise from the top.
    #[ui(default = -135.0)]
    pub start_angle: Property<f64>,
    /// End of the scale in degrees clockwise from the top.
    #[ui(default = 135.0)]
    pub end_angle: Property<f64>,
    #[ui]
    _value_changed: Event<f64>,
}

impl ElementImpl for RadialGauge {}

control_info! {
    RadialGauge, category: "Automation", summary: "Shows a value on a dial.",
    sample: "radial.xaml", theme_keys: [&GAUGE_NEEDLE, &GAUGE_TRACK],
}
