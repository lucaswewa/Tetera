//! The workflow `volume.make` (P3.07b): a z-stack, or one tile's, made into a volume kept with
//! its dataset, its voxel the stack's pixel across and its step deep.
//!
//! The stack's planes are read from the lowest, a plane at a time through the recipe, cropped,
//! made absorbance if asked, and given to the volume as each is read: the host writes each to
//! the store as it comes (ADR-0033), so the run holds a plane.

use crate::absorbance::Densities;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Instant;
use tetera_ext_sdk::artifact::{Contents, NewArtifact, Pixels, SampleType};
use tetera_ext_sdk::instrument::DatasetAbout;
use tetera_ext_sdk::stack::{Stack, stack};
use tetera_ext_sdk::{Input, Instrument, Stop, Workflow, WorkflowDescriptor};

/// The most planes a volume is made of.
pub const MOST_PLANES: usize = 1_000;

/// How far a stack's step may be from the mean of its steps, as a fraction of it: a volume's
/// planes are evenly apart.
pub const EVEN: f64 = 0.05;

/// How near a plane's z must be to the crop's box to be in it, µm: the stage's own rounding.
pub const NEAR_UM: f64 = 1e-6;

/// Which stack, and how.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Params {
    /// The z-stack's dataset ID.
    pub dataset: String,
    /// The tile, by name, such as `r1c2`, if the dataset is a tiled z-stack: its frames are
    /// those named for it.
    #[serde(default)]
    pub tile: Option<String>,
    /// What each voxel holds: `colour`, by default, or `absorbance`.
    #[serde(default)]
    pub values: Values,
    /// The box to keep, µm; the whole stack if not given.
    #[serde(default)]
    pub crop: Option<Crop>,
    /// The recipe each plane is read through: one that gives 8-bit colour.
    #[serde(default = "raw_to_colour")]
    pub recipe: String,
}

fn raw_to_colour() -> String {
    "raw-to-colour".into()
}

/// What each voxel holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Values {
    /// The plane's colour through the recipe: 3 channels of 8 bits.
    #[default]
    Colour,
    /// Its optical density, the mean of its channels': 1 channel of 32-bit floats, from 0 for
    /// glass to 3.
    Absorbance,
}

/// A box, µm: x and y from the frame's left and top edges, z from the stack's lowest plane.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Crop {
    /// Its corner: x, y and z.
    pub at_um: [f64; 3],
    /// Its width, height and depth, each above 0.
    pub size_um: [f64; 3],
}

/// What of a stack a volume holds: its pixels across and down, from the first to past the
/// last, and its planes, from the first to past the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut {
    /// The pixels across.
    pub x: [u32; 2],
    /// The pixels down.
    pub y: [u32; 2],
    /// The planes, from the lowest.
    pub planes: [usize; 2],
}

impl Cut {
    /// Its width, height and depth, voxels.
    pub fn size(&self) -> [u32; 3] {
        [
            self.x[1] - self.x[0],
            self.y[1] - self.y[0],
            (self.planes[1] - self.planes[0]) as u32,
        ]
    }
}

/// What `crop` keeps of a stack of frames `size` pixels, each `pixel_um` across, its planes at
/// `z_um` from the lowest: all of it if there is no crop. Pixels the box touches are kept,
/// rounded out; planes within it. Refused if it keeps nothing.
pub fn cut(
    crop: Option<&Crop>,
    [width, height]: [u32; 2],
    pixel_um: f64,
    z_um: &[f64],
) -> Result<Cut, String> {
    let Some(crop) = crop else {
        return Ok(Cut {
            x: [0, width],
            y: [0, height],
            planes: [0, z_um.len()],
        });
    };
    let [x, y, z] = crop.at_um;
    let [w, h, d] = crop.size_um;
    // From the pixel holding the box's first edge to the one holding its last.
    let pixels = |at: f64, size: f64, most: u32| {
        let from = (at / pixel_um).floor().clamp(0.0, f64::from(most)) as u32;
        let to = ((at + size) / pixel_um).ceil().clamp(0.0, f64::from(most)) as u32;
        [from, to]
    };
    let lowest = z_um.first().copied().unwrap_or_default();
    let within = |plane: &f64| {
        let above = plane - lowest;
        above >= z - NEAR_UM && above <= z + d + NEAR_UM
    };
    let first = z_um.iter().position(within).unwrap_or(z_um.len());
    let past = z_um.iter().rposition(within).map_or(first, |last| last + 1);
    let cut = Cut {
        x: pixels(x, w, width),
        y: pixels(y, h, height),
        planes: [first, past],
    };
    if cut.size().contains(&0) {
        return Err(format!(
            "a crop of {w} × {h} × {d} µm at ({x}, {y}, {z}) µm keeps nothing of a stack of {width} × {height} pixels, {pixel_um} µm across, and {} planes over {} µm",
            z_um.len(),
            z_um.last().copied().unwrap_or_default() - lowest
        ));
    }
    Ok(cut)
}

/// The step from one of a stack's planes to the next, µm, their z `z_um` from the lowest: the
/// mean of the steps, each of which must be within [`EVEN`] of it.
pub fn step(z_um: &[f64]) -> Result<f64, String> {
    let (Some(first), Some(last)) = (z_um.first(), z_um.last()) else {
        return Err("a stack of no planes".into());
    };
    if z_um.len() < 2 {
        return Err("a stack of one plane has no step".into());
    }
    let mean = (last - first) / (z_um.len() - 1) as f64;
    if let Some(w) = z_um
        .windows(2)
        .find(|w| ((w[1] - w[0]) - mean).abs() > EVEN * mean)
    {
        return Err(format!(
            "planes at {} and {} µm are {:.3} µm apart, and the stack's mean step is {mean:.3}: a volume's planes are evenly apart",
            w[0],
            w[1],
            w[1] - w[0]
        ));
    }
    Ok(mean)
}

