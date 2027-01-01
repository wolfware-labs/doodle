//! Fit measured labels inside the viewport without overlap.

use crate::geometry::Point;

/// An axis-aligned box in the same coordinates as the viewport.
///
/// ```
/// use doodle_engine::{geometry::Point, scale::Bounds};
/// let label = Bounds {
///     min: Point { x: 1.0, y: 2.0 },
///     max: Point { x: 9.0, y: 6.0 },
/// };
/// assert_eq!(label.max.x - label.min.x, 8.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// Top left corner.
    pub min: Point,
    /// Bottom right corner.
    pub max: Point,
}

impl Bounds {
    fn valid(self) -> bool {
        self.min.x.is_finite()
            && self.min.y.is_finite()
            && self.max.x.is_finite()
            && self.max.y.is_finite()
            && self.min.x < self.max.x
            && self.min.y < self.max.y
    }

    fn contains(self, other: Self) -> bool {
        self.min.x <= other.min.x
            && other.max.x <= self.max.x
            && self.min.y <= other.min.y
            && other.max.y <= self.max.y
    }

    fn overlaps(self, other: Self) -> bool {
        self.min.x < other.max.x
            && other.min.x < self.max.x
            && self.min.y < other.max.y
            && other.min.y < self.max.y
    }
}

/// Returns the indices of visible labels in input order. Tries the first label,
/// then the last, then the rest in order. Each must fit entirely in the viewport
/// and may touch but never overlap an earlier choice. Boxes must have finite
/// coordinates, positive width and positive height.
///
/// ```
/// use doodle_engine::{geometry::Point, scale::{Bounds, fit_labels}};
/// let view = Bounds {
///     min: Point { x: 0.0, y: 0.0 },
///     max: Point { x: 10.0, y: 5.0 },
/// };
/// assert_eq!(fit_labels(view, &[view, view]), [0]);
/// ```
pub fn fit_labels(viewport: Bounds, measured: &[Bounds]) -> Vec<usize> {
    let mut kept = Vec::new();
    if !viewport.valid() {
        return kept;
    }
    let mut labels = measured.iter().enumerate();
    let ends = labels.next().into_iter().chain(labels.next_back());
    for (index, &label) in ends.chain(labels) {
        if label.valid()
            && viewport.contains(label)
            && !kept.iter().any(|&i| label.overlaps(measured[i]))
        {
            kept.push(index);
        }
    }
    kept.sort_unstable();
    kept
}
