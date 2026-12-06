//! The levels, and the field drawn across them (P3.05a).

use super::*;
use crate::optics::{Optics, Sensor};

fn fov(magnification: f64, na: f64) -> FieldOfView {
    FieldOfView {
        centre: (5_000.0, 3_000.0),
        optics: Optics {
            sensor: Sensor {
                width: 192,
                height: 128,
                pixel: 2.4,
            },
            ..Optics::new(magnification, na, 0.0).unwrap()
        },
    }
}

fn tilted(tilt: [f64; 2]) -> Surface {
    Surface {
        tilt,
        pivot: (5_000.0, 3_000.0),
        ..Surface::FLAT
    }
}

#[test]
fn a_flat_section_is_one_level_and_a_tilted_one_as_many_as_cover_it() {
    let f = fov(20.0, 0.4);
    let step = 0.25 * f.optics.depth_of_field();
    assert_eq!(
        Levels::for_frame(&Surface::FLAT, &f, &Motion::STILL),
        Levels::flat(step)
    );
    // 192 pixels of 0.12 µm across, 23.04 µm, at 100 µm a mm: 2.304 µm high, about 2.5
    // steps of 0.93 µm, so 4 levels from its lowest.
    let l = Levels::for_frame(&tilted([100.0, 0.0]), &f, &Motion::STILL);
    assert_eq!(l.count, 1 + (2.304 / step).ceil() as u32);
    assert!((l.first + 1.152).abs() < 1e-9 && (l.step - step).abs() < 1e-12);
    assert!(l.height(l.count - 1) >= 1.152);
    // At 400 µm a mm, 9.216 µm high: 10 steps and a bit, 11 levels.
    assert_eq!(
        Levels::for_frame(&tilted([400.0, 0.0]), &f, &Motion::STILL).count,
        11
    );
    // Moving, its footprint grows the way it moves: 10 µm along x, then 5 µm down y and
    // back along x.
    let moving = Motion {
        velocity: (1_000.0, 0.0),
        exposure: 0.01,
        line_time: 0.0,
    };
    let (x0, _, x1, _) = footprint(&f, &moving);
    assert!((x0 - (5_000.0 - 11.52)).abs() < 1e-9 && (x1 - (5_000.0 + 11.52 + 10.0)).abs() < 1e-9);
    let l = Levels::for_frame(&tilted([100.0, 0.0]), &f, &moving);
    assert_eq!(l.count, 1 + ((2.304 + 1.0) / step).ceil() as u32);
    let back = Motion {
        velocity: (-1_000.0, -500.0),
        ..moving
    };
    let (x0, y0, x1, y1) = footprint(&f, &back);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(
        near(x0, 5_000.0 - 11.52 - 10.0)
            && near(x1, 5_000.0 + 11.52)
            && near(y0, 3_000.0 - 7.68 - 5.0)
            && near(y1, 3_000.0 + 7.68),
        "{:?}",
        (x0, y0, x1, y1)
    );
    let up = Motion {
        velocity: (0.0, 500.0),
        ..moving
    };
    let (_, y0, _, y1) = footprint(&f, &up);
    assert!(near(y0, 3_000.0 - 7.68) && near(y1, 3_000.0 + 7.68 + 5.0));
}

#[test]
fn each_height_is_weighed_between_the_two_levels_either_side_and_the_weights_sum_to_one() {
    let l = Levels {
        first: -1.0,
        step: 0.5,
        count: 5,
    };
    // At a level, all of it.
    assert_eq!(l.weight(2, 0.0), 1.0);
    assert_eq!(l.weight(1, 0.0), 0.0);
    assert_eq!(l.weight(3, 0.0), 0.0);
    // A quarter of the way from level 2 to 3.
    assert!((l.weight(2, 0.125) - 0.75).abs() < 1e-6);
    assert!((l.weight(3, 0.125) - 0.25).abs() < 1e-6);
    for i in 0..=400 {
        let h = -1.2 + 2.4 * i as f32 / 400.0;
        let sum: f32 = (0..l.count).map(|k| l.weight(k, h)).sum();
        assert!((sum - 1.0).abs() < 1e-6, "at {h}: {sum}");
        assert!((0..l.count).filter(|k| l.weight(*k, h) > 0.0).count() <= 2);
    }
    // Below the lowest and above the highest, held.
    assert_eq!(l.weight(0, -1.1), 1.0);
    assert_eq!(l.weight(4, 1.1), 1.0);
    assert_eq!(l.weight(1, -1.1), 0.0);
}

