//! The grid, the stacks' planes and their names; focus tracking's prediction and its checks;
//! and the parameters refused before a run. Each run on an instrument is `tetera-ext`'s tests
//! (`tests/zstack.rs`).

use super::*;
use tetera_ext_sdk::Workflow;

#[test]
fn its_tiles_are_taken_row_by_row_up_y_each_along_x_and_named_for_their_place() {
    let got = tiles([100.0, 200.0], [10.0, 20.0], [3, 2]);
    let places: Vec<([f64; 2], &str)> = got.iter().map(|t| (t.at, t.name.as_str())).collect();
    assert_eq!(
        places,
        [
            ([100.0, 200.0], "r1c1"),
            ([110.0, 200.0], "r1c2"),
            ([120.0, 200.0], "r1c3"),
            ([100.0, 220.0], "r2c1"),
            ([110.0, 220.0], "r2c2"),
            ([120.0, 220.0], "r2c3"),
        ]
    );
    assert_eq!((got[4].row, got[4].col), (1, 1));
    // Each as wide as the largest.
    let wide = tiles([0.0, 0.0], [1.0, 1.0], [12, 3]);
    assert_eq!(wide[0].name, "r1c01");
    assert_eq!(wide.last().unwrap().name, "r3c12");
}

#[test]
fn a_stacks_planes_are_a_step_apart_from_below_its_focus_to_above_it() {
    let zs = planes(1_000.0, 0.5, 11);
    assert_eq!(zs.len(), 11);
    assert_eq!((zs[0], zs[5], zs[10]), (997.5, 1_000.0, 1_002.5));
    assert!(zs.windows(2).all(|w| (w[1] - w[0] - 0.5).abs() < 1e-12));
    assert_eq!(planes(7.0, 2.0, 1), [7.0]);
    assert_eq!(planes(7.0, 2.0, 3), [5.0, 7.0, 9.0]);
    // Each frame named for its tile and plane, from 1, as wide as the most.
    assert_eq!(frame_name("r1c2", 2, 11), "r1c2 z03");
    assert_eq!(frame_name("r1c2", 10, 11), "r1c2 z11");
    assert_eq!(frame_name("r1c1", 0, 3), "r1c1 z1");
}

/// A tilted plane's z, µm: 1,000 at the origin, rising 3 µm a mm in x and 2 in y.
fn tilted(at: [f64; 2]) -> f64 {
    1_000.0 + 0.003 * at[0] + 0.002 * at[1]
}

#[test]
fn the_focus_is_none_before_one_is_found_then_the_nearest_tiles_then_a_planes() {
    let mut t = Tracker::new(4, 3.4);
    assert_eq!(t.predict([0.0, 0.0]), None, "none found");
    // One: its focus everywhere.
    t.keep([0.0, 0.0], 1_000.0, None);
    assert_eq!(t.predict([5_000.0, 5_000.0]), Some(1_000.0));
    // Two: the nearest's.
    t.keep([1_000.0, 0.0], 1_003.0, Some(1_000.0));
    assert_eq!(t.predict([300.0, 400.0]), Some(1_000.0));
    assert_eq!(t.predict([700.0, -400.0]), Some(1_003.0));
    // Equally near both: the first found.
    assert_eq!(t.predict([500.0, 0.0]), Some(1_000.0));
    // Nearest by both x and y: (0, 1,000) is 1,000 µm from the first, 906 from the second.
    let mut apart = Tracker::new(4, 3.4);
    apart.keep([0.0, 0.0], 1_000.0, None);
    apart.keep([900.0, 900.0], 1_003.0, None);
    assert_eq!(apart.predict([0.0, 1_000.0]), Some(1_003.0));
    // Three or more, not on a line: the plane through them, exact on a plane.
    let mut many = Tracker::new(4, 3.4);
    for at in [
        [0.0, 0.0],
        [1_000.0, 0.0],
        [0.0, 1_000.0],
        [2_000.0, 1_500.0],
    ] {
        many.keep(at, tilted(at), None);
    }
    for at in [[3_000.0, 3_000.0], [-500.0, 200.0], [1_234.0, 567.0]] {
        let z = many.predict(at).unwrap();
        assert!((z - tilted(at)).abs() < 1e-9, "{at:?}: {z}");
    }
    // The least squares' plane through points off it: the mean's z at their middle, and the
    // tilt of the points' own.
    let noisy = [
        ([0.0, 0.0], 1_000.5),
        ([1_000.0, 0.0], 1_002.5),
        ([0.0, 1_000.0], 1_001.5),
        ([1_000.0, 1_000.0], 1_004.5),
    ];
    let z = plane(&noisy, [500.0, 500.0]);
    assert!((z - 1_002.25).abs() < 1e-9, "{z}");
    let slope_x = plane(&noisy, [1_500.0, 500.0]) - z;
    // Over a mm in x: the right column 2 and 3 µm above the left, 2.5 on average.
    assert!((slope_x - 2.5).abs() < 1e-9, "{slope_x}");
}

