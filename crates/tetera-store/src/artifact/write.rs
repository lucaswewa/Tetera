//! An artifact, written into its folder.
//!
//! - **Image, pyramid and volume:** OME-Zarr v3, with OME-NGFF 0.5's metadata. A pyramid's
//!   levels are its scales. Chunks are 512 × 512 pixels, with all of an image's channels.
//! - **A pyramid written by regions** (P3.02d): each region is written as it comes, and the
//!   smaller levels are made when it is finished.
//! - **Table:** `table.csv`.
//! - **Annotations:** `annotations.json`.
//! - **Report:** `report.md`.
//! - **Every one:** `artifact.json`, its [`ArtifactInfo`].

use super::kinds::{CHUNK, Contents, MAX_REGION_BYTES, NewArtifact, Pixels, SampleType, csv};
use super::regions::{self, Written};
use super::{ARTIFACTS, ArtifactInfo, DESCRIPTION, Maker};
use crate::dataset::{self, IMAGE, ZSTD_LEVEL, zarr};
use crate::index::FileInfo;
use crate::store::Shared;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tetera_core::{Error, Result, UtcTime};
use zarrs::array::codec::ZstdCodec;
use zarrs::array::{Array, ArrayBuilder, ArraySubset, FillValue, data_type};
use zarrs::filesystem::FilesystemStore;
use zarrs::group::GroupBuilder;

/// An artifact being written. Dropped before [`finish`](Self::finish), it leaves nothing behind.
pub struct ArtifactWriter {
    shared: Arc<Shared>,
    info: ArtifactInfo,
    contents: Contents,
    dir: PathBuf,
    arrays: Vec<Array<FilesystemStore>>,
    written: Vec<bool>,
    /// A pyramid written by regions: what is written of its largest level.
    regions: Option<Written>,
    done: bool,
}

impl std::fmt::Debug for ArtifactWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArtifactWriter")
            .field("id", &self.info.id)
            .finish_non_exhaustive()
    }
}

impl ArtifactWriter {
    /// A new one, `id`, of dataset `dataset`, whose folder is `folder`: noted in the index, and its
    /// folder made.
    pub(crate) fn new(
        shared: Arc<Shared>,
        id: String,
        dataset: &str,
        folder: &Path,
        new: NewArtifact,
        maker: Maker,
        key: Option<String>,
    ) -> Result<Self> {
        new.check()?;
        let regions = new.contents.by_regions().map(Written::new);
        let contents = new.contents.with_levels();
        let info = ArtifactInfo {
            dataset: dataset.to_owned(),
            kind: contents.kind(),
            name: new.name,
            summary: new.summary,
            frame: new.frame,
            created: UtcTime::now(),
            maker,
            key,
            about: contents.about(),
            files: Vec::new(),
            id,
        };
        // Into the index first, so a crash leaves a trace to clear.
        shared.index().add_artifact(&info)?;
        let mut writer = Self {
            dir: folder.join(ARTIFACTS).join(&info.id),
            written: vec![false; contents.parts() as usize],
            contents,
            arrays: Vec::new(),
            regions,
            done: false,
            shared,
            info,
        };
        std::fs::create_dir_all(&writer.dir)
            .map_err(|e| Error::internal(format!("{}: {e}", writer.dir.display())))?;
        let halved = writer.regions.is_some();
        writer.arrays = arrays(&writer.dir, &writer.info.name, &writer.contents, halved)?;
        Ok(writer)
    }

    /// Its id.
    pub fn id(&self) -> &str {
        &self.info.id
    }

