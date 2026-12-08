//! The histo scan's own (P3.09b′): the tiles whose fields hold tissue, against a search the
//! long way over masks drawn by hand; a mosaic's corner on the stage; each region's share of
//! the progress; and the parameters.

use super::{close, mask};
use crate::grid::{Rect, Tile, tiles};
use crate::overview::Overview;
use crate::scan::{
    SURVEY, ScanParams, bands, corner, extent, holds_tissue, over_tissue, shares, tile_name,
};
use serde_json::json;

/// An overview of `size` pixels of 10 µm from (1,000, 500) µm.
fn overview(size: [usize; 2]) -> Overview {
    let [w, h] = size.map(|s| s as f64 * 10.0);
    Overview::new(Rect::new(1_000.0, 500.0, 1_000.0 + w, 500.0 + h), 10.0).unwrap()
}

/// Whether the field `field` about `at` holds tissue, by every pixel's middle in turn.
fn holds_by_search(at: [f64; 2], field: [f64; 2], o: &Overview, mask: &[bool]) -> bool {
    (0..mask.len()).any(|i| {
        let m = o.middle(i);
        mask[i] && (0..2).all(|k| (m[k] - at[k]).abs() <= field[k] / 2.0)
    })
}

#[test]
fn a_field_holds_tissue_when_a_pixels_middle_lies_within_it_edges_and_all() {
    let (m, size) = mask(&[
        "..........",
        "..........",
        "..........",
        "....#.....",
        "..........",
    ]);
    let o = overview(size);
    // The tissue's pixel, column 4 of row 3, has its middle at (1,045, 535) µm.
    assert_eq!(o.middle(3 * 10 + 4), [1_045.0, 535.0]);
    let holds = |x: f64, y: f64, field: [f64; 2]| holds_tissue([x, y], field, &o, &m);
    assert!(holds(1_045.0, 535.0, [5.0, 5.0]), "the middle alone");
    // Its middle on the field's edge counts; a hair beyond it doesn't.
    assert!(holds(1_035.0, 535.0, [20.0, 20.0]));
    assert!(holds(1_045.0, 545.0, [20.0, 20.0]));
    assert!(!holds(1_034.9, 535.0, [20.0, 20.0]));
    assert!(!holds(1_045.0, 524.9, [20.0, 20.0]));
    // Beyond the overview, and covering it all.
    assert!(!holds(0.0, 0.0, [100.0, 100.0]));
    assert!(!holds(5_000.0, 5_000.0, [100.0, 100.0]));
    assert!(holds(1_050.0, 525.0, [1_000.0, 1_000.0]));
    // No tissue, no field holds any.
    let glass = vec![false; m.len()];
    assert!(!holds_tissue(
        [1_045.0, 535.0],
        [1_000.0, 1_000.0],
        &o,
        &glass
    ));
    // A field over the overview's right edge reads no pixel of the next row, and one over its
    // bottom edge no pixel beyond the last row.
    let (m, size) = mask(&["..........", "#........."]);
    let o = overview(size);
    assert!(!holds_tissue([1_100.0, 505.0], [20.0, 5.0], &o, &m));
    assert!(!holds_tissue([1_015.0, 520.0], [5.0, 20.0], &o, &m));
    assert!(holds_tissue([1_005.0, 520.0], [5.0, 20.0], &o, &m));
}

#[test]
fn the_tiles_kept_are_those_over_tissue_as_a_search_finds_them_in_their_order() {
    let masks = [
        // A blob.
        [
            "....................",
            "......#####.........",
            ".....########.......",
            ".....#########......",
            "......#######.......",
            "........###.........",
            "....................",
            "....................",
        ],
        // Two parts, far apart.
        [
            "##..................",
            "##..................",
            "....................",
            "....................",
            "....................",
            "....................",
            "...................#",
            "..................##",
        ],
        // A thin strip, a pixel high.
        [
            "....................",
            "....................",
            "....................",
            "....................",
            "####################",
            "....................",
            "....................",
            "....................",
        ],
    ];
    for rows in &masks {
        let (m, size) = mask(rows);
        let o = overview(size);
        let field = [45.0, 30.0];
        let all = tiles(Rect::new(1_000.0, 500.0, 1_200.0, 580.0), field, 0.1).unwrap();
        let kept = over_tissue(all.clone(), field, &o, &m);
        let searched: Vec<Tile> = all
            .iter()
            .copied()
            .filter(|t| holds_by_search(t.at, field, &o, &m))
            .collect();
        assert_eq!(kept, searched, "{rows:?}");
        assert!(
            !kept.is_empty() && kept.len() < all.len(),
            "{rows:?}: {} of {}",
            kept.len(),
            all.len()
        );
    }
    let (m, size) = mask(&masks[0]);
    let glass = vec![false; m.len()];
    let all = tiles(Rect::new(1_000.0, 500.0, 1_200.0, 580.0), [45.0, 30.0], 0.1).unwrap();
    assert!(over_tissue(all, [45.0, 30.0], &overview(size), &glass).is_empty());
}

#[test]
fn a_mosaics_corner_is_a_tile_less_its_place_and_half_a_tile_through_the_geometry() {
    // Pixels of 0.5 µm, square to the stage: the tile's middle is 60 pixels each way
    // from the mosaic's corner.
    let square = [[0.5, 0.0], [0.0, 0.5]];
    assert_eq!(
        corner([1_000.0, 2_000.0], [10.0, 20.0], [100, 80], square),
        [970.0, 1_970.0]
    );
    // Turned by 30°, and flipped in y.
    let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    let turned = [[0.5 * c, 0.5 * s], [0.5 * s, -0.5 * c]];
    let got = corner([1_000.0, 2_000.0], [10.0, 20.0], [100, 80], turned);
    let (u, v) = (60.0, 60.0);
    let want = [
        1_000.0 - 0.5 * (c * u + s * v),
        2_000.0 - 0.5 * (s * u - c * v),
    ];
    assert!(
        close(got[0], want[0], 1e-9) && close(got[1], want[1], 1e-9),
        "{got:?}"
    );
}

