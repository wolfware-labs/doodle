//! Measures chart series, searches, stacks and reduction.

use std::hint::black_box;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use doodle_engine::chart::{Sample, Series, prepare, stack};
use doodle_engine::scale::Scale;

const MILLION: usize = 1_000_000;

fn readings() -> Vec<f64> {
    (0..MILLION)
        .map(|i| if i % 100 == 0 { f64::NAN } else { i as f64 })
        .collect()
}

fn series(c: &mut Criterion) {
    let mut group = c.benchmark_group("chart");
    group.sample_size(10);
    let mut values = readings();
    let mut points: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(i, &y)| Sample {
            x: (i / 2) as f64,
            y: Some(y),
        })
        .collect();
    let samples = Series::numbers("pairs", &points);
    let build = || Series::new("indexed", &values);
    let indexed = build();
    for series in [&indexed, &samples] {
        assert_eq!(series.samples().len(), MILLION);
        assert_eq!(
            series.samples().iter().filter(|s| s.y.is_none()).count(),
            10_000
        );
        assert_eq!(series.samples()[1].y, Some(1.0));
    }
    group.bench_function("series", |b| {
        b.iter(|| {
            (
                Series::new("indexed", black_box(&values)),
                Series::numbers("pairs", black_box(&points)),
            )
        })
    });

    assert_eq!(indexed.nearest(500_000.0), Some(499_999));
    group.bench_function("nearest_first", |b| {
        b.iter_batched_ref(
            build,
            |series| series.nearest(black_box(500_000.0)),
            BatchSize::PerIteration,
        )
    });

    let shift = 250_000.0;
    for sample in &mut points {
        sample.x -= shift;
    }
    let centered = Series::numbers("centered", &points);
    for sample in &mut points {
        sample.x += shift;
    }
    let mut targets: [f64; 100] =
        std::array::from_fn(|i| (i as f64 - 1.0) * 5_203.0 + (i % 3) as f64 * 0.25 - shift);
    targets[98] = -0.5;
    targets[99] = f64::NAN;
    assert_eq!(centered.nearest(0.0), Some(500_001));
    assert_eq!(centered.nearest(targets[98]), Some(499_998));
    assert_eq!(centered.nearest(targets[99]), None);
    for &x in &targets[..98] {
        let index = 2 * ((x + shift) as usize).min(MILLION / 2 - 1);
        assert_eq!(
            centered.nearest(x),
            Some(index + usize::from(index.is_multiple_of(100)))
        );
    }
    group.bench_function("nearest_repeated", |b| {
        b.iter(|| {
            for &x in black_box(&targets) {
                black_box(centered.nearest(x));
            }
        })
    });

    values[495_001..505_001].fill(f64::NAN);
    values[495_000] = 1.0;
    let gaps = Series::new("gap", &values);
    assert_eq!(gaps.nearest(500_000.0), Some(495_000));
    group.bench_function("nearest_gap", |b| {
        b.iter(|| gaps.nearest(black_box(500_000.0)))
    });

    points.reverse();
    let unsorted = Series::numbers("reversed", &points);
    assert_eq!(unsorted.nearest(250_000.0), Some(499_998));
    group.bench_function("nearest_unsorted", |b| {
        b.iter(|| unsorted.nearest(black_box(250_000.0)))
    });
}

fn stack_input(offset: usize, rotation: usize) -> Vec<Series> {
    (0..10)
        .map(|row| {
            let mut points: Vec<_> = (0..10_000)
                .map(|i| {
                    let x = ((row + 5) % 10 * offset + i / 2) as f64;
                    let y = match i {
                        2 if row < 2 => Some(f64::MAX),
                        _ if i % 100 == 0 => None,
                        _ if i % 50 == 1 => Some(0.0),
                        _ if i % 2 == 0 => Some(1.0),
                        _ => Some(-2.0),
                    };
                    Sample { x, y }
                })
                .collect();
            points[9_999].x = f64::INFINITY;
            points.rotate_left(rotation * row);
            Series::numbers("row", &points)
        })
        .collect()
}

