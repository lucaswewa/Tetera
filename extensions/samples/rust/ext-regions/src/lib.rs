//! `ext-regions`, a sample Rust extension of Tetera (P2.07b′, ADR-0030): one node,
//! `samples.regions`, which finds the parts of an image that are brighter than a level. It
//! gives the image as it was and how many there are, and makes two artifacts: a table of the
//! regions, and boxes around them.
//!
//! Its panel, `panels/samples.regions_panel.json`, has a button that runs the node.

#![forbid(unsafe_code)]

use schemars::JsonSchema;
use serde::Deserialize;
use tetera_ext_sdk::artifact::{CellType, Column, Contents, NewArtifact, Place, Shape};
use tetera_ext_sdk::{
    Host, Image, ImageMut, Input, Node, NodeDescriptor, Outputs, Port, PortType, Step,
};

/// `samples.regions`' parameters.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct Params {
    /// Pixels brighter than it are in a region. A pixel of several channels is as bright as
    /// their mean.
    pub level: f64,
    /// The fewest pixels in a region.
    pub smallest: u32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            level: 128.0,
            smallest: 4,
        }
    }
}

/// The node.
pub struct Regions;

impl Node for Regions {
    type Params = Params;

    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor::new(
            "samples.regions",
            "Finds the regions brighter than a level, and measures them.",
        )
        .input(Port::new("image", PortType::ANY_IMAGE, "An image."))
        .output(Port::new("image", PortType::ANY_IMAGE, "The image.").follows("image"))
        .output(Port::new(
            "regions",
            PortType::Scalar,
            "How many there are.",
        ))
    }

    fn prepare(&self, params: Params) -> Result<Box<dyn Step>, String> {
        if !params.level.is_finite() || params.smallest == 0 {
            return Err(
                "its level must be a number, and its smallest region a pixel or more".into(),
            );
        }
        Ok(Box::new(params))
    }
}

/// A region: pixels that touch by a side.
#[derive(Debug, Clone, PartialEq)]
struct Region {
    /// How many it has.
    area: u64,
    /// Their sums of x, y and brightness.
    sums: [f64; 3],
    /// Its first and last columns and rows.
    columns: [u32; 2],
    rows: [u32; 2],
}

/// The regions of `bright`, rows of `width` pixels each, that are above `level`, in the order
/// their first pixels come: each filled from its first pixel.
fn find(bright: &[f64], width: usize, level: f64) -> Vec<Region> {
    let mut seen: Vec<bool> = bright.iter().map(|&b| b <= level || b.is_nan()).collect();
    let mut regions = Vec::new();
    let mut next = Vec::new();
    for first in 0..bright.len() {
        if seen[first] {
            continue;
        }
        seen[first] = true;
        next.push(first);
        let mut region = Region {
            area: 0,
            sums: [0.0; 3],
            columns: [u32::MAX, 0],
            rows: [u32::MAX, 0],
        };
        while let Some(at) = next.pop() {
            let (x, y) = ((at % width) as u32, (at / width) as u32);
            region.area += 1;
            for (sum, v) in region.sums.iter_mut().zip([x.into(), y.into(), bright[at]]) {
                *sum += v;
            }
            region.columns = [region.columns[0].min(x), region.columns[1].max(x)];
            region.rows = [region.rows[0].min(y), region.rows[1].max(y)];
            let beside = [
                (x > 0).then(|| at - 1),
                (at % width + 1 < width).then_some(at + 1),
                at.checked_sub(width),
                Some(at + width).filter(|&below| below < bright.len()),
            ];
            for pixel in beside.into_iter().flatten() {
                if !seen[pixel] {
                    seen[pixel] = true;
                    next.push(pixel);
                }
            }
        }
        regions.push(region);
    }
    regions
}

/// Copies `image` into `out`, and gives each pixel's brightness.
fn copy<T: Copy + Into<f64>>(image: &Image<'_, T>, mut out: ImageMut<'_, T>) -> Vec<f64> {
    let channels = image.channels() as usize;
    let mut bright = Vec::with_capacity(image.width() as usize * image.height() as usize);
    for (y, row) in (0..).zip(image.rows()) {
        out.row_mut(y).copy_from_slice(row);
        let mean = |pixel: &[T]| pixel.iter().map(|&v| v.into()).sum::<f64>() / channels as f64;
        bright.extend(row.chunks_exact(channels).map(mean));
    }
    bright
}

impl Step for Params {
    fn run(
        &mut self,
        host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        let (bright, width, height) = match inputs {
            [Input::U8(i)] => {
                let (w, h) = (i.width(), i.height());
                (copy(i, outputs.u8(0, w, h, i.channels())?), w, h)
            }
            [Input::U16(i)] => {
                let (w, h) = (i.width(), i.height());
                (copy(i, outputs.u16(0, w, h, i.channels())?), w, h)
            }
            [Input::F32(i)] => {
                let (w, h) = (i.width(), i.height());
                (copy(i, outputs.f32(0, w, h, i.channels())?), w, h)
            }
            _ => return Err("it takes one image".into()),
        };
        let mut regions = find(&bright, width as usize, self.level);
        regions.retain(|r| r.area >= u64::from(self.smallest));
        outputs.scalar(1, regions.len() as f64)?;

        let columns = vec![
            Column::new("region", CellType::Integer),
            Column::number("area", "px"),
            Column::number("x", "px"),
            Column::number("y", "px"),
            Column::new("mean", CellType::Number),
        ];
        let mut rows = Vec::new();
        let mut shapes = Vec::new();
        for (number, r) in (1..).zip(&regions) {
            let mut row = vec![number.into(), r.area.into()];
            row.extend(r.sums.map(|sum| (sum / r.area as f64).into()));
            rows.push(row);
            shapes.push(Shape {
                at: Place::Box {
                    x: r.columns[0].into(),
                    y: r.rows[0].into(),
                    width: (r.columns[1] - r.columns[0] + 1).into(),
                    height: (r.rows[1] - r.rows[0] + 1).into(),
                },
                label: number.to_string(),
                properties: [("area".to_owned(), r.area.into())].into(),
            });
        }
        let table = Contents::Table { columns, rows };
        let boxes = Contents::Annotations {
            width,
            height,
            shapes,
        };
        for (name, contents) in [("regions", table), ("outlines", boxes)] {
            host.artifacts()
                .begin(&NewArtifact::new(name, contents))?
                .finish()?;
        }
        Ok(())
    }
}

tetera_ext_sdk::export!(nodes: [Regions]);

#[cfg(test)]
mod tests;
