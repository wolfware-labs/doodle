use doodle_engine::scale::{Outside, Scale};
use proptest::prelude::*;

const TINY: f64 = f64::from_bits(1);
const NONFINITE: [f64; 3] = [f64::NAN, f64::NEG_INFINITY, f64::INFINITY];

fn finite() -> impl Strategy<Value = f64> {
    use prop::num::f64::{NEGATIVE, NORMAL, POSITIVE, SUBNORMAL, ZERO};
    prop_oneof![
        POSITIVE | NEGATIVE | NORMAL | SUBNORMAL | ZERO,
        -1_000.0f64..1_000.0
    ]
}

fn check_point(scale: Scale, value: f64, position: f64) {
    for policy in [Outside::Clamp, Outside::Extend] {
        assert_eq!(
            scale.position(value, policy),
            Some(position),
            "{scale:?}, {value}"
        );
    }
    assert_eq!(scale.value(position), Some(value), "{scale:?}, {position}");
}

proptest! {
    #[test]
    fn readings_round_trip_in_both_directions(mut values in prop::array::uniform4(finite())) {
        values.sort_by(f64::total_cmp);
        let [lo, x, y, hi] = values;
        prop_assume!(lo < hi);
        let tolerance = 16.0 * f64::EPSILON * lo.abs().max(hi.abs()) + 4.0 * TINY;
        for (a, b, first, second) in [(lo, hi, x, y), (hi, lo, y, x)] {
            let scale = Scale::new(a, b).unwrap();
            check_point(scale, a, 0.0);
            check_point(scale, b, 1.0);
            let mut previous = 0.0;
            for reading in [first, second] {
                let p = scale.position(reading, Outside::Extend).unwrap();
                prop_assert!((previous..=1.0).contains(&p));
                prop_assert_eq!(scale.position(reading, Outside::Clamp), Some(p));
                let recovered = scale.value(p).unwrap();
                prop_assert!((recovered - reading).abs() <= tolerance,
                    "{scale:?} mapped {reading} through {p} to {recovered}");
                previous = p;
            }
        }
    }

    #[test]
    fn empty_scales_map_finite_readings_to_the_start(bound in finite(), x in finite()) {
        let scale = Scale::new(bound, bound).unwrap();
        prop_assert_eq!(scale.position(x, Outside::Clamp), Some(0.0));
        prop_assert_eq!(scale.position(x, Outside::Extend), Some(0.0));
        prop_assert_eq!(scale.value(x), Some(bound));
    }

    #[test]
    fn either_nonfinite_bound_prevents_construction(other in finite()) {
        for invalid in NONFINITE {
            prop_assert_eq!(Scale::new(invalid, other), None);
            prop_assert_eq!(Scale::new(other, invalid), None);
            prop_assert_eq!(Scale::new(invalid, invalid), None);
        }
    }
}

#[test]
fn reversing_the_scale_reverses_the_reading() {
    check_point(Scale::new(-2.0, 6.0).unwrap(), 0.0, 0.25);
    check_point(Scale::new(6.0, -2.0).unwrap(), 0.0, 0.75);
}

#[test]
fn adjacent_bounds_keep_both_endpoints() {
    for upper in [TINY, f64::MIN_POSITIVE, 1.0, f64::MAX] {
        let lower = upper.next_down();
        for (a, b) in [
            (lower, upper),
            (upper, lower),
            (-upper, -lower),
            (-lower, -upper),
        ] {
            let scale = Scale::new(a, b).unwrap();
            check_point(scale, a, 0.0);
            check_point(scale, b, 1.0);
        }
    }
    check_point(Scale::new(TINY, 3.0 * TINY).unwrap(), 2.0 * TINY, 0.5);
}

#[test]
fn only_clamp_holds_outside_readings_at_an_end() {
    for (a, b, x, p, end) in [
        (2.0, 6.0, 0.0, -0.5, 0.0),
        (2.0, 6.0, 8.0, 1.5, 1.0),
        (6.0, 2.0, 0.0, 1.5, 1.0),
        (6.0, 2.0, 8.0, -0.5, 0.0),
    ] {
        let scale = Scale::new(a, b).unwrap();
        assert_eq!(scale.position(x, Outside::Clamp), Some(end));
        assert_eq!(scale.position(x, Outside::Extend), Some(p));
        assert_eq!(scale.value(p), Some(x));
    }
}

#[test]
fn infinities_clamp_to_the_numeric_ends_or_have_no_position() {
    for (a, b, low, high) in [
        (-2.0, 6.0, 0.0, 1.0),
        (6.0, -2.0, 1.0, 0.0),
        (-0.0, 0.0, 0.0, 0.0),
        (7.0, 7.0, 0.0, 0.0),
    ] {
        let scale = Scale::new(a, b).unwrap();
        for (reading, end) in [(f64::NEG_INFINITY, low), (f64::INFINITY, high)] {
            assert_eq!(scale.position(reading, Outside::Clamp), Some(end));
            assert_eq!(scale.position(reading, Outside::Extend), None);
        }
    }
}

#[test]
fn nan_has_no_position_and_the_inverse_requires_finite_input() {
    for (a, b) in [(1.0, 4.0), (4.0, 1.0), (1.0, 1.0)] {
        let scale = Scale::new(a, b).unwrap();
        assert_eq!(scale.position(f64::NAN, Outside::Clamp), None);
        assert_eq!(scale.position(f64::NAN, Outside::Extend), None);
        for invalid in NONFINITE {
            assert_eq!(scale.value(invalid), None);
        }
    }
}

#[test]
fn an_overflowing_difference_can_still_give_a_finite_answer() {
    let d = f64::from_bits(0x7fe0_0000_0000_0000);
    for sign in [-1.0, 1.0] {
        let end = sign * d;
        let scale = Scale::new(-end, end).unwrap();
        check_point(scale, -end, 0.0);
        check_point(scale, -end / 2.0, 0.25);
        check_point(scale, 0.0, 0.5);
        check_point(scale, end / 2.0, 0.75);
        check_point(scale, end, 1.0);
        assert_eq!(scale.position(1.5 * end, Outside::Extend), Some(1.25));
        assert_eq!(scale.value(1.25), Some(1.5 * end));
        assert_eq!(scale.value(1.5), None);
        assert_eq!(scale.value(-0.5), None);

        let half = Scale::new(-end, 0.0).unwrap();
        assert_eq!(half.position(end, Outside::Extend), Some(2.0));
        assert_eq!(half.value(2.0), Some(end));
    }
    let full = Scale::new(f64::MIN, f64::MAX).unwrap();
    check_point(full, f64::MIN, 0.0);
    check_point(full, 0.0, 0.5);
    check_point(full, f64::MAX, 1.0);
}

#[test]
fn clamping_precedes_an_unrepresentable_quotient() {
    let scale = Scale::new(0.0, TINY).unwrap();
    for (x, end) in [(f64::MIN, 0.0), (f64::MAX, 1.0)] {
        assert_eq!(scale.position(x, Outside::Clamp), Some(end));
        assert_eq!(scale.position(x, Outside::Extend), None);
    }
}
