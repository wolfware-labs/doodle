//! Test helpers for Doodle control crates.

#[cfg(test)]
mod tests {
    #[test]
    fn crate_names() {
        assert_eq!(env!("CARGO_PKG_NAME"), "doodle-test");
        assert_eq!(env!("CARGO_CRATE_NAME"), "doodle_test");
    }
}
