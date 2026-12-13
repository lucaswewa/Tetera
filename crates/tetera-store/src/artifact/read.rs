//! A pyramid read back by regions (P3.03a), for deep zoom: any region of any level, a plane for
//! each channel, and halved as the store halves a level. An image is read so too, as a pyramid
//! of one level (P4.08b); one of labels is halved by taking a pixel of each four.

use super::kinds::{Contents, Pixels, SampleType};
use super::regions::{Mean, halve_plane};
use super::{ArtifactInfo, Kind};
use crate::dataset::{IMAGE, zarr};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use tetera_core::{Error, Result};
use zarrs::array::{Array, ArraySubset};
use zarrs::filesystem::FilesystemStore;

/// A region of a picture: a plane for each channel, each row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    /// Its width and height, pixels.
    pub size: [u32; 2],
    /// Its channels.
    pub channels: u8,
    /// Its samples, a plane for each channel.
    pub planes: Pixels,
}

impl Region {
    /// It halved, as the store makes a pyramid's levels (P3.02d): each pixel the mean of the two
    /// by two that it halves, or of fewer at an odd edge; whole numbers rounded to the nearest.
    /// Its sides are halved, rounded up.
    pub fn halved(&self) -> Self {
        fn each<T: Mean>(samples: &[T], [w, h]: [usize; 2]) -> Vec<T> {
            samples
                .chunks_exact(w * h)
                .flat_map(|plane| halve_plane(plane, w, h))
                .collect()
        }
        let size = self.size.map(|side| side as usize);
        let planes = match &self.planes {
            Pixels::U8(s) => Pixels::U8(each(s, size)),
            Pixels::U16(s) => Pixels::U16(each(s, size)),
            Pixels::F32(s) => Pixels::F32(each(s, size)),
        };
        Self {
            size: self.size.map(|side| side.div_ceil(2)),
            channels: self.channels,
            planes,
        }
    }

    /// It halved as a picture of labels is (P4.08b): each pixel the top left one of the two by
    /// two that it halves, as the mean of two labels is another's.
    pub fn thinned(&self) -> Self {
        fn each<T: Copy>(samples: &[T], [w, h]: [usize; 2]) -> Vec<T> {
            let rows = samples
                .chunks_exact(w * h)
                .flat_map(|p| p.chunks_exact(w).step_by(2));
            rows.flat_map(|row| row.iter().step_by(2).copied())
                .collect()
        }
        let size = self.size.map(|side| side as usize);
        let planes = match &self.planes {
            Pixels::U8(s) => Pixels::U8(each(s, size)),
            Pixels::U16(s) => Pixels::U16(each(s, size)),
            Pixels::F32(s) => Pixels::F32(each(s, size)),
        };
        Self {
            size: self.size.map(|side| side.div_ceil(2)),
            channels: self.channels,
            planes,
        }
    }
}

/// A pyramid's levels, to read by regions.
#[derive(Debug)]
pub struct PyramidReader {
    id: String,
    levels: Vec<[u32; 2]>,
    channels: u8,
    sample: SampleType,
    store: Arc<FilesystemStore>,
}

impl PyramidReader {
    /// Artifact `info`'s, kept in `dir`, an image's a pyramid of one level: refused for an
    /// artifact of another kind.
    pub(crate) fn open(info: &ArtifactInfo, dir: &Path) -> Result<Self> {
        let id = &info.id;
        let kind = json!(info.kind);
        if !matches!(info.kind, Kind::Pyramid | Kind::Image) {
            return Err(Error::invalid_argument(format!(
                "artifact {id} is a {}, not a pyramid or an image",
                kind.as_str().unwrap_or_default()
            )));
        }
        // What it holds, as its `about` keeps it, without its kind.
        let mut about = info.about.clone();
        about["kind"] = kind;
        let contents: Contents = serde_json::from_value(about)
            .map_err(|e| Error::internal(format!("pyramid {id}'s description: {e}")))?;
        let (levels, channels, sample) = match contents {
            Contents::Pyramid {
                levels,
                channels,
                sample,
                ..
            } => (levels, channels, sample),
            Contents::Image {
                width,
                height,
                channels,
                sample,
                ..
            } => (vec![[width, height]], channels, sample),
            _ => {
                return Err(Error::internal(format!(
                    "pyramid {id} isn't described as one"
                )));
            }
        };
        let store = Arc::new(FilesystemStore::new(dir.join(IMAGE)).map_err(zarr)?);
        Ok(Self {
            id: id.clone(),
            levels,
            channels,
            sample,
            store,
        })
    }

    /// Its id.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Its levels' widths and heights, the largest first.
    pub fn levels(&self) -> &[[u32; 2]] {
        &self.levels
    }

    /// Its channels: 1 or 3.
    pub fn channels(&self) -> u8 {
        self.channels
    }

    /// Its samples' type.
    pub fn sample(&self) -> SampleType {
        self.sample
    }

    /// Level `level`'s `size` pixels at `at`: refused unless they are in it, and at least one.
    pub fn read(&self, level: usize, at: [u32; 2], size: [u32; 2]) -> Result<Region> {
        let Some(&[w, h]) = self.levels.get(level) else {
            return Err(Error::invalid_argument(format!(
                "level {level} of a pyramid of {}",
                self.levels.len()
            )));
        };
        let within = |start: u32, side: u32, of: u32| {
            side > 0 && start.checked_add(side).is_some_and(|end| end <= of)
        };
        if !within(at[0], size[0], w) || !within(at[1], size[1], h) {
            return Err(Error::invalid_argument(format!(
                "{} × {} pixels at ({}, {}): not in level {level}'s {w} × {h}",
                size[0], size[1], at[0], at[1]
            )));
        }
        let array = Array::open(self.store.clone(), &format!("/{level}")).map_err(zarr)?;
        let [x, y, rw, rh] = [at[0], at[1], size[0], size[1]].map(u64::from);
        let subset =
            ArraySubset::new_with_ranges(&[0..u64::from(self.channels), y..y + rh, x..x + rw]);
        let planes = match self.sample {
            SampleType::U8 => Pixels::U8(array.retrieve_array_subset(&subset).map_err(zarr)?),
            SampleType::U16 => Pixels::U16(array.retrieve_array_subset(&subset).map_err(zarr)?),
            SampleType::F32 => Pixels::F32(array.retrieve_array_subset(&subset).map_err(zarr)?),
        };
        Ok(Region {
            size,
            channels: self.channels,
            planes,
        })
    }
}