    /// Writes part `part`'s pixels: an image's only one, a pyramid's level, a volume's plane.
    pub fn pixels(&mut self, part: u32, pixels: Pixels) -> Result<()> {
        if self.regions.is_some() {
            return Err(Error::invalid_argument(format!(
                "artifact {:?} is written by regions, not a part at a time",
                self.info.name
            )));
        }
        self.contents.check_part(part, &pixels)?;
        let ([width, height], channels, _) = self.contents.part(part)?;
        let written = &mut self.written[part as usize];
        if *written {
            return Err(Error::invalid_argument(format!(
                "part {part} of artifact {} is written already",
                self.info.id
            )));
        }
        let (array, outer) = match &self.contents {
            Contents::Volume { .. } => (&self.arrays[0], u64::from(part)..u64::from(part) + 1),
            _ => (&self.arrays[part as usize], 0..u64::from(channels)),
        };
        let at = ArraySubset::new_with_ranges(&[outer, 0..u64::from(height), 0..u64::from(width)]);
        let n = usize::from(channels);
        match pixels {
            Pixels::U8(s) => array.store_array_subset(&at, planes(s, n)),
            Pixels::U16(s) => array.store_array_subset(&at, planes(s, n)),
            Pixels::F32(s) => array.store_array_subset(&at, planes(s, n)),
        }
        .map_err(zarr)?;
        *written = true;
        Ok(())
    }

    /// What a region `size` wide and high at `at` takes: its samples' type, and how many. It is
    /// refused unless this is a pyramid written by regions, and the region is inside its largest
    /// level, of at most [`MAX_REGION_BYTES`].
    pub fn takes(&self, at: [u32; 2], size: [u32; 2]) -> Result<(SampleType, u64)> {
        let name = &self.info.name;
        let (
            Some(_),
            Contents::Pyramid {
                levels,
                channels,
                sample,
                ..
            },
        ) = (&self.regions, &self.contents)
        else {
            return Err(Error::invalid_argument(format!(
                "artifact {name:?} is given a part at a time, not by regions"
            )));
        };
        let ([x, y], [w, h], [width, height]) = (at, size, levels[0]);
        if w == 0
            || h == 0
            || u64::from(x) + u64::from(w) > u64::from(width)
            || u64::from(y) + u64::from(h) > u64::from(height)
        {
            return Err(Error::invalid_argument(format!(
                "a region of {w} × {h} at ({x}, {y}), not inside artifact {name:?}'s {width} × {height}"
            )));
        }
        let samples = u64::from(w) * u64::from(h) * u64::from(*channels);
        let bytes = samples * sample.bytes();
        if bytes > MAX_REGION_BYTES {
            return Err(Error::invalid_argument(format!(
                "a region of {bytes} bytes: at most {MAX_REGION_BYTES}"
            )));
        }
        Ok((*sample, samples))
    }

    /// Writes a region of a pyramid written by regions: `pixels`, `size` wide and high, at `at` on
    /// its largest level, row by row, its channels interleaved. It takes the place of what was
    /// written there before.
    pub fn region(&mut self, at: [u32; 2], size: [u32; 2], pixels: Pixels) -> Result<()> {
        let (sample, samples) = self.takes(at, size)?;
        if pixels.len() as u64 != samples || pixels.sample() != sample {
            return Err(Error::invalid_argument(format!(
                "a region of {} samples of type {:?}: it takes {samples} of type {sample:?}",
                pixels.len(),
                pixels.sample()
            )));
        }
        let ([x, y], [w, h]) = (at, size);
        let (x, y, w, h) = (u64::from(x), u64::from(y), u64::from(w), u64::from(h));
        let channels = samples / (w * h);
        let place = ArraySubset::new_with_ranges(&[0..channels, y..y + h, x..x + w]);
        let n = channels as usize;
        let array = &self.arrays[0];
        match pixels {
            Pixels::U8(s) => array.store_array_subset(&place, planes(s, n)),
            Pixels::U16(s) => array.store_array_subset(&place, planes(s, n)),
            Pixels::F32(s) => array.store_array_subset(&place, planes(s, n)),
        }
        .map_err(zarr)?;
        if let Some(written) = &mut self.regions {
            written.add(at, size);
        }
        Ok(())
    }

