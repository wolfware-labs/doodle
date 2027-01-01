use doodle_engine::scale::{Scale, Ticks};
use proptest::prelude::*;
use std::collections::BTreeSet;

fn both_ways(low: f64, high: f64, wanted: usize) -> Ticks {
    let forward = Scale::new(low, high).unwrap().ticks(wanted);
    let reverse = Scale::new(high, low).unwrap().ticks(wanted);
    let values = forward.values();
    assert!((1..=256).contains(&values.len()));
    assert!(values.iter().all(|x| (low..=high).contains(x)));
    assert!(values.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(values.iter().rev().eq(reverse.values()));
    assert!(forward.decimals() <= 324);
    assert_eq!(forward.decimals(), reverse.decimals());
    let mut labels = BTreeSet::new();
    for i in 0..values.len() {
        let label = forward.label(i).unwrap();
        assert_eq!(reverse.label(values.len() - 1 - i).as_ref(), Some(&label));
        assert!(labels.insert(label));
    }
    assert_eq!(forward.label(values.len()), None);
    assert_eq!(forward.label(usize::MAX), None);
    forward
}

fn decimal(coefficient: i64, places: usize) -> String {
    let mut digits = format!("{:0width$}", coefficient.unsigned_abs(), width = places + 1);
    digits.insert(digits.len() - places, '.');
    if coefficient < 0 {
        digits.insert(0, '-');
    }
    digits
}

fn check_grid(first: i64, intervals: i64, multiple: i64, places: usize) {
    let labels: Vec<_> = (first..=first + intervals)
        .map(|index| decimal(index * multiple, places))
        .collect();
    let expected: Vec<_> = labels.iter().map(|s| s.parse::<f64>().unwrap()).collect();
    let ticks = both_ways(expected[0], *expected.last().unwrap(), expected.len());
    assert_eq!(ticks.values(), expected.as_slice());
    assert_eq!(ticks.decimals(), places);
    for (i, label) in labels.into_iter().enumerate() {
        assert_eq!(ticks.label(i), Some(label));
    }
}

proptest! {
    #[test]
    fn tick_count_stays_near_the_request(
        a in -1_000_000i32..=1_000_000,
        b in -1_000_000i32..=1_000_000,
        wanted in 4usize..=100,
    ) {
        prop_assume!(a != b);
        let ticks = both_ways(f64::from(a.min(b)), f64::from(a.max(b)), wanted);
        let count = ticks.values().len();
        prop_assert!(wanted <= 2 * count && count <= 2 * wanted);
    }

    #[test]
    fn exact_decimal_grids_include_both_ends(
        first in -1_000_000i64..=1_000_000,
        intervals in 3i64..=99,
        multiple in prop::sample::select(vec![1i64, 2, 5]),
        places in 1usize..=30,
    ) {
        check_grid(first, intervals, multiple, places);
    }
}

#[test]
fn tenths_reach_positive_and_negative_ends() {
    for intervals in [3, 6, 12] {
        check_grid(0, intervals, 1, 1);
        check_grid(-intervals, intervals, 1, 1);
    }
    check_grid(-3, 9, 1, 1);
}

#[test]
fn decimal_grids_survive_inexact_divisors_and_numerators() {
    for places in [21, 22, 23, 30] {
        check_grid(1, 3, 1, places);
        check_grid(-4, 3, 1, places);
    }
    check_grid(2_000_000_000_000_001, 3, 5, 1);
}

#[test]
fn very_large_ticks_have_round_labels() {
    for (last, zeros) in [(3, 23), (5, 45)] {
        let suffix = "0".repeat(zeros);
        let mut labels = vec![String::from("0")];
        labels.extend((1..=last).map(|digit| format!("{digit}{suffix}")));
        let expected: Vec<_> = labels.iter().map(|s| s.parse::<f64>().unwrap()).collect();
        let ticks = both_ways(0.0, expected[last], expected.len());
        assert_eq!(ticks.values(), expected.as_slice());
        assert_eq!(ticks.decimals(), 0);
        for (i, label) in labels.into_iter().enumerate() {
            assert_eq!(ticks.label(i), Some(label));
        }
    }
}

#[test]
fn small_steps_keep_decimal_endpoints_even_below_the_normal_range() {
    for places in [322, 323] {
        check_grid(10_000, 3, 1, places);
        check_grid(-10_003, 3, 1, places);
    }
}

#[test]
fn small_range_keeps_four_decimal_places() {
    check_grid(10, 10, 1, 4);
}

#[test]
fn equally_close_counts_favor_the_coarser_step() {
    assert_eq!(both_ways(0.0, 4.0, 4).values(), &[0.0, 2.0, 4.0]);
}

#[test]
fn ticks_one_float_outside_the_scale_are_excluded() {
    let ticks = both_ways(0.3_f64.next_up(), 0.8, 5);
    assert_eq!(ticks.values(), &[0.4, 0.5, 0.6, 0.7, 0.8]);
    let ticks = both_ways(-0.8, (-0.3_f64).next_down(), 5);
    assert_eq!(ticks.values(), &[-0.8, -0.7, -0.6, -0.5, -0.4]);
}

#[test]
fn empty_scales_show_the_single_bound_at_its_own_precision() {
    let zero = both_ways(-0.0, 0.0, 4);
    assert_eq!(zero.values(), &[0.0]);
    assert_eq!(zero.decimals(), 0);
    assert_eq!(zero.label(0).as_deref(), Some("0"));
    let point = both_ways(1.25, 1.25, 4);
    assert_eq!(point.values(), &[1.25]);
    assert_eq!(point.decimals(), 2);
    assert_eq!(point.label(0).as_deref(), Some("1.25"));
}

#[test]
fn requests_are_clamped_and_oversized_grids_are_skipped() {
    for wanted in [0, 1, 2] {
        assert_eq!(both_ways(0.0, 200.0, wanted).values(), &[0.0, 200.0]);
    }
    for wanted in [256, usize::MAX] {
        assert_eq!(both_ways(0.0, 255.0, wanted).values().len(), 256);
        assert_eq!(both_ways(0.0, 300.0, wanted).values().len(), 151);
    }
}

#[test]
fn adjacent_bounds_retain_both_values() {
    for low in [
        0.0,
        f64::MIN_POSITIVE.next_down(),
        1.0,
        f64::MAX.next_down(),
    ] {
        let high = low.next_up();
        assert_eq!(both_ways(low, high, 10).values(), &[low, high]);
    }
}

#[test]
fn steps_are_used_up_to_the_last_exact_index() {
    let last = (1_i64 << 53) as f64;
    assert_eq!(
        both_ways(last - 3.0, last, 4).values(),
        &[last - 3.0, last - 2.0, last - 1.0, last]
    );
    assert_eq!(
        both_ways(-last, 3.0 - last, 4).values(),
        &[-last, 1.0 - last, 2.0 - last, 3.0 - last]
    );
}

#[test]
fn a_dense_request_on_large_values_uses_the_finest_exact_step() {
    let start = 500_000_000_000_000_000_i64;
    let ticks = both_ways(start as f64, (start + 448) as f64, 45);
    let expected = [0, 1, 2, 3, 4].map(|i| (start + i * 100) as f64);
    assert_eq!(ticks.values(), expected);
}

#[test]
fn a_finer_decade_is_tried_when_a_round_step_hits_the_scale_once() {
    assert_eq!(both_ways(0.3, 1.4, 2).values(), &[0.5, 1.0]);
}

#[test]
fn overflowing_spans_still_have_ordered_ticks() {
    let ticks = both_ways(-f64::MAX, f64::MAX, 7);
    assert_eq!(
        ticks.values(),
        &[-1.5e308, -1e308, -5e307, 0.0, 5e307, 1e308, 1.5e308]
    );
}
