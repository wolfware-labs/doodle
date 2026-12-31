//! Choose a decimal grid and format its labels.

use super::Scale;

const MAX_TICKS: usize = 256;
const MAX_EXACT_INDEX: i64 = 1 << 53;

#[derive(Clone, Copy)]
struct Step {
    multiple: i64,
    exponent: i32,
}

impl Step {
    fn at(self, index: i64) -> f64 {
        let numerator = index * self.multiple;
        if numerator.abs() <= MAX_EXACT_INDEX {
            // Powers of ten through 10^22 are exact in f64, so division rounds only once.
            // The largest power of ten that fits in i128 is 10^38.
            match self.exponent {
                -22..=0 => return numerator as f64 / 10_u128.pow((-self.exponent) as u32) as f64,
                1..=38 => {
                    if let Some(product) =
                        i128::from(numerator).checked_mul(10_i128.pow(self.exponent as u32))
                    {
                        return product as f64;
                    }
                }
                _ => {}
            }
        }
        format!("{numerator}e{}", self.exponent)
            .parse()
            .expect("an integer coefficient and exponent form a decimal number")
    }

    fn grid(self, low: f64, high: f64, output: &mut [f64; MAX_TICKS]) -> usize {
        // A subnormal step has too few digits for division. Scale both bounds and
        // the step by 1e308 to estimate the indices.
        let (factor, step) = if self.exponent <= -308 {
            let scaled = Self {
                exponent: self.exponent + 308,
                ..self
            };
            (1e308, scaled.at(1))
        } else {
            (1.0, self.at(1))
        };
        if !step.is_finite() {
            return 0;
        }
        let first = (low * factor / step).ceil();
        let last = (high * factor / step).floor();
        if first.abs().max(last.abs()) > MAX_EXACT_INDEX as f64 {
            return 0;
        }
        let mut count = 0;
        for index in (first as i64 - 1)..=(last as i64 + 1) {
            let value = self.at(index);
            if !(low..=high).contains(&value) || (count > 0 && value <= output[count - 1]) {
                continue;
            }
            if count == MAX_TICKS {
                return 0;
            }
            output[count] = value;
            count += 1;
        }
        count
    }
}

/// Tick values and the precision shared by their labels.
///
/// ```
/// # fn main() -> Result<(), &'static str> {
/// use doodle_engine::scale::{Scale, Ticks};
/// let ticks: Ticks = Scale::new(1.0, 0.0).ok_or("invalid scale")?.ticks(3);
/// assert_eq!(ticks.values(), &[1.0, 0.5, 0.0]);
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug)]
pub struct Ticks {
    values: Vec<f64>,
    decimals: usize,
}

impl Ticks {
    fn bounds(mut values: Vec<f64>) -> Self {
        for value in &mut values {
            if *value == 0.0 {
                *value = 0.0;
            }
        }
        let decimals = values
            .iter()
            .map(|x| {
                x.to_string()
                    .split_once('.')
                    .map_or(0, |(_, digits)| digits.len())
            })
            .max()
            .expect("a scale has at least one bound");
        Self { values, decimals }
    }

    /// Returns tick values in the direction of the scale.
    ///
    /// ```
    /// # fn main() -> Result<(), &'static str> {
    /// use doodle_engine::scale::Scale;
    /// assert_eq!(Scale::new(2.0, 2.0).ok_or("invalid scale")?.ticks(5).values(), &[2.0]);
    /// # Ok(())
    /// # }
    /// ```
    pub fn values(&self) -> &[f64] {
        &self.values
    }

    /// Returns the number of fractional digits in each label.
    ///
    /// ```
    /// # fn main() -> Result<(), &'static str> {
    /// use doodle_engine::scale::Scale;
    /// assert_eq!(Scale::new(0.0, 0.2).ok_or("invalid scale")?.ticks(3).decimals(), 1);
    /// # Ok(())
    /// # }
    /// ```
    pub fn decimals(&self) -> usize {
        self.decimals
    }

    /// Formats a tick without digit grouping. With no decimal places, the
    /// label is the shortest whole number that reads back to the tick.
    /// Returns `None` for an index outside the list.
    ///
    /// ```
    /// # fn main() -> Result<(), &'static str> {
    /// use doodle_engine::scale::Scale;
    /// let ticks = Scale::new(0.0, 1.0).ok_or("invalid scale")?.ticks(3);
    /// assert_eq!(ticks.label(2).as_deref(), Some("1.0"));
    /// assert_eq!(ticks.label(3), None);
    /// # Ok(())
    /// # }
    /// ```
    pub fn label(&self, index: usize) -> Option<String> {
        let value = self.values.get(index)?;
        if self.decimals == 0 {
            return Some(value.to_string());
        }
        Some(format!("{:.*}", self.decimals, value))
    }
}

impl Scale {
    /// Chooses a round step near the requested tick count, limited to 2 through 256.
    /// An empty scale has one tick. If no grid fits, the two bounds serve as ticks.
    ///
    /// ```
    /// # fn main() -> Result<(), &'static str> {
    /// use doodle_engine::scale::Scale;
    /// let scale = Scale::new(0.0, 0.3).ok_or("invalid scale")?;
    /// assert_eq!(scale.ticks(4).values(), &[0.0, 0.1, 0.2, 0.3]);
    /// # Ok(())
    /// # }
    /// ```
    pub fn ticks(self, wanted: usize) -> Ticks {
        let low = self.start.min(self.end);
        let high = self.start.max(self.end);
        if low == high {
            return Ticks::bounds(vec![low]);
        }
        let wanted = wanted.clamp(2, MAX_TICKS);
        let span = high - low;
        let log_span = if span.is_finite() {
            span.log10()
        } else {
            (high * 0.5 - low * 0.5).log10() + std::f64::consts::LOG10_2
        };
        let decade = (log_span - ((wanted - 1) as f64).log10()).floor() as i32;
        let mut candidate = [0.0; MAX_TICKS];
        let mut best = Ticks {
            values: Vec::new(),
            decimals: 0,
        };
        'steps: for exponent in ((decade - 1).max(-324)..=(decade + 1).min(308)).rev() {
            for multiple in [5, 2, 1] {
                let step = Step { multiple, exponent };
                let count = step.grid(low, high, &mut candidate);
                if count >= 2
                    && (best.values.is_empty()
                        || count.abs_diff(wanted) < best.values.len().abs_diff(wanted))
                {
                    best.values.clear();
                    best.values.extend_from_slice(&candidate[..count]);
                    best.decimals = (-exponent).max(0) as usize;
                }
                // Finer steps only add ticks, so none can come closer.
                if count >= wanted {
                    break 'steps;
                }
            }
        }
        if best.values.is_empty() {
            return Ticks::bounds(vec![self.start, self.end]);
        }
        if self.start > self.end {
            best.values.reverse();
        }
        best
    }
}
