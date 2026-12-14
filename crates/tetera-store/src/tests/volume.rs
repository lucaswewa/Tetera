//! P3.07a: volumes in levels. The levels' rule, z halved once the voxels are near cubes; a
//! volume written plane by plane, grey or in colour, each level made as halving makes it, in
//! each sample's type; any box of any level read back; and what isn't one refused.

use super::Scratch;
use super::artifacts::{array, maker, new, ome, refused, store};
use crate::Store;
use crate::artifact::kinds::{MAX_LEVELS, MAX_SIDE, SampleType, VolumeLevel, volume_levels};
use crate::artifact::{Brick, Pixels};
use serde_json::{Value, json};
use tetera_core::ErrorKind;

fn level(size: [u32; 3], scale: [u32; 3]) -> VolumeLevel {
    VolumeLevel { size, scale }
}

#[test]
fn z_is_halved_once_the_voxels_are_near_cubes() {
    // At 50×, full frames 0.5 µm apart: x and y alone are halved until a voxel is less than √2
    // times as deep as it is wide, 0.384 µm wide and 0.5 deep, and then all three.
    assert_eq!(
        volume_levels([5_472, 3_648, 21], Some(0.048), Some(0.5)),
        [
            level([5_472, 3_648, 21], [1, 1, 1]),
            level([2_736, 1_824, 21], [2, 2, 1]),
            level([1_368, 912, 21], [4, 4, 1]),
            level([684, 456, 21], [8, 8, 1]),
            level([342, 228, 11], [16, 16, 2]),
            level([171, 114, 6], [32, 32, 4]),
        ]
    );
    // Just deeper than √2 times its side, a voxel's z waits a level; just less, it doesn't.
    let deep = volume_levels([1_000, 1_000, 100], Some(1.0), Some(1.415));
    assert_eq!(deep[1], level([500, 500, 100], [2, 2, 1]));
    assert_eq!(deep[2], level([250, 250, 50], [4, 4, 2]));
    let near = volume_levels([1_000, 1_000, 100], Some(1.0), Some(1.414));
    assert_eq!(near[1], level([500, 500, 50], [2, 2, 2]));
    // At √2 exactly, either leaves the next voxel as near a cube: z waits, being not less.
    let at = volume_levels(
        [1_000, 1_000, 100],
        Some(1.0),
        Some(std::f64::consts::SQRT_2),
    );
    assert_eq!(at[1], level([500, 500, 100], [2, 2, 1]));
    // A voxel whose side or depth isn't known is taken for a cube: z is halved with x and y.
    let cubes = [
        level([600, 40, 9], [1, 1, 1]),
        level([300, 20, 5], [2, 2, 2]),
        level([150, 10, 3], [4, 4, 4]),
    ];
    assert_eq!(volume_levels([600, 40, 9], None, None), cubes);
    assert_eq!(volume_levels([600, 40, 9], Some(0.25), None), cubes);
    assert_eq!(volume_levels([600, 40, 9], None, Some(4.0)), cubes);
    // A single plane stays one, and so does its voxels' depth.
    assert_eq!(
        volume_levels([1_000, 3, 1], None, None)[2],
        level([250, 1, 1], [4, 4, 1])
    );
    // Down to the first level whose sides are each 256 or fewer, z's too.
    assert_eq!(volume_levels([256, 256, 256], None, None).len(), 1);
    assert_eq!(
        volume_levels([2, 2, 257], None, None),
        [level([2, 2, 257], [1, 1, 1]), level([1, 1, 129], [2, 2, 2])]
    );
    // At most 24, however deep the voxels.
    let flat = volume_levels([1, 1, MAX_SIDE], Some(1.0), Some(1e9));
    assert_eq!(flat.len(), MAX_LEVELS);
    assert_eq!(
        flat[MAX_LEVELS - 1],
        level([1, 1, MAX_SIDE], [1 << 23, 1 << 23, 1])
    );
}

