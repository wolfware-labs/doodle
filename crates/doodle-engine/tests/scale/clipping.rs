use doodle_engine::scale::{Outside, Scale};
use proptest::prelude::*;

proptest! {
    #[test]
    fn clipped_positions_match_the_integer_intersection(
        bounds in prop::array::uniform2(-1_000_000i32..=1_000_000),
        band in prop::array::uniform2(-1_000_000i32..=1_000_000),
    ) {
        let [a, b] = bounds;
        let [x, y] = band;
        let low = a.min(b).max(x.min(y));
        let high = a.max(b).min(x.max(y));
        let span = f64::from((b - a).abs());
        for (start, end) in [(a, b), (b, a)] {
            let scale = Scale::new(f64::from(start), f64::from(end)).unwrap();
            let distance = |v: i32| f64::from((v - start).abs()) / span;
            for (from, to) in [(x, y), (y, x)] {
                let result = scale.clip(f64::from(from), f64::from(to));
                if low >= high {
                    prop_assert_eq!(result, None);
                } else {
                    let (left, right) = result.unwrap();
                    let (first, last) = if start < end { (low, high) } else { (high, low) };
                    prop_assert!(0.0 <= left && left < right && right <= 1.0);
                    prop_assert!((left - distance(first)).abs() <= 4.0 * f64::EPSILON);
                    prop_assert!((right - distance(last)).abs() <= 4.0 * f64::EPSILON);
                }
            }
        }
    }
}

#[test]
fn a_band_can_start_or_end_outside_in_either_direction() {
    let forward = Scale::new(-2.0, 6.0).unwrap();
    let reverse = Scale::new(6.0, -2.0).unwrap();
    for (a, b, first, last) in [
        (-3.0, 4.0, 0.0, 0.75),
        (-1.0, 4.0, 0.125, 0.75),
        (-1.0, 8.0, 0.125, 1.0),
        (-3.0, 8.0, 0.0, 1.0),
        (-2.0, 6.0, 0.0, 1.0),
    ] {
        for (from, to) in [(a, b), (b, a)] {
            assert_eq!(forward.clip(from, to), Some((first, last)));
            assert_eq!(reverse.clip(from, to), Some((1.0 - last, 1.0 - first)));
        }
    }
}

#[test]
fn disjoint_touching_and_empty_intervals_have_no_band() {
    for (a, b) in [(-2.0, 6.0), (6.0, -2.0)] {
        let scale = Scale::new(a, b).unwrap();
        for (from, to) in [
            (-4.0, -3.0),
            (7.0, 8.0),
            (-3.0, -2.0),
            (6.0, 7.0),
            (1.0, 1.0),
        ] {
            assert_eq!(scale.clip(from, to), None, "{scale:?}, {from} to {to}");
            assert_eq!(scale.clip(to, from), None, "{scale:?}, {to} to {from}");
        }
    }
    assert_eq!(Scale::new(1.0, 1.0).unwrap().clip(-2.0, 6.0), None);
}

#[test]
fn nonfinite_band_ends_are_rejected_before_clipping() {
    let scale = Scale::new(-2.0, 6.0).unwrap();
    for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(scale.clip(invalid, 1.0), None);
        assert_eq!(scale.clip(1.0, invalid), None);
    }
}

#[test]
fn clipping_precedes_normalization_on_the_smallest_spans() {
    let tiny = f64::from_bits(1);
    let scale = Scale::new(-tiny, tiny).unwrap();
    assert_eq!(scale.clip(f64::MIN, f64::MAX), Some((0.0, 1.0)));
    assert_eq!(scale.clip(0.0, f64::MAX), Some((0.5, 1.0)));
}

#[test]
fn a_track_maps_zero_from_the_left_or_the_bottom() {
    for (a, b, x, y) in [(-2.0, 6.0, 30.0, 80.0), (6.0, -2.0, 70.0, 40.0)] {
        let scale = Scale::new(a, b).unwrap();
        let zero = scale.position(0.0, Outside::Clamp).unwrap();
        assert_eq!(10.0 + 80.0 * zero, x);
        assert_eq!(100.0 - 80.0 * zero, y);
    }
}
