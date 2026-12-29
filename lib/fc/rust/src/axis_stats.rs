//! Streaming mean and RMS of one sensor axis.
#![forbid(unsafe_code)]

/// Accumulator. The caller owns the storage; the fields are private.
#[repr(C)]
#[derive(Debug, Default)]
pub struct AxisStats {
    offset: i32,
    sum: i64,
    sum_sq: u64,
    count: u32,
    overflow: bool,
}

/// Mean and population standard deviation, rounded to nearest.
#[repr(C)]
#[derive(Debug, PartialEq, Eq)]
pub struct Summary {
    pub count: u32,
    pub mean: i32,
    pub rms: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StatsError {
    NoSamples,
    Overflow,
}

impl AxisStats {
    pub fn add(&mut self, sample: i32) {
        if self.overflow {
            return;
        }
        if self.count == 0 {
            self.offset = sample;
        }
        // `None` means some accumulator overflowed; nothing is half-updated.
        match self.accumulate(sample) {
            Some((sum, sum_sq, count)) => {
                self.sum = sum;
                self.sum_sq = sum_sq;
                self.count = count;
            }
            None => self.overflow = true,
        }
    }

    fn accumulate(&self, sample: i32) -> Option<(i64, u64, u32)> {
        let d = i64::from(sample) - i64::from(self.offset);
        let m = d.unsigned_abs(); // at most 2^32 - 1, so m * m fits in u64
        Some((
            self.sum.checked_add(d)?,
            self.sum_sq.checked_add(m * m)?,
            self.count.checked_add(1)?,
        ))
    }

    pub fn summary(&self) -> Result<Summary, StatsError> {
        if self.overflow {
            return Err(StatsError::Overflow);
        }
        if self.count == 0 {
            return Err(StatsError::NoSamples);
        }

        let n = f64::from(self.count);
        let mean = self.sum as f64 / n;
        // Rounding can push a near-zero variance slightly negative.
        let var = (self.sum_sq as f64 / n - mean * mean).max(0.0);

        Ok(Summary {
            count: self.count,
            mean: libm::round(f64::from(self.offset) + mean) as i32,
            rms: libm::round(libm::sqrt(var)) as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary_of(samples: &[i32]) -> Result<Summary, StatsError> {
        let mut s = AxisStats::default();
        samples.iter().for_each(|&x| s.add(x));
        s.summary()
    }

    #[test]
    fn empty_is_an_error() {
        assert_eq!(summary_of(&[]), Err(StatsError::NoSamples));
    }

    #[test]
    fn mean_and_rms() {
        let got = summary_of(&[90, 110, 90, 110]);
        assert_eq!(got, Ok(Summary { count: 4, mean: 100, rms: 10 }));
    }

    #[test]
    fn overflow_is_sticky() {
        let mut s = AxisStats { sum_sq: u64::MAX, count: 1, ..Default::default() };
        s.add(1);
        s.add(0);
        assert_eq!(s.summary(), Err(StatsError::Overflow));
    }
}
