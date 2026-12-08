//! The workflow `histo.scan` (P3.09b′), through the host, on the pretend: the tiles over the
//! tissue alone, fewer than the grid's, each at the focus map's z, in a dataset of the region's,
//! stitched where the stage put them; glass alone scanning nothing; and a cancel in each stage
//! keeping what was done before it.

use super::*;
use tetera_core::ErrorKind;

/// A scan of the overview's rectangle, from (0, 0) to (600, 400) µm, with `more`.
fn scan(more: Json) -> Json {
    let mut p = json!({ "overview": overview(json!({})) });
    p.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    p
}

/// Where the stage moved after the camera was set unbinned: the scan's tiles.
fn tiles_moved(pretend: &Pretend) -> Vec<[f64; 3]> {
    let from = pretend
        .did
        .iter()
        .position(|d| *d == Did::Camera(Some(1)))
        .expect("the camera set unbinned");
    pretend.did[from..]
        .iter()
        .filter_map(|d| match d {
            Did::Move(at) => Some(*at),
            _ => None,
        })
        .collect()
}

/// The pretend's slide with both discs, a rectangle from (0, 0) to (1,200, 400) µm, cancelled
/// at the progress that says `at`: the run's error, and the pretend.
fn cancelled_at(at: &'static str) -> (Error, Pretend) {
    let mut pretend = Pretend::new(true);
    pretend.discs.push(SECOND);
    pretend.cancel_at = Some(at);
    let p = json!({ "overview": overview(json!({ "x0": 1_200.0 })), "radius_px": 3.0 });
    let why = pretend.run_as("histo.scan", p).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled, "at {at:?}: {why}");
    (why, pretend)
}

