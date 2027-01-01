//! Measures scales, ticks, labels and outlines.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use doodle_engine::geometry::{Point, arc, band, needle};
use doodle_engine::scale::{Bounds, Outside, Scale, fit_labels};

fn mapping(c: &mut Criterion) {
    let inputs = [
        (0.0, 10.0, 2.5, Outside::Clamp, Some(2.5)),
        (10.0, 0.0, 12.5, Outside::Extend, Some(12.5)),
        (10.0, 0.0, f64::INFINITY, Outside::Clamp, Some(10.0)),
        (1.0, 1.0, 2.0, Outside::Extend, Some(1.0)),
        (f64::MIN, f64::MAX, 0.0, Outside::Clamp, Some(0.0)),
        (0.0, f64::from_bits(1), f64::MAX, Outside::Extend, None),
        (0.0, 1.0, f64::NEG_INFINITY, Outside::Extend, None),
        (0.0, f64::NAN, 0.0, Outside::Clamp, None),
    ];
    let round_trip = |a, b, x, policy| {
        let scale = Scale::new(a, b)?;
        scale.value(scale.position(x, policy)?)
    };
    for (a, b, x, policy, expected) in inputs {
        assert_eq!(round_trip(a, b, x, policy), expected);
    }
    let scale = Scale::new(0.0, 10.0).expect("finite benchmark bounds");
    assert!(scale.value(f64::NAN).is_none());
    assert!(scale.value(f64::MAX).is_none());
    c.bench_function("scale/map_inverse", |b| {
        b.iter(|| {
            for &(start, end, x, policy, _) in black_box(&inputs) {
                black_box(round_trip(start, end, x, policy));
            }
            black_box(scale.value(black_box(f64::NAN)));
            black_box(scale.value(black_box(f64::MAX)));
        })
    });

    let intervals = [
        (scale, 2.5, 12.0, Some((0.25, 1.0))),
        (
            Scale::new(10.0, 0.0).expect("finite benchmark bounds"),
            5.0,
            -1.0,
            Some((0.5, 1.0)),
        ),
        (scale, -10.0, 0.0, None),
        (scale, f64::NAN, 4.0, None),
    ];
    for (scale, from, to, expected) in intervals {
        assert_eq!(scale.clip(from, to), expected);
    }
    c.bench_function("scale/clip", |b| {
        b.iter(|| {
            for &(scale, from, to, _) in black_box(&intervals) {
                black_box(scale.clip(from, to));
            }
        })
    });
}

fn ticks(c: &mut Criterion) {
    let cases = [
        (0.0, 0.3, 4),
        (100.0, -100.0, 11),
        (0.0, 3e-25, 4),
        (1e-318, 1.0003e-318, 4),
        (1e15 + 0.5, 1e15 + 2.0, 4),
        (0.0, 300.0, usize::MAX),
        (f64::MIN, f64::MAX, 7),
        (1e45, 1e45 + 1e35, 11),
        (1.0, 1.0_f64.next_up(), 8),
        (-0.0, 0.0, 0),
    ]
    .map(|(start, end, wanted)| {
        (
            Scale::new(start, end).expect("finite benchmark bounds"),
            wanted,
        )
    });
    let selections = cases.map(|(scale, wanted)| scale.ticks(wanted));
    assert_eq!(selections[0].values(), &[0.0, 0.1, 0.2, 0.3]);
    for ticks in &selections {
        assert!(!ticks.values().is_empty());
        assert!(ticks.decimals() <= 324);
        for i in 0..ticks.values().len() {
            assert!(!ticks.label(i).expect("one label per tick").is_empty());
        }
        assert!(ticks.label(ticks.values().len()).is_none());
    }
    c.bench_function("scale/ticks", |b| {
        b.iter(|| {
            for &(scale, wanted) in black_box(&cases) {
                black_box(scale.ticks(wanted));
            }
        })
    });
    c.bench_function("scale/labels", |b| {
        b.iter(|| {
            for ticks in black_box(&selections) {
                for i in 0..ticks.values().len() {
                    black_box(ticks.label(i));
                }
            }
        })
    });
}

fn geometry(c: &mut Criterion) {
    let center = Point { x: 64.0, y: 64.0 };
    let arcs = [(90.0, 1), (-135.0, 2), (360.0, 4), (-450.0, 4), (0.0, 0)];
    for (sweep, count) in arcs {
        let path = arc(center, 50.0, 0.0, sweep);
        assert_eq!(path.map_or(0, |p| p.segments.len()), count);
    }
    c.bench_function("geometry/arc", |b| {
        b.iter(|| {
            for &(sweep, _) in black_box(&arcs) {
                black_box(arc(center, 50.0, 0.0, sweep));
            }
        })
    });

    let bands = [(40.0, 360.0, 9), (0.0, -180.0, 3), (60.0, 90.0, 0)];
    for (inner, sweep, count) in bands {
        let path = band(center, inner, 50.0, 45.0, sweep);
        assert_eq!(path.map_or(0, |p| p.segments.len()), count);
    }
    c.bench_function("geometry/band", |b| {
        b.iter(|| {
            for &(inner, sweep, _) in black_box(&bands) {
                black_box(band(center, inner, 50.0, 45.0, sweep));
            }
        })
    });

    let needles = [(45.0, 2.0), (-90.0, 1.0), (0.0, 0.0)];
    for (angle, width) in needles {
        let path = needle(center, 50.0, angle, width);
        assert_eq!(
            path.is_some_and(|p| p.closed && p.segments.len() == 2),
            width > 0.0
        );
    }
    c.bench_function("geometry/needle", |b| {
        b.iter(|| {
            for &(angle, width) in black_box(&needles) {
                black_box(needle(center, 50.0, angle, width));
            }
        })
    });
}

fn fitting(c: &mut Criterion) {
    let interval = |x, width| Bounds {
        min: Point { x, y: 0.0 },
        max: Point {
            x: x + width,
            y: 12.0,
        },
    };
    let view = interval(0.0, 2048.0);
    let sparse: Vec<_> = (0..20)
        .map(|i| interval(f64::from(i * 100), 48.0))
        .collect();
    let crowded: Vec<_> = (0..2000).map(|i| interval(f64::from(i), 48.0)).collect();
    let invalid = interval(0.0, 0.0);
    assert_eq!(fit_labels(view, &sparse).len(), sparse.len());
    assert!(fit_labels(invalid, &sparse).is_empty());
    assert!(fit_labels(view, &[invalid]).is_empty());
    let kept = fit_labels(view, &crowded);
    assert!(!kept.is_empty() && kept.len() < crowded.len());
    assert!(
        kept.windows(2)
            .all(|pair| crowded[pair[0]].max.x <= crowded[pair[1]].min.x)
    );
    c.bench_function("scale/fit_labels", |b| {
        b.iter(|| {
            black_box(fit_labels(view, black_box(&sparse)));
            black_box(fit_labels(view, black_box(&crowded)));
            black_box(fit_labels(black_box(invalid), &sparse));
            black_box(fit_labels(view, black_box(&[invalid])));
        })
    });
}

criterion_group!(benches, mapping, ticks, geometry, fitting);
criterion_main!(benches);
