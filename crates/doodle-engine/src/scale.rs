//! Map readings to positions, choose ticks and fit measured labels.
//!
//! ```
//! # fn main() -> Result<(), &'static str> {
//! use doodle_engine::scale::{Outside, Scale};
//! let scale = Scale::new(0.0, 100.0).ok_or("invalid scale")?;
//! assert_eq!(scale.position(40.0, Outside::Clamp), Some(0.4));
//! # Ok(())
//! # }
//! ```

mod labels;
mod ticks;

pub use labels::{Bounds, fit_labels};
pub use ticks::Ticks;

/// How to position readings beyond the scale's ends.
///
/// ```
/// # fn main() -> Result<(), &'static str> {
/// use doodle_engine::scale::{Outside, Scale};
/// let scale = Scale::new(0.0, 10.0).ok_or("invalid scale")?;
/// assert_eq!(scale.position(20.0, Outside::Clamp), Some(1.0));
/// assert_eq!(scale.position(20.0, Outside::Extend), Some(2.0));
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outside {
    /// Stop at the nearer end, even for infinite readings.
    Clamp,
    /// Extrapolate finite readings, for example before clipping a chart line.
    Extend,
}

/// A linear scale whose first bound maps to zero and second bound maps to one.
/// Equal bounds give an empty scale with a single position at zero.
///
/// ```
/// # fn main() -> Result<(), &'static str> {
/// use doodle_engine::scale::{Outside, Scale};
/// let decreasing = Scale::new(80.0, 20.0).ok_or("invalid scale")?;
/// assert_eq!(decreasing.position(65.0, Outside::Clamp), Some(0.25));
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    start: f64,
    end: f64,
}

impl Scale {
    /// Accepts finite bounds in either order.
    ///
    /// ```
    /// use doodle_engine::scale::Scale;
    /// assert!(Scale::new(5.0, 5.0).is_some());
    /// assert!(Scale::new(5.0, f64::INFINITY).is_none());
    /// ```
    pub fn new(start: f64, end: f64) -> Option<Self> {
        (start.is_finite() && end.is_finite()).then_some(Self { start, end })
    }

    /// Maps a reading to a position. Returns `None` for NaN or a nonfinite result.
    /// An empty scale maps every accepted reading to zero.
    ///
    /// ```
    /// # fn main() -> Result<(), &'static str> {
    /// use doodle_engine::scale::{Outside, Scale};
    /// let scale = Scale::new(2.0, 6.0).ok_or("invalid scale")?;
    /// assert_eq!(scale.position(1.0, Outside::Extend), Some(-0.25));
    /// # Ok(())
    /// # }
    /// ```
    pub fn position(self, reading: f64, outside: Outside) -> Option<f64> {
        let Self { start, end } = self;
        let reading = match outside {
            Outside::Clamp => reading.clamp(start.min(end), start.max(end)),
            Outside::Extend => reading,
        };
        if !reading.is_finite() {
            return None;
        }
        if start == end {
            return Some(0.0);
        }
        let offset = reading - start;
        let span = end - start;
        let position = if offset.is_finite() && span.is_finite() {
            offset / span
        } else {
            let origin = start * 0.5;
            (reading * 0.5 - origin) / (end * 0.5 - origin)
        };
        position.is_finite().then_some(position)
    }

    /// Converts a position back to a reading, extrapolating beyond either end.
    /// Returns `None` for nonfinite inputs or results.
    ///
    /// ```
    /// # fn main() -> Result<(), &'static str> {
    /// use doodle_engine::scale::Scale;
    /// let scale = Scale::new(30.0, 10.0).ok_or("invalid scale")?;
    /// assert_eq!(scale.value(0.5), Some(20.0));
    /// # Ok(())
    /// # }
    /// ```
    pub fn value(self, position: f64) -> Option<f64> {
        if !position.is_finite() {
            return None;
        }
        let Self { start, end } = self;
        let reading = if start.is_sign_negative() != end.is_sign_negative() {
            (1.0 - position).mul_add(start, position * end)
        } else if position <= 0.5 {
            position.mul_add(end - start, start)
        } else {
            (1.0 - position).mul_add(start - end, end)
        };
        reading.is_finite().then_some(reading)
    }

    /// Clips a finite interval to the scale and returns its positions in increasing order.
    /// Touching an end without covering any of the scale gives `None`.
    ///
    /// ```
    /// # fn main() -> Result<(), &'static str> {
    /// use doodle_engine::scale::Scale;
    /// let scale = Scale::new(10.0, 0.0).ok_or("invalid scale")?;
    /// assert_eq!(scale.clip(5.0, 12.0), Some((0.0, 0.5)));
    /// # Ok(())
    /// # }
    /// ```
    pub fn clip(self, from: f64, to: f64) -> Option<(f64, f64)> {
        if !from.is_finite() || !to.is_finite() {
            return None;
        }
        let (first, last) = if self.start < self.end {
            (from.min(to), from.max(to))
        } else {
            (from.max(to), from.min(to))
        };
        let a = self.position(first, Outside::Clamp)?;
        let b = self.position(last, Outside::Clamp)?;
        (a < b).then_some((a, b))
    }
}
