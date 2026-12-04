//! Batches (P1.19a, plan §6.11): a recipe run over a dataset's frames, a compute job's work,
//! its results kept beside the dataset with their provenance. The same recipe and inputs
//! reuse the results there.
//!
//! - **What the recipe is given.** Its input named by the request's `frames`, or else its one
//!   input that is neither `dark` nor `flat`, takes each frame: a raw mosaic, or a grey or
//!   colour image, of the dataset's format. `dark` takes the master dark of the calibration
//!   set the dataset names that matches the frame's mode, binning, gain and exposure; `flat` the
//!   set's master flat. Unless the request keeps the recipe's colour, each `tetera.colour`
//!   node takes the set's white balance and matrix, when it has them.
//! - **How it runs.** In tiles of the request's size when every step reaches a bounded way,
//!   whole frames otherwise; on the GPU when the backends have one. Frames run in order, so a
//!   stateful node carries its state from one to the next.
//! - **What it keeps.** Each output that is an image or a frame becomes a result: a dataset in
//!   the source's `results/`, its frames those of the source, its pixel scaled with its size.
//!   Scalars and tables go, each frame's, in the results' metadata. Artifacts that its nodes
//!   make (P2.07a′) are kept with the first result, by output, each with its frame. A cancel or
//!   an error leaves none.
//! - **Its provenance** is the recipe as it ran, every node's version given and its colour
//!   filled in, on the dataset and its calibration set's version. Its key finds a run's
//!   results; when every output is there, they are reused.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;
use tetera_compute::Compute;
use tetera_core::frame::format::BayerPattern;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{Error, PixelFormat, Result};
use tetera_imaging::{Image, Mosaic, MosaicLayout};
use tetera_pipeline::provenance::{self, Provenance};
use tetera_pipeline::{Context, Plan, PortType, Recipe, Registry, SampleType, Value};
use tetera_store::calibration::{CalibrationSet, Calibrations, Masters};
use tetera_store::{DatasetInfo, DatasetSpec, DatasetWriter, Derivation, Samples, Store};

/// The colour node's id in the registry, whose white balance and matrix a calibration gives.
pub const COLOUR_NODE: &str = "tetera.colour";
/// The recipe input a frame's master dark goes to.
pub const DARK: &str = "dark";
/// The recipe input the master flat goes to.
pub const FLAT: &str = "flat";
/// A result's kind, as the index has it.
pub const KIND: &str = "result";

/// What a batch runs with.
#[derive(Clone, Copy)]
pub struct BatchRig<'a> {
    /// The datasets, and where the results go.
    pub store: &'a Store,
    /// The calibration sets, for a recipe that takes the masters or the colour.
    pub calibrations: Option<&'a Calibrations>,
    /// The nodes.
    pub registry: &'a Registry,
    /// The backends.
    pub compute: &'a Compute,
}

/// Where a recipe's colour nodes take their white balance and matrix from.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ColourFrom {
    /// The dataset's calibration set, when it has them; else the recipe.
    #[default]
    Calibration,
    /// The recipe, as it is.
    Recipe,
}

/// A batch: a recipe, over a dataset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BatchRequest {
    /// The dataset's id.
    pub dataset: String,
    /// The recipe.
    pub recipe: Recipe,
    /// The recipe's input that takes the frames; its one input other than `dark` and `flat`
    /// when left out.
    #[serde(default)]
    pub frames: Option<String>,
    /// The tiles' size, columns and rows: whole frames when left out, or when the recipe
    /// can't run in tiles.
    #[serde(default)]
    pub tile: Option<[u32; 2]>,
    /// Where the colour nodes' white balance and matrix come from.
    #[serde(default)]
    pub colour: ColourFrom,
}

/// One of a batch's results: a recipe output's dataset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct BatchOutput {
    /// The recipe's output.
    pub output: String,
    /// Its dataset.
    pub dataset: DatasetInfo,
}

/// What a batch gave.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct BatchResult {
    /// Its results, by output.
    pub results: Vec<BatchOutput>,
    /// Whether they were there already, from a run of the same recipe and inputs.
    pub reused: bool,
    /// Their provenance: when reused, the run's that made them.
    pub provenance: Provenance,
    /// The frames it ran on.
    pub frames: u64,
    /// The time it took, s.
    pub seconds: f64,
}