#[test]
fn each_pixel_has_the_height_under_its_middle() {
    let f = fov(20.0, 0.4);
    let s = tilted([100.0, -50.0]);
    let h = heights(&s, &f, &Motion::STILL);
    assert_eq!(h.len(), 192 * 128);
    for (col, row) in [(0, 0), (191, 0), (95, 63), (17, 127)] {
        let (x, y) = f.position(f64::from(col), f64::from(row));
        let expected = s.height(x, y) as f32;
        assert_eq!(h[row as usize * 192 + col as usize], expected);
    }
    // Moving, at the middle of its row's exposure.
    let moving = Motion {
        velocity: (1_000.0, 400.0),
        exposure: 0.01,
        line_time: 0.001,
    };
    let h = heights(&s, &f, &moving);
    let (x, y) = f.position(5.0, 10.0);
    let t = 10.0 * 0.001 + 0.005;
    let expected = s.height(x + 1_000.0 * t, y + 400.0 * t) as f32;
    assert!((h[10 * 192 + 5] - expected).abs() < 1e-6);
}

pub(crate) mod field {
    use crate::he::{HeSample, SectionConfig};
    use crate::levels::Levels;
    use crate::optics::{Field, FieldOfView, Light, Motion, Optics, Sensor, field, field_moving};
    use crate::surface::Surface;

