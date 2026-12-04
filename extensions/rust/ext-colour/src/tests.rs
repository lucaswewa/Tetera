//! The extension's own tests, without Tetera: its maths against the standards and against
//! Sharma, Wu and Dalal's published pairs, and its nodes through the SDK's `run_in_memory`.

use super::maths::{decode, delta_e00, delta_e76, lab, white, xyz};
use super::{DeltaE, DeltaETo, DeltaParams, DeltaToParams, Encoding, Formula, Lab, LabParams};
use tetera_ext_sdk::{Data, Node, PortType, Sample, run_in_memory};

#[test]
fn the_srgb_curve_is_a_line_near_black_and_a_power_above() {
    assert_eq!(decode(0.0), 0.0);
    assert!((decode(1.0) - 1.0).abs() < 1e-12);
    // The line: 0.04045 / 12.92, where the two parts meet.
    assert!((decode(0.040_45) - 0.040_45 / 12.92).abs() < 1e-12);
    assert!((decode(0.02) - 0.02 / 12.92).abs() < 1e-12);
    // The parts meet within a millionth.
    let just_above = ((0.040_45 + 1e-9 + 0.055) / 1.055_f64).powf(2.4);
    assert!((just_above - decode(0.040_45)).abs() < 1e-6);
    // Middle grey, 0.5 encoded, is about 21.4 % of the light.
    assert!((decode(0.5) - 0.214_04).abs() < 1e-5, "{}", decode(0.5));
}

#[test]
fn white_is_d65_and_its_lightness_100_and_grey_has_no_colour() {
    let w = white();
    assert!((w[0] - 0.9505).abs() < 1e-12 && (w[1] - 1.0).abs() < 1e-12);
    assert!((w[2] - 1.089).abs() < 1e-12, "{w:?}");
    let l = lab(xyz([1.0; 3]));
    assert!((l[0] - 100.0).abs() < 1e-9 && l[1].abs() < 1e-9 && l[2].abs() < 1e-9);
    let grey = lab(xyz([0.18; 3]));
    assert!(grey[1].abs() < 1e-9 && grey[2].abs() < 1e-9, "{grey:?}");
    assert!((grey[0] - 49.496).abs() < 1e-3, "{grey:?}");
    // Below (6/29)³ of white, the straight line: L* = 24389/27 · Y.
    let dark = lab(xyz([0.001; 3]));
    assert!((dark[0] - 24_389.0 / 27.0 * 0.001).abs() < 1e-9, "{dark:?}");
    // sRGB's red, as tables give it, within the matrix's four decimals.
    let red = lab(xyz([1.0, 0.0, 0.0]));
    assert!((red[0] - 53.24).abs() < 0.05, "{red:?}");
    assert!(
        (red[1] - 80.09).abs() < 0.05 && (red[2] - 67.20).abs() < 0.05,
        "{red:?}"
    );
}

/// Sharma, Wu and Dalal's (2005) test data: two CIELAB colours and their CIEDE2000, to four
/// decimals.
const PAIRS: [([f64; 3], [f64; 3], f64); 34] = [
    ([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485], 2.0425),
    ([50.0, 3.1571, -77.2803], [50.0, 0.0, -82.7485], 2.8615),
    ([50.0, 2.8361, -74.0200], [50.0, 0.0, -82.7485], 3.4412),
    ([50.0, -1.3802, -84.2814], [50.0, 0.0, -82.7485], 1.0000),
    ([50.0, -1.1848, -84.8006], [50.0, 0.0, -82.7485], 1.0000),
    ([50.0, -0.9009, -85.5211], [50.0, 0.0, -82.7485], 1.0000),
    ([50.0, 0.0, 0.0], [50.0, -1.0, 2.0], 2.3669),
    ([50.0, -1.0, 2.0], [50.0, 0.0, 0.0], 2.3669),
    ([50.0, 2.4900, -0.0010], [50.0, -2.4900, 0.0009], 7.1792),
    ([50.0, 2.4900, -0.0010], [50.0, -2.4900, 0.0010], 7.1792),
    ([50.0, 2.4900, -0.0010], [50.0, -2.4900, 0.0011], 7.2195),
    ([50.0, 2.4900, -0.0010], [50.0, -2.4900, 0.0012], 7.2195),
    ([50.0, -0.0010, 2.4900], [50.0, 0.0009, -2.4900], 4.8045),
    ([50.0, -0.0010, 2.4900], [50.0, 0.0010, -2.4900], 4.8045),
    ([50.0, -0.0010, 2.4900], [50.0, 0.0011, -2.4900], 4.7461),
    ([50.0, 2.5000, 0.0], [50.0, 0.0, -2.5000], 4.3065),
    ([50.0, 2.5000, 0.0], [73.0, 25.0, -18.0], 27.1492),
    ([50.0, 2.5000, 0.0], [61.0, -5.0, 29.0], 22.8977),
    ([50.0, 2.5000, 0.0], [56.0, -27.0, -3.0], 31.9030),
    ([50.0, 2.5000, 0.0], [58.0, 24.0, 15.0], 19.4535),
    ([50.0, 2.5000, 0.0], [50.0, 3.1736, 0.5854], 1.0000),
    ([50.0, 2.5000, 0.0], [50.0, 3.2972, 0.0], 1.0000),
    ([50.0, 2.5000, 0.0], [50.0, 1.8634, 0.5757], 1.0000),
    ([50.0, 2.5000, 0.0], [50.0, 3.2592, 0.3350], 1.0000),
    (
        [60.2574, -34.0099, 36.2677],
        [60.4626, -34.1751, 39.4387],
        1.2644,
    ),
    (
        [63.0109, -31.0961, -5.8663],
        [62.8187, -29.7946, -4.0864],
        1.2630,
    ),
    (
        [61.2901, 3.7196, -5.3901],
        [61.4292, 2.2480, -4.9620],
        1.8731,
    ),
    (
        [35.0831, -44.1164, 3.7933],
        [35.0232, -40.0716, 1.5901],
        1.8645,
    ),
    (
        [22.7233, 20.0904, -46.6940],
        [23.0331, 14.9730, -42.5619],
        2.0373,
    ),
    (
        [36.4612, 47.8580, 18.3852],
        [36.2715, 50.5065, 21.2231],
        1.4146,
    ),
    (
        [90.8027, -2.0831, 1.4410],
        [91.1528, -1.6435, 0.0447],
        1.4441,
    ),
    (
        [90.9257, -0.5406, -0.9208],
        [88.6381, -0.8985, -0.7239],
        1.5381,
    ),
    (
        [6.7747, -0.2908, -2.4247],
        [5.8714, -0.0985, -2.2286],
        0.6377,
    ),
    (
        [2.0776, 0.0795, -1.1350],
        [0.9033, -0.0636, -0.5514],
        0.9082,
    ),
];

