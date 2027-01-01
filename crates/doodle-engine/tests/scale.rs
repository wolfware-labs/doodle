//! Checks scales, ticks, labels and outlines through the public API.

use doodle_engine::scale::{Outside, Scale};

mod scale {
    mod clipping;
    mod geometry;
    mod labels;
    mod mapping;
    mod ticks;
}

#[test]
fn scale_preserves_a_gauge_reading_inside_its_range() {
    let scale = Scale::new(20.0, 60.0).unwrap();
    let position = scale.position(30.0, Outside::Clamp).unwrap();
    assert_eq!(position, 0.25);
    assert_eq!(scale.value(position), Some(30.0));
}
