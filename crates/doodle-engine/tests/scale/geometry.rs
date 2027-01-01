use doodle_engine::geometry::Segment::{Cubic, Line};
use doodle_engine::geometry::{Point, Segment, arc, band, needle};

const ORIGIN: Point = Point { x: 0.0, y: 0.0 };

fn point(x: f64, y: f64) -> Point {
    Point { x, y }
}

#[track_caller]
fn near(actual: Point, expected: Point) {
    assert!(
        (actual.x - expected.x).abs() < 1e-9 && (actual.y - expected.y).abs() < 1e-9,
        "{actual:?} should be near {expected:?}"
    );
}

#[track_caller]
fn cubic(segment: Segment) -> [Point; 3] {
    let Cubic(a, b, end) = segment else {
        panic!("expected a cubic, got {segment:?}");
    };
    for p in [a, b, end] {
        assert!(p.x.is_finite() && p.y.is_finite(), "{p:?}");
    }
    [a, b, end]
}

#[test]
fn quarter_turns_start_on_the_right_and_positive_angles_run_clockwise() {
    for sign in [1.0, -1.0] {
        let path = arc(point(3.0, -4.0), 10.0, 0.0, sign * 90.0).unwrap();
        assert!(!path.closed);
        near(path.start, point(13.0, -4.0));
        assert_eq!(path.segments.len(), 1);
        let [a, b, end] = cubic(path.segments[0]);
        near(a, point(13.0, -4.0 + sign * 5.522_847_498_3));
        near(b, point(8.522_847_498_3, -4.0 + sign * 10.0));
        near(end, point(3.0, -4.0 + sign * 10.0));
    }
}

#[test]
fn adjacent_quarters_share_an_endpoint_and_tangent_across_zero() {
    let next = arc(ORIGIN, 1.0, 0.0, 90.0).unwrap();
    let [outgoing, _, _] = cubic(next.segments[0]);
    for start in [-90.0, 270.0] {
        let path = arc(ORIGIN, 1.0, start, 90.0).unwrap();
        near(path.start, point(0.0, -1.0));
        let [_, incoming, end] = cubic(path.segments[0]);
        near(end, next.start);
        near(incoming, point(1.0, -outgoing.y));
    }
}

#[test]
fn arcs_split_after_a_quarter_and_stop_at_one_signed_turn() {
    for sign in [1.0, -1.0] {
        let split = arc(ORIGIN, 1.0, 0.0, sign * 91.0).unwrap();
        assert!((2..=4).contains(&split.segments.len()));
        let [_, _, end] = cubic(*split.segments.last().unwrap());
        near(end, point(-0.017_452_406_4, sign * 0.999_847_695_2));

        let right = point(1.0, 0.0);
        let ends = [point(0.0, sign), point(-1.0, 0.0), point(0.0, -sign), right];
        for sweep in [360.0, 450.0] {
            let path = arc(ORIGIN, 1.0, 0.0, sign * sweep).unwrap();
            assert!(!path.closed);
            near(path.start, right);
            assert_eq!(path.segments.len(), ends.len());
            for (segment, expected) in path.segments.into_iter().zip(ends) {
                near(cubic(segment)[2], expected);
            }
        }
    }
}

#[test]
fn a_band_returns_along_the_inner_edge_or_joins_the_center() {
    let path = band(ORIGIN, 4.0, 10.0, 0.0, 90.0).unwrap();
    assert!(path.closed);
    near(path.start, point(10.0, 0.0));
    let [outer, Line(join), inner] = path.segments.as_slice() else {
        panic!("{path:?}");
    };
    near(cubic(*outer)[2], point(0.0, 10.0));
    near(*join, point(0.0, 4.0));
    let [a, b, end] = cubic(*inner);
    near(a, point(2.209_138_999_3, 4.0));
    near(b, point(4.0, 2.209_138_999_3));
    near(end, point(4.0, 0.0));

    let sector = band(ORIGIN, 0.0, 10.0, 0.0, -90.0).unwrap();
    assert!(sector.closed);
    let [edge, Line(center)] = sector.segments.as_slice() else {
        panic!("{sector:?}");
    };
    near(cubic(*edge)[2], point(0.0, -10.0));
    near(*center, ORIGIN);
}

