//! A z-stack in a dataset (P3.06a; in the SDK since P3.07b, for every workflow that reads one):
//! which of its frames, from the lowest, and the z each was taken at.
//!
//! A dataset holds a stack if its frames share their x and y and differ in z; a tiled z-stack
//! (P3.05b) holds one for each tile, its frames named `{tile} z{n}`, such as `r1c2 z3`.

use crate::instrument::DatasetAbout;
use serde_json::Value;
use std::ops::RangeInclusive;

/// How far apart a stack's frames may be across, µm.
pub const ACROSS_UM: f64 = 1.0;

/// A stack's planes: which of the dataset's frames, from the lowest, and the z each was taken
/// at, µm.
#[derive(Debug, Clone, PartialEq)]
pub struct Stack {
    /// The tile, if the stack is one tile's.
    pub tile: Option<String>,
    /// The frames, from the lowest.
    pub frames: Vec<u64>,
    /// Each one's z, µm: rising.
    pub z: Vec<f64>,
}

/// The stack in the dataset `about`: tile `tile`'s frames, those named for it, if it names
/// one; or else every frame, unless the dataset is a tiled z-stack, which needs a tile.
/// Its frames must share their x and y, to within [`ACROSS_UM`], and no two their z; there
/// must be as many of them as `planes` allows.
pub fn stack(
    about: &DatasetAbout,
    tile: Option<&str>,
    planes: RangeInclusive<usize>,
) -> Result<Stack, String> {
    let id = &about.id;
    let tiled = about
        .plan
        .as_ref()
        .and_then(|p| p.get("kind"))
        .and_then(Value::as_str)
        == Some("tiled_stack");
    let picked: Vec<u64> = match tile {
        Some(tile) => {
            let prefix = format!("{tile} z");
            let picked: Vec<u64> = (0..about.frames)
                .filter(|&i| {
                    let name = about.each.get(i as usize).and_then(|p| p.name.as_deref());
                    name.is_some_and(|n| n.strip_prefix(&prefix).is_some_and(is_number))
                })
                .collect();
            if picked.is_empty() {
                return Err(format!(
                    "dataset {id} has no frames of a tile named {tile:?}"
                ));
            }
            picked
        }
        None if tiled => {
            let first = about.each.first().and_then(|p| p.name.as_deref());
            let example = first.and_then(|n| n.split(' ').next()).unwrap_or("r1c1");
            return Err(format!(
                "dataset {id} is a tiled z-stack: name one of its tiles, such as {example:?}"
            ));
        }
        None => (0..about.frames).collect(),
    };
    let allowed = planes;
    let mut planes = Vec::with_capacity(picked.len());
    for &i in &picked {
        let p = about.each.get(i as usize).and_then(|p| p.position);
        let p = p
            .filter(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite())
            .ok_or_else(|| format!("frame {i} of dataset {id} has no stage position"))?;
        planes.push((i, p));
    }
    if !allowed.contains(&planes.len()) {
        return Err(format!(
            "a stack of {} planes: from {} to {}",
            planes.len(),
            allowed.start(),
            allowed.end()
        ));
    }
    let (_, first) = planes[0];
    if let Some((i, p)) = planes
        .iter()
        .find(|(_, p)| (p.x - first.x).hypot(p.y - first.y) > ACROSS_UM)
    {
        return Err(format!(
            "frame {i} is at ({:.1}, {:.1}) µm, and frame {} at ({:.1}, {:.1}): a stack's planes are at one place",
            p.x, p.y, planes[0].0, first.x, first.y
        ));
    }
    planes.sort_by(|a, b| a.1.z.total_cmp(&b.1.z));
    if let Some(w) = planes.windows(2).find(|w| w[1].1.z - w[0].1.z < 1e-6) {
        return Err(format!(
            "frames {} and {} are both at z {} µm: a stack's planes are at different heights",
            w[0].0, w[1].0, w[0].1.z
        ));
    }
    Ok(Stack {
        tile: tile.map(str::to_owned),
        frames: planes.iter().map(|(i, _)| *i).collect(),
        z: planes.iter().map(|(_, p)| p.z).collect(),
    })
}

/// Whether `text` is a plane's number: digits only.
fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}
