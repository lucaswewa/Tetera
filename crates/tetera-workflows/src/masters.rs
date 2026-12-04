//! What a calibration gives a recipe (P1.19a, P3.02b), shared by batches and workflows:
//!
//! - **Which input takes the frame:** the one named, or else the one input that is neither
//!   `dark` nor `flat`.
//! - **The calibration set:** the one a dataset names, or the one in use now.
//! - **The masters for one frame:** the master dark that matches its mode, binning, gain and
//!   exposure, and the master flat. The flat is measured in the binned live view, so a
//!   full-size frame gets it spread out: each site takes the flat of the same colour in the
//!   binned block that covers it.
//! - **The colour:** each `tetera.colour` node takes the set's white balance and matrix, when
//!   the set has them.

use crate::batch::{COLOUR_NODE, DARK, FLAT};
use std::collections::BTreeMap;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{Error, Result};
use tetera_imaging::{Mosaic, MosaicLayout};
use tetera_pipeline::{Recipe, Value};
use tetera_store::DatasetSpec;
use tetera_store::calibration::{CalibrationSet, Calibrations, Masters};

/// How a recipe's inputs are given.
#[derive(Debug, Clone)]
pub(crate) struct Given {
    /// The input that takes the frames.
    pub(crate) frames: String,
    /// Whether it takes the master dark, and the flat.
    pub(crate) dark: bool,
    pub(crate) flat: bool,
}

impl Given {
    /// How `recipe`'s inputs are given, `frames` naming the frames' if asked. `who` gives them,
    /// as an error says it: "a batch", say.
    pub(crate) fn of(recipe: &Recipe, frames: Option<&str>, who: &str) -> Result<Self> {
        let names: Vec<&str> = recipe.inputs.keys().map(String::as_str).collect();
        let frames = match frames {
            Some(f) if names.contains(&f) => f.to_string(),
            Some(f) => {
                return Err(Error::invalid_argument(format!(
                    "recipe `{}` has no input `{f}` for the frames",
                    recipe.name
                )));
            }
            None => {
                let others: Vec<&str> = names
                    .iter()
                    .copied()
                    .filter(|n| *n != DARK && *n != FLAT)
                    .collect();
                match others.as_slice() {
                    [one] => (*one).to_string(),
                    _ => {
                        return Err(Error::invalid_argument(format!(
                            "recipe `{}` takes {} inputs besides `dark` and `flat`: say which takes the frames",
                            recipe.name,
                            others.len()
                        )));
                    }
                }
            }
        };
        let given = Self {
            dark: frames != DARK && names.contains(&DARK),
            flat: frames != FLAT && names.contains(&FLAT),
            frames,
        };
        for name in names {
            if name != given.frames && name != DARK && name != FLAT {
                return Err(Error::invalid_argument(format!(
                    "recipe `{}` takes input `{name}`, which {who} can't give: it gives the frames, `dark` and `flat`",
                    recipe.name
                )));
            }
        }
        Ok(given)
    }

    /// Whether it takes a master.
    pub(crate) fn masters(&self) -> bool {
        self.dark || self.flat
    }

    /// As the provenance says it.
    pub(crate) fn describe(&self) -> serde_json::Value {
        let mut given = serde_json::Map::new();
        given.insert(self.frames.clone(), "frames".into());
        if self.dark {
            given.insert(DARK.into(), "calibration.dark".into());
        }
        if self.flat {
            given.insert(FLAT.into(), "calibration.flat".into());
        }
        serde_json::Value::Object(given)
    }
}

/// The calibration set that dataset `id`, of `spec`, names, read if it names one; refused if
/// the recipe takes masters that it has none of. A dataset names it in the instrument as it
/// was: `instrument.instrument.calibration`, its objective and version.
pub(crate) fn named_set(
    calibrations: Option<&Calibrations>,
    spec: &DatasetSpec,
    given: &Given,
    id: &str,
) -> Result<Option<CalibrationSet>> {
    if calibrations.is_none() && given.masters() && names_one(spec) {
        return Err(Error::invalid_argument(
            "a recipe that takes masters needs the calibration sets",
        ));
    }
    let set = named(calibrations, spec)?;
    has_masters(set.as_ref(), given, &format!("dataset {id}'s calibration"))?;
    Ok(set)
}

/// The calibration set that a dataset of `spec` names, if it names one, and the sets are given.
pub(crate) fn named(
    calibrations: Option<&Calibrations>,
    spec: &DatasetSpec,
) -> Result<Option<CalibrationSet>> {
    let named = &spec.instrument["instrument"]["calibration"];
    match (
        calibrations,
        named["objective"].as_str(),
        named["version"].as_u64(),
    ) {
        (Some(c), Some(objective), Some(version)) => Ok(Some(c.set(objective, version as u32)?)),
        _ => Ok(None),
    }
}

/// Whether a dataset of `spec` names a calibration set.
fn names_one(spec: &DatasetSpec) -> bool {
    let named = &spec.instrument["instrument"]["calibration"];
    named["objective"].is_string() && named["version"].is_u64()
}

