//! What deep zoom reads (P4.08b, ADR-0042): a picture in levels, by regions.
//!
//! - **A pyramid,** or an image, kept as an artifact.
//! - **A frame** developed, kept on the scratch disk ([`super::frames`]).
//! - **Labels:** an image whose samples number things, the pixels of nucleus 7 all 7. Its levels
//!   take a pixel of each four, as the mean of two labels is a third's, and it is shown with a
//!   colour for each label and nothing where there is none, to be laid over the picture it is of.

use tetera_core::{Error, Result};
use tetera_store::artifact::kinds::SampleType;
use tetera_store::{Pixels, PyramidReader, Region, Samples};

/// A picture in levels.
pub trait Source {
    /// What its blocks and tiles are kept by: no other picture's.
    fn id(&self) -> &str;
    /// Its levels' widths and heights, the largest first.
    fn levels(&self) -> &[[u32; 2]];
    /// Its channels.
    fn channels(&self) -> u8;
    /// Its samples' type.
    fn sample(&self) -> SampleType;
    /// Level `level`'s `size` pixels at `at`, which are in it.
    fn read(&self, level: usize, at: [u32; 2], size: [u32; 2]) -> Result<Region>;
    /// `region` halved, for a level it lacks.
    fn halved(&self, region: &Region) -> Region {
        region.halved()
    }
}

impl Source for PyramidReader {
    fn id(&self) -> &str {
        self.id()
    }

    fn levels(&self) -> &[[u32; 2]] {
        self.levels()
    }

    fn channels(&self) -> u8 {
        self.channels()
    }

    fn sample(&self) -> SampleType {
        self.sample()
    }

    fn read(&self, level: usize, at: [u32; 2], size: [u32; 2]) -> Result<Region> {
        self.read(level, at, size)
    }
}

/// An image's labels.
pub struct Labels {
    /// Its blocks are its own, as a pyramid of the same image halves them otherwise.
    id: String,
    image: PyramidReader,
}

impl Labels {
    /// Those of `image`: refused unless its samples are whole numbers, one to a pixel.
    pub fn of(image: PyramidReader) -> Result<Self> {
        if image.channels() != 1 || image.sample() == SampleType::F32 {
            return Err(Error::invalid_argument(format!(
                "artifact {} isn't a picture of labels: those are whole numbers, one to a pixel",
                image.id()
            )));
        }
        Ok(Self {
            id: format!("{}, its labels", image.id()),
            image,
        })
    }
}

impl Source for Labels {
    fn id(&self) -> &str {
        &self.id
    }

    /// Its largest alone: one kept as a pyramid has had its labels averaged below it.
    fn levels(&self) -> &[[u32; 2]] {
        &self.image.levels()[..1]
    }

    fn channels(&self) -> u8 {
        1
    }

    fn sample(&self) -> SampleType {
        self.image.sample()
    }

    fn read(&self, level: usize, at: [u32; 2], size: [u32; 2]) -> Result<Region> {
        self.image.read(level, at, size)
    }

    fn halved(&self, region: &Region) -> Region {
        region.thinned()
    }
}

/// `label`'s colour, red, green, blue and how opaque: nothing for 0, and for each other its hue,
/// those of labels near one another far apart. Each is the one before it and 0.618 of the circle
/// on, the golden ratio's part, which comes near none of those before it for longest.
pub fn colour(label: u16) -> [u8; 4] {
    if label == 0 {
        return [0; 4];
    }
    const GOLDEN: f64 = 0.618_033_988_749_895;
    let hue = (f64::from(label) * GOLDEN).fract() * 6.0;
    // Saturated, and light enough over a stained section: HSV's s 0.75, v 1.
    let channel = |n: f64| {
        let k = (n + hue) % 6.0;
        1.0 - 0.75 * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    let [r, g, b] = [5.0, 3.0, 1.0].map(|n| (channel(n) * 255.0).round() as u8);
    [r, g, b, 255]
}

/// `size` pixels of labels' `block` at `at`, as a PNG, each in its label's colour.
pub fn png(block: &Region, at: [u32; 2], size: [u32; 2]) -> Result<Vec<u8>> {
    let label = |i: usize| match &block.planes {
        Pixels::U8(s) => u16::from(s[i]),
        Pixels::U16(s) => s[i],
        Pixels::F32(_) => unreachable!("checked to be whole numbers"),
    };
    let wide = block.size[0] as usize;
    let mut pixels = Vec::with_capacity(size[0] as usize * size[1] as usize * 4);
    for y in at[1] as usize..(at[1] + size[1]) as usize {
        for x in at[0] as usize..(at[0] + size[0]) as usize {
            pixels.extend_from_slice(&colour(label(y * wide + x)));
        }
    }
    tetera_store::export::png::encode(size[0], size[1], 4, &Samples::U8(pixels))
}

#[cfg(test)]
mod tests;
