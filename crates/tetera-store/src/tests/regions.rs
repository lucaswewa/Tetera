//! P3.02d: pyramids written by regions. Regions in any order, the later over the earlier; the
//! smaller levels made by halving, in each sample's type; what isn't a region of the picture
//! refused; and a picture with pixels never written refused at its finish, leaving nothing.

use super::artifacts::{array, maker, new, ome, refused, store};
use super::{Scratch, read_json};
use crate::ArtifactInfo;
use crate::artifact::kinds::{MAX_SIDE, TILE, halving};
use crate::artifact::{ARTIFACTS, Contents, NewArtifact, Pixels};
use crate::dataset::IMAGE;
use serde_json::{Value, json};
use std::path::Path;
use zarrs::array::{ArraySubset, FromArrayBytes};

/// A pyramid of `size`, written by regions, of `channels` of `sample`.
pub(super) fn pyramid(size: [u32; 2], channels: u8, sample: &str) -> Value {
    json!({ "kind": "pyramid", "size": size, "channels": channels, "sample": sample })
}

/// `size` pixels at `at` of a picture of `channels`, whose sample `c` at (x, y) is
/// `value(x, y, c)`: row by row, its channels interleaved.
pub(super) fn cut<T>(
    at: [u32; 2],
    size: [u32; 2],
    channels: u32,
    value: impl Fn(u32, u32, u32) -> T,
) -> Vec<T> {
    let [x0, y0] = at;
    let mut samples = Vec::new();
    for y in y0..y0 + size[1] {
        for x in x0..x0 + size[0] {
            samples.extend((0..channels).map(|c| value(x, y, c)));
        }
    }
    samples
}

/// The same, for the whole of a picture of `size`, as planes: the store's own order.
pub(super) fn planes(
    size: [u32; 2],
    channels: u32,
    value: impl Fn(u32, u32, u32) -> f64,
) -> Vec<f64> {
    let mut samples = Vec::new();
    for c in 0..channels {
        samples.extend(cut([0, 0], size, 1, |x, y, _| value(x, y, c)));
    }
    samples
}

/// The level after `level`, of `size` pixels of `channels` as planes: each pixel the mean of
/// the two by two that it halves, or fewer at an odd edge, then `kept` as its type keeps it.
pub(super) fn halved(
    level: &[f64],
    size: [u32; 2],
    channels: u32,
    kept: fn(f64) -> f64,
) -> Vec<f64> {
    let [w, h] = size.map(|s| s as usize);
    let mut next = Vec::new();
    for c in 0..channels as usize {
        for y in 0..h.div_ceil(2) {
            for x in 0..w.div_ceil(2) {
                let (mut sum, mut n) = (0.0, 0.0);
                for yy in 2 * y..(2 * y + 2).min(h) {
                    for xx in 2 * x..(2 * x + 2).min(w) {
                        sum += level[(c * h + yy) * w + xx];
                        n += 1.0;
                    }
                }
                next.push(kept(sum / n));
            }
        }
    }
    next
}

/// Level `level` of artifact `info`, whole, as planes.
fn read<T: Into<f64>>(dir: &Path, info: &ArtifactInfo, level: u32) -> Vec<f64>
where
    Vec<T>: FromArrayBytes,
{
    let a = array(dir, info, level);
    let all = ArraySubset::new_with_shape(a.shape().to_vec());
    let samples: Vec<T> = a.retrieve_array_subset(&all).unwrap();
    samples.into_iter().map(Into::into).collect()
}

/// Each level of `info`, from the first, against `first` halved again and again.
fn check_levels<T: Into<f64>>(
    dir: &Path,
    info: &ArtifactInfo,
    first: Vec<f64>,
    channels: u32,
    kept: fn(f64) -> f64,
) where
    Vec<T>: FromArrayBytes,
{
    let levels: Vec<[u32; 2]> = serde_json::from_value(info.about["levels"].clone()).unwrap();
    let mut expected = first;
    for (n, size) in (0..).zip(&levels) {
        assert_eq!(read::<T>(dir, info, n), expected, "level {n} of {size:?}");
        expected = halved(&expected, *size, channels, kept);
    }
}

