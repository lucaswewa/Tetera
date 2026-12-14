//! Round numbers along a chart's axis (P4.10d′): steps of 1, 2 or 5 of a power of ten, as the
//! app's own charts have them (`web/src/ui/ticks.ts`).

/// Round numbers along an axis, and their step.
#[derive(Debug, Clone, PartialEq)]
pub struct Ticks {
    /// The numbers, from the least.
    pub values: Vec<f64>,
    /// Their step.
    pub step: f64,
}

/// Round numbers from `from` to `to`, at most `most` steps apart: `from` alone if there is no
/// span between them.
pub fn ticks(from: f64, to: f64, most: usize) -> Ticks {
    let rough = (to - from) / most.max(1) as f64;
    if !(rough > 0.0 && rough.is_finite()) {
        return Ticks {
            values: vec![from],
            step: 0.0,
        };
    }
    let step = step(rough);
    // A hair's room, as a tenth's multiples aren't exact.
    let first = (from / step - 1e-9).ceil() as i64;
    let last = (to / step + 1e-9).floor() as i64;
    let values = (first..=last).map(|k| round(k as f64 * step)).collect();
    Ticks { values, step }
}

/// The round step at least `rough`: 1, 2 or 5 of a power of ten.
pub fn step(rough: f64) -> f64 {
    let ten = 10f64.powf(rough.log10().floor());
    [1.0, 2.0, 5.0]
        .into_iter()
        .map(|n| n * ten)
        .find(|&s| s >= rough * (1.0 - 1e-12))
        .unwrap_or(10.0 * ten)
}

/// `value` to twelve figures, so that a step's multiple reads as written.
fn round(value: f64) -> f64 {
    if value == 0.0 {
        return 0.0;
    }
    let places = 11 - value.abs().log10().floor() as i32;
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

/// `value` written to as many places as `step` needs: none for a whole step.
pub fn label(value: f64, step: f64) -> String {
    let places = if step > 0.0 && step < 1.0 {
        (-step.log10().floor()) as usize
    } else {
        0
    };
    let text = format!("{value:.places$}");
    // No negative zero.
    match text
        .trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.')
    {
        true => text.trim_start_matches('-').to_owned(),
        false => text,
    }
}

#[cfg(test)]
mod tests;
