//! The shared properties as seen by a control, its descendants and the registry.

#[path = "support/grouped.rs"]
mod grouped;

use artic_core::property::{Affects, Property};
use artic_core::reactive::flush_effects;
use artic_core::tree::UiTree;
use artic_element::{Children, ElementImpl};
use artic_macros::element;
use artic_registry::UiType;
use doodle_core::{
    Density, DensityGroup, DensityGroupMethods, ScaleGroupMethods, ValueGroupMethods,
};
use grouped::{Grouped, property_names};

#[element]
#[derive(Debug)]
struct Entry {
    #[ui]
    value: Property<String>,
    #[ui(flatten)]
    density: DensityGroup,
}

impl ElementImpl for Entry {}

#[test]
fn the_groups_supply_properties_and_the_control_supplies_the_event() {
    let info = Grouped::TYPE_INFO;
    assert!(info.properties.is_empty());
    assert_eq!(
        property_names(info),
        ["Minimum", "Maximum", "Value", "Density"]
    );
    assert_eq!(info.events.len(), 1);
    assert_eq!(info.events[0].name, "ValueChanged");
    let text = Entry::TYPE_INFO.properties;
    assert_eq!(text.len(), 1);
    assert_eq!(text[0].name, info.property("Value").unwrap().info.name);
}

#[test]
fn defaults() {
    let control = Grouped::default();
    assert_eq!(control.scale.minimum.get(), 0.0);
    assert_eq!(control.scale.maximum.get(), 100.0);
    assert_eq!(control.value.value.get(), 0.0);
    assert_eq!(control.density.density.get(), Density::Comfortable);
}

#[test]
fn builders_keep_even_reversed_limits_and_nan() {
    let mut tree = UiTree::new();
    let control = Grouped::default()
        .minimum(20.0)
        .maximum(10.0)
        .value(f64::NAN)
        .density(Density::Compact)
        .build(&mut tree);
    let built = control.get(&tree);
    assert_eq!(built.scale.minimum.get(), 20.0);
    assert_eq!(built.scale.maximum.get(), 10.0);
    assert!(built.value.value.get().is_nan());
    assert_eq!(built.density.density.get(), Density::Compact);
}

fn check_change(set: impl Fn(&Grouped)) {
    let mut tree = UiTree::new();
    let control = Grouped::default().build(&mut tree);
    let both = Affects::LAYOUT | Affects::RENDER;
    for expected in [both, Affects::NONE] {
        tree.clear_dirty(control.id(), both);
        set(control.get(&tree));
        flush_effects();
        assert_eq!(tree.dirty(control.id()), expected);
    }
}

#[test]
fn minimum_invalidates_layout_and_render_only_on_change() {
    check_change(|control| control.scale.minimum.set(1.0));
}

#[test]
fn maximum_invalidates_layout_and_render_only_on_change() {
    check_change(|control| control.scale.maximum.set(10.0));
}

#[test]
fn value_invalidates_layout_and_render_only_on_change() {
    check_change(|control| control.value.value.set(2.0));
}

#[test]
fn density_invalidates_layout_and_render_only_on_change() {
    check_change(|control| control.density.density.set(Density::Touch));
}

#[test]
fn local_density_overrides_the_density_inherited_across_types() {
    let mut tree = UiTree::new();
    let parent = Grouped::default().build(&mut tree);
    let child = Entry::default().build(&mut tree);
    Children::add(&mut tree, parent.id(), child.id());
    let inherited = &child.get(&tree).density.density;
    parent.get(&tree).density.density.set(Density::Compact);
    assert_eq!(inherited.get(), Density::Compact);
    inherited.set(Density::Comfortable);
    parent.get(&tree).density.density.set(Density::Touch);
    assert_eq!(inherited.get(), Density::Comfortable);
}

#[test]
fn a_parents_density_invalidates_a_child_only_while_it_inherits() {
    let mut tree = UiTree::new();
    let parent = Grouped::default().build(&mut tree);
    let child = Entry::default().build(&mut tree);
    Children::add(&mut tree, parent.id(), child.id());
    let both = Affects::LAYOUT | Affects::RENDER;
    for (own, expected) in [(None, both), (Some(Density::Touch), Affects::NONE)] {
        if let Some(density) = own {
            child.get(&tree).density.density.set(density);
        }
        parent.get(&tree).density.density.set(Density::Comfortable);
        flush_effects();
        tree.clear_dirty(child.id(), both);
        parent.get(&tree).density.density.set(Density::Compact);
        flush_effects();
        assert_eq!(tree.dirty(child.id()), expected, "own density {own:?}");
    }
}

#[test]
fn density_ignores_case_and_lists_the_choices_on_error() {
    assert_eq!("TOUCH".parse::<Density>(), Ok(Density::Touch));
    let error = "narrow".parse::<Density>().unwrap_err();
    assert_eq!(error.expected, ["Compact", "Comfortable", "Touch"]);
}
