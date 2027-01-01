//! Logic for Doodle controls that runs without a user interface.

/// See [MissingProbe].
pub fn probe( value: i32 )->i32 { value + 0 }

#[cfg(windows)]
#[test]
fn windows_probe() {
    panic!("Windows test probe");
}

#[cfg(test)]
mod tests {
    #[test]
    fn crate_names() {
        assert_eq!(env!("CARGO_PKG_NAME"), "doodle-engine");
        assert_eq!(env!("CARGO_CRATE_NAME"), "doodle_engine");
    }
}
