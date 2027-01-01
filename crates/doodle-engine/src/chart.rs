//! Chart samples in source order, including gaps.
//!
//! ```
//! use doodle_engine::chart::Series;
//! let wind = Series::new("Wind", &[1.0, f64::NAN, 2.0]);
//! assert_eq!(wind.nearest(1.5), Some(2));
//! ```

use std::sync::Arc;

mod reduce;
mod stack;

pub use stack::{PreparedPoint, PreparedSeries, prepare, stack};

/// One reading or a gap at a given x.
///
/// ```
/// use doodle_engine::chart::Sample;
/// let gap = Sample { x: 8.0, y: None };
/// assert!(gap.y.is_none());
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Horizontal position in data units.
    pub x: f64,
    /// Vertical reading. A gap has no reading.
    pub y: Option<f64>,
}

/// A named sequence of samples. Clones share the name and samples.
///
/// ```
/// use doodle_engine::chart::Series;
/// let rain = Series::new("Rain", &[0.0, 3.0]);
/// assert_eq!(rain.samples().len(), 2);
/// ```
#[derive(Clone, Debug)]
pub struct Series(Arc<SeriesData>);

#[derive(Debug)]
struct SeriesData {
    name: String,
    samples: Vec<Sample>,
    ascending: bool,
}

impl Series {
    /// Copies readings with their zero-based indices as x. Nonfinite readings become gaps.
    ///
    /// ```
    /// use doodle_engine::chart::Series;
    /// let speed = Series::new("Speed", &[f64::NAN, 0.0]);
    /// assert_eq!(speed.samples()[1].x, 1.0);
    /// assert_eq!(speed.samples()[1].y, Some(0.0));
    /// ```
    pub fn new(name: impl Into<String>, values: &[f64]) -> Self {
        let samples = values
            .iter()
            .enumerate()
            .map(|(index, &y)| Sample {
                x: index as f64,
                y: y.is_finite().then_some(y),
            })
            .collect();
        Self(Arc::new(SeriesData {
            name: name.into(),
            samples,
            ascending: true,
        }))
    }

    /// Copies samples in order. A nonfinite x or y leaves a gap at the original x.
    ///
    /// ```
    /// use doodle_engine::chart::{Sample, Series};
    /// let sample = Sample { x: 0.5, y: Some(f64::INFINITY) };
    /// let speed = Series::numbers("Speed", &[sample]);
    /// assert_eq!(speed.samples()[0].y, None);
    /// ```
    pub fn numbers(name: impl Into<String>, samples: &[Sample]) -> Self {
        let mut previous = f64::NEG_INFINITY;
        let mut ascending = true;
        let samples = samples
            .iter()
            .map(|&Sample { x, y }| {
                ascending &= previous <= x;
                previous = x;
                Sample {
                    x,
                    y: y.filter(|y| x.is_finite() && y.is_finite()),
                }
            })
            .collect();
        Self(Arc::new(SeriesData {
            name: name.into(),
            samples,
            ascending,
        }))
    }

    /// Returns the name supplied by the caller, which can be empty.
    ///
    /// ```
    /// use doodle_engine::chart::Series;
    /// assert_eq!(Series::new("Wind", &[]).name(), "Wind");
    /// ```
    pub fn name(&self) -> &str {
        &self.0.name
    }

    /// Returns all samples, including gaps, in input order.
    ///
    /// ```
    /// use doodle_engine::chart::Series;
    /// let wind = Series::new("Wind", &[0.0, f64::NAN]);
    /// assert_eq!(wind.samples()[1].y, None);
    /// ```
    pub fn samples(&self) -> &[Sample] {
        &self.0.samples
    }

    /// Finds the original index of the nearest reading to x. Ties favor the
    /// lower x, then the earliest index. A nonfinite target or a series with
    /// no readings gives `None`.
    ///
    /// For nondecreasing x, a binary search locates the target, then walks
    /// past gaps. A long gap can span the whole series. Other orders and
    /// series with a NaN x require a full scan.
    ///
    /// ```
    /// use doodle_engine::chart::Series;
    /// let wind = Series::new("Wind", &[3.0, f64::NAN, 0.0]);
    /// assert_eq!(wind.nearest(1.0), Some(0));
    /// ```
    pub fn nearest(&self, x: f64) -> Option<usize> {
        if !x.is_finite() {
            return None;
        }
        let samples = self.samples();
        let (left, right) = if self.0.ascending {
            ordered_neighbors(samples, x)
        } else {
            scan_neighbors(samples, x)
        };
        match (left, right) {
            (Some(a), Some(b)) => {
                let low = samples[a].x;
                let high = samples[b].x;
                let before = x - low;
                let after = high - x;
                let closer = before < after
                    || (before == after
                        && subtraction_error(x, low, before) <= subtraction_error(high, x, after));
                Some(if closer { a } else { b })
            }
            _ => left.or(right),
        }
    }
}

fn subtraction_error(a: f64, b: f64, difference: f64) -> f64 {
    if a.abs() >= b.abs() {
        (a - difference) - b
    } else {
        a - (difference + b)
    }
}

fn ordered_neighbors(samples: &[Sample], x: f64) -> (Option<usize>, Option<usize>) {
    let split = samples.partition_point(|s| s.x < x);
    let present = |s: &Sample| s.y.is_some();
    let right = samples[split..].iter().position(present).map(|i| split + i);
    let left = samples[..split].iter().rposition(present).and_then(|last| {
        let first = samples[..last].partition_point(|s| s.x < samples[last].x);
        samples[first..=last]
            .iter()
            .position(present)
            .map(|i| first + i)
    });
    (left, right)
}

fn scan_neighbors(samples: &[Sample], x: f64) -> (Option<usize>, Option<usize>) {
    let mut left = None;
    let mut right = None;
    for (i, sample) in samples.iter().enumerate() {
        if sample.y.is_none() {
            continue;
        }
        if sample.x < x {
            if left.is_none_or(|j: usize| sample.x > samples[j].x) {
                left = Some(i);
            }
        } else if right.is_none_or(|j: usize| sample.x < samples[j].x) {
            right = Some(i);
        }
    }
    (left, right)
}
