//! The raster's grid, its order and its names; the autofocus's schedule; and the parameters
//! refused before a run. Each run on an instrument is `tetera-ext`'s tests (`tests/scans.rs`).

use super::*;
use serde_json::{Value, json};
use tetera_ext_sdk::Workflow;

/// A 10× field, µm.
const FIELD: [f64; 2] = [1_310.0, 870.0];

#[test]
fn a_grid_covers_its_rectangle_centred_on_it_its_tiles_sharing_the_overlap() {
    // 3,000 µm across: 1,310 and two steps of 1,179 cover 3,668, 334 over each side.
    let grid = Grid::new([[5_000.0, 2_000.0], [8_000.0, 2_500.0]], FIELD, 0.1).unwrap();
    assert_eq!(grid.tiles, [3, 1]);
    assert_eq!(grid.count(), 3);
    let [dx, dy] = grid.step;
    assert!((dx - 1_179.0).abs() < 1e-9 && (dy - 783.0).abs() < 1e-9);
    let [fx, fy] = grid.first;
    assert!((fx - (5_000.0 + 655.0 - 334.0)).abs() < 1e-9, "{fx}");
    // A rectangle within a field is one tile, on its middle.
    assert!((fy - 2_250.0).abs() < 1e-9, "{fy}");
    // The corners either way round.
    let back = Grid::new([[8_000.0, 2_500.0], [5_000.0, 2_000.0]], FIELD, 0.1).unwrap();
    assert_eq!(back, grid);
    // Exactly two steps and a field is three tiles, not four.
    let exact = Grid::new([[0.0, 0.0], [1_310.0 + 2.0 * 1_179.0, 0.0]], FIELD, 0.1).unwrap();
    assert_eq!(exact.tiles, [3, 1]);
    assert!((exact.first[0] - 655.0).abs() < 1e-9);
}

#[test]
fn a_grid_beyond_its_most_tiles_or_without_a_field_is_refused() {
    let wide = Grid::new([[0.0, 0.0], [1e12, 1e12]], FIELD, 0.0).unwrap_err();
    assert!(wide.contains("a raster takes 10000 at most"), "{wide}");
    // 100 × 100 is the most; 101 × 100 is too many.
    let x = |n: f64| 1_310.0 * n;
    let y = |n: f64| 870.0 * n;
    let most = Grid::new([[0.0, 0.0], [x(100.0), y(100.0)]], FIELD, 0.0).unwrap();
    assert_eq!(most.count(), MOST_TILES);
    let over = Grid::new([[0.0, 0.0], [x(101.0), y(100.0)]], FIELD, 0.0).unwrap_err();
    assert!(
        over.starts_with("101 × 100 tiles of 1310 × 870 µm"),
        "{over}"
    );
    for field in [[0.0, 870.0], [1_310.0, f64::NAN], [-1.0, 870.0]] {
        let why = Grid::new([[0.0, 0.0], [10.0, 10.0]], field, 0.1).unwrap_err();
        assert!(why.contains("there is no frame to tile with"), "{why}");
    }
}

#[test]
fn its_tiles_are_taken_row_by_row_up_y_each_row_along_x_and_named_for_their_place() {
    let grid = Grid {
        first: [100.0, 200.0],
        step: [10.0, 20.0],
        tiles: [3, 2],
    };
    let tiles = grid.tiles();
    let got: Vec<_> = tiles
        .iter()
        .map(|t| (t.row, t.col, t.at, t.name.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (0, 0, [100.0, 200.0], "r1c1"),
            (0, 1, [110.0, 200.0], "r1c2"),
            (0, 2, [120.0, 200.0], "r1c3"),
            (1, 0, [100.0, 220.0], "r2c1"),
            (1, 1, [110.0, 220.0], "r2c2"),
            (1, 2, [120.0, 220.0], "r2c3"),
        ]
    );
}

#[test]
fn a_tiles_row_and_column_are_as_wide_as_the_largest_of_each() {
    let grid = Grid {
        first: [0.0, 0.0],
        step: [1.0, 1.0],
        tiles: [12, 3],
    };
    let names: Vec<_> = grid.tiles().into_iter().map(|t| t.name).collect();
    assert_eq!(names.len(), 36);
    assert_eq!(names[0], "r1c01");
    assert_eq!(names[11], "r1c12");
    assert_eq!(names[35], "r3c12");
    let tall = Grid {
        tiles: [2, 100],
        ..grid
    };
    let names: Vec<_> = tall.tiles().into_iter().map(|t| t.name).collect();
    assert_eq!([&names[0], &names[199]], ["r001c1", "r100c2"]);
}

