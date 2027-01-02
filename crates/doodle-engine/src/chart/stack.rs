//! Prepare runs of readings from zero or from separate totals for each sign.

use super::{Sample, Series};

/// A value ready to draw between its base and top.
///
/// ```
/// use doodle_engine::chart::{PreparedPoint, Series, prepare};
/// let row = prepare(&[Series::new("Rain", &[2.0])]);
/// let expected = PreparedPoint { index: 0, x: 0.0, base: 0.0, top: 2.0 };
/// assert_eq!(row[0].runs().flatten().next(), Some(&expected));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreparedPoint {
    /// Index in the original series, counting gaps.
    pub index: usize,
    /// Horizontal position in data units.
    pub x: f64,
    /// Sum on this side of zero before adding the reading.
    pub base: f64,
    /// Sum after adding the reading. Negative readings end below the base.
    pub top: f64,
}

/// One series split into runs of points at gaps.
///
/// ```
/// use doodle_engine::chart::{Series, prepare};
/// let rows = prepare(&[Series::new("Rain", &[f64::NAN])]);
/// assert_eq!(rows.len(), 1);
/// assert_eq!(rows[0].runs().count(), 0);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedSeries {
    pub(super) index: usize,
    pub(super) points: Vec<PreparedPoint>,
    pub(super) ends: Vec<usize>,
}

impl PreparedSeries {
    /// Returns the position of the series in the input slice.
    ///
    /// ```
    /// use doodle_engine::chart::{Series, stack};
    /// let rows = stack(&[Series::new("A", &[]), Series::new("B", &[3.0])]);
    /// assert_eq!(rows[1].index(), 1);
    /// ```
    pub fn index(&self) -> usize {
        self.index
    }

    /// Visits the nonempty runs in source order. Draw each run separately.
    ///
    /// ```
    /// use doodle_engine::chart::{Series, prepare};
    /// let rows = prepare(&[Series::new("A", &[1.0, f64::NAN, 2.0, 3.0])]);
    /// assert_eq!(rows[0].runs().map(|run| run.len()).collect::<Vec<_>>(), [1, 2]);
    /// ```
    pub fn runs(&self) -> impl Iterator<Item = &[PreparedPoint]> {
        self.ends.iter().scan(0, |start, &end| {
            let run = &self.points[*start..end];
            *start = end;
            Some(run)
        })
    }

    fn build(
        index: usize,
        samples: &[Sample],
        mut heights: impl FnMut(usize, Sample) -> Option<(f64, f64)>,
    ) -> Self {
        let mut result = Self {
            index,
            points: Vec::with_capacity(samples.len()),
            ends: Vec::new(),
        };
        for (index, &sample) in samples.iter().enumerate() {
            if let Some((base, top)) = heights(index, sample) {
                result.points.push(PreparedPoint {
                    index,
                    x: sample.x,
                    base,
                    top,
                });
            } else {
                result.end_run();
            }
        }
        result.end_run();
        result
    }

    fn end_run(&mut self) {
        if self.points.len() > self.ends.last().copied().unwrap_or(0) {
            self.ends.push(self.points.len());
        }
    }
}

/// Starts every reading at zero. Each input series gives one result, even when empty.
///
/// ```
/// # fn main() -> Result<(), &'static str> {
/// use doodle_engine::chart::{Series, prepare};
/// let rows = prepare(&[Series::new("A", &[3.0]), Series::new("B", &[2.0])]);
/// let point = rows[1].runs().flatten().next().ok_or("missing reading")?;
/// assert_eq!(point.base, 0.0);
/// # Ok(())
/// # }
/// ```
pub fn prepare(series: &[Series]) -> Vec<PreparedSeries> {
    series
        .iter()
        .enumerate()
        .map(|(index, row)| {
            PreparedSeries::build(index, row.samples(), |_, sample| Some((0.0, sample.y?)))
        })
        .collect()
}

/// Stacks positive and negative readings separately at each x.
/// Repeated x values pair in source order. Gaps take their turn but add nothing.
/// Each input series gives one result, even when empty.
///
/// A zero takes the side of the last nonzero reading before it in its series,
/// in source order. Leading zeros take the side of the first nonzero reading.
/// If every reading is zero, the series uses the positive side.
///
/// If a sum overflows, that reading leaves a gap and the sum stays unchanged.
/// [`Series::samples`] still contains the original reading.
///
/// ```
/// # fn main() -> Result<(), &'static str> {
/// use doodle_engine::chart::{Series, stack};
/// let rows = stack(&[Series::new("A", &[3.0]), Series::new("B", &[2.0])]);
/// let point = rows[1].runs().flatten().next().ok_or("missing reading")?;
/// assert_eq!((point.base, point.top), (3.0, 5.0));
/// # Ok(())
/// # }
/// ```
pub fn stack(series: &[Series]) -> Vec<PreparedSeries> {
    if shares_x(series) {
        stack_by_index(series)
    } else {
        stack_by_x(series)
    }
}