/// The voxels of a volume of `size` and `channels`, whose sample `c` at (x, y, z) is
/// `value(x, y, z, c)`: as a box is read back, x first, then y, then z, a voxel's channels
/// together.
fn voxels(size: [u32; 3], channels: u32, value: impl Fn(u32, u32, u32, u32) -> f64) -> Vec<f64> {
    let [w, h, d] = size;
    let mut out = Vec::new();
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                out.extend((0..channels).map(|c| value(x, y, z, c)));
            }
        }
    }
    out
}

/// The level after one of `size` voxels of `channels`, `voxels`, as the reader gives them:
/// each the mean of the two by two it halves, and of two planes if z is halved too, `deeper`,
/// or of fewer at an odd edge; then kept as its type keeps it.
fn halved(
    voxels: &[f64],
    size: [u32; 3],
    channels: u32,
    deeper: bool,
    kept: fn(f64) -> f64,
) -> Vec<f64> {
    let [w, h, d] = size.map(|s| s as usize);
    let (c, deep) = (channels as usize, if deeper { 2 } else { 1 });
    let mut next = Vec::new();
    for z in 0..d.div_ceil(deep) {
        for y in 0..h.div_ceil(2) {
            for x in 0..w.div_ceil(2) {
                for channel in 0..c {
                    let (mut sum, mut n) = (0.0, 0.0);
                    for zz in deep * z..(deep * z + deep).min(d) {
                        for yy in 2 * y..(2 * y + 2).min(h) {
                            for xx in 2 * x..(2 * x + 2).min(w) {
                                sum += voxels[((zz * h + yy) * w + xx) * c + channel];
                                n += 1.0;
                            }
                        }
                    }
                    next.push(kept(sum / n));
                }
            }
        }
    }
    next
}

/// `brick`'s samples as numbers.
fn numbers(brick: &Brick) -> Vec<f64> {
    match &brick.voxels {
        Pixels::U8(s) => s.iter().map(|&v| f64::from(v)).collect(),
        Pixels::U16(s) => s.iter().map(|&v| f64::from(v)).collect(),
        Pixels::F32(s) => s.iter().map(|&v| f64::from(v)).collect(),
    }
}

/// `size` voxels at `at` of `whole`, a volume of `of` and `channels`.
fn crop(whole: &[f64], of: [u32; 3], channels: u32, at: [u32; 3], size: [u32; 3]) -> Vec<f64> {
    let [w, h, _] = of.map(|s| s as usize);
    let c = channels as usize;
    let mut out = Vec::new();
    for z in at[2] as usize..(at[2] + size[2]) as usize {
        for y in at[1] as usize..(at[1] + size[1]) as usize {
            let row = ((z * h + y) * w + at[0] as usize) * c;
            out.extend_from_slice(&whole[row..row + size[0] as usize * c]);
        }
    }
    out
}

/// A volume of `size` and `channels` of `sample`, `contents` besides, written to `store`'s
/// dataset `dataset` plane by plane, from the last, its samples `value`'s, as `pixels` holds
/// them: its id, and each level's voxels, as halving makes them.
fn written(
    (store, dataset): (&Store, &str),
    contents: Value,
    value: impl Fn(u32, u32, u32, u32) -> f64,
    pixels: fn(Vec<f64>) -> Pixels,
    kept: fn(f64) -> f64,
) -> (crate::ArtifactInfo, Vec<Vec<f64>>) {
    let size = ["width", "height", "planes"].map(|k| contents[k].as_u64().unwrap() as u32);
    let channels = contents["channels"].as_u64().unwrap_or(1) as u32;
    let mut writer = store
        .create_artifact(dataset, new(contents.clone()), maker(), None)
        .unwrap();
    // In any order.
    for z in (0..size[2]).rev() {
        let plane = voxels([size[0], size[1], 1], channels, |x, y, _, c| {
            value(x, y, z, c)
        });
        writer.pixels(z, pixels(plane)).unwrap();
    }
    let info = writer.finish().unwrap();
    let levels: Vec<VolumeLevel> = serde_json::from_value(info.about["levels"].clone()).unwrap();
    let pixel = contents["pixel_size_um"].as_f64();
    assert_eq!(
        levels,
        volume_levels(size, pixel, contents["z_step_um"].as_f64())
    );
    let mut expected = vec![voxels(size, channels, value)];
    for pair in levels.windows(2) {
        let deeper = pair[1].scale[2] > pair[0].scale[2];
        let next = halved(
            expected.last().unwrap(),
            pair[0].size,
            channels,
            deeper,
            kept,
        );
        expected.push(next);
    }
    (info, expected)
}