/// What a batch of `plan` over frames of `width` × `height` asks of the GPU's budget, bytes,
/// as a compute job: the plan's bytes a pixel over a tile and its halo, or over a whole frame
/// when it runs whole, and half again for the kernels' own scratch.
pub fn vram(plan: &Plan, width: u32, height: u32, tile: Option<[u32; 2]>) -> u64 {
    let (w, h) = match (tile, plan.reach()) {
        (Some([tw, th]), Ok(reach)) => {
            // The halo, as a tiled run rounds it: up to even, to keep the Bayer pattern.
            let halo = reach.next_multiple_of(2);
            ((tw + 2 * halo).min(width), (th + 2 * halo).min(height))
        }
        _ => (width, height),
    };
    u64::from(w) * u64::from(h) * plan.bytes_per_pixel() * 3 / 2
}

/// What a batch makes sure of before it runs: its provenance, what it asks of the GPU's
/// budget, bytes, and its frames.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Checked {
    /// The provenance its results will have.
    pub provenance: Provenance,
    /// What it asks of the job service's budget, [`vram`]'s.
    pub vram: u64,
    /// The frames it runs on.
    pub frames: u64,
}

/// `request` checked with `rig`, nothing run: refused as [`batch`] would refuse it, so a job
/// is refused before it is queued, and what it would ask of the GPU's budget.
pub fn check(rig: &BatchRig<'_>, request: &BatchRequest) -> Result<Checked> {
    let p = prepare(rig, request)?;
    Ok(Checked {
        vram: vram(&p.plan, p.spec.width, p.spec.height, p.tiles),
        frames: p.reader.frames(),
        provenance: p.provenance,
    })
}

/// A batch made ready: everything it refuses checked, its plan made and its provenance worked
/// out.
struct Prepared {
    source: DatasetInfo,
    reader: tetera_store::DatasetReader,
    spec: DatasetSpec,
    plan: Plan,
    given: Given,
    set: Option<CalibrationSet>,
    kept: BTreeSet<String>,
    tiles: Option<[u32; 2]>,
    provenance: Provenance,
}

fn prepare(rig: &BatchRig<'_>, request: &BatchRequest) -> Result<Prepared> {
    let source = rig.store.dataset(&request.dataset)?;
    if source.source.is_some() {
        return Err(Error::invalid_argument(format!(
            "dataset {} is a result: run the recipe on its source, {}",
            source.id,
            source.source.as_deref().unwrap_or_default()
        )));
    }
    let reader = rig.store.read(&source.id)?;
    let spec = reader.metadata().spec.clone();
    let mut recipe = provenance::as_run(&request.recipe, rig.registry)?;
    let given = Given::of(&recipe, request.frames.as_deref())?;
    let set = calibration_set(rig, &spec, &given, &source.id)?;
    if request.colour == ColourFrom::Calibration
        && let Some(colour) = set.as_ref().and_then(|s| s.colour.as_ref())
    {
        for node in recipe.nodes.iter_mut().filter(|n| n.node == COLOUR_NODE) {
            if !node.params.is_object() {
                node.params = serde_json::json!({});
            }
            node.params["white_balance"] = serde_json::json!(colour.white_balance);
            node.params["matrix"] = serde_json::json!(colour.ccm);
        }
    }
    let plan = Plan::new(&recipe, rig.registry)?;
    let kept = kept_outputs(&plan, &recipe.name)?;
    check_frames_input(&plan, &given.frames, &spec)?;
    if let Some([w, h]) = request.tile
        && (w == 0 || h == 0)
    {
        return Err(Error::invalid_argument(format!("tiles of {w} × {h}")));
    }
    let tiles = request.tile.filter(|_| plan.reach().is_ok());
    let inputs = serde_json::json!({
        "dataset": source.id,
        "calibration": set.as_ref().map(|s| serde_json::json!({
            "objective": s.objective,
            "version": s.version,
        })),
        "given": given.describe(),
    });
    let gpu = Context {
        compute: rig.compute,
    }
    .gpu();
    let backend = if gpu { "cuda" } else { "cpu" };
    let provenance = Provenance::new(recipe, inputs, backend, tiles);
    Ok(Prepared {
        source,
        reader,
        spec,
        plan,
        given,
        set,
        kept,
        tiles,
        provenance,
    })
}

