//! The Doodle gauge in #26 will declare the same GaugeNeedle key as the fixture.
//! Link only Doodle here.

use artic_registry::{UI_TYPES, crate_of};
use doodle::{controls as _, core::registration_problems, theme as _};

#[test]
fn no_registration_problems() {
    assert!(
        UI_TYPES
            .iter()
            .all(|ty| crate_of(ty.rust_path) != "doodle_registration_fixture")
    );
    let problems = registration_problems();
    assert!(problems.is_empty(), "{problems:?}");
}
