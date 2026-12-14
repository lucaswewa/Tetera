//! Volumes in levels (P3.07a, ADR-0033): each level after the finest made at the finish from the
//! one before, a plane or two at a time; and a box of any level read back, its voxels as VTK.js
//! takes them.
//!
//! Neither holds the volume. A level whose z is halved is made from two planes of the one
//! before at a time, each voxel the mean of the two by two by two it halves; one whose z isn't,
//! from one plane, each voxel the mean of the two by two.
//!
//! An image of one channel is read so too (P4.10c″), as a volume of one plane: its array is its
//! channels, its height and its width, as a volume of one channel's is its planes, its height and
//! its width. A depth map is one, its heights the volume's samples.

use super::kinds::{Contents, Pixels, SampleType, VolumeLevel};
use super::regions::{Mean, halve_planes};
use super::{ArtifactInfo, Kind};
use crate::dataset::{IMAGE, zarr};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use tetera_core::{Error, Result};
use zarrs::array::{Array, ArraySubset, FromArrayBytes, IntoArrayBytes};
use zarrs::filesystem::FilesystemStore;

/// The box of `size` voxels, its width, height and depth, at `at`, its x, y and z, in a volume of
/// `channels`, as its array's subset: the channels its first axis if it has 3.
pub(super) fn subset(channels: u8, at: [u32; 3], size: [u32; 3]) -> ArraySubset {
    let [x, y, z] = at.map(u64::from);
    let [w, h, d] = size.map(u64::from);
    let mut ranges = vec![z..z + d, y..y + h, x..x + w];
    if channels > 1 {
        ranges.insert(0, 0..u64::from(channels));
    }
    ArraySubset::new_with_ranges(&ranges)
}

/// Makes each of a volume's levels after the first in `arrays`, as `levels` says, from the one
/// before: each voxel the mean of the two by two that it halves, and of two planes where z is
/// halved; of fewer at an odd edge; whole numbers rounded to the nearest.
pub(super) fn make_levels(
    arrays: &[Array<FilesystemStore>],
    levels: &[VolumeLevel],
    channels: u8,
    sample: SampleType,
) -> Result<()> {
    match sample {
        SampleType::U8 => make_as::<u8>(arrays, levels, channels),
        SampleType::U16 => make_as::<u16>(arrays, levels, channels),
        SampleType::F32 => make_as::<f32>(arrays, levels, channels),
    }
}

fn make_as<T: Mean>(
    arrays: &[Array<FilesystemStore>],
    levels: &[VolumeLevel],
    channels: u8,
) -> Result<()>
where
    Vec<T>: FromArrayBytes + IntoArrayBytes<'static>,
{
    for (k, pair) in levels.windows(2).enumerate() {
        let ([w, h, d], to) = (pair[0].size, pair[1]);
        let deeper = to.scale[2] > pair[0].scale[2];
        let across = w as usize * h as usize;
        for z in 0..to.size[2] {
            let (first, last) = match deeper {
                true => (2 * z, (2 * z + 2).min(d)),
                false => (z, z + 1),
            };
            let n = (last - first) as usize;
            let from: Vec<T> = arrays[k]
                .retrieve_array_subset(&subset(channels, [0, 0, first], [w, h, last - first]))
                .map_err(zarr)?;
            // Each channel's planes, one after the other.
            let made: Vec<T> = (0..usize::from(channels))
                .flat_map(|c| {
                    let planes: Vec<&[T]> = (0..n)
                        .map(|p| &from[(c * n + p) * across..][..across])
                        .collect();
                    halve_planes(&planes, w as usize, h as usize)
                })
                .collect();
            let [tw, th, _] = to.size;
            arrays[k + 1]
                .store_array_subset(&subset(channels, [0, 0, z], [tw, th, 1]), made)
                .map_err(zarr)?;
        }
    }
    Ok(())
}

/// A box of a volume's voxels: x first, then y, then z, a voxel's channels together, as VTK.js
/// takes them.
#[derive(Debug, Clone, PartialEq)]
pub struct Brick {
    /// Its width, height and depth, voxels.
    pub size: [u32; 3],
    /// Its channels.
    pub channels: u8,
    /// Its samples.
    pub voxels: Pixels,
}

/// A volume's levels, to read by boxes: each level's array opened once, so that a box may be read
/// a plane at a time, from many threads.
#[derive(Debug)]
pub struct VolumeReader {
    id: String,
    levels: Vec<VolumeLevel>,
    channels: u8,
    sample: SampleType,
    pixel_size_um: Option<f64>,
    z_step_um: Option<f64>,
    arrays: Vec<Array<FilesystemStore>>,
}

