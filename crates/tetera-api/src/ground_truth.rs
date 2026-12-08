//! The ground truth (P3.05a′): what later phases check against, over HTTP as
//! `simulation.ground_truth`. On a grid over a region of the slide, the stage's z at which
//! the section's lower face and its middle are in focus, and how much of each point's column
//! is tissue; and the nuclei whose centres lie in the region, each with the stage's z at
//! which it is in focus.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tetera_core::{Error, Result};
use tetera_sim::HeSample;
use tetera_sim::he::NUCLEUS_CELL;

/// The most points a grid may have: 500 × 500.
pub const MOST_GRID_POINTS: usize = 250_000;

/// The most cells of the nuclei's grid a region may touch, each holding a nucleus at most:
/// about 10 mm², a square 3.16 mm a side.
pub const MOST_NUCLEUS_CELLS: usize = 100_000;

/// A rectangle on the slide, µm: from `x[0]` to `x[1]` and from `y[0]` to `y[1]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SlideRegion {
    /// Its least and greatest x, µm.
    pub x: [f64; 2],
    /// Its least and greatest y, µm.
    pub y: [f64; 2],
}

/// A nucleus as the sample truly has it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TrueNucleus {
    /// Its centre on the slide, µm.
    pub centre_um: [f64; 2],
    /// The stage's z at which its centre is in focus, µm.
    pub z_um: f64,
    /// Its centre's depth in the section, µm above the section's lower face.
    pub depth_um: f32,
    /// Its semi-axes, µm: along its orientation, across it, and in depth.
    pub axes_um: [f32; 3],
    /// Its orientation, radians counterclockwise from the slide's x axis.
    pub angle_rad: f32,
}

/// The ground truth over a region of the slide.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GroundTruth {
    /// The grid's first point, the region's least x and y, µm.
    pub origin_um: [f64; 2],
    /// From one point of the grid to the next, along x and along y, µm.
    pub step_um: f64,
    /// The grid's points along x and along y; each list below holds them row by row, from
    /// the least y, each row from the least x.
    pub size: [usize; 2],
    /// At each point, the stage's z at which the section's lower face is in focus, µm.
    pub lower_face_z_um: Vec<f64>,
    /// At each point, the stage's z at which the section's middle is in focus, µm: half its
    /// thickness above its lower face, which a fold doubles.
    pub middle_z_um: Vec<f64>,
    /// At each point, how much of its column is tissue: 0 over glass, 1 over tissue, and
    /// between them at its edge.
    pub tissue: Vec<f32>,
    /// The nuclei whose centres lie in the region, if asked for.
    pub nuclei: Vec<TrueNucleus>,
}