#[test]
fn a_scan_takes_the_tiles_over_the_tissue_alone_each_at_the_maps_z_and_stitches_them() {
    let mut pretend = Pretend::new(true);
    let done = pretend
        .run_as("histo.scan", scan(json!({ "radius_px": 3.0 })))
        .unwrap();
    // The overview binned, then the slide kept before the camera is set unbinned for the tiles.
    assert_eq!(pretend.did[0], Did::Camera(Some(2)));
    assert_eq!(pretend.begun[0], "slide");
    let moved = tiles_moved(&pretend);
    let taken = moved.len();
    assert_eq!(done["grid"], 36, "6 × 6 tiles over the whole rectangle");
    assert_eq!(done["tiles"], taken);
    assert!(taken > 0 && taken < 36, "{taken}");
    let after = pretend
        .did
        .iter()
        .rposition(|d| *d == Did::Camera(Some(1)))
        .unwrap();
    assert_eq!(
        pretend.did[after..]
            .iter()
            .filter(|d| **d == Did::Snap)
            .count(),
        taken
    );
    // Each tile's field, 120 × 80 µm, reaches the disc, give or take an overview's pixel; and
    // each is at the surface's z, as the map is the surface (P3.09a′).
    let (middle, radius) = DISC;
    for &[x, y, z] in &moved {
        let dx = ((x - middle[0]).abs() - 60.0).max(0.0);
        let dy = ((y - middle[1]).abs() - 40.0).max(0.0);
        assert!(
            dx.hypot(dy) <= radius + 5.0,
            "a tile at ({x}, {y}) on glass"
        );
        assert!((z - surface(x, y)).abs() < 1e-6, "at ({x}, {y}): {z}");
    }
    // The region's dataset: its tiles in order, named by their row and column, with its plan.
    assert_eq!(pretend.datasets.len(), 2);
    let region = &pretend.datasets[1];
    assert_eq!(region.new.name, "overview, region 1");
    assert!(region.writer.is_none(), "the region's dataset finished");
    let at: Vec<[f64; 3]> = region.frames.iter().map(|(_, p)| [p.x, p.y, p.z]).collect();
    assert_eq!(at, moved);
    let plan = region.new.plan.clone().unwrap();
    assert_eq!(
        (&plan["region"], &plan["overlap"]),
        (&json!(1), &json!(0.1))
    );
    assert_eq!(plan["tiles"], json!(moved));
    let names = &pretend.names[pretend.names.len() - taken..];
    let width = names[0].len();
    for name in names {
        let (row, col) = name[1..].split_once('c').unwrap();
        assert!(name.starts_with('r') && name.len() == width, "{names:?}");
        assert!(
            row.parse::<usize>().is_ok() && col.parse::<usize>().is_ok(),
            "{name}"
        );
    }
    let mut unique = names.to_vec();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), taken, "{names:?}");
    // Its result: the stitch's, its mosaic's corner on the stage putting each tile's middle
    // where the stage was, within the stitch's radius, and on average exactly.
    let result = &done["regions"][0];
    assert_eq!(done["regions"].as_array().unwrap().len(), 1);
    assert_eq!(
        (&result["region"], &result["tiles"]),
        (&json!(1), &json!(taken))
    );
    assert_eq!(result["dataset"], region.id);
    assert_eq!(result["pixel_size_um"], 1.0);
    assert_eq!(
        result["z_um"],
        json!(moved.iter().map(|m| m[2]).collect::<Vec<_>>())
    );
    assert_eq!(done["overview"]["regions"][0]["x"], result["x"]);
    assert_eq!(done["overview"]["regions"][0]["y"], result["y"]);
    let corner: [f64; 2] = serde_json::from_value(result["corner_um"].clone()).unwrap();
    let places: Vec<[f64; 2]> = serde_json::from_value(result["places"].clone()).unwrap();
    assert_eq!(places.len(), taken);
    let mut mean = [0.0; 2];
    for (i, (place, at)) in places.iter().zip(&moved).enumerate() {
        let off = [0, 1].map(|k| corner[k] + place[k] + f64::from(SENSOR[k]) / 2.0 - at[k]);
        assert!(off.iter().all(|o| o.abs() <= 3.0), "tile {i}: {off:?}");
        mean = [0, 1].map(|k| mean[k] + off[k] / taken as f64);
    }
    assert!(mean.iter().all(|m| m.abs() < 1e-9), "{mean:?}");
    let pairs = result["used"].as_u64().unwrap() + result["unsure"].as_u64().unwrap();
    assert_eq!(result["missed"], 0, "{result}");
    assert!(pairs > 0, "{result}");
    // What is kept: the overview's with its dataset, and the slide; the mosaic and its tables
    // with the region's.
    let overview = pretend.datasets[0].id.clone();
    assert_eq!(done["overview"]["dataset"], overview);
    assert_eq!(
        pretend.finished(&overview),
        [
            "focus_map",
            "focus_points",
            "overview",
            "regions",
            "slide",
            "summary",
            "tissue"
        ]
    );
    assert_eq!(
        pretend.finished(&region.id),
        ["overview, region 1", "pairs", "tiles"]
    );
    assert_eq!(pretend.begun, ["slide", "overview, region 1"]);
    let ids: Vec<&Json> = vec![&done["slide"], &result["mosaic"], &result["tables"][0]];
    assert!(ids.iter().all(|id| id.is_string()), "{done}");
    // Its progress rises: the overview's to a quarter, then the region's tiles to 0.7, a tile
    // at a time, then its stitch to the end.
    let told = &pretend.progress;
    assert!(told.windows(2).all(|w| w[0].0 <= w[1].0), "{told:?}");
    let overview_said = told
        .iter()
        .take_while(|(_, m)| m.starts_with("the overview: "))
        .count();
    assert!(
        told[..overview_said]
            .iter()
            .all(|(d, _)| *d <= 0.25 + 1e-12)
    );
    let tiles_said: Vec<&(f64, String)> = told[overview_said..].iter().take(taken).collect();
    for (k, (done, message)) in tiles_said.iter().enumerate() {
        assert_eq!(
            *message,
            format!("region 1 of 1: tile {} of {taken}", k + 1)
        );
        let want = 0.25 + 0.75 * 0.6 * (k + 1) as f64 / taken as f64;
        assert!((done - want).abs() < 1e-12, "{done} for {want}");
    }
    let stitch_said = &told[overview_said + taken..];
    assert!(
        stitch_said[0]
            .1
            .starts_with("region 1 of 1: placing: tile 1 of")
    );
    let (last, message) = stitch_said.last().unwrap();
    assert!(
        message.starts_with("region 1 of 1: blending: "),
        "{message}"
    );
    assert!((last - 1.0).abs() < 1e-12, "{last}");
}

