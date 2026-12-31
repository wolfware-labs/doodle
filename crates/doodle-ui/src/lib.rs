//! The public interface to Doodle controls for Artic applications.

#[cfg(test)]
mod tests {
    #[test]
    fn crate_names() {
        assert_eq!(env!("CARGO_PKG_NAME"), "doodle-ui");
        assert_eq!(env!("CARGO_CRATE_NAME"), "doodle");
    }
}
