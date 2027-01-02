//! Series ownership, gaps and nearest samples.

use doodle_engine::chart::Series;
use proptest::prelude::*;

use super::sample;

const NONFINITE: [f64; 3] = [f64::NAN, f64::NEG_INFINITY, f64::INFINITY];

#[test]
fn clones_share_samples_after_the_input_is_dropped() {
    fn shareable<T: Send + Sync>() {}
    shareable::<Series>();

    let indexed = {
        let values = [3.0, 0.0, -1.0];
        Series::new(String::from("温度"), &values)
    };
    assert_eq!(indexed.name(), "温度");
    assert_eq!(
        indexed.samples(),
        &[
            sample(0.0, Some(3.0)),
            sample(1.0, Some(0.0)),
            sample(2.0, Some(-1.0))
        ]
    );
    let explicit = {
        let points = [sample(7.0, None), sample(3.5, Some(-4.0))];
        Series::numbers("", &points)
    };
    assert_eq!(explicit.name(), "");
    assert_eq!(
        explicit.samples(),
        &[sample(7.0, None), sample(3.5, Some(-4.0))]
    );
    for series in [indexed, explicit] {
        let copy = series.clone();
        assert!(std::ptr::eq(series.samples(), copy.samples()));
        assert!(std::ptr::eq(series.name(), copy.name()));
    }
}

#[test]
fn nonfinite_values_are_gaps() {
    let values = [f64::NEG_INFINITY, f64::NAN, 0.0, f64::INFINITY];
    let indexed = Series::new("", &values);
    assert_eq!(indexed.samples()[1].y, None);
    assert_eq!(
        indexed.samples(),
        &[
            sample(0.0, None),
            sample(1.0, None),
            sample(2.0, Some(0.0)),
            sample(3.0, None)
        ]
    );
    assert_eq!(indexed.nearest(0.0), Some(2));
    for invalid in NONFINITE {
        let points = [
            sample(invalid, Some(1.0)),
            sample(1.0, Some(invalid)),
            sample(2.0, None),
            sample(invalid, Some(2.0)),
        ];
        let series = Series::numbers("", &points);
        assert_eq!(series.samples().len(), points.len());
        for (stored, input) in series.samples().iter().zip(points) {
            assert_eq!(stored.x.to_bits(), input.x.to_bits());
            assert_eq!(stored.y, None);
        }
        assert_eq!(series.nearest(1.0), None);
    }
}

#[test]
fn empty_and_all_gap_series_have_no_nearest_sample() {
    for series in [
        Series::new("", &[]),
        Series::numbers("", &[]),
        Series::new("", &NONFINITE),
    ] {
        assert_eq!(series.nearest(0.0), None);
    }
}

#[test]
fn a_single_value_is_nearest_to_every_finite_target() {
    let series = Series::new("", &[0.0]);
    for x in [f64::MIN, 0.0, f64::MAX] {
        assert_eq!(series.nearest(x), Some(0));
    }
    for x in NONFINITE {
        assert_eq!(series.nearest(x), None);
    }
}

#[test]
fn a_tie_across_a_gap_goes_to_the_lower_x_in_either_order() {
    let mut points = [
        sample(-1.0, Some(3.0)),
        sample(1.0, None),
        sample(3.0, Some(4.0)),
    ];
    for (low, high) in [(0, 2), (2, 0)] {
        let series = Series::numbers("", &points);
        for (x, index) in [(-2.0, low), (1.0, low), (1.5, high), (4.0, high)] {
            assert_eq!(series.nearest(x), Some(index), "{points:?} at {x}");
        }
        points.reverse();
    }
}

#[test]
fn equal_x_uses_the_first_value_on_either_side_of_the_target() {
    for (first, last) in [(-4.0, 4.0), (4.0, -4.0)] {
        let points = [
            sample(first, Some(2.0)),
            sample(-0.0, None),
            sample(0.0, Some(0.0)),
            sample(-0.0, Some(5.0)),
            sample(last, Some(3.0)),
        ];
        let series = Series::numbers("", &points);
        for x in [-1.0, 0.0, 1.0] {
            assert_eq!(series.nearest(x), Some(2), "{points:?} at {x}");
        }
    }
}

#[test]
fn a_bad_x_does_not_hide_the_samples_after_it() {
    let points = [
        sample(4.0, Some(1.0)),
        sample(f64::NAN, Some(0.0)),
        sample(-1.0, Some(2.0)),
    ];
    let series = Series::numbers("", &points);
    assert_eq!(series.nearest(0.0), Some(2));
    assert_eq!(series.nearest(3.0), Some(0));
}

#[test]
fn nearest_distinguishes_extreme_samples_even_when_distances_overflow() {
    let low = sample(f64::MIN, Some(1.0));
    let high = sample(f64::MAX, Some(2.0));
    let series = Series::numbers("", &[low, high]);
    assert_eq!(series.nearest(f64::MIN), Some(0));
    assert_eq!(series.nearest(f64::MAX), Some(1));
    assert_eq!(series.nearest(0.0), Some(0));
    assert_eq!(series.nearest(1.0), Some(1));

    for (far, target) in [(low, f64::MAX), (high, f64::MIN)] {
        let near = sample(far.x / 2.0, Some(1.0));
        assert_eq!(Series::numbers("", &[far, near]).nearest(target), Some(1));
        assert_eq!(Series::numbers("", &[near, far]).nearest(target), Some(0));
    }
}

#[test]
fn nearest_distinguishes_distances_that_round_to_a_tie() {
    let wide = 2.0_f64.powi(54);
    for (low, high, target, index) in [(-wide, wide - 8.0, -3.0, 1), (8.0 - wide, wide, 3.0, 0)] {
        assert_eq!(target - low, high - target);
        let points = [sample(low, Some(1.0)), sample(high, Some(2.0))];
        assert_eq!(Series::numbers("", &points).nearest(target), Some(index));
    }
}

#[test]
fn adjacent_and_subnormal_samples_keep_their_order() {
    for x in [f64::from_bits(1), 1.0, f64::MAX.next_down()] {
        let low = sample(x, Some(2.0));
        let high = sample(x.next_up(), Some(1.0));
        for (pair, first) in [([low, high], 0), ([high, low], 1)] {
            let series = Series::numbers("", &pair);
            assert_eq!(series.nearest(low.x), Some(first));
            assert_eq!(series.nearest(high.x), Some(1 - first));
        }
    }
    let tiny = f64::from_bits(1);
    let sides = [sample(-tiny, Some(0.0)), sample(tiny, Some(3.0))];
    assert_eq!(Series::numbers("", &sides).nearest(0.0), Some(0));
}

proptest! {
    #[test]
    fn nearest_matches_a_scan(
        data in prop::collection::vec((-8i16..=8, any::<bool>()), 0..100),
        target in -20i16..=20,
    ) {
        let mut sorted = data.clone();
        sorted.sort_by_key(|&(x, _)| x);
        for data in [data, sorted] {
            let points: Vec<_> = data.iter()
                .map(|&(x, present)| sample(f64::from(x), present.then_some(0.0)))
                .collect();
            let expected = data.iter().enumerate()
                .filter(|(_, (_, present))| *present)
                .min_by_key(|(index, (x, _))| ((2 * x - target).abs(), *x, *index))
                .map(|(index, _)| index);
            let series = Series::numbers("", &points);
            prop_assert_eq!(series.nearest(f64::from(target) / 2.0), expected);
        }
    }
}
