//! Logic for Doodle controls that runs without a user interface.
//!
//! ```
//! use doodle_engine::geometry::{Point, needle};
//! use doodle_engine::scale::{Outside, Scale};
//! # fn main() -> Result<(), &'static str> {
//! let scale = Scale::new(0.0, 100.0).ok_or("invalid scale")?;
//! let position = scale.position(50.0, Outside::Clamp).ok_or("invalid reading")?;
//! let center = Point { x: 50.0, y: 50.0 };
//! let hand = needle(center, 40.0, position * 180.0, 2.0).ok_or("invalid needle")?;
//! assert!(hand.closed);
//! # Ok(())
//! # }
//! ```

pub mod chart;
pub mod geometry;
pub mod scale;

#[cfg(test)]
mod tests {
    #[test]
    fn crate_names() {
        assert_eq!(env!("CARGO_PKG_NAME"), "doodle-engine");
        assert_eq!(env!("CARGO_CRATE_NAME"), "doodle_engine");
    }
}