/// Runs `request` with `rig`. `step(done, message)` is called as it goes, `done` from 0 to 1:
/// an error from it cancels the batch, which leaves no result.
pub fn batch(
    rig: &BatchRig<'_>,
    request: &BatchRequest,
    step: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<BatchResult> {
    let began = Instant::now();
    let Prepared {
        source,
        reader,
        spec,
        mut plan,
        given,
        set,
        kept,
        tiles,
        provenance,
    } = prepare(rig, request)?;
    let context = Context {
        compute: rig.compute,
    };
    if let Some(reused) = reuse(rig.store, &source.id, &provenance.key, &kept)? {
        return Ok(BatchResult {
            frames: reader.frames(),
            seconds: began.elapsed().as_secs_f64(),
            ..reused
        });
    }
    let masters = match (&set, rig.calibrations) {
        (Some(s), Some(c)) if given.dark || given.flat => Some(c.masters(s)?),
        _ => None,
    };
    let derivation = |output: &str| Derivation {
        source: source.id.clone(),
        key: provenance.key.clone(),
        output: output.to_string(),
        provenance: serde_json::to_value(&provenance).expect("a provenance is JSON"),
    };
    let n = reader.frames();
    let mut writers: BTreeMap<String, DatasetWriter> = BTreeMap::new();
    let mut values = Vec::with_capacity(n as usize);
    for t in 0..n {
        step(t as f64 / n as f64, &format!("frame {} of {n}", t + 1))?;
        let meta = reader
            .metadata()
            .frames
            .get(t as usize)
            .cloned()
            .unwrap_or_default();
        let frame = frame_value(reader.read(t)?, &spec)?;
        let mut inputs = BTreeMap::new();
        if let Some(m) = &masters {
            given_masters(&mut inputs, m, &given, &meta, &spec)
                .map_err(|e| e.context(format!("frame {t}")))?;
        }
        inputs.insert(given.frames.clone(), frame);
        let outputs = match tiles {
            Some([w, h]) => plan.run_tiled(&context, inputs, (w, h)),
            None => plan.run(&context, inputs),
        }
        .map_err(|e| e.context(format!("frame {t} of dataset {}", source.id)))?;
        let mut numbers = serde_json::Map::new();
        for (output, value) in outputs {
            match value {
                Value::Scalar(x) => {
                    numbers.insert(output, serde_json::json!(x));
                }
                Value::Table(table) => {
                    numbers.insert(output, serde_json::json!(table));
                }
                value => {
                    let (shape, samples) = samples_of(value, &output)?;
                    let w = match writers.entry(output) {
                        std::collections::btree_map::Entry::Occupied(w) => w.into_mut(),
                        std::collections::btree_map::Entry::Vacant(place) => {
                            let output = place.key();
                            let result = result_spec(&spec, &provenance.recipe.name, output, shape);
                            let w =
                                rig.store
                                    .create_result(&source.id, result, derivation(output))?;
                            place.insert(w)
                        }
                    };
                    w.append_samples(samples, meta.clone())?;
                }
            }
        }
        values.push(serde_json::Value::Object(numbers));
        for mut made in plan.take_artifacts() {
            let (_, first) = writers
                .first_key_value()
                .ok_or_else(|| Error::internal("a batch without a result"))?;
            made.new.frame = Some(t);
            let key = Some(provenance.key.clone());
            rig.store
                .keep_artifact(first.id(), made, key)
                .map_err(|e| e.context(format!("frame {t} of dataset {}", source.id)))?;
        }
    }
    step(1.0, "keeping the results")?;
    let numbers = values
        .iter()
        .any(|v| v.as_object().is_some_and(|m| !m.is_empty()));
    let mut results = Vec::with_capacity(writers.len());
    for (output, mut w) in writers {
        if numbers {
            w.set_values(values.clone());
        }
        results.push(BatchOutput {
            output,
            dataset: w.finish()?,
        });
    }
    Ok(BatchResult {
        results,
        reused: false,
        provenance,
        frames: n,
        seconds: began.elapsed().as_secs_f64(),
    })
}

/// How the recipe's inputs are given.
#[derive(Debug)]
struct Given {
    /// The input that takes the frames.
    frames: String,
    /// Whether it takes the master dark, and the flat.
    dark: bool,
    flat: bool,
}

impl Given {
    /// How `recipe`'s inputs are given, `frames` naming the frames' if the request did.
    fn of(recipe: &Recipe, frames: Option<&str>) -> Result<Self> {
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
                    "recipe `{}` takes input `{name}`, which a batch can't give: it gives the frames, `dark` and `flat`",
                    recipe.name
                )));
            }
        }
        Ok(given)
    }

    /// As the provenance says it.
    fn describe(&self) -> serde_json::Value {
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

/// The calibration set dataset `id`, of `spec`, names, read if it names one; refused if the
/// recipe takes masters the dataset has none of. A capture's or a scan's dataset names it in
/// the instrument as it was: `instrument.instrument.calibration`, its objective and version.
fn calibration_set(
    rig: &BatchRig<'_>,
    spec: &DatasetSpec,
    given: &Given,
    id: &str,
) -> Result<Option<CalibrationSet>> {
    let named = &spec.instrument["instrument"]["calibration"];
    let set = match (named["objective"].as_str(), named["version"].as_u64()) {
        (Some(objective), Some(version)) => match rig.calibrations {
            Some(c) => Some(c.set(objective, version as u32)?),
            None if given.dark || given.flat => {
                return Err(Error::invalid_argument(
                    "a batch that takes masters needs the calibration sets",
                ));
            }
            None => None,
        },
        _ => None,
    };
    let missing = |what: &str| {
        Error::invalid_argument(format!(
            "the recipe takes `{what}`, and dataset {id}'s calibration has none"
        ))
    };
    match &set {
        None if given.dark => return Err(missing(DARK)),
        None if given.flat => return Err(missing(FLAT)),
        Some(s) if given.dark && s.darks.is_empty() => return Err(missing(DARK)),
        Some(s) if given.flat && s.flat.is_none() => return Err(missing(FLAT)),
        _ => {}
    }
    Ok(set)
}

/// The recipe's outputs a batch keeps as results: images and frames, by name. Refused if it
/// gives none, or one a dataset can't hold.
fn kept_outputs(plan: &Plan, recipe: &str) -> Result<BTreeSet<String>> {
    let mut kept = BTreeSet::new();
    for (name, ty) in plan.outputs() {
        match ty {
            PortType::Raw => {
                kept.insert(name.to_string());
            }
            PortType::Image { channels, sample } => {
                if sample == &Some(SampleType::F32) || channels.is_some_and(|c| c != 1 && c != 3) {
                    return Err(Error::invalid_argument(format!(
                        "recipe `{recipe}`'s output `{name}` is {ty}: a result holds grey or RGB images of 8 or 16 bits"
                    )));
                }
                kept.insert(name.to_string());
            }
            PortType::Scalar | PortType::Table => {}
            PortType::Encoded { .. } => {
                return Err(Error::invalid_argument(format!(
                    "recipe `{recipe}`'s output `{name}` is {ty}: a batch keeps images, frames, scalars and tables"
                )));
            }
        }
    }
    if kept.is_empty() {
        return Err(Error::invalid_argument(format!(
            "recipe `{recipe}` gives no image or frame for a result"
        )));
    }
    Ok(kept)
}

/// The type a dataset of `spec`'s frames are given as.
pub fn frame_type(spec: &DatasetSpec) -> PortType {
    let sample = if spec.format.bytes_per_sample() == 1 {
        SampleType::U8
    } else {
        SampleType::U16
    };
    match spec.format {
        PixelFormat::Bayer8 { .. } | PixelFormat::Bayer16 { .. } => PortType::Raw,
        format => PortType::image(format.samples_per_pixel() as u8, sample),
    }
}

/// Whether the recipe's frames input takes what the dataset holds.
fn check_frames_input(plan: &Plan, frames: &str, spec: &DatasetSpec) -> Result<()> {
    let want = frame_type(spec);
    let (_, ty) = plan
        .inputs()
        .find(|(n, _)| *n == frames)
        .expect("checked to be the recipe's");
    if *ty != want {
        return Err(Error::invalid_argument(format!(
            "recipe `{}` takes {ty} as input `{frames}`; the dataset's frames are {want}",
            plan.name()
        )));
    }
    Ok(())
}

/// A frame's `samples`, of a dataset of `spec`, as the recipe takes them.
pub(crate) fn frame_value(samples: Samples, spec: &DatasetSpec) -> Result<Value> {
    let (w, h) = (spec.width, spec.height);
    let channels = spec.format.samples_per_pixel() as u8;
    Ok(match (spec.format, samples) {
        (
            PixelFormat::Bayer16 {
                pattern,
                significant_bits,
            },
            Samples::U16(s),
        ) => Value::Raw(Mosaic::new(layout(w, h, pattern, significant_bits), s)?),
        (PixelFormat::Bayer8 { pattern }, Samples::U8(s)) => Value::Raw(Mosaic::new(
            layout(w, h, pattern, 8),
            s.into_iter().map(u16::from).collect(),
        )?),
        (_, Samples::U8(s)) => Value::U8(Image::new(w, h, channels, s)?),
        (_, Samples::U16(s)) => Value::U16(Image::new(w, h, channels, s)?),
    })
}

fn layout(width: u32, height: u32, pattern: BayerPattern, significant_bits: u8) -> MosaicLayout {
    MosaicLayout {
        width,
        height,
        pattern,
        significant_bits,
    }
}

/// The masters the recipe takes for a frame of `meta`, put in `inputs`.
fn given_masters(
    inputs: &mut BTreeMap<String, Value>,
    masters: &Masters,
    given: &Given,
    meta: &FrameMeta,
    spec: &DatasetSpec,
) -> Result<()> {
    if given.dark {
        let (pattern, bits) = match spec.format {
            PixelFormat::Bayer16 {
                pattern,
                significant_bits,
            } => (pattern, significant_bits),
            PixelFormat::Bayer8 { pattern } => (pattern, 8),
            other => {
                return Err(Error::invalid_argument(format!(
                    "a master dark for {other:?} frames: darks are raw"
                )));
            }
        };
        let dark = masters
            .darks
            .select(meta, &layout(spec.width, spec.height, pattern, bits))?;
        inputs.insert(DARK.into(), Value::Raw(dark.mosaic.clone()));
    }
    if given.flat {
        let flat = masters.flat.clone().expect("checked to be the set's");
        inputs.insert(FLAT.into(), Value::Raw(flat));
    }
    Ok(())
}

/// An output's `value` as a dataset's samples, and the frames' shape they make.
fn samples_of(value: Value, output: &str) -> Result<(Shape, Samples)> {
    let colour = |c: u8, grey: PixelFormat, rgb: PixelFormat| match c {
        1 => Ok(grey),
        3 => Ok(rgb),
        c => Err(Error::invalid_argument(format!(
            "output `{output}` is an image of {c} channels: a result holds grey or RGB"
        ))),
    };
    let shape = |format, width, height| Shape {
        format,
        width,
        height,
    };
    Ok(match value {
        Value::Raw(m) => {
            let l = *m.layout();
            let format = PixelFormat::bayer16(l.pattern, l.significant_bits)?;
            (
                shape(format, l.width, l.height),
                Samples::U16(m.sites().to_vec()),
            )
        }
        Value::U8(i) => (
            shape(
                colour(i.channels(), PixelFormat::Mono8, PixelFormat::Rgb8)?,
                i.width(),
                i.height(),
            ),
            Samples::U8(i.into_data()),
        ),
        Value::U16(i) => (
            shape(
                colour(i.channels(), PixelFormat::Mono16, PixelFormat::Rgb16)?,
                i.width(),
                i.height(),
            ),
            Samples::U16(i.into_data()),
        ),
        other => {
            return Err(Error::invalid_argument(format!(
                "output `{output}` gave {}: a result holds images and frames of 8 or 16 bits",
                other.port_type()
            )));
        }
    })
}

/// An output's frames, as a result holds them: their format and size.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shape {
    format: PixelFormat,
    width: u32,
    height: u32,
}

