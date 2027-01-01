//! Stacking order, signed totals and runs separated by gaps.

use doodle_engine::chart::{PreparedPoint, PreparedSeries, Series, prepare, stack};
use proptest::prelude::*;

use super::sample;

fn points(series: &PreparedSeries) -> Vec<PreparedPoint> {
    series.runs().flatten().copied().collect()
}

fn point(index: usize, x: f64, base: f64, top: f64) -> PreparedPoint {
    PreparedPoint {
        index,
        x,
        base,
        top,
    }
}

#[test]
fn signs_stack_apart() {
    let input = [3.0, -2.0, f64::NAN, 5.0, -4.0].map(|y| Series::new("", &[y]));
    let result = stack(&input);
    assert_eq!(points(&result[3])[0].base, 3.0);
    let expected = [
        vec![point(0, 0.0, 0.0, 3.0)],
        vec![point(0, 0.0, 0.0, -2.0)],
        vec![],
        vec![point(0, 0.0, 3.0, 8.0)],
        vec![point(0, 0.0, -2.0, -6.0)],
    ];
    assert_eq!(result.len(), expected.len());
    for (i, row) in result.iter().enumerate() {
        assert_eq!(row.index(), i);
        assert_eq!(points(row), expected[i]);
    }
}

#[test]
fn gaps_split_runs() {
    let input = [
        Series::new("", &[9.0; 7]),
        Series::numbers(
            "",
            &[
                sample(0.0, None),
                sample(1.0, Some(0.0)),
                sample(2.0, None),
                sample(f64::NAN, Some(4.0)),
                sample(4.0, Some(2.0)),
                sample(5.0, Some(-3.0)),
                sample(6.0, None),
            ],
        ),
    ];
    for (result, base) in [(prepare(&input), 0.0), (stack(&input), 9.0)] {
        assert_eq!(result[1].index(), 1);
        let mut runs = result[1].runs();
        assert_eq!(runs.next().unwrap(), &[point(1, 1.0, base, base)]);
        assert_eq!(
            runs.next().unwrap(),
            &[point(4, 4.0, base, base + 2.0), point(5, 5.0, 0.0, -3.0)]
        );
        assert_eq!(runs.next(), None);
    }
}

#[test]
fn empty_inputs_produce_no_runs() {
    let input = [Series::new("", &[]), Series::new("", &[f64::NAN; 2])];
    for build in [prepare, stack] {
        assert!(build(&[]).is_empty());
        let result = build(&input);
        assert_eq!(result.len(), 2);
        for (i, row) in result.iter().enumerate() {
            assert_eq!(row.index(), i);
            assert_eq!(row.runs().next(), None);
        }
    }
}

#[test]
fn repeated_values_pair_in_source_order() {
    let a = [
        sample(1.0, Some(1.0)),
        sample(1.0, Some(10.0)),
        sample(2.0, Some(4.0)),
    ];
    let b = [
        sample(2.0, Some(1.0)),
        sample(1.0, Some(2.0)),
        sample(1.0, None),
        sample(3.0, Some(7.0)),
    ];
    let c = [sample(1.0, Some(5.0)), sample(1.0, Some(6.0))];
    let result = stack(&[
        Series::numbers("", &a),
        Series::numbers("", &b),
        Series::numbers("", &c),
    ]);
    assert_eq!(
        points(&result[0]),
        [
            point(0, 1.0, 0.0, 1.0),
            point(1, 1.0, 0.0, 10.0),
            point(2, 2.0, 0.0, 4.0)
        ]
    );
    assert_eq!(
        points(&result[1]),
        [
            point(0, 2.0, 4.0, 5.0),
            point(1, 1.0, 1.0, 3.0),
            point(3, 3.0, 0.0, 7.0)
        ]
    );
    assert_eq!(
        points(&result[2]),
        [point(0, 1.0, 3.0, 8.0), point(1, 1.0, 10.0, 16.0)]
    );
}

#[test]
fn signed_zeros_pair_even_after_sorting() {
    let a = [sample(-0.0, Some(3.0)), sample(0.0, Some(7.0))];
    let b = [
        sample(2.0, Some(1.0)),
        sample(0.0, None),
        sample(-0.0, Some(1.0)),
    ];
    let result = stack(&[Series::numbers("", &a), Series::numbers("", &b)]);
    assert_eq!(
        points(&result[1]),
        [point(0, 2.0, 0.0, 1.0), point(2, 0.0, 7.0, 8.0)]
    );
}

#[test]
fn disjoint_series_start_at_zero() {
    let input = [5.0, 1.0, 8.0].map(|x| Series::numbers("", &[sample(x, Some(x))]));
    assert_eq!(stack(&input), prepare(&input));
}

#[test]
fn overflow_skips_one_point_and_preserves_the_total() {
    for y in [f64::MIN, f64::MAX] {
        let input = [y, y, y.signum()].map(|v| Series::new("", &[v]));
        let result = stack(&input);
        assert_eq!(result[1].runs().next(), None);
        assert_eq!(input[1].samples()[0].y, Some(y));
        assert_eq!(points(&result[2]), [point(0, 0.0, y, y)]);
    }
}

fn by_turn(series: &Series, earlier: &[Series]) -> Vec<Vec<PreparedPoint>> {
    let mut runs = Vec::new();
    let mut run = Vec::new();
    for (i, sample) in series.samples().iter().enumerate() {
        let Some(y) = sample.y else {
            if !run.is_empty() {
                runs.push(std::mem::take(&mut run));
            }
            continue;
        };
        let x = sample.x;
        let turn = series.samples()[..i].iter().filter(|s| s.x == x).count();
        let base = earlier
            .iter()
            .filter_map(|row| row.samples().iter().filter(|s| s.x == x).nth(turn)?.y)
            .filter(|&value| (value < 0.0) == (y < 0.0))
            .sum::<f64>();
        run.push(point(i, x, base, base + y));
    }
    if !run.is_empty() {
        runs.push(run);
    }
    runs
}

proptest! {
    #[test]
    fn stack_matches_a_search_by_turn(
        rows in prop::collection::vec(
            prop::collection::vec((-3i8..=3, prop::option::of(-8i8..=8)), 0..20), 0..8
        ),
    ) {
        for sorted in [false, true] {
            let input: Vec<_> = rows.iter().map(|row| {
                let mut samples: Vec<_> = row.iter()
                    .map(|&(x, y)| sample(f64::from(x), y.map(f64::from)))
                    .collect();
                if sorted {
                    samples.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
                }
                Series::numbers("", &samples)
            }).collect();
            let result = stack(&input);
            prop_assert_eq!(result.len(), input.len());
            for (i, row) in result.iter().enumerate() {
                prop_assert_eq!(row.index(), i);
                prop_assert_eq!(row.runs().collect::<Vec<_>>(), by_turn(&input[i], &input[..i]));
            }
        }
    }

    #[test]
    fn positive_heights_add_up_to_the_last_positive_top(
        values in prop::collection::vec(prop::array::uniform4(-1000.0f64..1000.0), 1..30),
    ) {
        let input: Vec<_> = values.iter().map(|row| Series::new("", row)).collect();
        let result = stack(&input);
        for i in 0..4 {
            let mut height = 0.0_f64;
            let mut last = 0.0_f64;
            for (row, source) in result.iter().zip(&values) {
                if source[i] > 0.0 {
                    let reading = row.runs().next().unwrap()[i];
                    prop_assert_eq!(reading.base, last);
                    height += source[i];
                    last = reading.top;
                }
            }
            prop_assert!((height - last).abs() <= f64::EPSILON * height);
        }
    }
}
