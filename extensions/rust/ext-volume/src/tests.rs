use crate::absorbance::{Densities, LEAST_LIGHT, density, linear};
use crate::workflow::{Crop, Cut, EVEN, MakeVolume, Params, Values, cropped, cut, step};
use serde_json::json;
use tetera_ext_sdk::Workflow;

#[test]
fn absorbance_is_minus_log_of_the_linear_light() {
    // White lets all the light through, black none, which is held at the least told apart.
    assert_eq!(density(255), 0.0);
    assert!(density(255).is_sign_positive());
    assert!((density(0) + LEAST_LIGHT.log10()).abs() < 1e-12);
    assert!((density(0) - 3.0).abs() < 1e-12);
    // sRGB's mid-grey is about a fifth of the light, by IEC 61966-2-1, not a half.
    assert!((linear(128) - 0.215_861).abs() < 1e-6, "{}", linear(128));
    assert!((density(128) - 0.665_827).abs() < 1e-6, "{}", density(128));
    // The straight part, at the darkest: 10 / 255 / 12.92.
    assert!((linear(10) - 10.0 / 255.0 / 12.92).abs() < 1e-12);
    assert!((linear(11) - ((11.0 / 255.0 + 0.055) / 1.055f64).powf(2.4)).abs() < 1e-12);
    // Darker is denser, down to the least light told apart: below it, samples 0 to 3, all 3.
    for s in 1..=255u8 {
        if linear(s) < LEAST_LIGHT {
            assert_eq!(density(s), 3.0, "{s}");
        } else {
            assert!(density(s) < density(s - 1), "{s}");
        }
    }
    assert!(linear(3) < LEAST_LIGHT && linear(4) > LEAST_LIGHT);
}

#[test]
fn a_pixel_s_density_is_the_mean_of_its_channels() {
    let d = Densities::default();
    let got = d.of(&[255, 255, 255, 0, 0, 0, 255, 128, 0, 128, 128, 128]);
    let want = [0.0, 3.0, (0.0 + density(128) + 3.0) / 3.0, density(128)];
    assert_eq!(got.len(), 4);
    for (g, w) in got.iter().zip(want) {
        assert!((f64::from(*g) - w).abs() < 1e-6, "{got:?}");
    }
    // Which channel is which doesn't matter.
    let [a, b] = [d.of(&[10, 20, 30])[0], d.of(&[30, 10, 20])[0]];
    assert!((a - b).abs() < 1e-6, "{a} {b}");
}

#[test]
fn the_step_is_the_mean_and_must_be_even() {
    assert_eq!(step(&[10.0, 10.5, 11.0, 11.5]), Ok(0.5));
    assert_eq!(step(&[-1.0, 1.0]), Ok(2.0));
    // Within 5 % of the mean either way.
    let near = 0.5 * (1.0 - EVEN) + 1e-9;
    assert!(step(&[0.0, near, 1.0]).is_ok());
    let far = 0.5 * (1.0 - EVEN) - 1e-9;
    let err = step(&[0.0, far, 1.0]).unwrap_err();
    assert!(err.contains("evenly apart"), "{err}");
    assert!(err.contains("mean step is 0.500"), "{err}");
    assert!(step(&[0.0, 0.5, 1.0, 2.0]).is_err());
    assert!(step(&[5.0]).unwrap_err().contains("one plane"));
    assert!(step(&[]).unwrap_err().contains("no planes"));
}

#[test]
fn no_crop_keeps_the_whole_stack() {
    let z = [0.0, 0.5, 1.0];
    let whole = cut(None, [40, 30], 0.25, &z).unwrap();
    assert_eq!(
        whole,
        Cut {
            x: [0, 40],
            y: [0, 30],
            planes: [0, 3]
        }
    );
    assert_eq!(whole.size(), [40, 30, 3]);
}