fn stack_by_index(series: &[Series]) -> Vec<PreparedSeries> {
    let mut totals = Vec::new();
    series
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let samples = row.samples();
            let sides = stack_sides(samples);
            totals.resize_with(totals.len().max(samples.len()), Total::default);
            PreparedSeries::build(index, samples, |i, sample| {
                totals[i].add(sample.y?, sides[i])
            })
        })
        .collect()
}

fn stack_by_x(series: &[Series]) -> Vec<PreparedSeries> {
    let mut order = Vec::new();
    let mut heights = Vec::with_capacity(series.len());
    let mut sides = Vec::with_capacity(series.len());
    for (row, samples) in series.iter().map(Series::samples).enumerate() {
        sides.push(stack_sides(samples));
        heights.push(vec![None; samples.len()]);
        for (i, sample) in samples.iter().enumerate() {
            if sample.x.is_finite() {
                order.push((sample.x, row, i));
            }
        }
    }

    // Equal x must keep source order. total_cmp would put -0.0 before 0.0.
    order.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("finite x"));
    let mut totals = Vec::new();
    for at_x in order.chunk_by(|a, b| a.0 == b.0) {
        totals.clear();
        for in_row in at_x.chunk_by(|a, b| a.1 == b.1) {
            totals.resize_with(totals.len().max(in_row.len()), Total::default);
            for (turn, &(_, row, i)) in in_row.iter().enumerate() {
                if let Some(y) = series[row].samples()[i].y {
                    heights[row][i] = totals[turn].add(y, sides[row][i]);
                }
            }
        }
    }

    series
        .iter()
        .zip(heights)
        .enumerate()
        .map(|(index, (row, heights))| {
            PreparedSeries::build(index, row.samples(), |i, _| heights[i])
        })
        .collect()
}

fn shares_x(series: &[Series]) -> bool {
    let longest = series
        .iter()
        .map(Series::samples)
        .max_by_key(|samples| samples.len())
        .unwrap_or_default();
    series
        .iter()
        .all(|row| row.samples().iter().zip(longest).all(|(a, b)| a.x == b.x))
}

#[derive(Clone, Copy)]
enum Side {
    Positive,
    Negative,
}

fn stack_sides(samples: &[Sample]) -> Vec<Side> {
    let mut sides = Vec::with_capacity(samples.len());
    let mut last = None;
    for sample in samples {
        if let Some(y) = sample.y.filter(|&y| y != 0.0) {
            let side = if y.is_sign_negative() {
                Side::Negative
            } else {
                Side::Positive
            };
            if last.replace(side).is_none() {
                sides.fill(side);
            }
        }
        sides.push(last.unwrap_or(Side::Positive));
    }
    sides
}

#[derive(Default)]
struct Total {
    positive: f64,
    negative: f64,
}

impl Total {
    fn add(&mut self, y: f64, side: Side) -> Option<(f64, f64)> {
        let sum = match side {
            Side::Positive => &mut self.positive,
            Side::Negative => &mut self.negative,
        };
        let base = *sum;
        let top = base + y;
        if !top.is_finite() {
            return None;
        }
        *sum = top;
        Some((base, top))
    }
}

#[cfg(test)]
mod tests {
    use super::{Sample, Series, shares_x};

    #[test]
    fn shared_x_requires_each_row_to_match_the_start_of_the_longest() {
        let row = |xs: &[f64]| {
            let samples: Vec<_> = xs.iter().map(|&x| Sample { x, y: Some(1.0) }).collect();
            Series::numbers("", &samples)
        };
        for (a, b, expected) in [
            (&[1.0, 2.0][..], &[1.0, 2.0][..], true),
            (&[2.0, 1.0, 2.0], &[2.0, 1.0, 2.0], true),
            (&[1.0], &[1.0, 2.0], true),
            (&[], &[1.0], true),
            (&[1.0, f64::INFINITY], &[1.0, f64::INFINITY], true),
            (&[0.0], &[-0.0], true),
            (&[1.0, 3.0], &[1.0, 2.0], false),
            (&[2.0], &[1.0, 2.0], false),
            (&[f64::NAN], &[f64::NAN], false),
        ] {
            for (first, second) in [(a, b), (b, a)] {
                let rows = [row(first), row(second)];
                assert_eq!(shares_x(&rows), expected, "{first:?} and {second:?}");
            }
        }
        assert!(shares_x(&[]));
        assert!(!shares_x(&[row(&[f64::NAN])]));
        let divergent = [row(&[1.0]), row(&[1.0, 2.0]), row(&[1.0, 3.0])];
        assert!(!shares_x(&divergent));
    }
}