#[test]
fn ciede2000_is_sharma_wu_and_dalals_on_each_of_their_pairs() {
    for (i, (first, second, want)) in PAIRS.iter().enumerate() {
        let got = delta_e00(*first, *second);
        assert!(
            (got - want).abs() < 5e-5,
            "pair {}: {got}, not {want}",
            i + 1
        );
        let back = delta_e00(*second, *first);
        assert!(
            (back - got).abs() < 1e-12,
            "pair {}: not the same both ways",
            i + 1
        );
    }
    assert_eq!(delta_e00([50.0, 10.0, -5.0], [50.0, 10.0, -5.0]), 0.0);
}

/// Pairs whose hues are more than 180° apart, which Sharma, Wu and Dalal's pairs leave out,
/// with the server's own CIEDE2000 (`tetera-imaging`, written apart from this) to 10⁻⁹.
const FAR: [([f64; 3], [f64; 3], f64); 4] = [
    // Hues 4° and 190°: their mean the long way, 277°, where blue's rotation is largest.
    ([50.0, 30.0, 2.0], [55.0, -50.0, -9.0], 66.109_388_316_944),
    // Hues 89° and 272°: their mean just past 0°, so the other way round.
    ([50.0, 0.4, 20.0], [60.0, 2.0, -60.0], 42.355_834_381_086),
    // Hues 162° and 349°: their mean 75°.
    ([45.0, -30.0, 10.0], [55.0, 50.0, -10.0], 60.498_257_843_213),
    // A hue of exactly 180°: a* below zero, b* zero.
    ([50.0, -20.0, 0.0], [55.0, -18.0, 4.0], 5.866_047_534_035),
];

#[test]
fn ciede2000_takes_hues_the_short_way_round_the_circle() {
    for (i, (first, second, want)) in FAR.iter().enumerate() {
        for got in [delta_e00(*first, *second), delta_e00(*second, *first)] {
            assert!(
                (got - want).abs() < 1e-9,
                "pair {}: {got}, not {want}",
                i + 1
            );
        }
    }
}

#[test]
fn cie76_is_the_straight_distance() {
    assert_eq!(delta_e76([50.0, 0.0, 0.0], [53.0, 4.0, 0.0]), 5.0);
    assert_eq!(delta_e76([10.0, -3.0, 7.0], [10.0, -3.0, 7.0]), 0.0);
}

fn rgb_u8(samples: Vec<u8>) -> Data {
    Data::U8 {
        width: (samples.len() / 3) as u32,
        height: 1,
        channels: 3,
        samples,
    }
}

fn floats(data: &Data) -> &[f32] {
    match data {
        Data::F32 { samples, .. } => samples,
        other => panic!("not floats: {other:?}"),
    }
}