#[test]
fn a_full_ring_winds_in_opposite_directions_around_its_hole() {
    for sweep in [360.0, 450.0] {
        let ring = band(ORIGIN, 1.0, 2.0, 0.0, sweep).unwrap();
        assert!(ring.closed);
        near(ring.start, point(2.0, 0.0));
        assert_eq!(ring.segments.len(), 9);
        let Line(join) = ring.segments[4] else {
            panic!("{ring:?}");
        };
        near(join, point(1.0, 0.0));
        let ends = [(0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (1.0, 0.0)];
        for (i, (x, y)) in ends.into_iter().enumerate() {
            near(cubic(ring.segments[i])[2], point(2.0 * x, 2.0 * y));
            near(cubic(ring.segments[i + 5])[2], point(x, -y));
        }
    }
}

#[test]
fn a_backward_band_returns_to_its_start_angle_on_the_inner_edge() {
    let path = band(ORIGIN, 5.0, 10.0, 135.0, -90.0).unwrap();
    assert!(path.closed);
    near(path.start, point(-7.071_067_811_9, 7.071_067_811_9));
    let [outer, Line(join), inner] = path.segments.as_slice() else {
        panic!("{path:?}");
    };
    near(cubic(*outer)[2], point(7.071_067_811_9, 7.071_067_811_9));
    near(*join, point(3.535_533_905_9, 3.535_533_905_9));
    near(cubic(*inner)[2], point(-3.535_533_905_9, 3.535_533_905_9));
}

#[test]
fn a_backward_ring_stops_both_edges_at_one_turn() {
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let ring = band(ORIGIN, 1.0, 2.0, 45.0, -450.0).unwrap();
    assert!(ring.closed);
    assert_eq!(ring.segments.len(), 9);
    near(ring.start, point(2.0 * h, 2.0 * h));
    let Line(join) = ring.segments[4] else {
        panic!("{ring:?}");
    };
    near(join, point(h, h));
    let outer = [(h, -h), (-h, -h), (-h, h), (h, h)];
    let inner = [(-h, h), (-h, -h), (h, -h), (h, h)];
    for (i, (x, y)) in outer.into_iter().enumerate() {
        near(cubic(ring.segments[i])[2], point(2.0 * x, 2.0 * y));
    }
    for (i, (x, y)) in inner.into_iter().enumerate() {
        near(cubic(ring.segments[i + 5])[2], point(x, y));
    }
}

#[test]
fn a_long_arc_preserves_its_start_angle_and_turns_each_tangent() {
    let path = arc(ORIGIN, 1.0, 30.0, 270.0).unwrap();
    assert_eq!(path.segments.len(), 3);
    near(path.start, point(0.866_025_403_8, 0.5));
    near(cubic(path.segments[0])[2], point(-0.5, 0.866_025_403_8));
    let [a, b, end] = cubic(path.segments[1]);
    near(a, point(-0.978_292_623_5, 0.589_883_028_9));
    near(b, point(-1.142_167_778_7, -0.021_707_376_5));
    near(end, point(-0.866_025_403_8, -0.5));
    near(cubic(path.segments[2])[2], point(0.5, -0.866_025_403_8));
}

#[test]
fn the_needle_has_a_centered_base_and_a_tip_at_the_radius() {
    let path = needle(point(3.0, -4.0), 10.0, 90.0, 2.0).unwrap();
    assert!(path.closed);
    near(path.start, point(1.0, -4.0));
    let [Line(tip), Line(base)] = path.segments.as_slice() else {
        panic!("{path:?}");
    };
    near(*tip, point(3.0, 6.0));
    near(*base, point(5.0, -4.0));
}

#[test]
fn empty_sweeps_and_invalid_dimensions_have_no_outline() {
    assert!(arc(ORIGIN, 1.0, 0.0, 0.0).is_none());
    assert!(band(ORIGIN, 0.0, 1.0, 0.0, -0.0).is_none());
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(arc(ORIGIN, bad, 0.0, 90.0).is_none());
        assert!(band(ORIGIN, 0.0, bad, 0.0, 90.0).is_none());
        assert!(needle(ORIGIN, bad, 0.0, 1.0).is_none());
        assert!(needle(ORIGIN, 1.0, 0.0, bad).is_none());
    }
    for inner in [-1.0, 1.0, 2.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(band(ORIGIN, inner, 1.0, 0.0, 90.0).is_none());
    }
}

#[test]
fn nonfinite_centers_and_angles_have_no_outline() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for center in [point(bad, 0.0), point(0.0, bad)] {
            assert!(arc(center, 1.0, 0.0, 90.0).is_none());
            assert!(band(center, 0.5, 1.0, 0.0, 90.0).is_none());
            assert!(needle(center, 1.0, 0.0, 1.0).is_none());
        }
        for (start, sweep) in [(bad, 90.0), (0.0, bad)] {
            assert!(arc(ORIGIN, 1.0, start, sweep).is_none());
            assert!(band(ORIGIN, 0.5, 1.0, start, sweep).is_none());
        }
        assert!(needle(ORIGIN, 1.0, bad, 1.0).is_none());
    }
}

#[test]
fn finite_inputs_cannot_produce_overflowing_points_or_controls() {
    let center = point(f64::MAX, 0.0);
    assert!(arc(center, f64::MAX, 0.0, 90.0).is_none());
    assert!(band(center, 1.0, f64::MAX, 0.0, 90.0).is_none());
    assert!(needle(center, f64::MAX, 0.0, 1.0).is_none());

    let offset = point(0.2 * f64::MAX, 0.0);
    let radius = 0.8 * f64::MAX;
    assert!(arc(offset, radius, -45.0, 90.0).is_none());
    assert!(band(offset, 1.0, radius, -45.0, 90.0).is_none());
}