/// Refused if the recipe takes a master that `set`, which `whose` says, has none of.
pub(crate) fn has_masters(set: Option<&CalibrationSet>, given: &Given, whose: &str) -> Result<()> {
    let missing = |what: &str| {
        Error::invalid_argument(format!("the recipe takes `{what}`, and {whose} has none"))
    };
    match set {
        None if given.dark => Err(missing(DARK)),
        None if given.flat => Err(missing(FLAT)),
        Some(s) if given.dark && s.darks.is_empty() => Err(missing(DARK)),
        Some(s) if given.flat && s.flat.is_none() => Err(missing(FLAT)),
        _ => Ok(()),
    }
}

/// Gives each of `recipe`'s colour nodes `set`'s white balance and matrix, if it has them.
pub(crate) fn colour_from(recipe: &mut Recipe, set: Option<&CalibrationSet>) {
    let Some(colour) = set.and_then(|s| s.colour.as_ref()) else {
        return;
    };
    for node in recipe.nodes.iter_mut().filter(|n| n.node == COLOUR_NODE) {
        if !node.params.is_object() {
            node.params = serde_json::json!({});
        }
        node.params["white_balance"] = serde_json::json!(colour.white_balance);
        node.params["matrix"] = serde_json::json!(colour.ccm);
    }
}

/// The masters the recipe takes for a frame of `meta` and `layout`, put in `inputs`.
pub(crate) fn given(
    inputs: &mut BTreeMap<String, Value>,
    masters: &Masters,
    given: &Given,
    meta: &FrameMeta,
    layout: &MosaicLayout,
) -> Result<()> {
    if given.dark {
        let dark = masters.darks.select(meta, layout)?;
        inputs.insert(DARK.into(), Value::Raw(dark.mosaic.clone()));
    }
    if given.flat {
        let flat = masters.flat.as_ref().expect("checked to be the set's");
        inputs.insert(FLAT.into(), Value::Raw(spread(flat, layout)?));
    }
    Ok(())
}

/// `flat`, for frames of `layout`. A flat binned `k` × `k` against them is spread out: each
/// site takes the flat of the same colour in the binned block that covers it. A flat's sites
/// count only against the mean of their own colour, so its level doesn't change. A flat of
/// any other size is given as it is, and the recipe refuses it.
fn spread(flat: &Mosaic, layout: &MosaicLayout) -> Result<Mosaic> {
    let from = flat.layout();
    let k = layout.width / from.width.max(1);
    let fits = k >= 2
        && from.pattern == layout.pattern
        && (from.width * k, from.height * k) == (layout.width, layout.height);
    if !fits {
        return Ok(flat.clone());
    }
    // A full-size site at (x, y) is in Bayer block (x / 2, y / 2), and so in binned block
    // (x / 2k, y / 2k); its colour is at (x % 2, y % 2) in each.
    let at = |v: u32| 2 * (v / (2 * k)) + v % 2;
    let sites = flat.sites();
    let spread = (0..layout.height)
        .flat_map(|y| (0..layout.width).map(move |x| (x, y)))
        .map(|(x, y)| sites[(at(y) * from.width + at(x)) as usize])
        .collect();
    let layout = MosaicLayout {
        significant_bits: from.significant_bits,
        ..*layout
    };
    Mosaic::new(layout, spread)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tetera_core::frame::format::BayerPattern;

    fn rggb(width: u32, height: u32) -> MosaicLayout {
        MosaicLayout {
            width,
            height,
            pattern: BayerPattern::Rggb,
            significant_bits: 12,
        }
    }

    /// A flat measured in the live view, in 8 bits.
    fn live(width: u32, height: u32) -> MosaicLayout {
        MosaicLayout {
            significant_bits: 8,
            ..rggb(width, height)
        }
    }

    #[test]
    fn a_binned_flat_is_spread_over_a_full_frame_each_site_from_its_own_colour() {
        // Binned 2 × 2: one Bayer block of 4 × 4 sites, 10 to 13 by colour, then 20 to 23.
        let flat = Mosaic::new(live(4, 2), vec![10, 11, 20, 21, 12, 13, 22, 23]).unwrap();
        let full = spread(&flat, &rggb(8, 4)).unwrap();
        // The frame's size, and the flat's own bits.
        assert_eq!(
            (full.layout().width, full.layout().significant_bits),
            (8, 8)
        );
        let rows: Vec<&[u16]> = full.sites().chunks(8).collect();
        assert_eq!(rows[0], [10, 11, 10, 11, 20, 21, 20, 21]);
        assert_eq!(rows[1], [12, 13, 12, 13, 22, 23, 22, 23]);
        assert_eq!(rows[2], rows[0]);
        assert_eq!(rows[3], rows[1]);
        // Binned 3 × 3: each block covers 6 × 6 sites.
        let flat = Mosaic::new(rggb(2, 2), vec![1, 2, 3, 4]).unwrap();
        let full = spread(&flat, &rggb(6, 6)).unwrap();
        assert!(
            full.sites()
                .chunks(6)
                .step_by(2)
                .all(|r| r == [1, 2, 1, 2, 1, 2])
        );
        // A flat of the frame's own size, or of a size that doesn't divide it, is as it was.
        let same = spread(&flat, &rggb(2, 2)).unwrap();
        assert_eq!(same.sites(), flat.sites());
        let odd = spread(&flat, &rggb(6, 4)).unwrap();
        assert_eq!(odd.layout().width, 2);
    }
}