#[test]
fn regions_in_any_order_the_later_over_the_earlier_make_a_pyramid_halved_to_a_tile() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    let size = [999, 701];
    let value = |x: u32, y: u32, c: u32| ((x * 7 + y * 3 + c * 50) % 251) as u8;
    let over = |x: u32, y: u32, c: u32| 255 - value(x, y, c);
    let mut w = store
        .create_artifact(&id, new(pyramid(size, 3, "u8")), maker(), None)
        .unwrap();
    let mut region = |at: [u32; 2], size: [u32; 2], value: &dyn Fn(u32, u32, u32) -> u8| {
        w.region(at, size, Pixels::U8(cut(at, size, 3, value)))
    };
    // Written over by the regions after it.
    region([100, 100], [600, 200], &|_, _, _| 1).unwrap();
    // 300 × 250 pixels at a time, which the chunks of 512 don't line up with, out of order.
    let (xs, ys) = ([0, 300, 600, 900], [0, 250, 500]);
    for k in [7, 2, 11, 0, 5, 9, 1, 10, 3, 8, 4, 6] {
        let (x, y) = (xs[k % 4], ys[k / 4]);
        let wh = [(x + 300).min(size[0]) - x, (y + 250).min(size[1]) - y];
        region([x, y], wh, &value).unwrap();
    }
    // Over them all.
    region([450, 400], [200, 200], &over).unwrap();
    let info = w.finish().unwrap();
    assert_eq!(
        info.about,
        json!({
            "levels": [[999, 701], [500, 351], [250, 176]],
            "channels": 3, "sample": "u8", "pixel_size_um": null,
        })
    );
    let inside = |x: u32, y: u32| (450..650).contains(&x) && (400..600).contains(&y);
    let first = planes(size, 3, |x, y, c| {
        f64::from(if inside(x, y) {
            over(x, y, c)
        } else {
            value(x, y, c)
        })
    });
    check_levels::<u8>(&dir, &info, first, 3, f64::round);
    // Every channel in a chunk, and each level twice the scale of the one before.
    let image = dir.join(ARTIFACTS).join(&info.id).join(IMAGE);
    let chunks = &read_json(&image.join("0/zarr.json"))["chunk_grid"]["configuration"];
    assert_eq!(chunks["chunk_shape"], json!([3, 512, 512]));
    let ms = ome(&dir, &info);
    let scale = |n: usize| ms["datasets"][n]["coordinateTransformations"][0]["scale"].clone();
    assert_eq!(scale(2), json!([1.0, 4.0, 4.0]));
}

#[test]
fn each_samples_type_is_halved_to_its_nearest() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    // Grey, in 16 bits: the means of odd sums are rounded. Its second level is still two
    // chunks a side.
    let size = [1030, 1027];
    let value = |x: u32, y: u32, _: u32| (x * 3 + y * 1_001) as u16;
    let mut w = store
        .create_artifact(&id, new(pyramid(size, 1, "u16")), maker(), None)
        .unwrap();
    w.region([0, 0], size, Pixels::U16(cut([0, 0], size, 1, value)))
        .unwrap();
    let info = w.finish().unwrap();
    let levels = json!([[1030, 1027], [515, 514], [258, 257], [129, 129]]);
    assert_eq!(info.about["levels"], levels);
    let first = planes(size, 1, |x, y, c| f64::from(value(x, y, c)));
    check_levels::<u16>(&dir, &info, first, 1, f64::round);
    // Colour, in floats: their means as they are.
    let size = [520, 5];
    let value = |x: u32, y: u32, c: u32| (x as f32).mul_add(0.1, y as f32 * 0.37) - c as f32;
    let mut w = store
        .create_artifact(&id, new(pyramid(size, 3, "f32")), maker(), None)
        .unwrap();
    w.region([0, 0], size, Pixels::F32(cut([0, 0], size, 3, value)))
        .unwrap();
    let info = w.finish().unwrap();
    let first = planes(size, 3, |x, y, c| f64::from(value(x, y, c)));
    check_levels::<f32>(&dir, &info, first, 3, |mean| f64::from(mean as f32));
}

#[test]
fn pixels_never_written_are_refused_at_the_finish_and_leave_nothing() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    let finished_of = |size: [u32; 2], regions: &[([u32; 2], [u32; 2])]| {
        let mut w = store
            .create_artifact(&id, new(pyramid(size, 1, "u8")), maker(), None)
            .unwrap();
        let folder = dir.join(ARTIFACTS).join(w.id());
        for (at, size) in regions {
            let n = (size[0] * size[1]) as usize;
            w.region(*at, *size, Pixels::U8(vec![9; n])).unwrap();
        }
        (w.finish(), folder)
    };
    let finished = |regions: &[_]| finished_of([1000, 600], regions);
    // A column of one pixel, inside a chunk.
    let (result, folder) = finished(&[([0, 0], [500, 600]), ([501, 0], [499, 600])]);
    let why = refused(result);
    assert!(
        why.contains("has pixels never written, the first at (500, 0)"),
        "{why}"
    );
    assert!(!folder.exists());
    // A row of one pixel, inside a chunk below the first.
    let (result, _) = finished(&[([0, 0], [1000, 550]), ([0, 551], [1000, 49])]);
    assert!(refused(result).contains("the first at (0, 550)"));
    // A chunk never touched.
    let (result, _) = finished(&[([0, 0], [1000, 512]), ([0, 512], [512, 88])]);
    let why = refused(result);
    assert!(why.contains("the first at (512, 512)"), "{why}");
    assert_eq!(store.artifacts(&id).unwrap(), []);
    // Each chunk written in two halves is written whole.
    let (result, _) = finished(&[([0, 0], [1000, 300]), ([0, 300], [1000, 300])]);
    let info = result.unwrap();
    assert_eq!(store.artifacts(&id).unwrap(), [info]);
    // Regions that end at the edge of a picture whose sides are whole chunks.
    let (result, _) = finished_of([1024, 1024], &[([0, 0], [1024, 512])]);
    assert!(refused(result).contains("the first at (0, 512)"));
    let (result, _) = finished_of([1024, 1024], &[([0, 512], [1024, 512])]);
    assert!(refused(result).contains("the first at (0, 0)"));
}