impl VolumeReader {
    /// Artifact `info`'s, kept in `dir`: a volume, or an image of one channel as a volume of one
    /// plane; refused for an artifact of another kind, and for an image in colour.
    pub(crate) fn open(info: &ArtifactInfo, dir: &Path) -> Result<Self> {
        let id = &info.id;
        let kind = json!(info.kind);
        let kind = kind.as_str().unwrap_or_default();
        if !matches!(info.kind, Kind::Volume | Kind::Image) {
            let a = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            return Err(Error::invalid_argument(format!(
                "artifact {id} is {a} {kind}, not a volume or an image"
            )));
        }
        // What it holds, as its `about` keeps it, without its kind.
        let mut about = info.about.clone();
        about["kind"] = json!(kind);
        let contents: Contents = serde_json::from_value(about)
            .map_err(|e| Error::internal(format!("{kind} {id}'s description: {e}")))?;
        let (channels, sample, pixel_size_um, z_step_um, levels) = match contents {
            Contents::Volume {
                width,
                height,
                planes,
                channels,
                sample,
                pixel_size_um,
                z_step_um,
                levels,
            } => {
                // One kept before P3.07a has its own size alone.
                let levels = match levels.is_empty() {
                    true => vec![VolumeLevel {
                        size: [width, height, planes],
                        scale: [1, 1, 1],
                    }],
                    false => levels,
                };
                (channels, sample, pixel_size_um, z_step_um, levels)
            }
            Contents::Image {
                width,
                height,
                channels: 1,
                sample,
                pixel_size_um,
            } => {
                let level = VolumeLevel {
                    size: [width, height, 1],
                    scale: [1, 1, 1],
                };
                (1, sample, pixel_size_um, None, vec![level])
            }
            Contents::Image { channels, .. } => {
                return Err(Error::invalid_argument(format!(
                    "artifact {id} is an image of {channels} channels: only one of one is read as a volume"
                )));
            }
            _ => {
                return Err(Error::internal(format!(
                    "{kind} {id} isn't described as one"
                )));
            }
        };
        let store = Arc::new(FilesystemStore::new(dir.join(IMAGE)).map_err(zarr)?);
        let arrays = (0..levels.len())
            .map(|k| Array::open(store.clone(), &format!("/{k}")).map_err(zarr))
            .collect::<Result<_>>()?;
        Ok(Self {
            id: id.clone(),
            levels,
            channels,
            sample,
            pixel_size_um,
            z_step_um,
            arrays,
        })
    }

    /// Its id.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Its levels, the finest first.
    pub fn levels(&self) -> &[VolumeLevel] {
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

    /// A voxel's side at the finest level, µm, if it is known.
    pub fn pixel_size_um(&self) -> Option<f64> {
        self.pixel_size_um
    }

    /// A voxel's depth at the finest level, µm, if it is known.
    pub fn z_step_um(&self) -> Option<f64> {
        self.z_step_um
    }

    /// Level `level`'s box of `size` voxels, its width, height and depth, at `at`, its x, y and
    /// z: refused unless it is in the level, and at least a voxel.
    pub fn read(&self, level: usize, at: [u32; 3], size: [u32; 3]) -> Result<Brick> {
        let Some(&VolumeLevel { size: whole, .. }) = self.levels.get(level) else {
            return Err(Error::invalid_argument(format!(
                "level {level} of a volume of {}",
                self.levels.len()
            )));
        };
        let inside = (0..3).all(|i| {
            size[i] > 0
                && at[i]
                    .checked_add(size[i])
                    .is_some_and(|end| end <= whole[i])
        });
        if !inside {
            let ([x, y, z], [w, h, d], [lw, lh, ld]) = (at, size, whole);
            return Err(Error::invalid_argument(format!(
                "{w} × {h} × {d} voxels at ({x}, {y}, {z}): not in level {level}'s {lw} × {lh} × {ld}"
            )));
        }
        let array = &self.arrays[level];
        let boxed = subset(self.channels, at, size);
        let c = usize::from(self.channels);
        let voxels = match self.sample {
            SampleType::U8 => Pixels::U8(together(
                array.retrieve_array_subset(&boxed).map_err(zarr)?,
                c,
            )),
            SampleType::U16 => Pixels::U16(together(
                array.retrieve_array_subset(&boxed).map_err(zarr)?,
                c,
            )),
            SampleType::F32 => Pixels::F32(together(
                array.retrieve_array_subset(&boxed).map_err(zarr)?,
                c,
            )),
        };
        Ok(Brick {
            size,
            channels: self.channels,
            voxels,
        })
    }
}

/// The samples of `channels`, one after the other, as each voxel's together. One channel's are
/// already so, and aren't copied.
fn together<T: Copy>(apart: Vec<T>, channels: usize) -> Vec<T> {
    if channels == 1 {
        return apart;
    }
    let (apart, n) = (&apart, apart.len() / channels);
    (0..n)
        .flat_map(|i| (0..channels).map(move |c| apart[c * n + i]))
        .collect()
}
