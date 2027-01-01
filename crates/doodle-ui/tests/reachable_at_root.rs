//! Checks that registered Doodle types are reachable through the public crate paths.

use artic::view::crate_paths;
use artic_registry::{UI_TYPES, crate_and_item, crate_of};
use doodle::{controls as _, core as _, theme as _, xaml::add_paths};
use std::collections::BTreeSet;

macro_rules! reachable {
    ($($module:ident::$name:ident),* $(,)?) => {
        const REACHABLE: &[(&str, &str, &str)] = &[$({
            use ::doodle::$module::$name;
            (
                concat!("doodle_", stringify!($module)),
                stringify!($name),
                <$name as artic_registry::UiType>::TYPE_INFO.rust_path,
            )
        },)*];
    };
}

reachable!();

fn is_doodle(krate: &str) -> bool {
    krate == "doodle" || krate.starts_with("doodle_")
}

#[test]
fn ui_types_are_at_their_crate_root() {
    let mut registered: Vec<_> = UI_TYPES
        .iter()
        .map(|info| {
            let (krate, item) = crate_and_item(info.rust_path);
            (krate, item, info.rust_path)
        })
        .filter(|(krate, _, _)| is_doodle(krate))
        .collect();
    let mut imported = REACHABLE.to_vec();
    registered.sort_unstable();
    imported.sort_unstable();
    assert_eq!(registered, imported);
}

#[test]
fn defining_crates_have_facade_paths() {
    let mut paths = crate_paths();
    add_paths(&mut paths);
    let unmapped: BTreeSet<_> = UI_TYPES
        .iter()
        .flat_map(|info| {
            std::iter::once(info.rust_path).chain(info.groups.iter().map(|group| group.methods))
        })
        .map(crate_of)
        .filter(|krate| is_doodle(krate))
        .filter(|krate| !paths.path_of(krate).starts_with("::doodle::"))
        .collect();
    assert!(unmapped.is_empty(), "missing facade paths for {unmapped:?}");
}
