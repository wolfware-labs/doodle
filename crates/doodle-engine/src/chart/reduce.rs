//! Keep the edges of each run as it crosses the plot.

use crate::scale::{Outside, Scale};

use super::{PreparedPoint, PreparedSeries};

#[derive(PartialEq)]
enum Place {
    Below,
    Column(usize),
    Above,
}

impl PreparedSeries {
    /// Keeps the ends and the lowest and highest base and top each time
    /// a run visits a plot column. Ties keep the first point. Points stay
    /// in source order and gaps still separate the runs.
    ///
    /// Zero columns counts as one. Each side outside the scale forms a
    /// separate group so lines crossing the plot keep both ends. A line
    /// that keeps changing columns can retain every point.
    ///
    /// ```
    /// # fn main() -> Result<(), &'static str> {
    /// use doodle_engine::chart::{Series, prepare};
    /// use doodle_engine::scale::Scale;
    /// let rows = prepare(&[Series::new("Speed", &[2.0, 2.0, 9.0, 2.0])]);
    /// let x = Scale::new(0.0, 3.0).ok_or("invalid scale")?;
    /// let reduced = rows[0].reduce(x, 1);
    /// let indices: Vec<_> = reduced.runs().flatten().map(|p| p.index).collect();
    /// assert_eq!(indices, [0, 2, 3]);
    /// # Ok(())
    /// # }
    /// ```
    pub fn reduce(&self, x: Scale, columns: usize) -> PreparedSeries {
        let columns = columns.max(1);
        let start = x.value(0.0).expect("finite start");
        let end = x.value(1.0).expect("finite end");
        let place = |reading: f64| {
            if reading < start.min(end) {
                Place::Below
            } else if reading > start.max(end) {
                Place::Above
            } else {
                let fraction = x
                    .position(reading, Outside::Clamp)
                    .expect("reading within scale");
                let column = (fraction * columns as f64) as usize;
                Place::Column(column.min(columns - 1))
            }
        };

        let mut points = Vec::new();
        let mut ends = Vec::with_capacity(self.ends.len());
        for run in self.runs() {
            let mut first = 0;
            let mut current = place(run[0].x);
            for (i, point) in run.iter().enumerate().skip(1) {
                let next = place(point.x);
                if next != current {
                    keep_edges(&run[first..i], &mut points);
                    first = i;
                    current = next;
                }
            }
            keep_edges(&run[first..], &mut points);
            ends.push(points.len());
        }
        PreparedSeries {
            index: self.index,
            points,
            ends,
        }
    }
}

fn keep_edges(stay: &[PreparedPoint], output: &mut Vec<PreparedPoint>) {
    if stay.len() <= 2 {
        output.extend_from_slice(stay);
        return;
    }

    let (mut low_base, mut high_base) = (0, 0);
    let (mut low_top, mut high_top) = (0, 0);
    for (i, p) in stay.iter().enumerate().skip(1) {
        if p.base < stay[low_base].base {
            low_base = i;
        }
        if p.base > stay[high_base].base {
            high_base = i;
        }
        if p.top < stay[low_top].top {
            low_top = i;
        }
        if p.top > stay[high_top].top {
            high_top = i;
        }
    }

    let mut keep = [0, low_base, high_base, low_top, high_top, stay.len() - 1];
    keep.sort_unstable();
    for (i, &index) in keep.iter().enumerate() {
        if i == 0 || keep[i - 1] != index {
            output.push(stay[index]);
        }
    }
}
