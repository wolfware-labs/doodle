//! The shared vocabulary of Doodle: property groups, density, theme keys and control information.

mod groups;
mod info;
mod keys;
mod vocabulary;

pub use groups::{
    Density, DensityGroup, DensityGroupMethods, ScaleGroup, ScaleGroupMethods, ValueGroup,
    ValueGroupMethods,
};
pub use info::{ControlInfo, RegistrationProblem, controls, registration_problems};
pub use keys::{ColorKey, Semantic, color_keys};
pub use vocabulary::{NameKind, OTHER_NAMES, PREFIXES, SHARED, SharedName, key_prefix};

#[doc(hidden)]
pub mod __private {
    pub use crate::info::CONTROLS;
    pub use crate::keys::COLOR_KEYS;
    pub use artic_registry::{UiType, linkme};
}

#[cfg(test)]
mod tests {
    #[test]
    fn crate_names_and_artic_property() {
        use artic_core::property::{Affects, Inheritance, Property, PropertyKey};

        static WIDTH: PropertyKey<f64> =
            PropertyKey::new("Width", Affects::LAYOUT, Inheritance::None);

        assert_eq!(Property::new(&WIDTH, 2.5).get(), 2.5);
        assert_eq!(env!("CARGO_PKG_NAME"), "doodle-core");
        assert_eq!(env!("CARGO_CRATE_NAME"), "doodle_core");
    }
}