/// The workflow.
pub struct MakeVolume;

impl Workflow for MakeVolume {
    type Params = Params;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new(
            "volume.make",
            "A z-stack made into a volume, its voxel the stack's pixel across and its step deep, in colour or as absorbance.",
        )
    }

    fn check(&self, params: &Params) -> Result<(), String> {
        if params.tile.as_deref().is_some_and(|t| t.trim().is_empty()) {
            return Err("a blank tile".into());
        }
        if let Some(crop) = &params.crop {
            let numbers = crop.at_um.iter().chain(&crop.size_um);
            if !numbers.clone().all(|n| n.is_finite()) || crop.size_um.iter().any(|&s| s <= 0.0) {
                return Err(format!(
                    "a crop at {:?} µm of {:?} µm: its corner numbers, and its sides above 0",
                    crop.at_um, crop.size_um
                ));
            }
        }
        Ok(())
    }

    fn run(&self, instrument: &Instrument<'_>, params: Params) -> Result<Value, Stop> {
        let began = Instant::now();
        let about = instrument.dataset_info(&params.dataset)?;
        let stack = stack(&about, params.tile.as_deref(), 2..=MOST_PLANES)?;
        let step = step(&stack.z)?;
        let size = [about.width, about.height];
        let cut = cut(params.crop.as_ref(), size, about.pixel_size_um, &stack.z)?;
        let [width, height, planes] = cut.size();
        let (what, channels, sample) = match params.values {
            Values::Colour => ("volume", 3, SampleType::U8),
            Values::Absorbance => ("absorbance", 1, SampleType::F32),
        };
        let contents = Contents::Volume {
            width,
            height,
            planes,
            channels,
            sample,
            pixel_size_um: Some(about.pixel_size_um),
            z_step_um: Some(step),
        };
        let name = match &stack.tile {
            Some(tile) => format!("{tile}, {what}"),
            None => what.to_owned(),
        };
        let summary = format!(
            "The z-stack's {planes} planes, {:.3} µm apart, as a volume of {width} × {height} × {planes} voxels, each {} µm across: {}.",
            step,
            about.pixel_size_um,
            match params.values {
                Values::Colour => "in 8-bit sRGB",
                Values::Absorbance => "as absorbance, the optical density, from 0 for glass to 3",
            }
        );
        let new = NewArtifact::new(&name, contents)
            .summary(&summary)
            .dataset(&about.id);
        let mut volume = instrument.artifacts().begin(&new)?;
        let densities = Densities::default();
        let [from, past] = cut.planes;
        for (k, &frame) in stack.frames[from..past].iter().enumerate() {
            let rgb = cropped(
                &colour(instrument, &about, &params.recipe, frame)?,
                about.width,
                &cut,
            );
            volume = match params.values {
                Values::Colour => volume.part(k as u32, Pixels::U8(&rgb))?,
                Values::Absorbance => volume.part(k as u32, Pixels::F32(&densities.of(&rgb)))?,
            };
            let message = format!("plane {} of {planes}", k + 1);
            instrument.progress((k + 1) as f64 / f64::from(planes), &message)?;
        }
        let id = volume.finish()?;
        let Stack { tile, frames, z } = stack;
        Ok(json!({
            "volume": id,
            "values": params.values,
            "tile": tile,
            "frames": &frames[from..past],
            "z_um": &z[from..past],
            "size": cut.size(),
            "voxel_um": [about.pixel_size_um, about.pixel_size_um, step],
            "crop": { "x": cut.x, "y": cut.y, "planes": cut.planes },
            "seconds": began.elapsed().as_secs_f64(),
        }))
    }
}

/// Frame `i` of dataset `about` through `recipe`, in 8-bit colour, row by row.
fn colour(
    instrument: &Instrument<'_>,
    about: &DatasetAbout,
    recipe: &str,
    i: u64,
) -> Result<Vec<u8>, Stop> {
    let frame = instrument.read_frame_through(&about.id, i, recipe)?;
    let Input::U8(image) = frame.image()? else {
        return Err(format!("frame {i} through {recipe:?} isn't 8-bit").into());
    };
    let size = [image.width(), image.height()];
    if image.channels() != 3 || size != [about.width, about.height] {
        return Err(format!(
            "frame {i} through {recipe:?} is {} × {} in {} channels: {} × {} in colour was expected",
            size[0],
            size[1],
            image.channels(),
            about.width,
            about.height
        )
        .into());
    }
    let mut samples = Vec::with_capacity(size[0] as usize * size[1] as usize * 3);
    for row in image.rows() {
        samples.extend_from_slice(row);
    }
    Ok(samples)
}

/// The part of a plane in 8-bit colour, `width` pixels wide, that `cut` keeps.
pub(crate) fn cropped(rgb: &[u8], width: u32, cut: &Cut) -> Vec<u8> {
    let [x0, x1] = cut.x.map(|x| 3 * x as usize);
    let row = 3 * width as usize;
    (cut.y[0] as usize..cut.y[1] as usize)
        .flat_map(|y| &rgb[y * row + x0..y * row + x1])
        .copied()
        .collect()
}