#[test]
fn the_autofocus_is_at_the_first_tile_by_default_or_every_so_many() {
    let at = |a: Autofocus| (0..7).filter(|&i| a.at(i)).collect::<Vec<_>>();
    assert_eq!(Autofocus::default(), Autofocus::First);
    assert_eq!(at(Autofocus::First), [0]);
    assert_eq!(at(Autofocus::Never), [] as [u64; 0]);
    assert_eq!(at(Autofocus::Every { tiles: 3 }), [0, 3, 6]);
    assert_eq!(at(Autofocus::Every { tiles: 1 }), [0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(at(Autofocus::Every { tiles: 0 }), [] as [u64; 0]);
    let read = |v: Value| serde_json::from_value::<Autofocus>(v).unwrap();
    assert_eq!(
        read(json!({ "at": "every", "tiles": 4 })),
        Autofocus::Every { tiles: 4 }
    );
    assert_eq!(read(json!({ "at": "never" })), Autofocus::Never);
}

#[test]
fn a_place_below_is_by_the_approach_in_x_and_y() {
    let at = Position {
        x: 100.0,
        y: 50.0,
        z: 3.0,
    };
    let from = below(at, 20.0);
    assert_eq!([from.x, from.y, from.z], [80.0, 30.0, 3.0]);
}

/// A raster's parameters, with `change` made to them.
fn raster(change: Value) -> Result<(), String> {
    let mut params = json!({
        "project": "p", "name": "r",
        "x0": 0.0, "y0": 0.0, "x1": 3_000.0, "y1": 2_000.0, "overlap": 0.1,
    });
    for (k, v) in change.as_object().unwrap() {
        params[k] = v.clone();
    }
    let params: RasterParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
    Raster.check(&params)
}

#[test]
fn a_rasters_parameters_are_checked_before_its_run() {
    assert_eq!(raster(json!({})), Ok(()));
    assert_eq!(
        raster(json!({ "z": 120.0, "approach_um": 0.0, "settle_ms": 0.0 })),
        Ok(())
    );
    assert_eq!(raster(json!({ "overlap": 0.5 })), Ok(()));
    for (change, why) in [
        (
            json!({ "name": " " }),
            "its project and its name aren't blank",
        ),
        (
            json!({ "project": "" }),
            "its project and its name aren't blank",
        ),
        (
            json!({ "overlap": 0.6 }),
            "its overlap is 0 to 0.5, not 0.6",
        ),
        (
            json!({ "overlap": -0.1 }),
            "its overlap is 0 to 0.5, not -0.1",
        ),
        (
            json!({ "autofocus": { "at": "every", "tiles": 0 } }),
            "it autofocuses every tile or more, not every 0",
        ),
        (
            json!({ "approach_um": -1.0 }),
            "its approach is 0 µm or more, not -1",
        ),
        (
            json!({ "settle_ms": -5.0 }),
            "its settle is 0 ms or more, not -5",
        ),
    ] {
        assert_eq!(raster(change.clone()), Err(why.to_owned()), "{change}");
    }
    // What JSON can't say is said by its reader; what it can, but isn't a number, is refused.
    let mut odd = serde_json::from_value::<RasterParams>(json!({
        "project": "p", "name": "r", "x0": 0, "y0": 0, "x1": 1, "y1": 1, "overlap": 0.1,
    }))
    .unwrap();
    odd.x1 = f64::INFINITY;
    assert_eq!(
        Raster.check(&odd),
        Err("its corners, (0, 0) and (inf, 1) µm, are numbers".into())
    );
    odd.x1 = 1.0;
    odd.z = Some(f64::NAN);
    assert_eq!(Raster.check(&odd), Err("its z is a number, not NaN".into()));
    odd.z = None;
    odd.approach_um = Some(f64::NAN);
    assert_eq!(
        Raster.check(&odd),
        Err("its approach is 0 µm or more, not NaN".into())
    );
    odd.approach_um = None;
    odd.settle_ms = Some(f64::INFINITY);
    assert_eq!(
        Raster.check(&odd),
        Err("its settle is 0 ms or more, not inf".into())
    );
    let unknown = raster(json!({ "rows": "back" })).unwrap_err();
    assert!(unknown.contains("unknown field `rows`"), "{unknown}");
}

/// Places named `names`, each at 1,000 µm in x and y.
fn places(names: &[&str]) -> Vec<Place> {
    names
        .iter()
        .map(|&name| Place {
            name: name.to_owned(),
            x: 1_000.0,
            y: 1_000.0,
            z: None,
        })
        .collect()
}

/// Positions' parameters, of `places`.
fn positions(places: Vec<Place>) -> PositionsParams {
    PositionsParams {
        project: "p".into(),
        name: "ten".into(),
        places,
        autofocus: true,
        approach_um: None,
        settle_ms: None,
    }
}

#[test]
fn a_list_of_places_is_checked_before_its_run() {
    let fine = positions(places(&["A1", "B2"]));
    assert_eq!(Positions.check(&fine), Ok(()));
    let long = "é".repeat(MAX);
    assert_eq!(Positions.check(&positions(places(&[&long]))), Ok(()));
    let most: Vec<String> = (0..MOST_PLACES).map(|n| n.to_string()).collect();
    let most: Vec<&str> = most.iter().map(String::as_str).collect();
    assert_eq!(Positions.check(&positions(places(&most))), Ok(()));
    let over: Vec<String> = (0..=MOST_PLACES).map(|n| n.to_string()).collect();
    let over: Vec<&str> = over.iter().map(String::as_str).collect();
    let too_long = "é".repeat(MAX + 1);
    for (params, why) in [
        (
            positions(vec![]),
            "its places are from 1 to 1000, not 0".to_owned(),
        ),
        (
            positions(places(&over)),
            "its places are from 1 to 1000, not 1001".to_owned(),
        ),
        (
            positions(places(&["A1", " "])),
            "place 2's name, \" \": a name is up to 64 characters, not blank".to_owned(),
        ),
        (
            positions(places(&[&too_long])),
            format!("place 1's name, {too_long:?}: a name is up to 64 characters, not blank"),
        ),
        (
            positions(places(&["A1", "B2", "A1"])),
            "two places are named \"A1\"".to_owned(),
        ),
        (
            PositionsParams {
                name: "".into(),
                ..fine.clone()
            },
            "its project and its name aren't blank".to_owned(),
        ),
        (
            PositionsParams {
                settle_ms: Some(-1.0),
                ..fine.clone()
            },
            "its settle is 0 ms or more, not -1".to_owned(),
        ),
    ] {
        assert_eq!(Positions.check(&params), Err(why));
    }
    for (x, y, z) in [
        (f64::NAN, 0.0, None),
        (0.0, f64::INFINITY, None),
        (0.0, 0.0, Some(f64::NAN)),
    ] {
        let mut odd = places(&["A1"]);
        odd[0] = Place {
            x,
            y,
            z,
            ..odd[0].clone()
        };
        let why = Positions.check(&positions(odd)).unwrap_err();
        assert!(why.ends_with("its coordinates are numbers"), "{why}");
    }
}

/// The most characters in a name.
const MAX: usize = tetera_ext_sdk::instrument::MAX_NAME;

#[test]
fn a_place_is_read_with_its_z_or_without() {
    let read: PositionsParams = serde_json::from_value(json!({
        "project": "p", "name": "n",
        "places": [{ "name": "A", "x": 1, "y": 2 }, { "name": "B", "x": 3, "y": 4, "z": 5 }],
    }))
    .unwrap();
    assert_eq!(read.places[0].z, None);
    assert_eq!(read.places[1].z, Some(5.0));
    assert!(!read.autofocus, "not unless asked");
    // A place is written back as it was read, into the plan.
    assert_eq!(
        serde_json::to_value(&read.places).unwrap(),
        json!([{ "name": "A", "x": 1.0, "y": 2.0 }, { "name": "B", "x": 3.0, "y": 4.0, "z": 5.0 }])
    );
    let unknown = serde_json::from_value::<Place>(json!({ "name": "A", "x": 1, "y": 2, "w": 3 }));
    assert!(unknown.is_err());
}

#[test]
fn both_workflows_are_described() {
    assert_eq!(Raster.descriptor().id, "scans.raster");
    assert_eq!(Positions.descriptor().id, "scans.positions");
}