#[test]
fn a_scans_parameters_out_of_range_are_refused_before_the_first_move() {
    let mut pretend = Pretend::new(true);
    let e = pretend
        .run_as("histo.scan", scan(json!({ "overlap": 0.6 })))
        .unwrap_err();
    assert!(
        e.message()
            .contains("the tiles' overlap is 0.05 to 0.5, not 0.6"),
        "{e}"
    );
    assert!(pretend.did.is_empty() && pretend.datasets.is_empty());
}

#[test]
fn a_scan_of_glass_alone_takes_no_tile_and_keeps_the_slide() {
    let mut pretend = Pretend::new(false);
    let done = pretend.run_as("histo.scan", scan(json!({}))).unwrap();
    assert_eq!((&done["tiles"], &done["regions"]), (&json!(0), &json!([])));
    assert_eq!(done["grid"], 36);
    assert!(tiles_moved(&pretend).is_empty());
    assert_eq!(pretend.datasets.len(), 1, "no region's dataset");
    let overview = pretend.datasets[0].id.clone();
    assert!(pretend.finished(&overview).contains(&"slide".to_owned()));
    assert_eq!(pretend.begun, ["slide"]);
}

#[test]
fn a_scan_cancelled_in_each_stage_keeps_what_was_done_before_it() {
    // During the overview's tiles: nothing kept, nor the camera unbinned.
    let (_, pretend) = cancelled_at("the overview: tile 3 of");
    assert_eq!(pretend.datasets.len(), 1);
    assert!(
        pretend.datasets[0].writer.is_some(),
        "the overview's unfinished"
    );
    assert!(pretend.kept.is_empty() && pretend.begun.is_empty());
    assert!(!pretend.did.contains(&Did::Camera(Some(1))));
    // During the focus map: the overview, its tissue and regions kept, as soon as found.
    let (_, pretend) = cancelled_at("the overview: focus point 2 of");
    let overview = pretend.datasets[0].id.clone();
    assert_eq!(
        pretend.finished(&overview),
        ["overview", "regions", "tissue"]
    );
    assert!(!pretend.did.contains(&Did::Camera(Some(1))));
    // During the first region's stitch: its dataset finished, its mosaic not.
    let (_, pretend) = cancelled_at("region 1 of 2: blending");
    assert_eq!(pretend.datasets.len(), 2);
    let overview = pretend.datasets[0].id.clone();
    assert_eq!(
        pretend.finished(&overview),
        [
            "focus_map",
            "focus_points",
            "overview",
            "regions",
            "slide",
            "summary",
            "tissue"
        ]
    );
    let first = &pretend.datasets[1];
    assert!(first.writer.is_none() && !first.frames.is_empty());
    assert!(
        pretend.finished(&first.id).is_empty(),
        "no mosaic, nor tables"
    );
    // During the second region's tiles: the first region's mosaic and tables kept.
    let (_, pretend) = cancelled_at("region 2 of 2: tile 1 of");
    assert_eq!(pretend.datasets.len(), 3);
    let first = &pretend.datasets[1];
    assert_eq!(
        pretend.finished(&first.id),
        ["overview, region 1", "pairs", "tiles"]
    );
    let second = &pretend.datasets[2];
    assert_eq!(second.new.name, "overview, region 2");
    assert_eq!(second.frames.len(), 1);
    assert!(second.writer.is_some(), "the second region's unfinished");
}