/// The ground truth of `sample`, its lower face in focus where the stage's z is `section_z`
/// above it: on a grid `step` µm apart over `region`, and the nuclei in it if `nuclei`.
/// A grid of more than [`MOST_GRID_POINTS`], or nuclei over more than [`MOST_NUCLEUS_CELLS`],
/// is refused.
pub fn ground_truth(
    sample: &HeSample,
    section_z: f64,
    region: SlideRegion,
    step: f64,
    nuclei: bool,
) -> Result<GroundTruth> {
    let SlideRegion { x, y } = region;
    // A comparison fails for NaN, and the finite check for infinity.
    let ordered = |r: [f64; 2]| r.iter().all(|v| v.is_finite()) && r[0] <= r[1];
    if !ordered(x) || !ordered(y) || !(step.is_finite() && step > 0.0) {
        return Err(Error::invalid_argument(format!(
            "a ground truth over {region:?}, {step} µm apart: a region's least x and y before its greatest, and a step of more than 0"
        )));
    }
    // Counted in floating point, so a region too large for a usize is still refused.
    let along = |r: [f64; 2]| ((r[1] - r[0]) / step).floor() + 1.0;
    let (nx, ny) = (along(x), along(y));
    if nx * ny > MOST_GRID_POINTS as f64 {
        return Err(Error::invalid_argument(format!(
            "a grid of {nx} × {ny} points: at most {MOST_GRID_POINTS}; a coarser step, or a smaller region"
        )));
    }
    let cells = |r: [f64; 2]| ((r[1] / NUCLEUS_CELL).floor() - (r[0] / NUCLEUS_CELL).floor()) + 1.0;
    if nuclei && cells(x) * cells(y) > MOST_NUCLEUS_CELLS as f64 {
        return Err(Error::invalid_argument(format!(
            "the nuclei over {region:?}: over at most {MOST_NUCLEUS_CELLS} of their {NUCLEUS_CELL} µm cells, about 10 mm²; a smaller region, or none of the nuclei"
        )));
    }
    let size = [nx as usize, ny as usize];
    let mut truth = GroundTruth {
        origin_um: [x[0], y[0]],
        step_um: step,
        size,
        lower_face_z_um: Vec::new(),
        middle_z_um: Vec::new(),
        tissue: Vec::new(),
        nuclei: Vec::new(),
    };
    for j in 0..size[1] {
        let py = y[0] + j as f64 * step;
        for i in 0..size[0] {
            let px = x[0] + i as f64 * step;
            let lower = section_z + sample.lower_face(px, py);
            truth.lower_face_z_um.push(lower);
            truth
                .middle_z_um
                .push(lower + f64::from(sample.thickness(px, py)) / 2.0);
            truth.tissue.push(sample.tissue(px, py));
        }
    }
    if nuclei {
        // The region's greatest x and y are in it: the sample's list is half-open.
        let past = |v: f64| v.next_up();
        truth.nuclei = sample
            .nuclei(x[0], y[0], past(x[1]), past(y[1]))
            .into_iter()
            .map(|n| TrueNucleus {
                centre_um: [n.centre.0, n.centre.1],
                z_um: section_z + sample.lower_face(n.centre.0, n.centre.1) + f64::from(n.depth),
                depth_um: n.depth,
                axes_um: n.axes,
                angle_rad: n.angle,
            })
            .collect();
    }
    Ok(truth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tetera_sim::he::Pieces;
    use tetera_sim::{SectionConfig, Surface};

    fn tilted() -> HeSample {
        HeSample::new(
            7,
            SectionConfig {
                thickness: 4.0,
                folds: false,
                surface: Surface {
                    tilt: [3.0, -2.0],
                    pivot: (2_000.0, 2_000.0),
                    bow: 4.0,
                    bow_width: 5.0,
                    bow_centre: (2_500.0, 2_300.0),
                },
                pieces: Pieces::NONE,
            },
        )
        .unwrap()
    }

    fn region(x: [f64; 2], y: [f64; 2]) -> SlideRegion {
        SlideRegion { x, y }
    }

    #[test]
    fn its_surface_is_the_samples_on_a_grid() {
        let sample = tilted();
        let truth = ground_truth(
            &sample,
            1_000.0,
            region([1_000.0, 3_000.0], [1_500.0, 2_500.0]),
            100.0,
            false,
        )
        .unwrap();
        assert_eq!(truth.size, [21, 11]);
        assert_eq!(truth.origin_um, [1_000.0, 1_500.0]);
        assert_eq!(truth.lower_face_z_um.len(), 21 * 11);
        assert_eq!(truth.middle_z_um.len(), 21 * 11);
        assert_eq!(truth.tissue.len(), 21 * 11);
        assert!(truth.nuclei.is_empty(), "none asked for");
        // Row by row from the least y, each from the least x.
        for (k, (lower, middle)) in truth
            .lower_face_z_um
            .iter()
            .zip(&truth.middle_z_um)
            .enumerate()
        {
            let (i, j) = (k % 21, k / 21);
            let (x, y) = (1_000.0 + 100.0 * i as f64, 1_500.0 + 100.0 * j as f64);
            assert_eq!(*lower, 1_000.0 + sample.lower_face(x, y), "at ({x}, {y})");
            assert_eq!(*middle, lower + 2.0, "at ({x}, {y})");
            assert_eq!(truth.tissue[k], sample.tissue(x, y), "at ({x}, {y})");
        }
        // The tilt shows: 3 µm a mm along x, and the pivot is in focus at `section_z`.
        let at = |i: usize, j: usize| truth.lower_face_z_um[j * 21 + i];
        assert!(at(20, 5) - at(0, 5) > 5.0, "{} {}", at(0, 5), at(20, 5));
        let pivot = ground_truth(
            &sample,
            1_000.0,
            region([2_000.0; 2], [2_000.0; 2]),
            1.0,
            false,
        )
        .unwrap();
        assert_eq!(pivot.size, [1, 1]);
        assert_eq!(pivot.lower_face_z_um, [1_000.0]);
        assert_eq!(pivot.middle_z_um, [1_002.0]);
    }

    #[test]
    fn a_fold_doubles_the_depth_to_the_middle() {
        let sample = HeSample::new(
            7,
            SectionConfig {
                thickness: 4.0,
                folds: true,
                surface: Surface::FLAT,
                pieces: Pieces::NONE,
            },
        )
        .unwrap();
        let truth = ground_truth(
            &sample,
            1_000.0,
            region([0.0, 9_980.0], [0.0, 9_980.0]),
            20.0,
            false,
        )
        .unwrap();
        let depths: Vec<f64> = truth
            .middle_z_um
            .iter()
            .zip(&truth.lower_face_z_um)
            .map(|(m, l)| m - l)
            .collect();
        assert!(
            depths.contains(&2.0) && depths.contains(&4.0),
            "a fold somewhere"
        );
        assert!(depths.iter().all(|d| *d == 2.0 || *d == 4.0));
    }

    #[test]
    fn its_mask_is_0_over_glass_1_over_tissue_and_between_at_its_edge() {
        let sample = tilted();
        let truth = ground_truth(
            &sample,
            1_000.0,
            region([0.0, 9_980.0], [0.0, 9_980.0]),
            20.0,
            false,
        )
        .unwrap();
        let glass = truth.tissue.iter().filter(|t| **t == 0.0).count();
        let tissue = truth.tissue.iter().filter(|t| **t == 1.0).count();
        let edge = truth
            .tissue
            .iter()
            .filter(|t| **t > 0.0 && **t < 1.0)
            .count();
        let n = truth.tissue.len();
        assert!(
            glass > n / 20 && tissue > n / 2,
            "{glass} glass, {tissue} tissue of {n}"
        );
        assert!(edge > 0 && edge < n / 20, "{edge} at the edge of {n}");
    }

    #[test]
    fn its_nuclei_are_the_samples_own_each_in_focus_where_its_surface_puts_it() {
        let sample = tilted();
        // Far from the pivot, the surface 4 µm up or more: a nucleus's z without it is off.
        let (x, y) = ([3_800.0, 4_100.0], [2_000.0, 2_200.0]);
        let truth = ground_truth(&sample, 1_000.0, region(x, y), 50.0, true).unwrap();
        let own = sample.nuclei(x[0], y[0], x[1], y[1]);
        assert!(own.len() > 50, "{} nuclei", own.len());
        assert_eq!(truth.nuclei.len(), own.len());
        for (t, n) in truth.nuclei.iter().zip(&own) {
            assert_eq!(t.centre_um, [n.centre.0, n.centre.1]);
            assert_eq!(
                (t.depth_um, t.axes_um, t.angle_rad),
                (n.depth, n.axes, n.angle)
            );
            let under = sample.lower_face(n.centre.0, n.centre.1);
            assert!(under > 4.0, "{under}");
            assert_eq!(t.z_um, 1_000.0 + under + f64::from(n.depth));
            assert!(t.z_um > 1_000.0 + under && t.z_um < 1_000.0 + under + 4.0);
        }
        // The region's greatest x and y are in it.
        let n = own[0];
        let one = ground_truth(
            &sample,
            1_000.0,
            region([n.centre.0; 2], [n.centre.1; 2]),
            1.0,
            true,
        )
        .unwrap();
        assert_eq!(one.nuclei.len(), 1);
        assert_eq!(one.nuclei[0].centre_um, [n.centre.0, n.centre.1]);
    }

    #[test]
    fn a_region_or_grid_too_large_is_refused() {
        let sample = tilted();
        let refused = |r: SlideRegion, step: f64, nuclei: bool| {
            ground_truth(&sample, 1_000.0, r, step, nuclei)
                .unwrap_err()
                .message()
                .to_string()
        };
        // 500 × 500 is the most; 501 × 500 too many.
        assert_eq!(
            ground_truth(
                &sample,
                1_000.0,
                region([0.0, 4_990.0], [0.0, 4_990.0]),
                10.0,
                false
            )
            .unwrap()
            .size,
            [500, 500]
        );
        assert!(
            refused(region([0.0, 5_000.0], [0.0, 4_990.0]), 10.0, false).contains("at most 250000")
        );
        assert!(refused(region([0.0, 1e300], [0.0, 1e300]), 1e-300, false).contains("at most"));
        // The nuclei over 10 mm² are the most; over more, refused, unless not asked for.
        let most = region([0.0, 3_999.0], [0.0, 2_499.0]);
        assert!(ground_truth(&sample, 1_000.0, most, 100.0, true).is_ok());
        let more = region([0.0, 4_000.0], [0.0, 2_499.0]);
        assert!(refused(more, 100.0, true).contains("at most 100000"));
        assert!(ground_truth(&sample, 1_000.0, more, 100.0, false).is_ok());
        // Counted from the cell of the region's least x and y, wherever it starts.
        let away = region([5_005.0, 8_999.0], [-2_500.0, -1.0]);
        assert!(ground_truth(&sample, 1_000.0, away, 100.0, true).is_ok());
        let further = region([5_005.0, 9_000.0], [-2_500.0, -1.0]);
        assert!(refused(further, 100.0, true).contains("at most 100000"));
        // A region the wrong way round, not a number, or a step of 0.
        for (r, step) in [
            (region([10.0, 0.0], [0.0, 10.0]), 1.0),
            (region([0.0, 10.0], [f64::NAN, 10.0]), 1.0),
            (region([0.0, f64::INFINITY], [0.0, 10.0]), 1.0),
            (region([0.0, 10.0], [0.0, 10.0]), 0.0),
            (region([0.0, 10.0], [0.0, 10.0]), -1.0),
            (region([0.0, 10.0], [0.0, 10.0]), f64::NAN),
        ] {
            assert!(
                refused(r, step, false).contains("a step of more than 0"),
                "{r:?} {step}"
            );
        }
    }
}