#[test]
fn a_region_is_inside_its_picture_and_holds_what_the_pyramid_does() {
    let scratch = Scratch::new();
    let (store, id, _) = store(&scratch);
    let begin = |contents: Value| store.create_artifact(&id, new(contents), maker(), None);
    let mut w = begin(pyramid([100, 80], 1, "u8")).unwrap();
    let mut why = |at: [u32; 2], size: [u32; 2], pixels: Pixels| {
        let why = w.region(at, size, pixels).unwrap_err();
        why.message().to_owned()
    };
    let samples = |n: usize| Pixels::U8(vec![0; n]);
    for (at, size) in [
        ([90, 0], [11, 10]),
        ([0, 75], [10, 6]),
        ([0, 0], [0, 5]),
        ([u32::MAX, 0], [2, 1]),
    ] {
        let why = why(at, size, samples(0));
        assert!(
            why.contains("not inside artifact \"a\"'s 100 × 80"),
            "{at:?} {size:?}: {why}"
        );
    }
    let wrong = why([0, 0], [10, 10], samples(99));
    assert!(
        wrong.contains("a region of 99 samples of type U8: it takes 100 of type U8"),
        "{wrong}"
    );
    let wrong = why([0, 0], [10, 10], Pixels::U16(vec![0; 100]));
    assert!(wrong.contains("it takes 100 of type U8"), "{wrong}");
    let part = w.pixels(0, samples(8_000)).unwrap_err();
    assert!(
        part.message()
            .contains("is written by regions, not a part at a time"),
        "{part}"
    );
    drop(w);
    // Any number of samples, but a region of at most 64 MiB.
    let mut w = begin(pyramid([MAX_SIDE, MAX_SIDE], 3, "f32")).unwrap();
    let why = w
        .region([0, 0], [2_400, 2_400], Pixels::F32(Vec::new()))
        .unwrap_err();
    assert!(
        why.message()
            .contains("a region of 69120000 bytes: at most 67108864"),
        "{why}"
    );
    let why = w
        .region([0, 0], [2_048, 2_048], Pixels::F32(Vec::new()))
        .unwrap_err();
    assert!(why.message().contains("it takes 12582912"), "{why}");
    drop(w);
    // Exactly 64 MiB is let through, to be held to its samples.
    let mut w = begin(pyramid([MAX_SIDE, MAX_SIDE], 1, "u8")).unwrap();
    let why = w
        .region([0, 0], [8_192, 8_192], Pixels::U8(Vec::new()))
        .unwrap_err();
    assert!(why.message().contains("it takes 67108864"), "{why}");
    drop(w);
    // A pyramid given a level at a time takes no region.
    let levels = json!({ "kind": "pyramid", "levels": [[4, 4]], "channels": 1, "sample": "u8" });
    let mut w = begin(levels).unwrap();
    let why = w.region([0, 0], [4, 4], samples(16)).unwrap_err();
    assert!(
        why.message()
            .contains("is given a part at a time, not by regions"),
        "{why}"
    );
    drop(w);
    // Its size, or its levels; and sides of at most 2^20.
    let both = json!({
        "kind": "pyramid", "size": [4, 4], "levels": [[4, 4]], "channels": 1, "sample": "u8",
    });
    let why = begin(both).unwrap_err();
    assert!(
        why.message().contains("has its size, and no levels"),
        "{why}"
    );
    let why = begin(pyramid([MAX_SIDE + 1, 1], 1, "u8")).unwrap_err();
    assert!(
        why.message().contains("each side is between 1 and"),
        "{why}"
    );
}

#[test]
fn halving_ends_at_the_first_level_that_fits_a_tile() {
    let levels = halving([40_000, 30_000]);
    assert_eq!(levels.len(), 9);
    assert_eq!(levels[1], [20_000, 15_000]);
    assert_eq!(levels[8], [157, 118]);
    assert_eq!(halving([TILE, 3]), [[TILE, 3]]);
    assert_eq!(halving([3, TILE + 1]), [[3, 257], [2, 129]]);
    assert_eq!(halving([MAX_SIDE, 1]).len(), 13);
}

#[test]
fn shapes_take_no_pixels_so_their_frame_may_be_of_any_size() {
    let frame = |side: u32| -> NewArtifact {
        let contents =
            json!({ "kind": "annotations", "width": side, "height": side, "shapes": [] });
        let contents: Contents = serde_json::from_value(contents).unwrap();
        NewArtifact {
            name: "a".into(),
            summary: String::new(),
            frame: None,
            contents,
        }
    };
    assert!(frame(MAX_SIDE).check().is_ok());
    assert!(frame(MAX_SIDE + 1).check().is_err());
}
