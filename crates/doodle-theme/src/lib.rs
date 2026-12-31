//! The palettes and looks beyond the defaults, and the types that choose them.

#[cfg(test)]
mod tests {
    #[test]
    fn crate_names() {
        assert_eq!(env!("CARGO_PKG_NAME"), "doodle-theme");
        assert_eq!(env!("CARGO_CRATE_NAME"), "doodle_theme");
    }
}
