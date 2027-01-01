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
/// use doodle_engine::chart::{Series, prepare};
/// let rows = prepare(&[Series::new("A", &[3.0]), Series::new("B", &[2.0])]);
/// assert_eq!(rows[1].runs().next().unwrap()[0].base, 0.0);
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

/// Stacks positive and negative readings separately at each x. Zero uses the positive sum.
/// Repeated x values pair in source order. Gaps take their turn but add nothing.
/// Each input series gives one result, even when empty.
///
/// If a sum overflows, that reading leaves a gap and the sum stays unchanged.
/// [`Series::samples`] still contains the original reading.
///
/// Prefer series that share x values. Each row visits all accumulated totals.
/// With disjoint x values, the work grows quadratically in the number of rows.
/// Rows out of order also require a stable sort of their indices.
///
/// ```
/// use doodle_engine::chart::{Series, stack};
/// let rows = stack(&[Series::new("A", &[3.0]), Series::new("B", &[2.0])]);
/// let point = rows[1].runs().next().unwrap()[0];
/// assert_eq!((point.base, point.top), (3.0, 5.0));
/// ```
pub fn stack(series: &[Series]) -> Vec<PreparedSeries> {
    let mut totals: Vec<Total> = Vec::new();
    let mut rows = Vec::with_capacity(series.len());
    for (index, row) in series.iter().enumerate() {
        let samples = row.samples();
        let mut merged = Vec::with_capacity(totals.len() + samples.len());
        let mut previous = totals.into_iter().peekable();
        let mut visit = |sample: Sample| {
            let x = sample.x;
            if !x.is_finite() {
                return None;
            }
            while let Some(lower) = previous.next_if(|t| t.x < x) {
                merged.push(lower);
            }
            let mut total = previous.next_if(|t| t.x == x).unwrap_or(Total {
                x,
                positive: 0.0,
                negative: 0.0,
            });
            let heights = sample.y.and_then(|y| total.add(y));
            merged.push(total);
            heights
        };
        let prepared = if row.0.ascending {
            PreparedSeries::build(index, samples, |_, s| visit(s))
        } else {
            let mut order: Vec<_> = (0..samples.len())
                .filter(|&i| samples[i].x.is_finite())
                .collect();
            order.sort_by(|&a, &b| samples[a].x.partial_cmp(&samples[b].x).expect("finite x"));
            let mut heights = vec![None; samples.len()];
            for i in order {
                heights[i] = visit(samples[i]);
            }
            PreparedSeries::build(index, samples, |i, _| heights[i])
        };
        rows.push(prepared);
        merged.extend(previous);
        totals = merged;
    }
    rows
}

struct Total {
    x: f64,
    positive: f64,
    negative: f64,
}

impl Total {
    fn add(&mut self, y: f64) -> Option<(f64, f64)> {
        let sum = if y < 0.0 {
            &mut self.negative
        } else {
            &mut self.positive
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
