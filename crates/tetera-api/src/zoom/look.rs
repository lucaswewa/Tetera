//! The look a tile is shown through (P3.03a): black, white and gamma, as the live view's
//! display transform has them (`tetera_imaging::display`). At or below black a sample is 0, at
//! or above white 255; between, `t^(1/γ)`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tetera_core::{Error, Result};
use tetera_store::artifact::kinds::SampleType;

/// A look, as a tile's query gives it: each left out takes its default for the samples.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LookQuery {
    /// The value shown as black.
    pub black: Option<f64>,
    /// The value shown as white.
    pub white: Option<f64>,
    /// The tone curve's γ, above 0: 1 is linear.
    pub gamma: Option<f64>,
}

/// A look: from samples of any type to 8 bits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    black: f64,
    white: f64,
    gamma: f64,
}

impl Look {
    /// `query` over the defaults for `sample`: black at 0; white at 255 for 8 bits, 65,535 for
    /// 16, and 1 for floats; γ 1. Refused unless each is a finite number, white is above
    /// black, and γ is above 0.
    pub fn new(query: LookQuery, sample: SampleType) -> Result<Self> {
        let most = match sample {
            SampleType::U8 => 255.0,
            SampleType::U16 => 65_535.0,
            SampleType::F32 => 1.0,
        };
        let look = Self {
            black: query.black.unwrap_or(0.0),
            white: query.white.unwrap_or(most),
            gamma: query.gamma.unwrap_or(1.0),
        };
        let finite = [look.black, look.white, look.gamma]
            .iter()
            .all(|v| v.is_finite());
        if !finite {
            return Err(Error::invalid_argument(format!(
                "a look's black, white and gamma are numbers, not {}, {} and {}",
                look.black, look.white, look.gamma
            )));
        }
        if look.white <= look.black {
            return Err(Error::invalid_argument(format!(
                "a look's white, {}, must be above its black, {}",
                look.white, look.black
            )));
        }
        if look.gamma <= 0.0 {
            return Err(Error::invalid_argument(format!(
                "a look's gamma must be above 0, not {}",
                look.gamma
            )));
        }
        Ok(look)
    }

    /// What tells it from another look: its black, white and γ, bit for bit.
    pub fn key(&self) -> [u64; 3] {
        [self.black, self.white, self.gamma].map(f64::to_bits)
    }

    /// `value` shown: 0 to 255. Not a number is black.
    pub fn show(&self, value: f64) -> u8 {
        let t = ((value - self.black) / (self.white - self.black)).clamp(0.0, 1.0);
        if t.is_nan() {
            return 0;
        }
        let t = if self.gamma == 1.0 {
            t
        } else {
            t.powf(1.0 / self.gamma)
        };
        (t * 255.0).round() as u8
    }

    /// Every 8-bit value shown.
    pub fn table_u8(&self) -> Vec<u8> {
        (0..=u8::MAX).map(|v| self.show(f64::from(v))).collect()
    }

    /// Every 16-bit value shown.
    pub fn table_u16(&self) -> Vec<u8> {
        (0..=u16::MAX).map(|v| self.show(f64::from(v))).collect()
    }
}