#[test]
fn each_regions_share_of_the_progress_follows_its_tiles_after_the_overview() {
    let got = shares(&[10, 30, 0, 60]);
    let want = [[0.25, 0.325], [0.325, 0.55], [0.55, 0.55], [0.55, 1.0]];
    assert_eq!(got.len(), 4);
    for (g, w) in got.iter().zip(want) {
        assert!(
            close(g[0], w[0], 1e-12) && close(g[1], w[1], 1e-12),
            "{got:?}"
        );
    }
    assert_eq!(SURVEY, 0.25);
    assert!(shares(&[]).is_empty());
    assert_eq!(shares(&[0, 0]), [[SURVEY, SURVEY]; 2]);
}

#[test]
fn the_slide_goes_in_bands_of_whole_rows_each_within_the_bytes_allowed() {
    // 4 pixels of 3 samples a row, 12 bytes; 7 rows.
    let picture: Vec<u8> = (0..84).collect();
    let got = bands(&picture, [4, 7], 30);
    let rows: Vec<(u32, u32)> = got.iter().map(|b| (b.0, b.1)).collect();
    assert_eq!(rows, [(0, 2), (2, 2), (4, 2), (6, 1)]);
    assert!(
        got.iter()
            .all(|b| b.2.len() == 12 * b.1 as usize && b.2.len() <= 30)
    );
    let joined: Vec<u8> = got.iter().flat_map(|b| b.2.iter().copied()).collect();
    assert_eq!(joined, picture);
    // A row more than the bytes allowed goes a row at a time; all of it in one if it fits.
    assert_eq!(bands(&picture, [4, 7], 5).len(), 7);
    assert_eq!(bands(&picture, [4, 7], 84), [(0, 7, &picture[..])]);
    assert!(bands(&[], [0, 0], 30).is_empty());
}

#[test]
fn a_tiles_name_is_its_row_and_column_as_wide_as_its_regions_extent() {
    let all = tiles(Rect::new(0.0, 0.0, 1_000.0, 450.0), [100.0, 50.0], 0.1).unwrap();
    // 11 columns of 100 µm over 1,000 at 10 % overlap, and 10 rows over 450.
    assert_eq!(extent(&all), [10, 11]);
    let some: Vec<Tile> = all
        .iter()
        .copied()
        .filter(|t| t.row < 3 && t.col < 9)
        .collect();
    assert_eq!(extent(&some), [3, 9]);
    assert_eq!(extent(&[]), [0, 0]);
    let tile = |row, col| Tile {
        row,
        col,
        at: [0.0, 0.0],
    };
    assert_eq!(tile_name(&tile(0, 9), [10, 11]), "r01c10");
    assert_eq!(tile_name(&tile(9, 0), [10, 11]), "r10c01");
    assert_eq!(tile_name(&tile(2, 8), [3, 9]), "r3c9");
}

fn scan_params(more: serde_json::Value) -> Result<ScanParams, String> {
    let mut p = json!({ "overview": {
        "project": "p", "name": "scan", "x0": 0.0, "y0": 0.0, "x1": 1_000.0, "y1": 800.0,
    } });
    p.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    let p: ScanParams = serde_json::from_value(p).map_err(|e| e.to_string())?;
    p.check().map(|()| p)
}

#[test]
fn its_parameters_default_and_are_refused_out_of_range_the_overviews_with_them() {
    let p = scan_params(json!({})).unwrap();
    assert_eq!((p.overlap, p.exposure_ms, p.radius_px), (0.1, None, None));
    assert_eq!((p.overview.binning, p.overview.focus_points), (2, 16));
    let refused = |more: serde_json::Value, why: &str| {
        let got = scan_params(more.clone()).unwrap_err();
        assert!(got.contains(why), "{more}: {got}");
    };
    refused(
        json!({ "overlap": 0.04 }),
        "the tiles' overlap is 0.05 to 0.5, not 0.04",
    );
    refused(
        json!({ "overlap": 0.51 }),
        "the tiles' overlap is 0.05 to 0.5, not 0.51",
    );
    refused(
        json!({ "exposure_ms": 0.0 }),
        "the tiles' exposure is more than 0 ms, not 0",
    );
    refused(
        json!({ "radius_px": -1.0 }),
        "the stitch's radius is more than 0 pixels, not -1",
    );
    refused(
        json!({ "radius_px": 0.0 }),
        "the stitch's radius is more than 0 pixels, not 0",
    );
    refused(json!({ "pixel_um": 5.0 }), "unknown field `pixel_um`");
    let mut overview = json!({
        "project": "p", "name": "scan", "x0": 0.0, "y0": 0.0, "x1": 1_000.0, "y1": 800.0,
    });
    overview["binning"] = json!(9);
    refused(
        json!({ "overview": overview }),
        "its binning is 1 to 8, not 9",
    );
    let p = scan_params(json!({ "overlap": 0.05, "exposure_ms": 2.5, "radius_px": 16.0 })).unwrap();
    assert_eq!(
        (p.overlap, p.exposure_ms, p.radius_px),
        (0.05, Some(2.5), Some(16.0))
    );
    assert!(scan_params(json!({ "overlap": 0.5 })).is_ok());
}