#[test]
fn a_colour_volume_is_written_plane_by_plane_and_each_level_halves_the_one_before() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    // Of voxels taken for cubes: z is halved at each level.
    let contents = json!({
        "kind": "volume", "width": 600, "height": 40, "planes": 9, "channels": 3, "sample": "u8",
    });
    let value = |x: u32, y: u32, z: u32, c: u32| f64::from((x + 3 * y + 7 * z + 85 * c) % 256);
    let (info, expected) = written(
        (&store, &id),
        contents,
        value,
        |v| Pixels::U8(v.into_iter().map(|v| v as u8).collect()),
        f64::round,
    );
    assert_eq!(info.about["channels"], 3);
    let reader = store.volume(&info.id).unwrap();
    assert_eq!((reader.id(), reader.channels()), (&*info.id, 3));
    assert_eq!((reader.pixel_size_um(), reader.z_step_um()), (None, None));
    for (k, (level, expected)) in reader.levels().iter().zip(&expected).enumerate() {
        let whole = reader.read(k, [0, 0, 0], level.size).unwrap();
        assert_eq!((whole.size, whole.channels), (level.size, 3));
        assert_eq!(numbers(&whole), *expected, "level {k}");
        // Its channels first, then z: a chunk a plane deep, with all its channels.
        let [w, h, d] = level.size.map(u64::from);
        let a = array(&dir, &info, k as u32);
        assert_eq!(a.shape(), [3, d, h, w]);
        let chunk = a.chunk_shape(&[0, 0, 0, 0]).unwrap();
        let chunk: Vec<u64> = chunk.iter().map(|n| n.get()).collect();
        assert_eq!(chunk, [3, 1, h.min(512), w.min(512)]);
    }
    let ms = ome(&dir, &info);
    let names: Vec<&str> = ms["axes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["c", "z", "y", "x"]);
    // Neither length is known, so each is in voxels.
    assert_eq!(ms["axes"][1], json!({ "name": "z", "type": "space" }));
    assert_eq!(
        ms["datasets"][2]["coordinateTransformations"][0]["scale"],
        json!([1.0, 4.0, 4.0, 4.0])
    );
}

#[test]
fn each_samples_type_is_halved_to_its_nearest_through_planes_and_levels() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    // Deep voxels, 3 µm deep and 1 wide: z isn't halved, as they are never near cubes.
    let contents = json!({
        "kind": "volume", "width": 520, "height": 6, "planes": 4, "sample": "u16",
        "pixel_size_um": 1.0, "z_step_um": 3.0,
    });
    let value = |x: u32, y: u32, z: u32, _| f64::from((97 * x + 13 * y + 1_000 * z) % 65_536);
    let (info, expected) = written(
        (&store, &id),
        contents,
        value,
        |v| Pixels::U16(v.into_iter().map(|v| v as u16).collect()),
        f64::round,
    );
    let reader = store.volume(&info.id).unwrap();
    assert_eq!(
        reader.levels(),
        [
            level([520, 6, 4], [1, 1, 1]),
            level([260, 3, 4], [2, 2, 1]),
            level([130, 2, 4], [4, 4, 1])
        ]
    );
    for (k, level) in reader.levels().iter().enumerate() {
        let whole = reader.read(k, [0, 0, 0], level.size).unwrap();
        assert_eq!(numbers(&whole), expected[k], "level {k}");
    }
    // Grey, as before P3.07a: z, y and x alone, z in µm.
    assert_eq!(array(&dir, &info, 1).shape(), [4, 3, 260]);
    let ms = ome(&dir, &info);
    assert_eq!(
        ms["axes"][0],
        json!({ "name": "z", "type": "space", "unit": "micrometer" })
    );
    assert_eq!(
        ms["datasets"][2]["coordinateTransformations"][0]["scale"],
        json!([3.0, 4.0, 4.0])
    );

    // Floats, of voxels taken for cubes, halved by an odd edge in each axis.
    let contents = json!({
        "kind": "volume", "width": 301, "height": 3, "planes": 3, "sample": "f32",
    });
    let value = |x: u32, y: u32, z: u32, _| f64::from(x) * 0.25 - f64::from(y) * 0.5 + f64::from(z);
    let (info, expected) = written(
        (&store, &id),
        contents,
        value,
        |v| Pixels::F32(v.into_iter().map(|v| v as f32).collect()),
        |v| f64::from(v as f32),
    );
    let reader = store.volume(&info.id).unwrap();
    assert_eq!(reader.levels()[1], level([151, 2, 2], [2, 2, 2]));
    let whole = reader.read(1, [0, 0, 0], [151, 2, 2]).unwrap();
    assert_eq!(numbers(&whole), expected[1]);
}

