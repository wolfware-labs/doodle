//! Measures chart calculations on original samples.

use std::hint::black_box;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use doodle_engine::chart::{Sample, Series};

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

    let mut targets: [f64; 100] =
        std::array::from_fn(|i| (i as f64 - 1.0) * 5_203.0 + (i % 3) as f64 * 0.25);
    targets[99] = f64::NAN;
    assert_eq!(samples.nearest(targets[99]), None);
    for &x in &targets[..99] {
        let index = 2 * (x as usize).min(MILLION / 2 - 1);
        assert_eq!(
            samples.nearest(x),
            Some(index + usize::from(index.is_multiple_of(100)))
        );
    }
    group.bench_function("nearest_repeated", |b| {
        b.iter(|| {
            for &x in black_box(&targets) {
                black_box(samples.nearest(x));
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

criterion_group!(benches, series);
criterion_main!(benches);
