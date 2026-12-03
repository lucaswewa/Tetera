//! The spiral's shape, the parameters refused, and the descriptor. Its run on the instrument is
//! `tetera-api`'s tests.

use super::*;

fn distance([ax, ay]: [f64; 2], [bx, by]: [f64; 2]) -> f64 {
    (ax - bx).hypot(ay - by)
}

#[test]
fn it_starts_in_the_middle_and_its_points_are_soon_a_spacing_apart() {
    let points: Vec<_> = spiral(10.0).take(500).collect();
    assert_eq!(points[0], [0.0, 0.0]);
    for (n, pair) in points.windows(2).enumerate() {
        // A chord is shorter than its arc, and the spiral curls most in the middle.
        let apart = distance(pair[0], pair[1]);
        let least = match n {
            0 => 5.0,
            1..6 => 8.9,
            _ => 9.7,
        };
        assert!((least..=10.0 + 1e-9).contains(&apart), "{n}: {apart}");
    }
}

#[test]
fn its_turns_are_a_spacing_apart() {
    for [x, y] in spiral(10.0).take(500) {
        // On r = bθ, the radius over the spacing is the angle in turns.
        let turns = x.hypot(y) / 10.0;
        let off = (turns - y.atan2(x) / TAU).rem_euclid(1.0);
        assert!(off.min(1.0 - off) < 1e-6 || turns < 1e-9, "{x}, {y}: {off}");
    }
}

#[test]
fn no_two_points_are_close() {
    let points: Vec<_> = spiral(10.0).take(300).collect();
    for (n, a) in points.iter().enumerate() {
        for b in &points[..n] {
            assert!(distance(*a, *b) > 5.0, "{a:?} and {b:?}");
        }
    }
}

#[test]
fn it_is_as_long_as_its_points_say() {
    // Its length over b, summed from short pieces of the curve to the last point's angle.
    let last = spiral(TAU).nth(40).unwrap();
    let end = last[0].hypot(last[1]);
    let pieces = 200_000;
    let piece = end / f64::from(pieces);
    let sum: f64 = (0..pieces)
        .map(|i| ((f64::from(i) + 0.5) * piece).hypot(1.0) * piece)
        .sum();
    assert!((sum - 40.0 * TAU).abs() < 1e-3, "{sum}");
}

fn params(frames: u64, spacing_um: Option<f64>) -> Params {
    Params {
        project: "p".into(),
        name: "a spiral".into(),
        frames,
        spacing_um,
    }
}

#[test]
fn what_it_cant_run_with_is_refused() {
    let why = |p: &Params| SpiralScan.check(p).unwrap_err();
    for frames in [0, 10_001] {
        assert_eq!(
            why(&params(frames, None)),
            format!("its frames are from 1 to 10000, not {frames}")
        );
    }
    for spacing in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            why(&params(5, Some(spacing))),
            format!("its spacing is more than 0 µm, not {spacing}")
        );
    }
    for (project, name) in [("", "a"), ("p", "")] {
        let p = Params {
            project: project.into(),
            name: name.into(),
            ..params(5, None)
        };
        assert_eq!(why(&p), "its project and its name aren't empty");
    }
    for good in [params(1, None), params(10_000, Some(0.1))] {
        assert_eq!(SpiralScan.check(&good), Ok(()));
    }
}

#[test]
fn its_parameters_are_read_and_a_misspelt_one_is_refused() {
    let read = |json: Value| serde_json::from_value::<Params>(json);
    let given = json!({ "project": "p", "name": "a spiral", "frames": 5 });
    assert_eq!(read(given).unwrap(), params(5, None));
    let misspelt = json!({ "project": "p", "name": "n", "frames": 5, "spacing": 2.0 });
    assert!(read(misspelt).unwrap_err().to_string().contains("spacing"));
    assert_eq!(SpiralScan.descriptor().id, "samples.spiral_scan");
}