#[test]
fn a_box_of_any_level_is_read_back_and_one_not_in_it_refused() {
    let scratch = Scratch::new();
    let (store, id, _) = store(&scratch);
    let contents = json!({
        "kind": "volume", "width": 600, "height": 40, "planes": 9, "channels": 3, "sample": "u8",
        "pixel_size_um": 0.5, "z_step_um": 0.5,
    });
    let value = |x: u32, y: u32, z: u32, c: u32| f64::from((x + 3 * y + 7 * z + 85 * c) % 256);
    let (info, expected) = written(
        (&store, &id),
        contents,
        value,
        |v| Pixels::U8(v.into_iter().map(|v| v as u8).collect()),
        f64::round,
    );
    let reader = store.volume(&info.id).unwrap();
    assert_eq!(
        (reader.pixel_size_um(), reader.z_step_um()),
        (Some(0.5), Some(0.5))
    );
    for (k, level) in reader.levels().iter().enumerate() {
        // The last row's and plane's voxels, from a corner that isn't a chunk's.
        let [w, h, d] = level.size;
        let at = [w / 3, h - 1, d - 2];
        let size = [w - at[0], 1, 2];
        let part = reader.read(k, at, size).unwrap();
        assert_eq!(part.size, size);
        assert_eq!(
            numbers(&part),
            crop(&expected[k], level.size, 3, at, size),
            "level {k}"
        );
    }
    let why = |level: usize, at: [u32; 3], size: [u32; 3]| {
        let why = reader.read(level, at, size).unwrap_err();
        assert_eq!(why.kind(), ErrorKind::InvalidArgument, "{why}");
        why.message().to_owned()
    };
    assert_eq!(
        why(0, [599, 0, 0], [2, 1, 1]),
        "2 × 1 × 1 voxels at (599, 0, 0): not in level 0's 600 × 40 × 9"
    );
    assert!(why(0, [0, 39, 0], [1, 2, 1]).contains("not in level 0's"));
    assert!(why(1, [0, 0, 4], [1, 1, 2]).contains("not in level 1's 300 × 20 × 5"));
    assert!(why(0, [0, 0, 0], [1, 0, 1]).contains("1 × 0 × 1 voxels"));
    assert!(why(0, [u32::MAX, 0, 0], [1, 1, 1]).contains("not in level 0's"));
    assert_eq!(why(3, [0, 0, 0], [1, 1, 1]), "level 3 of a volume of 3");
    // A box of a single voxel, at the far corner.
    let corner = reader.read(2, [149, 9, 2], [1, 1, 1]).unwrap();
    assert_eq!(
        numbers(&corner),
        crop(&expected[2], [150, 10, 3], 3, [149, 9, 2], [1, 1, 1])
    );

    // An image in colour isn't a volume (P4.10c″), nor are other kinds; nor is what isn't there.
    let image = json!({ "kind": "image", "width": 1, "height": 1, "channels": 3, "sample": "u8" });
    let mut w = store
        .create_artifact(&id, new(image), maker(), None)
        .unwrap();
    w.pixels(0, Pixels::U8(vec![0, 0, 0])).unwrap();
    let image = w.finish().unwrap();
    let why = store.volume(&image.id).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::InvalidArgument, "{why}");
    assert_eq!(
        why.message(),
        format!(
            "artifact {} is an image of 3 channels: only one of one is read as a volume",
            image.id
        )
    );
    let report = json!({ "kind": "report", "markdown": "a" });
    let report = store
        .create_artifact(&id, new(report), maker(), None)
        .unwrap()
        .finish()
        .unwrap();
    let why = store.volume(&report.id).unwrap_err();
    assert!(
        why.message()
            .ends_with("is a report, not a volume or an image"),
        "{why}"
    );
    assert_eq!(
        store.volume("none").unwrap_err().kind(),
        ErrorKind::NotFound
    );
}

