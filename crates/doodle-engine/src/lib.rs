//! Logic for Doodle controls that runs without a user interface.

#[cfg(test)]
mod tests {
    #[test]
    fn crate_names() {
        assert_eq!(env!("CARGO_PKG_NAME"), "doodle-engine");
        assert_eq!(env!("CARGO_CRATE_NAME"), "doodle_engine");
    }
}
