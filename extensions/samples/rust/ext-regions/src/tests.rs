//! `samples.regions`, run without Tetera through the SDK's in-memory host.

use super::{Params, Regions, find};
use tetera_ext_sdk::artifact::{Contents, Place};
use tetera_ext_sdk::{Data, Node, prepare_in_memory, run_in_memory};

#[test]
fn pixels_that_touch_by_a_side_are_one_region() {
    // A U, joined at its foot; a pixel beside it; and one that touches only by a corner.
    let u = [
        9.0, 0.0, 9.0, 0.0, 9.0, //
        9.0, 0.0, 9.0, 0.0, 0.0, //
        9.0, 9.0, 9.0, 0.0, 9.0, //
    ];
    let found = find(&u, 5, 5.0);
    let areas: Vec<u64> = found.iter().map(|r| r.area).collect();
    assert_eq!(areas, [7, 1, 1]);
    assert_eq!((found[0].columns, found[0].rows), ([0, 2], [0, 2]));
    assert_eq!(found[0].sums, [7.0, 8.0, 63.0]);
    assert_eq!((found[2].columns, found[2].rows), ([4, 4], [2, 2]));
    // A J, whose foot is to the left of its first pixel.
    let j = [0.0, 0.0, 9.0, 0.0, 0.0, 9.0, 9.0, 9.0, 9.0];
    assert_eq!(find(&j, 3, 5.0).len(), 1);
    // A row's last pixel doesn't touch the next row's first.
    assert_eq!(find(&[0.0, 9.0, 9.0, 0.0], 2, 5.0).len(), 2);
    // At the level isn't above it; nor is what isn't a number.
    assert!(find(&[5.0, f64::NAN], 2, 5.0).is_empty());
}

#[test]
fn it_gives_the_image_and_makes_a_table_and_boxes() {
    let mut samples = vec![40_u8; 8 * 4 * 3];
    // Two by three pixels, as bright as their channels' mean; and one too small.
    for (x, y) in [(1, 1), (2, 1), (1, 2), (2, 2), (1, 3), (2, 3), (7, 3)] {
        samples[(y * 8 + x) * 3..][..3].copy_from_slice(&[100, 200, 255]);
    }
    let image = Data::U8 {
        width: 8,
        height: 4,
        channels: 3,
        samples,
    };
    let mut step = prepare_in_memory(&Regions, Params::default()).unwrap();
    let out = step.run(std::slice::from_ref(&image)).unwrap();
    assert_eq!(out, [image, Data::Scalar(1.0)]);
    let [table, boxes] = step.artifacts() else {
        panic!("not two: {:?}", step.artifacts())
    };
    assert_eq!((&*table.name, &*boxes.name), ("regions", "outlines"));
    let Contents::Table { columns, rows } = &table.contents else {
        panic!("{table:?}")
    };
    let names: Vec<&str> = columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["region", "area", "x", "y", "mean"]);
    assert_eq!(
        serde_json::json!(rows),
        serde_json::json!([[1, 6, 1.5, 2.0, 185.0]])
    );
    let Contents::Annotations {
        width,
        height,
        shapes,
    } = &boxes.contents
    else {
        panic!("{boxes:?}")
    };
    assert_eq!((*width, *height, shapes.len()), (8, 4, 1));
    let place = Place::Box {
        x: 1.0,
        y: 1.0,
        width: 2.0,
        height: 3.0,
    };
    assert_eq!((&shapes[0].at, &*shapes[0].label), (&place, "1"));
    assert_eq!(shapes[0].properties["area"], 6);
}

#[test]
fn other_samples_and_parameters_that_cant_be() {
    let params = |level, smallest| Params { level, smallest };
    let u16s = Data::U16 {
        width: 3,
        height: 1,
        channels: 1,
        samples: vec![4_000, 4_000, 0],
    };
    let out = run_in_memory(&Regions, params(2_000.0, 2), std::slice::from_ref(&u16s)).unwrap();
    assert_eq!(out, [u16s, Data::Scalar(1.0)]);
    let f32s = Data::F32 {
        width: 2,
        height: 1,
        channels: 1,
        samples: vec![0.5, f32::INFINITY],
    };
    let out = run_in_memory(&Regions, params(0.1, 3), std::slice::from_ref(&f32s)).unwrap();
    assert_eq!(out, [f32s, Data::Scalar(0.0)]);
    for wrong in [params(f64::NAN, 1), params(1.0, 0)] {
        assert!(Regions.prepare(wrong).is_err(), "{wrong:?}");
    }
    let why = run_in_memory(&Regions, Params::default(), &[Data::Scalar(1.0)]).unwrap_err();
    assert!(why.contains("it takes one image"), "{why}");
}