    /// FNV-1a over the field's bits.
    pub(crate) fn fingerprint(f: &Field) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for v in f.rgb.iter().flatten() {
            for b in v.to_bits().to_le_bytes() {
                h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        h
    }

    fn sample(surface: Surface) -> HeSample {
        HeSample::new(
            7,
            SectionConfig {
                surface,
                ..SectionConfig::default()
            },
        )
        .unwrap()
    }

    fn view(m: f64, na: f64, angle: f64, width: u32, height: u32) -> FieldOfView {
        FieldOfView {
            centre: (1_000.0, 1_000.0),
            optics: Optics {
                sensor: Sensor {
                    width,
                    height,
                    pixel: 2.4,
                },
                ..Optics::new(m, na, angle).unwrap()
            },
        }
    }

    /// Tilted 20 µm a mm in x about the view's centre.
    fn steep() -> Surface {
        Surface {
            tilt: [20.0, 0.0],
            pivot: (1_000.0, 1_000.0),
            ..Surface::FLAT
        }
    }

    /// The field at sensor column `col` of `fov`, drawn directly at `focus` on `sample`: from a
    /// sensor 96 pixels wide about it, wider than any blur here, its column 48. Without
    /// vignetting or unevenness, a pixel's light depends only on its place on the slide.
    fn column(sample: &HeSample, fov: &FieldOfView, col: u32, focus: f64) -> Vec<[f32; 3]> {
        let s = fov.optics.sensor;
        let p = fov.optics.pixel();
        let (sin, cos) = fov.optics.mounting_angle.sin_cos();
        let shift = (f64::from(col) - f64::from(s.width) / 2.0) * p;
        let narrow = FieldOfView {
            centre: (fov.centre.0 + shift * cos, fov.centre.1 + shift * sin),
            optics: Optics {
                sensor: Sensor { width: 96, ..s },
                ..fov.optics
            },
        };
        let f = field(sample, &narrow, &even(), focus).unwrap();
        (0..s.height as usize)
            .map(|row| f.rgb[row * 96 + 48])
            .collect()
    }

    /// The light, even.
    fn even() -> Light {
        Light {
            unevenness: 0.0,
            ..Light::default()
        }
    }

    #[test]
    fn each_pixel_is_blurred_for_its_own_height_within_the_blends_tolerance() {
        let light = even();
        // 960 pixels of 0.12 µm at 20×, 115 µm across: 2.3 µm of the surface, 4 levels
        // 0.85 µm apart.
        let mut fov = view(20.0, 0.42, 0.0, 960, 32);
        fov.optics.vignetting = 0.0;
        let surface = steep();
        let levels = Levels::for_frame(&surface, &fov, &Motion::STILL);
        assert_eq!(levels.count, 4);
        let flat = sample(Surface::FLAT);
        for (focus, most) in [(2.0, 0.015), (8.0, 0.005)] {
            let tilted = field(&sample(surface), &fov, &light, focus).unwrap();
            let (mut at_levels, mut between) = (0.0f32, 0.0f32);
            // Away from the sensor's edges, where the blur is held.
            for col in (48..912).step_by(8) {
                let (x, y) = fov.position(f64::from(col), 0.0);
                let h = surface.height(x, y);
                let t = (h - levels.first) / levels.step;
                let direct = column(&flat, &fov, col, focus - h);
                let (rgb, w) = (&tilted.rgb, fov.optics.sensor.width as usize);
                let worst = direct
                    .iter()
                    .enumerate()
                    .flat_map(|(row, d)| {
                        let k = row * w + col as usize;
                        (0..3).map(move |c| (rgb[k][c] - d[c]).abs())
                    })
                    .fold(0.0, f32::max)
                    / light.intensity;
                if (t - t.round()).abs() < 0.01 {
                    at_levels = at_levels.max(worst);
                } else {
                    between = between.max(worst);
                }
            }
            eprintln!(
                "focus {focus} µm: at a level within {at_levels:.1e} of the light, between two within {between:.1e}"
            );
            assert!(
                at_levels < 1e-4,
                "at a level, the level's field: {at_levels}"
            );
            assert!(between < most, "between two: {between}");
        }
    }

    #[test]
    fn a_flat_section_is_drawn_as_before_bit_for_bit() {
        // The fields' fingerprints at 5×, at 20× moving, and at 50× far from focus. P3.05a's
        // levels left them as they were; they were taken again when the light was blurred, not
        // the stains.
        let moving = Motion {
            velocity: (300.0, -120.0),
            exposure: 0.004,
            line_time: 1e-5,
        };
        let flat = sample(Surface::FLAT);
        for (m, na, angle, focus, motion, before) in [
            (5.0, 0.14, 0.0, 2.0, Motion::STILL, 0x7d79_6e66_e971_08da),
            (20.0, 0.42, 0.3, 1.0, moving, 0xe402_7ffb_ea54_8a61),
            (50.0, 0.55, -0.2, 8.0, Motion::STILL, 0x1a4f_e195_8aab_d2f4),
        ] {
            let fov = view(m, na, angle, 160, 120);
            let f = field_moving(&flat, &fov, &motion, &Light::default(), focus).unwrap();
            assert_eq!(fingerprint(&f), before, "{m}×");
        }
    }

    /// The sum of the green's squared steps along the rows, over columns `from` to `to`.
    fn sharpness(f: &Field, from: usize, to: usize) -> f64 {
        let w = f.width as usize;
        (0..f.height as usize)
            .flat_map(|row| (from..to - 1).map(move |col| row * w + col))
            .map(|k| f64::from(f.rgb[k + 1][1] - f.rgb[k][1]).powi(2))
            .sum()
    }

    #[test]
    fn a_frame_across_a_tilt_is_sharp_where_its_surface_is_in_focus() {
        // At 50×, 1,920 pixels of 0.048 µm, 92 µm across, tilted 20 µm a mm: the section's
        // lower face 1.8 µm higher at the right than at the left.
        let fov = view(50.0, 0.55, 0.0, 1_920, 48);
        let tilted = sample(steep());
        let light = even();
        let (x0, _) = fov.position(0.0, 0.0);
        let left = steep().height(x0, 1_000.0);
        // Focused on the left's middle: the left sharp, the right blurred; and the other way.
        let on_left = field(&tilted, &fov, &light, left + 2.0).unwrap();
        let on_right = field(&tilted, &fov, &light, -left + 2.0).unwrap();
        let (a, b) = (
            sharpness(&on_left, 0, 480),
            sharpness(&on_left, 1_440, 1_920),
        );
        let (c, d) = (
            sharpness(&on_right, 0, 480),
            sharpness(&on_right, 1_440, 1_920),
        );
        eprintln!(
            "focused on the left: {a:.0} against {b:.0}; on the right: {c:.0} against {d:.0}"
        );
        assert!(
            a > 1.3 * c && d > 1.3 * b,
            "each side sharper focused on it"
        );
        // Focused on its middle, the left is about as sharp as a flat section in focus.
        let flat = field(&sample(Surface::FLAT), &fov, &light, 2.0).unwrap();
        let e = sharpness(&flat, 0, 480);
        eprintln!("a flat section's left, in focus: {e:.0}");
        assert!(a > 0.9 * e && a < 1.1 * e, "{a} against {e}");
    }
}
