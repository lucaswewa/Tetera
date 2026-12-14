//! A report's figures (P4.10d′): its pictures, developed and fitted to the page as JPEG; shapes
//! over their frame; the user's shapes measured; and charts of a table's column.

use super::{Charted, Rect};
use crate::zoom::QUALITY;
use crate::zoom::levels::cut;
use crate::zoom::look::{Look, LookQuery};
use tetera_core::{Error, Result};
use tetera_imaging::Image;
use tetera_report::chart::{MOST_BINS, histogram, series};
use tetera_report::figure::{MOST_SIDE, Mark, Marked, fitted};
use tetera_store::annotations::measure::measure;
use tetera_store::artifact::kinds::{Place, Shape};
use tetera_store::{ArtifactInfo, Region, Store, TableText};
use tetera_workflows::develop::{Darkroom, develop};

/// A report's frames, as the viewer shows them: the one last developed kept, as a frame's
/// picture, its shapes and its measurements each need it.
pub(super) struct Developing<'a> {
    rig: Darkroom<'a>,
    dataset: &'a str,
    kept: Option<(u64, Region)>,
}

impl<'a> Developing<'a> {
    /// The frames of dataset `dataset`, developed by `rig`.
    pub(super) fn new(rig: Darkroom<'a>, dataset: &'a str) -> Self {
        Self {
            rig,
            dataset,
            kept: None,
        }
    }

    /// Frame `index`, developed, or kept from the last block that asked for it.
    fn frame(&mut self, index: u64) -> Result<&Region> {
        if self.kept.as_ref().is_none_or(|(at, _)| *at != index) {
            self.kept = None;
            self.kept = Some((index, develop(self.rig, self.dataset, index)?));
        }
        Ok(&self.kept.as_ref().expect("kept just now").1)
    }
}

/// `size` pixels of `region` at `at`, through `look`, fitted within [`MOST_SIDE`] pixels:
/// 8 bits, their channels interleaved.
pub(super) fn picture(
    region: &Region,
    at: [u32; 2],
    size: [u32; 2],
    look: LookQuery,
) -> Result<Image<u8>> {
    let look = Look::new(look, region.planes.sample())?;
    let image = cut(region, at, size, &look)?;
    let (samples, size) = fitted(image.data(), size, region.channels, MOST_SIDE);
    Image::new(size[0], size[1], region.channels, samples)
}

/// [`picture`] as JPEG: its bytes and its size.
fn jpeg(
    region: &Region,
    at: [u32; 2],
    size: [u32; 2],
    look: LookQuery,
) -> Result<(Vec<u8>, [u32; 2])> {
    let image = picture(region, at, size, look)?;
    let size = [image.width(), image.height()];
    Ok((tetera_imaging::jpeg::encode(&image, QUALITY)?, size))
}

/// Frame `index`'s picture, of `region` of it or the whole, through `look`: its JPEG, its size,
/// and what it is of. Refused for a region that isn't within the frame.
pub(super) fn frame(
    frames: &mut Developing<'_>,
    index: u64,
    region: Option<Rect>,
    look: LookQuery,
) -> Result<(Vec<u8>, [u32; 2], String)> {
    let developed = frames.frame(index)?;
    let [width, height] = developed.size;
    let said = format!("Frame {}", index + 1);
    let Some(Rect {
        x,
        y,
        width: w,
        height: h,
    }) = region
    else {
        let (jpeg, size) = jpeg(developed, [0, 0], developed.size, look)?;
        return Ok((jpeg, size, said));
    };
    let within =
        |at: u32, side: u32, of: u32| side > 0 && u64::from(at) + u64::from(side) <= u64::from(of);
    if !(within(x, w, width) && within(y, h, height)) {
        return Err(Error::invalid_argument(format!(
            "a region of frame {index} at ({x}, {y}), {w} × {h} pixels, isn't within its \
             {width} × {height}"
        )));
    }
    let (jpeg, size) = jpeg(developed, [x, y], [w, h], look)?;
    let said = format!("{said}, from ({x}, {y}), {w} × {h} pixels");
    Ok((jpeg, size, said))
}

/// Image or pyramid `id`'s picture, at its largest level that is within [`MOST_SIDE`] pixels
/// either way, or its smallest, fitted: its JPEG and its size.
pub(super) fn image(store: &Store, id: &str, look: LookQuery) -> Result<(Vec<u8>, [u32; 2])> {
    let pyramid = store.pyramid(id)?;
    let levels = pyramid.levels();
    let level = levels
        .iter()
        .position(|[w, h]| *w <= MOST_SIDE && *h <= MOST_SIDE)
        .unwrap_or(levels.len() - 1);
    let region = pyramid.read(level, [0, 0], levels[level])?;
    jpeg(&region, [0, 0], region.size, look)
}