#[test]
fn a_picture_in_each_sample_type_becomes_lab_its_white_and_encoding_heeded() {
    let lab_of = |rgb: [f64; 3]| lab(xyz(rgb));
    // 8 bits, sRGB-encoded: white, black, and a middle grey.
    let got = run_in_memory(
        &Lab,
        LabParams::default(),
        &[rgb_u8(vec![255, 255, 255, 0, 0, 0, 128, 128, 128])],
    )
    .unwrap();
    let got = floats(&got[0]);
    let grey = lab_of([decode(128.0 / 255.0); 3]);
    let want = [100.0, 0.0, 0.0, 0.0, 0.0, 0.0, grey[0], grey[1], grey[2]];
    for (g, w) in got.iter().zip(want) {
        assert!((f64::from(*g) - w).abs() < 1e-4, "{got:?}");
    }
    // 16 bits, linear, 12 significant: 4095 is white.
    let u16s = Data::U16 {
        width: 1,
        height: 1,
        channels: 3,
        samples: vec![4_095, 0, 0],
    };
    let params = LabParams {
        encoding: Encoding::Linear,
        white: Some(4_095.0),
    };
    let got = run_in_memory(&Lab, params, &[u16s]).unwrap();
    let red = lab_of([1.0, 0.0, 0.0]);
    for (g, w) in floats(&got[0]).iter().zip(red) {
        assert!((f64::from(*g) - w).abs() < 1e-4, "{got:?}");
    }
    // Floats, linear, white at 1 by default.
    let f32s = Data::F32 {
        width: 1,
        height: 1,
        channels: 3,
        samples: vec![0.2, 0.4, 0.6],
    };
    let params = LabParams {
        encoding: Encoding::Linear,
        white: None,
    };
    let got = run_in_memory(&Lab, params, &[f32s]).unwrap();
    let want = lab_of([0.2, 0.4, 0.6].map(|v: f32| f64::from(v)));
    for (g, w) in floats(&got[0]).iter().zip(want) {
        assert!((f64::from(*g) - w).abs() < 1e-4, "{got:?}");
    }
}

#[test]
fn a_difference_is_pixel_by_pixel_to_another_picture_or_to_one_colour() {
    let picture = |samples: Vec<f32>| Data::F32 {
        width: 2,
        height: 1,
        channels: 3,
        samples,
    };
    let first = picture(vec![50.0, 2.6772, -79.7751, 50.0, 0.0, 0.0]);
    let second = picture(vec![50.0, 0.0, -82.7485, 50.0, -1.0, 2.0]);
    let got = run_in_memory(&DeltaE, DeltaParams::default(), &[first.clone(), second]).unwrap();
    let got = floats(&got[0]).to_vec();
    assert!(
        (got[0] - 2.0425).abs() < 1e-3 && (got[1] - 2.3669).abs() < 1e-3,
        "{got:?}"
    );

    let params = DeltaToParams {
        formula: Formula::Cie76,
        colour: [50.0, 0.0, 0.0],
    };
    let got = run_in_memory(&DeltaETo, params, &[first]).unwrap();
    let got = floats(&got[0]).to_vec();
    let want = 2.6772_f64.hypot(-79.7751) as f32;
    assert!((got[0] - want).abs() < 1e-3 && got[1] == 0.0, "{got:?}");
}

#[test]
fn wrong_parameters_and_pictures_are_refused() {
    for white in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let params = LabParams {
            encoding: Encoding::Srgb,
            white: Some(white),
        };
        let why = run_in_memory(&Lab, params, &[rgb_u8(vec![1, 2, 3])]).unwrap_err();
        assert!(why.contains("white"), "{why}");
    }
    let params = DeltaToParams {
        formula: Formula::Ciede2000,
        colour: [f64::NAN, 0.0, 0.0],
    };
    let lab = Data::F32 {
        width: 1,
        height: 1,
        channels: 3,
        samples: vec![50.0, 0.0, 0.0],
    };
    let why = run_in_memory(&DeltaETo, params, std::slice::from_ref(&lab)).unwrap_err();
    assert!(why.contains("colour"), "{why}");
    // Two pictures of different sizes.
    let wide = Data::F32 {
        width: 2,
        height: 1,
        channels: 3,
        samples: vec![0.0; 6],
    };
    let why = run_in_memory(&DeltaE, DeltaParams::default(), &[lab, wide]).unwrap_err();
    assert!(why.contains("one size"), "{why}");
}

#[test]
fn the_nodes_ports_say_what_they_take_and_give() {
    let rgb = PortType::Image {
        channels: Some(3),
        sample: None,
    };
    let lab = PortType::Image {
        channels: Some(3),
        sample: Some(Sample::F32),
    };
    let grey = PortType::Image {
        channels: Some(1),
        sample: Some(Sample::F32),
    };
    let d = Lab.descriptor();
    assert_eq!((d.inputs[0].ty, d.outputs[0].ty), (rgb, lab));
    let d = DeltaE.descriptor();
    assert_eq!(
        d.inputs.iter().map(|p| p.ty).collect::<Vec<_>>(),
        [lab, lab]
    );
    assert_eq!(d.outputs[0].ty, grey);
    let d = DeltaETo.descriptor();
    assert_eq!((d.inputs.len(), d.outputs[0].ty), (1, grey));
}