#[test]
fn a_volumes_levels_are_the_stores_and_its_planes_its_own_channels() {
    let scratch = Scratch::new();
    let (store, id, _) = store(&scratch);
    let write = |contents: Value, plane: Pixels| {
        let mut w = store.create_artifact(&id, new(contents), maker(), None)?;
        w.pixels(0, plane)?;
        w.finish()
    };
    let volume = json!({ "kind": "volume", "width": 2, "height": 1, "planes": 1, "sample": "u8" });
    let mut given = volume.clone();
    given["levels"] = json!([{ "size": [2, 1, 1], "scale": [1, 1, 1] }]);
    assert!(refused(write(given, Pixels::U8(vec![0; 2]))).ends_with("the store makes them"));
    let mut two = volume.clone();
    two["channels"] = json!(2);
    assert!(refused(write(two, Pixels::U8(vec![0; 4]))).ends_with("2 channels: there are 1 or 3"));
    let mut colour = volume.clone();
    colour["channels"] = json!(3);
    assert!(
        refused(write(colour, Pixels::U8(vec![0; 2])))
            .contains("part 0 has 2 samples of type U8: it takes 6 of type U8")
    );
    // Grey, as a volume was before P3.07a.
    let grey = write(volume, Pixels::U8(vec![4, 5])).unwrap();
    assert_eq!(grey.about["channels"], 1);
    assert_eq!(
        grey.about["levels"],
        json!([{ "size": [2, 1, 1], "scale": [1, 1, 1] }])
    );
}

#[test]
fn an_image_of_one_channel_is_a_volume_of_one_plane() {
    let scratch = Scratch::new();
    let (store, id, _) = store(&scratch);
    // A depth map's: heights in µm, not a number where unclear.
    let (w, h) = (5_u32, 3_u32);
    let heights: Vec<f32> = (0..w * h)
        .map(|i| {
            if i == 7 {
                f32::NAN
            } else {
                i as f32 * 0.5 - 2.0
            }
        })
        .collect();
    let about = json!({
        "kind": "image", "width": w, "height": h, "channels": 1, "sample": "f32",
        "pixel_size_um": 0.25,
    });
    let mut writer = store
        .create_artifact(&id, new(about), maker(), None)
        .unwrap();
    writer.pixels(0, Pixels::F32(heights.clone())).unwrap();
    let image = writer.finish().unwrap();

    let reader = store.volume(&image.id).unwrap();
    assert_eq!(reader.id(), image.id);
    assert_eq!(
        reader.levels(),
        [VolumeLevel {
            size: [w, h, 1],
            scale: [1, 1, 1]
        }]
    );
    assert_eq!(reader.channels(), 1);
    assert_eq!(reader.sample(), SampleType::F32);
    assert_eq!(reader.pixel_size_um(), Some(0.25));
    assert_eq!(reader.z_step_um(), None);
    // Its pixels, row by row, are the plane's voxels: the gap's too.
    let whole = reader.read(0, [0, 0, 0], [w, h, 1]).unwrap();
    let Pixels::F32(read) = &whole.voxels else {
        panic!("{:?}", whole.voxels)
    };
    let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(read), bits(&heights));
    // A box of it, and a column: x first, then y.
    let part = reader.read(0, [1, 1, 0], [3, 2, 1]).unwrap();
    let Pixels::F32(part) = &part.voxels else {
        panic!()
    };
    let expected: Vec<f32> = [6, 7, 8, 11, 12, 13].map(|i| heights[i]).to_vec();
    assert_eq!(bits(part), bits(&expected));
    // There is no second plane.
    let why = reader.read(0, [0, 0, 1], [1, 1, 1]).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::InvalidArgument, "{why}");
}
