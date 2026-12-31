//! Outlines in a plane with x increasing to the right and y increasing down.
//! Angles are in degrees, starting at the right and increasing clockwise.
//!
//! ```
//! # fn main() -> Result<(), &'static str> {
//! use doodle_engine::geometry::{Point, arc};
//! let center = Point { x: 0.0, y: 0.0 };
//! assert_eq!(arc(center, 1.0, 0.0, 180.0).ok_or("invalid outline")?.segments.len(), 2);
//! # Ok(())
//! # }
//! ```

/// A position in the caller's coordinate system.
///
/// ```
/// use doodle_engine::geometry::Point;
/// let p = Point { x: 5.0, y: 2.0 };
/// assert_eq!((p.x, p.y), (5.0, 2.0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

impl Point {
    fn direction(degrees: f64) -> Self {
        match degrees.rem_euclid(360.0) {
            0.0 => Self { x: 1.0, y: 0.0 },
            90.0 => Self { x: 0.0, y: 1.0 },
            180.0 => Self { x: -1.0, y: 0.0 },
            270.0 => Self { x: 0.0, y: -1.0 },
            angle => {
                let (y, x) = angle.to_radians().sin_cos();
                Self { x, y }
            }
        }
    }

    fn perpendicular(self) -> Self {
        Self {
            x: -self.y,
            y: self.x,
        }
    }

    fn offset(self, direction: Self, distance: f64) -> Option<Self> {
        let x = direction.x.mul_add(distance, self.x);
        let y = direction.y.mul_add(distance, self.y);
        (x.is_finite() && y.is_finite()).then_some(Self { x, y })
    }
}

/// A path segment starting at the previous endpoint.
///
/// ```
/// use doodle_engine::geometry::{Point, Segment};
/// let corner = Point { x: 0.0, y: 1.0 };
/// let end = Point { x: 1.0, y: 1.0 };
/// let straight = Segment::Line(end);
/// let curved = Segment::Cubic(corner, corner, end);
/// assert_ne!(straight, curved);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    /// A straight line to the endpoint.
    Line(Point),
    /// Two control points followed by the endpoint of a cubic Bézier curve.
    Cubic(Point, Point, Point),
}

/// One continuous path, optionally closed by a line back to its start.
///
/// ```
/// use doodle_engine::geometry::{Outline, Point, Segment};
/// let line = Outline {
///     start: Point { x: 0.0, y: 0.0 },
///     segments: vec![Segment::Line(Point { x: 1.0, y: 2.0 })],
///     closed: false,
/// };
/// assert!(!line.closed);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// Starting point of the first segment.
    pub start: Point,
    /// Lines and curves in traversal order.
    pub segments: Vec<Segment>,
    /// Whether to join the final endpoint to the start.
    pub closed: bool,
}

/// Approximates a circular arc with up to four cubics. Sweeps stop at one full turn.
/// A zero sweep, nonpositive radius or nonfinite input or output gives `None`.
///
/// ```
/// # fn main() -> Result<(), &'static str> {
/// use doodle_engine::geometry::{Point, arc};
/// let center = Point { x: 1.0, y: 2.0 };
/// let quarter = arc(center, 2.0, 0.0, -90.0).ok_or("invalid outline")?;
/// assert_eq!(quarter.start, Point { x: 3.0, y: 2.0 });
/// # Ok(())
/// # }
/// ```
pub fn arc(center: Point, radius: f64, start: f64, sweep: f64) -> Option<Outline> {
    if radius <= 0.0 || !sweep.is_finite() || sweep == 0.0 {
        return None;
    }
    let start = start.rem_euclid(360.0);
    let sweep = sweep.clamp(-360.0, 360.0);
    let pieces = (sweep.abs() / 90.0).ceil().max(1.0) as u32;
    let delta = sweep / f64::from(pieces);
    let tangent = radius * (4.0 / 3.0 * (delta.to_radians() / 4.0).tan());
    let initial = Point::direction(start);
    let first = center.offset(initial, radius)?;
    let mut segments = Vec::with_capacity(pieces as usize);
    let mut point = first;
    let mut direction = initial;
    for i in 1..=pieces {
        let next = if i == pieces && sweep.abs() == 360.0 {
            initial
        } else {
            Point::direction(start + f64::from(i) * delta)
        };
        let end = center.offset(next, radius)?;
        segments.push(Segment::Cubic(
            point.offset(direction.perpendicular(), tangent)?,
            end.offset(next.perpendicular(), -tangent)?,
            end,
        ));
        point = end;
        direction = next;
    }
    Some(Outline {
        start: first,
        segments,
        closed: false,
    })
}

/// Closes an outer arc along a smaller, reversed arc. An inner radius of zero
/// produces a solid sector. Requires `0 <= inner < outer` and a valid [arc].
///
/// ```
/// # fn main() -> Result<(), &'static str> {
/// use doodle_engine::geometry::{Point, band};
/// let ring = band(Point { x: 1.0, y: 1.0 }, 0.5, 1.0, 0.0, 360.0).ok_or("invalid outline")?;
/// assert!(ring.closed);
/// # Ok(())
/// # }
/// ```
pub fn band(center: Point, inner: f64, outer: f64, start: f64, sweep: f64) -> Option<Outline> {
    if !(0.0..outer).contains(&inner) {
        return None;
    }
    let mut path = arc(center, outer, start, sweep)?;
    if inner == 0.0 {
        path.segments.push(Segment::Line(center));
    } else {
        let sweep = sweep.clamp(-360.0, 360.0);
        let back = arc(center, inner, start.rem_euclid(360.0) + sweep, -sweep)?;
        path.segments.push(Segment::Line(back.start));
        path.segments.extend(back.segments);
    }
    path.closed = true;
    Some(path)
}

/// Builds a triangle from a centered base to a tip at the given radius.
/// The radius and half-width must be positive. All inputs and points must be finite.
///
/// ```
/// # fn main() -> Result<(), &'static str> {
/// use doodle_engine::geometry::{Point, needle};
/// let hand = needle(Point { x: 0.0, y: 0.0 }, 10.0, 0.0, 1.0).ok_or("invalid outline")?;
/// assert_eq!(hand.segments.len(), 2);
/// # Ok(())
/// # }
/// ```
pub fn needle(center: Point, radius: f64, angle: f64, half_width: f64) -> Option<Outline> {
    if radius <= 0.0 || half_width <= 0.0 {
        return None;
    }
    let direction = Point::direction(angle);
    let across = direction.perpendicular();
    let start = center.offset(across, half_width)?;
    let tip = center.offset(direction, radius)?;
    let end = center.offset(across, -half_width)?;
    Some(Outline {
        start,
        segments: vec![Segment::Line(tip), Segment::Line(end)],
        closed: true,
    })
}