#[test]
fn foci_on_a_line_predict_along_it_and_level_across_it_and_at_a_point_their_mean() {
    // A first row: along x, and nothing to say of y.
    let row: Vec<Found> = [0.0, 600.0, 1_200.0]
        .iter()
        .map(|&x| ([x, 50.0], tilted([x, 50.0])))
        .collect();
    let z = plane(&row, [1_800.0, 50.0]);
    assert!((z - tilted([1_800.0, 50.0])).abs() < 1e-9, "{z}");
    let across = plane(&row, [1_800.0, 650.0]);
    assert!((across - z).abs() < 1e-9, "level across: {across} {z}");
    // A column: along y.
    let column: Vec<Found> = [0.0, 600.0, 1_200.0]
        .iter()
        .map(|&y| ([50.0, y], tilted([50.0, y])))
        .collect();
    let z = plane(&column, [50.0, 1_800.0]);
    assert!((z - tilted([50.0, 1_800.0])).abs() < 1e-9, "{z}");
    // A diagonal, its points on a line neither x nor y.
    let diagonal: Vec<Found> = [0.0, 600.0, 1_200.0]
        .iter()
        .map(|&s| ([s, 2.0 * s], tilted([s, 2.0 * s])))
        .collect();
    let z = plane(&diagonal, [1_800.0, 3_600.0]);
    assert!((z - tilted([1_800.0, 3_600.0])).abs() < 1e-9, "{z}");
    let across = plane(&diagonal, [1_800.0 + 200.0, 3_600.0 - 100.0]);
    assert!((across - z).abs() < 1e-9, "level across: {across} {z}");
    // Nearly on a line, a row with one focus off it: a line while it is off by less than about
    // a five-hundredth of the row, level across within a tenth of the 1.2 µm the tilt across
    // would add; and a plane when by more. A row a millimetre long, or ten.
    for length in [1_200.0, 12_000.0] {
        let off = |by: f64| -> Vec<Found> {
            [0.0, 0.5, 1.0]
                .iter()
                .zip([0.0, 0.0, by * length])
                .map(|(&s, dy)| ([s * length, 50.0 + dy], tilted([s * length, 50.0 + dy])))
                .collect()
        };
        let beyond = [1.5 * length, 650.0];
        let level = tilted([1.5 * length, 50.0]);
        let line = plane(&off(5e-4), beyond);
        assert!(
            (line - level).abs() < 0.1,
            "{length}: a line, level across: {line}"
        );
        let tilt = plane(&off(5e-3), beyond);
        assert!(
            (tilt - tilted(beyond)).abs() < 1e-6,
            "{length}: a plane: {tilt}"
        );
    }
    // All at one place: their mean.
    let one = [([5.0, 5.0], 1.0), ([5.0, 5.0], 2.0), ([5.0, 5.0], 6.0)];
    assert_eq!(plane(&one, [100.0, 100.0]), 3.0);
}

#[test]
fn a_check_is_due_until_a_focus_is_found_every_so_many_tiles_and_after_a_miss() {
    // A depth of field of 4 µm: a miss is more than 1 µm off.
    let mut t = Tracker::new(3, 4.0);
    assert!(t.due(0) && t.due(1) && t.due(5), "none found: every tile");
    t.none();
    assert!(t.due(1), "still none found");
    // Until three are found, for a plane: every tile.
    t.keep([0.0, 0.0], 1_000.0, None);
    assert!(t.due(1) && t.due(2), "one found");
    t.keep([5.0, 0.0], 1_000.0, Some(1_000.0));
    assert!(t.due(1) && t.due(2), "two found");
    t.keep([8.0, 0.0], 1_000.0, Some(1_000.0));
    let due: Vec<u64> = (1..10).filter(|&i| t.due(i)).collect();
    assert_eq!(due, [3, 6, 9], "every third");
    // Within a quarter of the depth of field: no miss.
    t.keep([10.0, 0.0], 1_001.0, Some(1_000.0));
    assert!(!t.due(4));
    // More than a quarter: the next tile is checked, whenever it is.
    t.keep([20.0, 0.0], 1_002.5, Some(1_001.0));
    assert!(t.due(4) && t.due(5) && t.due(7));
    // Below the prediction counts too.
    t.keep([30.0, 0.0], 1_001.0, Some(1_002.5));
    assert!(t.due(4));
    // A check that hits clears it.
    t.keep([40.0, 0.0], 1_001.2, Some(1_001.0));
    assert!(!t.due(4));
    // As does one that finds nothing.
    t.keep([50.0, 0.0], 1_005.0, Some(1_001.0));
    assert!(t.due(4));
    t.none();
    assert!(!t.due(4));
    assert_eq!(t.found().len(), 8);
    // Every 0 is taken as every 1.
    let zero = Tracker::new(0, 4.0);
    assert!(Tracker::new(1, 4.0).due(7) && zero.due(7));
}

