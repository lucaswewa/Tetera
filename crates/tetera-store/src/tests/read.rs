//! P3.03a: an artifact found by its ID alone; a pyramid read back by regions, each level's, and
//! halved as the store halves its levels; what isn't in a level refused.

use super::Scratch;
use super::artifacts::{maker, new, store};
use super::regions::{cut, halved, planes, pyramid};
use crate::artifact::kinds::SampleType;
use crate::artifact::{Pixels, Region};
use serde_json::{Value, json};
use tetera_core::ErrorKind;

/// `region`'s samples as numbers, plane by plane.
fn numbers(region: &Region) -> Vec<f64> {
    match &region.planes {
        Pixels::U8(s) => s.iter().map(|&v| f64::from(v)).collect(),
        Pixels::U16(s) => s.iter().map(|&v| f64::from(v)).collect(),
        Pixels::F32(s) => s.iter().map(|&v| f64::from(v)).collect(),
    }
}

/// `size` pixels at `at` of `whole`, planes of `channels` of a picture of `of`.
fn crop(whole: &[f64], of: [u32; 2], channels: u32, at: [u32; 2], size: [u32; 2]) -> Vec<f64> {
    let [w, h] = of.map(|s| s as usize);
    let mut out = Vec::new();
    for c in 0..channels as usize {
        for y in at[1] as usize..(at[1] + size[1]) as usize {
            let row = (c * h + y) * w;
            out.extend_from_slice(&whole[row + at[0] as usize..row + (at[0] + size[0]) as usize]);
        }
    }
    out
}

/// Each level of a pyramid whose largest is `first`, of `channels`, as planes: halved again and
/// again, each kept as its type keeps it.
fn expected(
    first: Vec<f64>,
    levels: &[[u32; 2]],
    channels: u32,
    kept: fn(f64) -> f64,
) -> Vec<Vec<f64>> {
    let mut all = vec![first];
    for size in &levels[..levels.len() - 1] {
        let next = halved(all.last().unwrap(), *size, channels, kept);
        all.push(next);
    }
    all
}

/// Planes of `channels` as one picture's samples, interleaved.
fn interleaved(planes: &[f64], size: [u32; 2], channels: u32) -> Vec<f64> {
    let n = (size[0] * size[1]) as usize;
    (0..n)
        .flat_map(|i| (0..channels as usize).map(move |c| planes[c * n + i]))
        .collect()
}

/// Every level of pyramid `id`, read back whole and at an edge, against `levels`, each also
/// halved against the next.
fn check(store: &crate::Store, id: &str, sizes: &[[u32; 2]], levels: &[Vec<f64>], channels: u32) {
    let reader = store.pyramid(id).unwrap();
    assert_eq!(reader.id(), id);
    assert_eq!(reader.levels(), sizes);
    assert_eq!(u32::from(reader.channels()), channels);
    for (k, (&size, level)) in sizes.iter().zip(levels).enumerate() {
        let whole = reader.read(k, [0, 0], size).unwrap();
        assert_eq!(whole.size, size);
        assert_eq!(numbers(&whole), *level, "level {k}, whole");
        // The last row's and column's pixels, from a corner that isn't a chunk's.
        let at = [size[0] / 3, size[1] - 1];
        let part = [size[0] - at[0], 1];
        let edge = reader.read(k, at, part).unwrap();
        assert_eq!(
            numbers(&edge),
            crop(level, size, channels, at, part),
            "level {k}"
        );
        if let Some(next) = levels.get(k + 1) {
            let made = whole.halved();
            assert_eq!(made.size, sizes[k + 1]);
            assert_eq!(numbers(&made), *next, "level {k}, halved");
        }
    }
}

#[test]
fn an_artifact_is_found_by_its_id_alone_once_it_is_finished() {
    let scratch = Scratch::new();
    let (store, dataset, _) = store(&scratch);
    let table = json!({
        "kind": "table", "columns": [{ "name": "n", "type": "integer" }], "rows": [[1]],
    });
    let writer = store
        .create_artifact(&dataset, new(table), maker(), None)
        .unwrap();
    let id = writer.id().to_owned();
    let unfinished = store.artifact(&id).unwrap_err();
    assert_eq!(unfinished.kind(), ErrorKind::NotFound, "{unfinished}");
    let info = writer.finish().unwrap();
    assert_eq!(store.artifact(&id).unwrap(), info);
    let missing = "01938a1e-0000-7000-8000-000000000000";
    let none = store.artifact(missing).unwrap_err();
    assert_eq!(none.kind(), ErrorKind::NotFound);
    assert_eq!(none.message(), format!("no artifact {missing}"));
    assert_eq!(
        store.pyramid(missing).unwrap_err().kind(),
        ErrorKind::NotFound
    );

    // Only a pyramid or an image is read by regions.
    let why = store.pyramid(&id).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::InvalidArgument);
    assert_eq!(
        why.message(),
        format!("artifact {id} is a table, not a pyramid or an image")
    );
    let image = json!({ "kind": "image", "width": 2, "height": 1, "channels": 1, "sample": "u8" });
    let mut writer = store
        .create_artifact(&dataset, new(image), maker(), None)
        .unwrap();
    writer.pixels(0, Pixels::U8(vec![1, 2])).unwrap();
    let image = writer.finish().unwrap();
    let reader = store.pyramid(&image.id).unwrap();
    assert_eq!(reader.levels(), [[2, 1]]);
    assert_eq!((reader.channels(), reader.sample()), (1, SampleType::U8));
    let second = reader.read(0, [1, 0], [1, 1]).unwrap();
    assert_eq!(second.planes, Pixels::U8(vec![2]));
}

