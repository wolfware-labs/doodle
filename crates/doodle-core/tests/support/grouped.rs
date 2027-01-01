//! A control shared by the property tests and the benchmark.

use artic_core::event::Event;
use artic_element::{Appearance, ElementImpl, Identity, Interaction, Layout};
use artic_macros::element;
use artic_registry::{PropertyGroup, TypeInfo};
use doodle_core::{DensityGroup, ScaleGroup, ValueGroup};

#[element]
#[derive(Debug)]
pub struct Grouped {
    #[ui(flatten)]
    pub scale: ScaleGroup,
    #[ui(flatten)]
    pub value: ValueGroup,
    #[ui(flatten)]
    pub density: DensityGroup,
    #[ui]
    _value_changed: Event<f64>,
}

impl ElementImpl for Grouped {}

pub fn property_names(info: &TypeInfo) -> Vec<&'static str> {
    let universal = [
        Layout::METHODS,
        Appearance::METHODS,
        Interaction::METHODS,
        Identity::METHODS,
    ];
    let groups = info
        .groups
        .iter()
        .filter(|group| !universal.contains(&group.methods))
        .flat_map(|group| group.properties);
    info.properties
        .iter()
        .chain(groups)
        .map(|property| property.name)
        .collect()
}
