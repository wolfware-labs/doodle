//! Preserving the visible edges and source order across plot columns.

use doodle_engine::chart::{PreparedPoint, PreparedSeries, Series, prepare, stack};
use doodle_engine::scale::Scale;
use proptest::prelude::*;

use super::sample;

fn scale(start: f64, end: f64) -> Scale {
    Scale::new(start, end).unwrap()
}

fn indices(row: &PreparedSeries) -> Vec<usize> {
    row.runs().flatten().map(|p| p.index).collect()
}

#[test]
fn a_spike_survives_a_million_points() {
    let mut values = vec![0.0; 1_000_000];
    values[654_321] = 1_000.0;
    let rows = prepare(&[Series::new("", &values)]);
    let reduced = rows[0].reduce(scale(0.0, 999_999.0), 1_000);
    let mut runs = reduced.runs();
    let run = runs.next().unwrap();
    assert_eq!(run.len(), 2_001);
    assert!(run.iter().any(|p| p.index == 654_321 && p.top == 1_000.0));
    assert_eq!(runs.next(), None);
}

#[test]
fn a_boundary_belongs_to_the_column_that_starts_there() {
    let values = [1.0, 5.0, 0.0, 2.0, 2.0, 9.0, 3.0, 3.0, 3.0];
    let rows = prepare(&[Series::new("", &values)]);
    assert_eq!(
        indices(&rows[0].reduce(scale(0.0, 8.0), 2)),
        [0, 1, 2, 3, 4, 5, 8]
    );
    assert_eq!(
        indices(&rows[0].reduce(scale(8.0, 0.0), 2)),
        [0, 1, 2, 4, 5, 6, 8]
    );
}

#[test]
fn equal_values_keep_the_ends_and_the_first_extremes() {
    let rows = prepare(&[
        Series::new("", &[1.0; 4]),
        Series::new("", &[0.0, 4.0, 4.0, -2.0, -2.0, 0.0]),
        Series::new("", &[]),
    ]);
    for columns in [0, 1] {
        assert_eq!(indices(&rows[0].reduce(scale(0.0, 5.0), columns)), [0, 3]);
        let reduced = rows[1].reduce(scale(0.0, 5.0), columns);
        assert_eq!(reduced.index(), 1);
        assert_eq!(indices(&reduced), [0, 1, 3, 5]);
        assert_eq!(rows[2].reduce(scale(0.0, 5.0), columns), rows[2]);
    }
    assert_eq!(rows[0].reduce(scale(0.0, 3.0), usize::MAX), rows[0]);
}

#[test]
fn a_gap_splits_even_one_column() {
    let rows = prepare(&[Series::new("", &[1.0, 1.0, 1.0, f64::NAN, 1.0])]);
    let reduced = rows[0].reduce(scale(0.0, 4.0), 1);
    let mut runs = reduced.runs();
    assert_eq!(
        runs.next()
            .unwrap()
            .iter()
            .map(|p| p.index)
            .collect::<Vec<_>>(),
        [0, 2]
    );
    assert_eq!(runs.next().unwrap()[0].index, 4);
    assert_eq!(runs.next(), None);
}

#[test]
fn crossing_the_plot_or_returning_to_a_column_keeps_both_ends() {
    for (xs, ys, columns) in [
        (
            &[-9.0, -5.0, -1.0, 20.0, 30.0][..],
            &[0.0, 7.0, 1.0, 3.0, 1.0][..],
            4,
        ),
        (&[0.0, 9.0, 1.0, 8.0][..], &[0.0, 1.0, 2.0, 3.0][..], 2),
    ] {
        let points: Vec<_> = xs
            .iter()
            .zip(ys)
            .map(|(&x, &y)| sample(x, Some(y)))
            .collect();
        let rows = prepare(&[Series::numbers("", &points)]);
        assert_eq!(rows[0].reduce(scale(0.0, 10.0), columns), rows[0]);
    }
}

#[test]
fn outside_points_stay_separate_on_empty_and_tiny_scales() {
    let tiny = f64::from_bits(1);
    let points = [f64::MIN, -1.0, -tiny, 0.0, tiny, 1.0, f64::MAX].map(|x| sample(x, Some(1.0)));
    let rows = prepare(&[Series::numbers("", &points)]);
    assert_eq!(
        indices(&rows[0].reduce(scale(0.0, 0.0), 1)),
        [0, 2, 3, 4, 6]
    );
    for bounds in [scale(0.0, tiny), scale(tiny, 0.0)] {
        assert_eq!(indices(&rows[0].reduce(bounds, 1)), [0, 2, 3, 4, 5, 6]);
    }
}

#[test]
fn a_spike_in_the_base_survives_a_flat_top() {
    let rows = stack(&[
        Series::new("", &[2.0, 6.0, 1.0, 2.0]),
        Series::new("", &[5.0, 1.0, 6.0, 5.0]),
    ]);
    assert!(rows[1].runs().flatten().all(|p| p.top == 7.0));
    assert_eq!(rows[1].reduce(scale(0.0, 3.0), 1), rows[1]);
}

fn reference(run: &[PreparedPoint], falling: bool, columns: i32) -> Vec<PreparedPoint> {
    let columns = columns.max(1);
    let column = |p: &PreparedPoint| {
        let x = (if falling { -p.x } else { p.x }) as i32;
        match x {
            ..=-9 => -1,
            9.. => columns,
            _ => ((x + 8) * columns / 16).min(columns - 1),
        }
    };
    let mut result = Vec::new();
    for stay in run.chunk_by(|a, b| column(a) == column(b)) {
        let mut keep = vec![stay[0], stay[stay.len() - 1]];
        let edges: [fn(&PreparedPoint) -> f64; 2] = [|p| p.base, |p| p.top];
        for edge in edges {
            let mut ordered = stay.to_vec();
            ordered.sort_by(|a, b| edge(a).partial_cmp(&edge(b)).unwrap());
            keep.push(ordered[0]);
            ordered.sort_by(|a, b| edge(b).partial_cmp(&edge(a)).unwrap());
            keep.push(ordered[0]);
        }
        keep.sort_by_key(|p| p.index);
        keep.dedup_by_key(|p| p.index);
        result.extend(keep);
    }
    result
}

proptest! {
    #[test]
    fn reduction_matches_sorted_extremes_within_each_run(
        data in prop::collection::vec((-12i8..=12, 0i8..=8, -7i8..=7, 0..10u8), 0..120),
        columns in 0..=50i32,
    ) {
        let bases: Vec<_> = data.iter().map(|&(x, y, _, _)| {
            sample(f64::from(x), Some(f64::from(y)))
        }).collect();
        let heights: Vec<_> = data.iter().map(|&(x, _, y, present)| {
            sample(f64::from(x), (present != 0).then_some(f64::from(y)))
        }).collect();
        let rows = stack(&[Series::numbers("", &bases), Series::numbers("", &heights)]);
        for falling in [false, true] {
            let bounds = if falling { scale(8.0, -8.0) } else { scale(-8.0, 8.0) };
            let expected: Vec<_> = rows[1].runs()
                .map(|run| reference(run, falling, columns))
                .collect();
            let reduced = rows[1].reduce(bounds, columns as usize);
            prop_assert_eq!(reduced.index(), 1);
            prop_assert_eq!(reduced.runs().collect::<Vec<_>>(), expected);
        }
    }
}