#[test]
fn a_crop_keeps_the_pixels_it_touches_and_the_planes_within_it() {
    let z: Vec<f64> = (0..10).map(|k| 100.0 + 0.5 * f64::from(k)).collect();
    let crop = |at_um, size_um| Crop { at_um, size_um };
    // Pixels 0.25 µm across: from 1.1 µm, pixel 4, to 2.0 µm, past pixel 7; from 0 to 0.5,
    // pixels 0 to 1. Planes from 1 µm above the lowest to 2 µm, the 3rd to the 5th.
    let c = cut(
        Some(&crop([1.1, 0.0, 1.0], [0.9, 0.5, 1.0])),
        [40, 30],
        0.25,
        &z,
    )
    .unwrap();
    assert_eq!(
        c,
        Cut {
            x: [4, 8],
            y: [0, 2],
            planes: [2, 5]
        }
    );
    assert_eq!(c.size(), [4, 2, 3]);
    // A box past the far sides is cut there; one before the near sides, at 0.
    let c = cut(
        Some(&crop([9.0, -1.0, -5.0], [5.0, 2.0, 5.2])),
        [40, 30],
        0.25,
        &z,
    )
    .unwrap();
    assert_eq!(
        c,
        Cut {
            x: [36, 40],
            y: [0, 4],
            planes: [0, 1]
        }
    );
    // A plane on the box's side, within the stage's rounding, is in it.
    let c = cut(
        Some(&crop([0.0, 0.0, 0.5 + 1e-7], [1.0, 1.0, 1.0 - 2e-7])),
        [4, 4],
        0.25,
        &z,
    );
    assert_eq!(c.unwrap().planes, [1, 4]);
    // A box between two planes, or past the stack, keeps none of it.
    for (at, size) in [
        ([0.0, 0.0, 0.1], [1.0, 1.0, 0.3]),
        ([0.0, 0.0, 4.6], [1.0, 1.0, 10.0]),
        ([10.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
        ([0.0, -2.0, 0.0], [1.0, 1.0, 1.0]),
    ] {
        let err = cut(Some(&crop(at, size)), [40, 30], 0.25, &z).unwrap_err();
        assert!(err.contains("keeps nothing"), "{err}");
        assert!(err.contains("10 planes over 4.5 µm"), "{err}");
    }
}

#[test]
fn a_plane_is_cropped_row_by_row() {
    // 4 × 3 pixels, each its own number in all three channels.
    let rgb: Vec<u8> = (0..12u8).flat_map(|p| [p, p, p]).collect();
    let c = Cut {
        x: [1, 3],
        y: [1, 3],
        planes: [0, 1],
    };
    assert_eq!(
        cropped(&rgb, 4, &c),
        [5, 5, 5, 6, 6, 6, 9, 9, 9, 10, 10, 10]
    );
    assert_eq!(c.size(), [2, 2, 1]);
    let whole = Cut {
        x: [0, 4],
        y: [0, 3],
        planes: [0, 1],
    };
    assert_eq!(cropped(&rgb, 4, &whole), rgb);
}

#[test]
fn the_params_have_their_defaults_and_are_checked() {
    let p: Params = serde_json::from_value(json!({ "dataset": "d" })).unwrap();
    assert_eq!(p.values, Values::Colour);
    assert_eq!(
        (p.recipe.as_str(), p.tile.as_deref(), p.crop),
        ("raw-to-colour", None, None)
    );
    assert!(MakeVolume.check(&p).is_ok());
    let p: Params = serde_json::from_value(json!({
        "dataset": "d",
        "tile": "r1c2",
        "values": "absorbance",
        "crop": { "at_um": [1, 2, 3], "size_um": [4, 5, 6] },
    }))
    .unwrap();
    assert_eq!(p.values, Values::Absorbance);
    assert_eq!(
        p.crop,
        Some(Crop {
            at_um: [1.0, 2.0, 3.0],
            size_um: [4.0, 5.0, 6.0]
        })
    );
    assert!(MakeVolume.check(&p).is_ok());
    for bad in [
        json!({ "dataset": "d", "values": "density" }),
        json!({ "dataset": "d", "levels": 3 }),
        json!({ "dataset": "d", "crop": { "at_um": [0, 0], "size_um": [1, 1, 1] } }),
        json!({ "dataset": "d", "crop": { "at_um": [0, 0, 0], "size_um": [1, 1, 1], "z": 0 } }),
    ] {
        assert!(
            serde_json::from_value::<Params>(bad.clone()).is_err(),
            "{bad}"
        );
    }
    let mut p: Params = serde_json::from_value(json!({ "dataset": "d", "tile": " " })).unwrap();
    assert!(MakeVolume.check(&p).unwrap_err().contains("blank"));
    p.tile = None;
    for (at_um, size_um) in [
        ([0.0, 0.0, 0.0], [1.0, 0.0, 1.0]),
        ([0.0, 0.0, 0.0], [1.0, 1.0, -1.0]),
        ([f64::NAN, 0.0, 0.0], [1.0, 1.0, 1.0]),
        ([0.0, 0.0, 0.0], [f64::INFINITY, 1.0, 1.0]),
    ] {
        p.crop = Some(Crop { at_um, size_um });
        let err = MakeVolume.check(&p).unwrap_err();
        assert!(err.contains("sides above 0"), "{err}");
    }
    // A corner below 0 is allowed: the box is cut at the stack's sides.
    p.crop = Some(Crop {
        at_um: [-1.0, -1.0, -1.0],
        size_um: [1e-3, 1e-3, 1e-3],
    });
    assert!(MakeVolume.check(&p).is_ok());
}
