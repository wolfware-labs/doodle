//! Doodle, a UI controls library.

pub use doodle_controls as controls;
pub use doodle_core as core;
pub use doodle_theme as theme;

#[cfg(feature = "xaml-compiler")]
pub mod xaml;

#[cfg(test)]
mod tests {
    #[test]
    fn crate_names() {
        assert_eq!(env!("CARGO_PKG_NAME"), "doodle-ui");
        assert_eq!(env!("CARGO_CRATE_NAME"), "doodle");
    }
}