fn params(change: serde_json::Value) -> Result<(), String> {
    let mut asked = serde_json::json!({
        "project": "p", "name": "stacks", "x": 5_000.0, "y": 4_000.0, "tiles": [4, 4],
    });
    for (k, v) in change.as_object().unwrap() {
        asked[k] = v.clone();
    }
    let params: TiledParams = serde_json::from_value(asked).map_err(|e| e.to_string())?;
    Tiled.check(&params)
}

#[test]
fn its_parameters_are_checked_before_its_run() {
    assert_eq!(params(serde_json::json!({})), Ok(()));
    let edges = serde_json::json!({
        "planes": 101, "tiles": [1, 99], "overlap": 0.5, "step_um": 100.0, "check_every": 1,
        "check_range": 20.0, "approach_um": 0.0, "settle_ms": 0.0, "z": 1_002.0,
    });
    assert_eq!(params(edges), Ok(()));
    let most = serde_json::json!({ "tiles": [100, 100], "planes": 1 });
    assert_eq!(params(most), Ok(()), "10,000 frames");
    for (change, why) in [
        (serde_json::json!({ "name": " " }), "aren't blank"),
        (serde_json::json!({ "project": "" }), "aren't blank"),
        (serde_json::json!({ "tiles": [0, 4] }), "1 or more each way"),
        (serde_json::json!({ "tiles": [4, 0] }), "1 or more each way"),
        (serde_json::json!({ "planes": 10 }), "odd, from 1 to 101"),
        (serde_json::json!({ "planes": 0 }), "odd, from 1 to 101"),
        (serde_json::json!({ "planes": 103 }), "odd, from 1 to 101"),
        (
            serde_json::json!({ "tiles": [1, 100], "planes": 101 }),
            "10000 at most",
        ),
        (
            serde_json::json!({ "tiles": [10, 10], "planes": 101 }),
            "10000 at most",
        ),
        (
            serde_json::json!({ "overlap": 0.51 }),
            "overlap is 0 to 0.5",
        ),
        (
            serde_json::json!({ "overlap": -0.1 }),
            "overlap is 0 to 0.5",
        ),
        (serde_json::json!({ "step_um": 0.0 }), "step is more than 0"),
        (
            serde_json::json!({ "step_um": 100.5 }),
            "step is more than 0",
        ),
        (serde_json::json!({ "check_every": 0 }), "not every 0"),
        (serde_json::json!({ "check_range": 0.0 }), "a check's range"),
        (
            serde_json::json!({ "check_range": 20.5 }),
            "a check's range",
        ),
        (
            serde_json::json!({ "approach_um": -1.0 }),
            "approach is 0 µm or more",
        ),
        (
            serde_json::json!({ "settle_ms": -1.0 }),
            "settle is 0 ms or more",
        ),
    ] {
        let got = params(change.clone()).unwrap_err();
        assert!(got.contains(why), "{change}: {got}");
    }
    // NaN as JSON is null: a z, a step and a range that aren't numbers, given as numbers.
    let nan = TiledParams {
        z: Some(f64::NAN),
        ..serde_json::from_value(serde_json::json!({
            "project": "p", "name": "s", "x": 0.0, "y": 0.0, "tiles": [1, 1],
        }))
        .unwrap()
    };
    assert!(Tiled.check(&nan).unwrap_err().contains("its z is a number"));
    let nowhere = TiledParams {
        x: f64::NAN,
        z: None,
        ..nan.clone()
    };
    assert!(Tiled.check(&nowhere).unwrap_err().contains("is a place"));
    for bad in [
        TiledParams {
            step_um: Some(f64::NAN),
            ..nan.clone()
        },
        TiledParams {
            check_range: Some(f64::NAN),
            z: None,
            ..nan.clone()
        },
    ] {
        assert!(Tiled.check(&bad).is_err(), "{bad:?}");
    }
    // Unknown parameters are refused as they are read.
    assert!(params(serde_json::json!({ "plane": 11 })).is_err());
}

#[test]
fn it_is_described() {
    let d = Tiled.descriptor();
    assert_eq!(d.id, "zstack.tiled");
}
