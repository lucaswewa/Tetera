//! The colour science, on the CPU, in `f64`: the sRGB curve (IEC 61966-2-1:1999), linear sRGB
//! to CIE XYZ and XYZ to CIELAB under sRGB's D65 white (CIE 15:2018), and two colour
//! differences: ΔE*ab, the distance in CIELAB (CIE 1976), and CIEDE2000, step by step as
//! Sharma, Wu and Dalal (2005) give it. The GPU's kernels, in `kernels/colour.cu`, do the same
//! in `f32`.

/// IEC 61966-2-1's matrix from linear sRGB to CIE XYZ, row by row: X, Y and Z.
pub const SRGB_TO_XYZ: [[f64; 3]; 3] = [
    [0.4124, 0.3576, 0.1805],
    [0.2126, 0.7152, 0.0722],
    [0.0193, 0.1192, 0.9505],
];

/// sRGB's encoded value `v`, white at 1, made linear: a straight line near black, a power of
/// 2.4 above it.
pub fn decode(v: f64) -> f64 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear sRGB to CIE XYZ.
pub fn xyz(rgb: [f64; 3]) -> [f64; 3] {
    SRGB_TO_XYZ.map(|row| row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2])
}

/// sRGB's white, D65, in XYZ: the matrix's rows summed, so that (1, 1, 1) is white exactly.
pub fn white() -> [f64; 3] {
    SRGB_TO_XYZ.map(|row| row[0] + row[1] + row[2])
}

/// CIE XYZ to CIELAB under sRGB's white. Below (6/29)³ of the white, the cube root becomes a
/// straight line, so that dark colours don't amplify noise.
pub fn lab(xyz: [f64; 3]) -> [f64; 3] {
    const D: f64 = 6.0 / 29.0;
    let f = |t: f64| {
        if t > D * D * D {
            t.cbrt()
        } else {
            t / (3.0 * D * D) + 4.0 / 29.0
        }
    };
    let w = white();
    let [fx, fy, fz] = [0, 1, 2].map(|i| f(xyz[i] / w[i]));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// ΔE*ab: the straight distance between two CIELAB colours.
pub fn delta_e76(first: [f64; 3], second: [f64; 3]) -> f64 {
    let [dl, da, db] = [0, 1, 2].map(|i| second[i] - first[i]);
    (dl * dl + da * da + db * db).sqrt()
}

/// CIEDE2000 between two CIELAB colours, its weights kL, kC and kH 1, by Sharma, Wu and Dalal's
/// steps, their numbers in the comments.
pub fn delta_e00(first: [f64; 3], second: [f64; 3]) -> f64 {
    let [l1, a1, b1] = first;
    let [l2, a2, b2] = second;
    // `c`⁷ over `c`⁷ + 25⁷: near 1 for vivid colours, near 0 for greys.
    let vivid = |c: f64| {
        let c7 = c.powi(7);
        c7 / (c7 + 25_f64.powi(7))
    };
    // (2)–(5): a* stretched for colours near grey, then chroma and hue again.
    let mean_chroma = (a1.hypot(b1) + a2.hypot(b2)) / 2.0;
    let g = 0.5 * (1.0 - vivid(mean_chroma).sqrt());
    let (a1, a2) = ((1.0 + g) * a1, (1.0 + g) * a2);
    let (c1, c2) = (a1.hypot(b1), a2.hypot(b2));
    let (h1, h2) = (hue(a1, b1), hue(a2, b2));
    // (8)–(10): the differences in lightness, chroma and hue.
    let (dl, dc) = (l2 - l1, c2 - c1);
    let both = c1 * c2 != 0.0;
    let dh = if !both {
        0.0
    } else if (h2 - h1).abs() <= 180.0 {
        h2 - h1
    } else if h2 - h1 > 180.0 {
        h2 - h1 - 360.0
    } else {
        h2 - h1 + 360.0
    };
    let dh_big = 2.0 * (c1 * c2).sqrt() * (dh / 2.0).to_radians().sin();
    // (12)–(14): the means, the mean hue the short way round the circle.
    let l = (l1 + l2) / 2.0;
    let c = (c1 + c2) / 2.0;
    let h = if !both {
        h1 + h2
    } else if (h1 - h2).abs() <= 180.0 {
        (h1 + h2) / 2.0
    } else if h1 + h2 < 360.0 {
        (h1 + h2 + 360.0) / 2.0
    } else {
        (h1 + h2 - 360.0) / 2.0
    };
    // (15)–(21): the weights, and the rotation that blue's hues need.
    let cos = |degrees: f64| degrees.to_radians().cos();
    let t = 1.0 - 0.17 * cos(h - 30.0) + 0.24 * cos(2.0 * h) + 0.32 * cos(3.0 * h + 6.0)
        - 0.20 * cos(4.0 * h - 63.0);
    let rotation = 30.0 * (-((h - 275.0) / 25.0).powi(2)).exp();
    let rc = 2.0 * vivid(c).sqrt();
    let l50 = (l - 50.0).powi(2);
    let sl = 1.0 + 0.015 * l50 / (20.0 + l50).sqrt();
    let sc = 1.0 + 0.045 * c;
    let sh = 1.0 + 0.015 * c * t;
    let rt = -(2.0 * rotation).to_radians().sin() * rc;
    // (22).
    let (dl, dc, dh) = (dl / sl, dc / sc, dh_big / sh);
    (dl * dl + dc * dc + dh * dh + rt * dc * dh).sqrt()
}

/// The hue angle of (`a`, `b`), degrees from 0 up to 360; 0 for a grey.
fn hue(a: f64, b: f64) -> f64 {
    if a == 0.0 && b == 0.0 {
        0.0
    } else {
        b.atan2(a).to_degrees().rem_euclid(360.0)
    }
}
