//! Times the test swatch in every phase, as a control's own benchmark does.

#[path = "../tests/support/swatch.rs"]
mod swatch;

use artic_render::{Color, PhysicalSize};
use criterion::{Criterion, criterion_group, criterion_main};
use swatch::Swatch;

fn control(c: &mut Criterion) {
    let (red, blue) = (Color::rgb(255, 0, 0), Color::rgb(0, 0, 255));
    doodle_test::bench::control(
        c,
        "swatch",
        PhysicalSize::new(120, 40),
        4,
        Swatch::with_children,
        &[red, blue],
        |tree, root, color| {
            tree.get_as::<Swatch>(root)
                .expect("the swatch")
                .color
                .set(*color);
        },
    );
}

criterion_group!(benches, control);
criterion_main!(benches);