/// `shape` as a figure draws it.
pub(super) fn marked(shape: &Shape) -> Marked {
    let mark = match &shape.at {
        Place::Point { x, y } => Mark::Point([*x, *y]),
        Place::Line { points } => Mark::Line(points.clone()),
        Place::Polygon { points } => Mark::Polygon(points.clone()),
        Place::Box {
            x,
            y,
            width,
            height,
        } => Mark::Box([*x, *y], [*width, *height]),
    };
    Marked {
        mark,
        label: shape.label.clone(),
    }
}

/// The measurements' columns, with a mean for each of `channels`.
pub(super) fn measured_columns(channels: u8) -> Vec<String> {
    let means: &[&str] = match channels {
        0 => &[],
        1 => &["mean"],
        _ => &["mean red", "mean green", "mean blue"],
    };
    [
        "shape",
        "label",
        "kind",
        "length (µm)",
        "area (µm²)",
        "pixels",
    ]
    .iter()
    .chain(means)
    .map(|name| (*name).to_owned())
    .collect()
}

/// What a place is, in a word.
fn kind(place: &Place) -> &'static str {
    match place {
        Place::Point { .. } => "point",
        Place::Line { .. } => "line",
        Place::Polygon { .. } => "polygon",
        Place::Box { .. } => "box",
    }
}

/// The user's shapes on a frame, measured.
pub(super) struct Measured {
    /// The artifact that keeps them.
    pub(super) artifact: String,
    /// The table's columns.
    pub(super) columns: Vec<String>,
    /// Its rows, a shape each.
    pub(super) rows: Vec<Vec<String>>,
}

/// The user's shapes on frame `index`, measured on it as the workspace measures them; none if
/// none are drawn.
pub(super) fn measurements(frames: &mut Developing<'_>, index: u64) -> Result<Option<Measured>> {
    let store = frames.rig.store;
    let Some(drawn) = store
        .annotations(frames.dataset)?
        .into_iter()
        .find(|one| one.frame == index)
    else {
        return Ok(None);
    };
    let pixel = store.read(frames.dataset)?.metadata().spec.pixel_size_um;
    let developed = frames.frame(index)?;
    let places = |v: Option<f64>, n: usize| v.map_or_else(String::new, |v| format!("{v:.n$}"));
    let rows = drawn
        .shapes
        .iter()
        .enumerate()
        .map(|(k, shape)| {
            let m = measure(shape, developed, pixel, None);
            let mut row = vec![
                (k + 1).to_string(),
                shape.label.clone(),
                kind(&shape.at).to_owned(),
                places(m.length_um, 2),
                places(m.area_um2, 2),
                m.pixels.to_string(),
            ];
            let means = m.intensity.iter().map(|i| places(Some(i.mean), 1));
            row.extend(means);
            row
        })
        .collect();
    Ok(Some(Measured {
        artifact: drawn.artifact,
        columns: measured_columns(developed.channels),
        rows,
    }))
}

/// A chart of table `info`'s column `column`, its cells `table`'s: its values as numbers, a
/// cell that isn't one a gap. Refused for a column it hasn't, or a histogram's bins not 1 to
/// 100.
pub(super) fn chart(
    info: &ArtifactInfo,
    table: &TableText,
    column: &str,
    chart: Charted,
    bins: Option<u32>,
    title: &str,
) -> Result<String> {
    let Some(k) = table.columns.iter().position(|name| name == column) else {
        return Err(Error::invalid_argument(format!(
            "table {} has no column {column:?}: it has {}",
            info.id,
            table.columns.join(", ")
        )));
    };
    if let Some(n) = bins.filter(|n| !(1..=MOST_BINS as u32).contains(n)) {
        return Err(Error::invalid_argument(format!(
            "a histogram of {n} bins: 1 to {MOST_BINS}"
        )));
    }
    let values: Vec<Option<f64>> = table
        .rows
        .iter()
        .map(|row| row.get(k).and_then(|cell| cell.parse().ok()))
        .collect();
    // Its unit, as the table's columns say it.
    let name = match info.about["columns"][k]["unit"].as_str() {
        Some(unit) if !unit.is_empty() => format!("{column} ({unit})"),
        _ => column.to_owned(),
    };
    Ok(match chart {
        Charted::Histogram => {
            let values: Vec<f64> = values.into_iter().flatten().collect();
            histogram(title, &name, &values, bins.map(|n| n as usize))
        }
        Charted::Series => series(title, &name, &values),
    })
}

#[cfg(test)]
mod tests;
