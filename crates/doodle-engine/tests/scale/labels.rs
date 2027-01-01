use doodle_engine::geometry::Point;
use doodle_engine::scale::{Bounds, fit_labels};

fn bounds(left: f64, top: f64, right: f64, bottom: f64) -> Bounds {
    Bounds {
        min: Point { x: left, y: top },
        max: Point {
            x: right,
            y: bottom,
        },
    }
}

fn interval(left: f64, right: f64) -> Bounds {
    bounds(left, 0.0, right, 2.0)
}

#[test]
fn labels_must_fit_entirely_inside_the_viewport() {
    let view = interval(0.0, 10.0);
    assert!(fit_labels(view, &[]).is_empty());
    assert_eq!(fit_labels(view, &[view]), [0]);
    let outside = [
        interval(-1.0, 2.0),
        interval(9.0, 11.0),
        bounds(1.0, -1.0, 2.0, 1.0),
        bounds(1.0, 1.0, 2.0, 3.0),
        interval(-1.0, 11.0),
    ];
    assert!(fit_labels(view, &outside).is_empty());
    assert_eq!(fit_labels(view, &[outside[0], view, outside[1]]), [1]);
}

#[test]
fn ends_have_priority_but_the_result_keeps_input_order() {
    let view = interval(0.0, 10.0);
    let labels = [
        interval(0.0, 2.0),
        interval(7.0, 9.0),
        interval(2.0, 4.0),
        interval(8.0, 10.0),
    ];
    assert_eq!(fit_labels(view, &labels), [0, 2, 3]);
    let colliding = [interval(0.0, 3.0), interval(3.0, 6.0), interval(2.0, 4.0)];
    assert_eq!(fit_labels(view, &colliding), [0, 1]);
}

#[test]
fn touching_is_allowed_but_one_step_of_overlap_is_too_much() {
    let view = bounds(0.0, 0.0, 4.0, 4.0);
    let top_left = interval(0.0, 2.0);
    let bottom_right = bounds(2.0, 2.0, 4.0, 4.0);
    assert_eq!(fit_labels(view, &[top_left, bottom_right]), [0, 1]);
    let bottom_left = bounds(0.0, 2.0, 2.0, 4.0);
    assert_eq!(fit_labels(view, &[top_left, bottom_left]), [0, 1]);
    assert_eq!(fit_labels(view, &[bottom_left, top_left]), [0, 1]);
    let overlap = interval(2.0_f64.next_down(), 4.0);
    assert_eq!(fit_labels(view, &[top_left, overlap]), [0]);
}

#[test]
fn dial_labels_are_checked_against_every_retained_box() {
    let view = bounds(0.0, 0.0, 12.0, 12.0);
    let square = |x, y| bounds(x, y, x + 2.0, y + 2.0);
    let labels = [
        square(9.0, 5.0),
        square(5.0, 1.0),
        square(1.0, 5.0),
        square(5.0, 9.0),
        square(5.5, 1.5),
        square(8.0, 5.0),
    ];
    assert_eq!(fit_labels(view, &labels), [0, 1, 2, 3]);
}

#[test]
fn invalid_viewports_and_invalid_labels_are_ignored() {
    let valid = interval(0.0, 2.0);
    let check = |bad| {
        assert!(fit_labels(bad, &[valid]).is_empty(), "{bad:?}");
        assert_eq!(fit_labels(valid, &[bad, valid]), [1], "{bad:?}");
    };
    check(interval(1.0, 1.0));
    check(interval(2.0, 1.0));
    check(bounds(0.0, 1.0, 2.0, 1.0));
    check(bounds(0.0, 2.0, 2.0, 1.0));
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        check(interval(bad, 2.0));
        check(interval(0.0, bad));
        check(bounds(0.0, bad, 2.0, 2.0));
        check(bounds(0.0, 0.0, 2.0, bad));
    }
}

#[test]
fn every_category_can_fit_even_beyond_the_tick_limit() {
    let labels: Vec<_> = (0..300)
        .map(|i| interval(f64::from(i), f64::from(i + 1)))
        .collect();
    let kept = fit_labels(interval(0.0, 300.0), &labels);
    assert_eq!(kept, (0..300).collect::<Vec<_>>());
}