/// A result's spec, holding `output` of `recipe` run on a dataset of `source`, in frames of
/// `shape`: the source's frames' times or planes, its pixel scaled with its width, the
/// instrument as it was.
fn result_spec(source: &DatasetSpec, recipe: &str, output: &str, shape: Shape) -> DatasetSpec {
    DatasetSpec {
        name: format!("{recipe}: {output}"),
        kind: KIND.into(),
        format: shape.format,
        width: shape.width,
        height: shape.height,
        frames: source.frames,
        pixel_size_um: source.pixel_size_um * f64::from(source.width) / f64::from(shape.width),
        interval_s: source.interval_s,
        z_step_um: source.z_step_um,
        instrument: source.instrument.clone(),
    }
}

/// The results of the run of `key` on `source`, if each of `kept` is there; a partial set,
/// left by a run stopped as it finished, removed.
fn reuse(
    store: &Store,
    source: &str,
    key: &str,
    kept: &BTreeSet<String>,
) -> Result<Option<BatchResult>> {
    let found = store.find_results(source, key)?;
    if found.is_empty() {
        return Ok(None);
    }
    let outputs: BTreeSet<String> = found.iter().map(|(o, _)| o.clone()).collect();
    if &outputs != kept {
        for (_, d) in &found {
            store.delete(&d.id)?;
        }
        return Ok(None);
    }
    let derived = store
        .read(&found[0].1.id)?
        .metadata()
        .derived
        .clone()
        .ok_or_else(|| {
            Error::internal(format!(
                "result {} says nothing of its making",
                found[0].1.id
            ))
        })?;
    let provenance: Provenance = serde_json::from_value(derived.provenance)
        .map_err(|e| Error::internal(format!("result {}'s provenance: {e}", found[0].1.id)))?;
    Ok(Some(BatchResult {
        results: found
            .into_iter()
            .map(|(output, dataset)| BatchOutput { output, dataset })
            .collect(),
        reused: true,
        provenance,
        frames: 0,
        seconds: 0.0,
    }))
}

#[cfg(test)]
mod tests;