fn stacking(c: &mut Criterion) {
    let mut group = c.benchmark_group("chart");
    group.sample_size(10);
    let input = [Series::new("indexed", &readings())];
    let rows = prepare(&input);
    assert_eq!(rows[0].runs().count(), 10_000);
    assert_eq!(rows[0].runs().flatten().count(), 990_000);
    group.bench_function("prepare", |b| b.iter(|| prepare(black_box(&input))));

    for (name, offset, rotation) in [
        ("stack", 0, 0),
        ("stack_unsorted", 0, 4),
        ("stack_apart", 10_000, 0),
    ] {
        let input = stack_input(offset, rotation);
        let rows = stack(&input);
        assert_eq!(rows.len(), 10);
        let shared = offset == 0;
        assert_eq!(
            rows[1].runs().flatten().count(),
            9_899 - usize::from(shared)
        );
        let point = rows[9]
            .runs()
            .flatten()
            .find(|p| p.index == (10_005 - 9 * rotation) % 10_000)
            .unwrap();
        assert_eq!(point.top, if shared { -20.0 } else { -2.0 });
        group.bench_function(name, |b| b.iter(|| stack(black_box(&input))));
    }

    for (name, offset, top) in [
        ("stack_many_shared", 0, 1_000.0),
        ("stack_many_apart", 1, 1.0),
    ] {
        let input: Vec<_> = (0..1_000)
            .map(|row| {
                let samples: [_; 100] = std::array::from_fn(|i| Sample {
                    x: (i * 1_000 + row * offset) as f64,
                    y: Some(1.0),
                });
                Series::numbers("row", &samples)
            })
            .collect();
        let rows = stack(&input);
        assert_eq!(rows.len(), 1_000);
        let last = rows[999].runs().flatten().last().expect("last reading");
        assert_eq!((last.index, last.top), (99, top));
        group.bench_function(name, |b| b.iter(|| stack(black_box(&input))));
    }
}

fn reduction(c: &mut Criterion) {
    let mut group = c.benchmark_group("chart");
    group.sample_size(10);
    let rows = prepare(&[Series::new("indexed", &readings())]);
    let x = Scale::new(100_000.0, 900_000.0).expect("finite benchmark bounds");
    let reduced = rows[0].reduce(x, 1_000);
    assert_eq!(reduced.runs().count(), 10_000);
    assert_eq!(reduced.runs().flatten().count(), 20_000);
    group.bench_function("reduce", |b| {
        b.iter(|| rows[0].reduce(black_box(x), black_box(1_000)))
    });

    // Two indices share a column, and a gap leaves one reading alone. Readings
    // rise, so a column with three would lose the middle one.
    let x = Scale::new(0.0, 1_048_576.0).expect("finite benchmark bounds");
    let reduced = rows[0].reduce(x, 524_288);
    assert_eq!(reduced.runs().flatten().count(), 990_000);
    assert!(reduced == rows[0]);
    group.bench_function("reduce_sparse", |b| {
        b.iter(|| rows[0].reduce(black_box(x), black_box(524_288)))
    });

    let stacked = stack(&stack_input(0, 0));
    let x = Scale::new(0.0, 4_999.0).expect("finite benchmark bounds");
    let reduced = stacked[9].reduce(x, 1_000);
    assert_eq!(reduced.index(), 9);
    assert_eq!(reduced.runs().count(), 100);
    assert!(
        reduced
            .runs()
            .flatten()
            .any(|p| p.index == 2 && p.top == f64::MAX)
    );
    group.bench_function("reduce_stacked", |b| {
        b.iter(|| stacked[9].reduce(black_box(x), black_box(1_000)))
    });
}

criterion_group!(benches, series, stacking, reduction);
criterion_main!(benches);