    /// Finishes it, checked: every part is written, and a report's artifacts are there. A pyramid
    /// written by regions must have had every pixel written; its smaller levels are made. It is
    /// listed from then on.
    pub fn finish(mut self) -> Result<ArtifactInfo> {
        if let (
            Some(written),
            Contents::Pyramid {
                levels,
                channels,
                sample,
                ..
            },
        ) = (&self.regions, &self.contents)
        {
            if let Some([x, y]) = written.missing() {
                return Err(Error::invalid_argument(format!(
                    "artifact {:?} has pixels never written, the first at ({x}, {y})",
                    self.info.name
                )));
            }
            regions::halve(&self.arrays, levels, *channels, *sample)?;
            self.written.fill(true);
        }
        let missing = self.written.iter().filter(|w| !**w).count();
        if missing > 0 {
            return Err(Error::invalid_argument(format!(
                "artifact {:?} lacks {missing} of its {} parts",
                self.info.name,
                self.written.len()
            )));
        }
        if let Contents::Report { shows, .. } = &self.contents {
            let there = self.shared.index().artifacts(&self.info.dataset)?;
            if let Some(id) = shows.iter().find(|id| !there.iter().any(|a| a.id == **id)) {
                return Err(Error::invalid_argument(format!(
                    "a report that shows {id:?}, which isn't an artifact of its dataset"
                )));
            }
        }
        let folder = format!("{ARTIFACTS}/{}", self.info.id);
        let file = |name: &str, kind: &str, bytes: u64| FileInfo {
            path: format!("{folder}/{name}"),
            kind: kind.to_owned(),
            bytes,
        };
        let text = match &self.contents {
            Contents::Table { columns, rows } => Some(("table.csv", "table", csv(columns, rows))),
            Contents::Annotations {
                width,
                height,
                shapes,
            } => {
                let json = json!({ "width": width, "height": height, "shapes": shapes });
                Some(("annotations.json", "annotations", json.to_string()))
            }
            Contents::Report { markdown, .. } => Some(("report.md", "report", markdown.clone())),
            _ => None,
        };
        let mut files = match text {
            Some((name, kind, text)) => {
                self.write(name, text.as_bytes())?;
                vec![file(name, kind, text.len() as u64)]
            }
            None => vec![file(
                IMAGE,
                "ome-zarr",
                dataset::size(&self.dir.join(IMAGE)),
            )],
        };
        self.info.files = files.clone();
        let json = serde_json::to_vec_pretty(&self.info)
            .map_err(|e| Error::internal(format!("an artifact's description: {e}")))?;
        self.write(DESCRIPTION, &json)?;
        files.push(file(DESCRIPTION, "artifact", json.len() as u64));
        self.info.files = files;
        self.shared.index().complete_artifact(&self.info)?;
        self.done = true;
        Ok(self.info.clone())
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<()> {
        let path = self.dir.join(name);
        std::fs::write(&path, bytes)
            .map_err(|e| Error::internal(format!("{}: {e}", path.display())))
    }
}

impl Drop for ArtifactWriter {
    /// Unfinished: its folder and its place in the index removed.
    fn drop(&mut self) {
        if !self.done {
            self.arrays.clear();
            if let Err(e) = self.shared.remove_artifact(&self.info.id, &self.dir) {
                tracing::warn!("artifact {} not cleared: {e}", self.info.id);
            }
        }
    }
}

/// Interleaved samples of `channels` channels, as a plane for each channel.
fn planes<T: Copy>(samples: Vec<T>, channels: usize) -> Vec<T> {
    if channels == 1 {
        return samples;
    }
    (0..channels)
        .flat_map(|c| samples.iter().skip(c).step_by(channels).copied())
        .collect()
}

/// The empty arrays of `contents`, in an OME-Zarr image in `dir`: one for an image or a volume,
/// one for each of a pyramid's levels, none for what has no pixels.
/// A pyramid made by `halved` has each level's scale a power of 2, as made.
fn arrays(
    dir: &Path,
    name: &str,
    contents: &Contents,
    halved: bool,
) -> Result<Vec<Array<FilesystemStore>>> {
    let (outer, sample, pixel, outer_step, shapes) = match contents {
        Contents::Image {
            width,
            height,
            channels,
            sample,
            pixel_size_um,
        } => {
            let shape = [u64::from(*channels), u64::from(*height), u64::from(*width)];
            ("c", *sample, *pixel_size_um, None, vec![shape])
        }
        Contents::Pyramid {
            levels,
            channels,
            sample,
            pixel_size_um,
            ..
        } => {
            let shape = |[w, h]: &[u32; 2]| [u64::from(*channels), u64::from(*h), u64::from(*w)];
            let shapes = levels.iter().map(shape).collect();
            ("c", *sample, *pixel_size_um, None, shapes)
        }
        Contents::Volume {
            width,
            height,
            planes,
            sample,
            pixel_size_um,
            z_step_um,
        } => {
            let shape = [u64::from(*planes), u64::from(*height), u64::from(*width)];
            ("z", *sample, *pixel_size_um, *z_step_um, vec![shape])
        }
        _ => return Ok(Vec::new()),
    };
    let store = Arc::new(FilesystemStore::new(dir.join(IMAGE)).map_err(zarr)?);
    let mut group = GroupBuilder::new()
        .build(store.clone(), "/")
        .map_err(zarr)?;
    let ome = ngff(name, outer, pixel, outer_step, &shapes, halved);
    group.attributes_mut().insert("ome".into(), ome);
    group.store_metadata().map_err(zarr)?;
    let (data_type, fill): (_, FillValue) = match sample {
        SampleType::U8 => (data_type::uint8(), 0u8.into()),
        SampleType::U16 => (data_type::uint16(), 0u16.into()),
        SampleType::F32 => (data_type::float32(), 0f32.into()),
    };
    let array = |(level, shape): (usize, &[u64; 3])| {
        // An image's channels together; a volume's planes apart.
        let together = if outer == "c" { shape[0] } else { 1 };
        let side = u64::from(CHUNK);
        let chunk = [together, shape[1].min(side), shape[2].min(side)];
        let array = ArrayBuilder::new(
            shape.to_vec(),
            chunk.to_vec(),
            data_type.clone(),
            fill.clone(),
        )
        .bytes_to_bytes_codecs(vec![Arc::new(ZstdCodec::new(ZSTD_LEVEL, false))])
        .dimension_names(Some([outer, "y", "x"]))
        .build(store.clone(), &format!("/{level}"))
        .map_err(zarr)?;
        array.store_metadata().map_err(zarr)?;
        Ok(array)
    };
    shapes.iter().enumerate().map(array).collect()
}

/// OME-NGFF 0.5's metadata: a scale for each of `shapes`, whose first axis is `outer`. A length
/// that isn't known is given in pixels, with no unit. Levels made by `halved` are each twice the
/// scale of the one before; others are as much larger as their sides are smaller.
fn ngff(
    name: &str,
    outer: &str,
    pixel_um: Option<f64>,
    outer_step: Option<f64>,
    shapes: &[[u64; 3]],
    halved: bool,
) -> Value {
    let axis = |name: &str, known: bool| match (name, known) {
        ("c", _) => json!({ "name": "c", "type": "channel" }),
        (_, true) => json!({ "name": name, "type": "space", "unit": "micrometer" }),
        (_, false) => json!({ "name": name, "type": "space" }),
    };
    let side = pixel_um.unwrap_or(1.0);
    let scale = |(level, shape): (usize, &[u64; 3])| {
        let larger = |axis: usize| match halved {
            true => side * f64::from(1 << level),
            false => side * shapes[0][axis] as f64 / shape[axis] as f64,
        };
        json!({
            "path": level.to_string(),
            "coordinateTransformations": [{
                "type": "scale",
                "scale": [outer_step.unwrap_or(1.0), larger(1), larger(2)],
            }],
        })
    };
    let known = pixel_um.is_some();
    json!({
        "version": "0.5",
        "multiscales": [{
            "name": name,
            "axes": [axis(outer, outer_step.is_some()), axis("y", known), axis("x", known)],
            "datasets": shapes.iter().enumerate().map(scale).collect::<Vec<_>>(),
        }],
    })
}