#[test]
fn labels_are_halved_to_one_of_each_four_and_never_to_another() {
    let labels = Region {
        size: [5, 3],
        channels: 1,
        planes: Pixels::U16(vec![1, 9, 2, 2, 3, 9, 9, 2, 2, 3, 4, 4, 0, 5, 6]),
    };
    let thinned = labels.thinned();
    assert_eq!((thinned.size, thinned.channels), ([3, 2], 1));
    assert_eq!(thinned.planes, Pixels::U16(vec![1, 2, 3, 4, 0, 6]));
    // Plane by plane, of any samples.
    let two = Region {
        size: [2, 1],
        channels: 2,
        planes: Pixels::U8(vec![1, 2, 3, 4]),
    };
    assert_eq!(two.thinned().planes, Pixels::U8(vec![1, 3]));
}

#[test]
fn a_pyramids_regions_read_back_and_halve_as_its_levels_were_made() {
    let scratch = Scratch::new();
    let (store, dataset, _) = store(&scratch);

    // 8-bit colour, written by regions: the store made its smaller levels.
    let size = [700, 300];
    let value = |x: u32, y: u32, c: u32| ((x * 5 + y * 11 + c * 70) % 253) as u8;
    let mut writer = store
        .create_artifact(&dataset, new(pyramid(size, 3, "u8")), maker(), None)
        .unwrap();
    for (at, part) in [([0, 0], [512, 300]), ([512, 0], [188, 300])] {
        let pixels = Pixels::U8(cut(at, part, 3, value));
        writer.region(at, part, pixels).unwrap();
    }
    let colour = writer.finish().unwrap();
    let sizes = [[700, 300], [350, 150], [175, 75]];
    let first = planes(size, 3, |x, y, c| f64::from(value(x, y, c)));
    let levels = expected(first, &sizes, 3, f64::round);
    check(&store, &colour.id, &sizes, &levels, 3);

    // 16-bit grey and float colour, each given a level at a time, as it was halved.
    type Case = (&'static str, [[u32; 2]; 3], u32, fn(f64) -> f64);
    let cases: [Case; 2] = [
        ("u16", [[301, 201], [151, 101], [76, 51]], 1, f64::round),
        ("f32", [[9, 5], [5, 3], [3, 2]], 3, |v| f64::from(v as f32)),
    ];
    for (sample, sizes, channels, kept) in cases {
        let first = planes(sizes[0], channels, |x, y, c| {
            f64::from((x * 37 + y * 101 + c * 7_001) % 65_521) / 1.5
        });
        let levels = expected(
            first.iter().map(|&v| kept(v)).collect(),
            &sizes,
            channels,
            kept,
        );
        let parts: Vec<Pixels> = sizes
            .iter()
            .zip(&levels)
            .map(|(&size, level)| {
                let samples = interleaved(level, size, channels);
                match sample {
                    "u16" => Pixels::U16(samples.iter().map(|&v| v as u16).collect()),
                    _ => Pixels::F32(samples.iter().map(|&v| v as f32).collect()),
                }
            })
            .collect();
        let contents: Value = json!({
            "kind": "pyramid", "levels": sizes, "channels": channels, "sample": sample,
        });
        let mut writer = store
            .create_artifact(&dataset, new(contents), maker(), None)
            .unwrap();
        for (k, part) in (0..).zip(parts) {
            writer.pixels(k, part).unwrap();
        }
        let info = writer.finish().unwrap();
        check(&store, &info.id, &sizes, &levels, channels);
    }
}

#[test]
fn what_isnt_in_a_level_is_refused() {
    let scratch = Scratch::new();
    let (store, dataset, _) = store(&scratch);
    let contents = json!({
        "kind": "pyramid", "levels": [[700, 300], [350, 150]], "channels": 1, "sample": "u8",
    });
    let mut writer = store
        .create_artifact(&dataset, new(contents), maker(), None)
        .unwrap();
    writer.pixels(0, Pixels::U8(vec![7; 700 * 300])).unwrap();
    writer.pixels(1, Pixels::U8(vec![7; 350 * 150])).unwrap();
    let info = writer.finish().unwrap();
    let reader = store.pyramid(&info.id).unwrap();
    let refused = |level: usize, at: [u32; 2], size: [u32; 2]| {
        let why = reader.read(level, at, size).unwrap_err();
        assert_eq!(why.kind(), ErrorKind::InvalidArgument, "{why}");
        why.message().to_owned()
    };
    assert_eq!(refused(2, [0, 0], [1, 1]), "level 2 of a pyramid of 2");
    assert_eq!(
        refused(1, [349, 0], [2, 1]),
        "2 × 1 pixels at (349, 0): not in level 1's 350 × 150"
    );
    assert_eq!(
        refused(1, [0, 149], [1, 2]),
        "1 × 2 pixels at (0, 149): not in level 1's 350 × 150"
    );
    refused(0, [0, 0], [0, 1]);
    refused(0, [0, 0], [1, 0]);
    refused(0, [u32::MAX, 0], [2, 1]);
    refused(0, [0, u32::MAX], [1, 2]);
    // What is in it, to its last pixel, is read.
    let last = reader.read(1, [349, 149], [1, 1]).unwrap();
    assert_eq!(last.planes, Pixels::U8(vec![7]));
}
