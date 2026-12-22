//! The steadier on synthetic frames bent by a known vibration, as a rolling shutter bends them:
//! found, steadied and straightened, as mode 0's crawling ripple and mode 1's jumping one; a
//! still image left as it came; a blank field and a moved stage passed through, and recovered
//! from. And its parts: the circle, the evidence's peak, the bands' layout and the warp.

use super::*;

/// A uniform draw in [0, 1) from `state`, a 64-bit LCG's.
fn next(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*state >> 11) as f64 / (1u64 << 53) as f64
}

/// A scene: smoothed noise, as a sample's texture is, `w` × `h`, values about 128.
struct Scene {
    w: usize,
    h: usize,
    v: Vec<f32>,
}

impl Scene {
    fn new(w: usize, h: usize, seed: u64) -> Self {
        let mut state = seed;
        let v: Vec<f32> = (0..w * h).map(|_| next(&mut state) as f32).collect();
        Self { w, h, v }.blurred()
    }

    /// Box-blurred three times along each axis, 5 wide, and scaled about 128 again: from noise,
    /// blobs of a few pixels; then smoother, as tissue is at the frame's scale.
    fn blurred(self) -> Self {
        let Self { w, h, mut v } = self;
        for _ in 0..3 {
            let mut out = v.clone();
            for y in 0..h {
                for x in 0..w {
                    let s: f32 = (0..5)
                        .map(|k| v[y * w + (x + k).saturating_sub(2).min(w - 1)])
                        .sum();
                    out[y * w + x] = s / 5.0;
                }
            }
            v = out.clone();
            for y in 0..h {
                for x in 0..w {
                    let s: f32 = (0..5)
                        .map(|k| v[(y + k).saturating_sub(2).min(h - 1) * w + x])
                        .sum();
                    out[y * w + x] = s / 5.0;
                }
            }
            v = out;
        }
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len() as f32).sqrt();
        Self {
            w,
            h,
            v: v.iter().map(|x| 128.0 + (x - mean) / sd * 40.0).collect(),
        }
    }

    /// Bilinearly at (`x`, `y`), clamped.
    fn at(&self, x: f64, y: f64) -> f32 {
        let x = x.clamp(0.0, (self.w - 2) as f64);
        let y = y.clamp(0.0, (self.h - 2) as f64);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
        let v = |xx, yy| self.v[yy * self.w + xx];
        let top = v(x0, y0) + (v(x0 + 1, y0) - v(x0, y0)) * fx;
        let bottom = v(x0, y0 + 1) + (v(x0 + 1, y0 + 1) - v(x0, y0 + 1)) * fx;
        top + (bottom - top) * fy
    }
}

const W: usize = 640;
const H: usize = 640;
/// The scene's margin about the frame.
const M: usize = 24;

/// A vibration: amplitudes along x and y, image pixels; cycles a frame row; the phase's step
/// a frame, cycles; and y's lead, cycles.
#[derive(Clone, Copy)]
struct Vibration {
    amplitude: [f64; 2],
    kappa: f64,
    step: f64,
    lead: f64,
}

/// Mode 0's: 6.9 cycles a frame, crawling.
const CRAWLING: Vibration = Vibration {
    amplitude: [1.0, 0.8],
    kappa: 6.9 / H as f64,
    step: -0.035,
    lead: 0.25,
};

/// Mode 1's: 1.7 cycles a frame, jumping.
const JUMPING: Vibration = Vibration {
    amplitude: [1.0, 0.8],
    kappa: 1.7 / H as f64,
    step: 0.27,
    lead: 0.25,
};

/// The virtual camera's live mode at 53 frames a second, the image at the frame's scale: under
/// a cycle a frame, five and three pixels, crawling back.
const WIDE: Vibration = Vibration {
    amplitude: [5.0, 3.0],
    kappa: 0.94 / H as f64,
    step: -0.057,
    lead: 0.25,
};

impl Vibration {
    /// Frame `i`'s displacement of row `y`, image pixels, the frame's offset `c` added.
    fn at(&self, i: usize, y: f64, c: [f64; 2]) -> [f64; 2] {
        let phase = TAU * (self.kappa * (y + 0.5) + self.step * i as f64);
        [
            c[0] + self.amplitude[0] * phase.sin(),
            c[1] + self.amplitude[1] * (phase + TAU * self.lead).sin(),
        ]
    }
}

/// Frame `i` of `scene` under `vibration`, its content moved by `c` too, with a grain of σ 1,
/// one grey channel; or three, the scene's grey in each. The vibration and `c` within the
/// scene's margin.
fn frame(scene: &Scene, vibration: &Vibration, i: usize, c: [f64; 2], channels: u8) -> Image<u8> {
    let mut grain = 0x9e37_79b9 ^ i as u64;
    let mut data = Vec::with_capacity(W * H * usize::from(channels));
    for y in 0..H {
        let [dx, dy] = vibration.at(i, y as f64, c);
        // The row's fractions the same along it.
        let (sx, sy) = (M as f64 - dx, (y + M) as f64 - dy);
        let (x0, y0) = (sx.floor() as usize, sy.floor() as usize);
        let (fx, fy) = ((sx - x0 as f64) as f32, (sy - y0 as f64) as f32);
        let (r0, r1) = (&scene.v[y0 * scene.w..], &scene.v[(y0 + 1) * scene.w..]);
        for x in 0..W {
            let (a, b) = (x0 + x, x0 + x + 1);
            let top = r0[a] + (r0[b] - r0[a]) * fx;
            let bottom = r1[a] + (r1[b] - r1[a]) * fx;
            // A grain of σ 1: a uniform draw's, scaled.
            let n = (next(&mut grain) as f32 - 0.5) * 12f32.sqrt();
            let v = (top + (bottom - top) * fy + n).round().clamp(0.0, 255.0) as u8;
            data.extend(std::iter::repeat_n(v, usize::from(channels)));
        }
    }
    Image::new(W as u32, H as u32, channels, data).unwrap()
}

/// The image's grey plane, its first channel's.
fn plane(image: &Image<u8>) -> Vec<f32> {
    let c = usize::from(image.channels());
    image
        .data()
        .iter()
        .step_by(c)
        .map(|v| f32::from(*v))
        .collect()
}

/// The scene as an unmoved frame shows it.
fn truth(scene: &Scene) -> Vec<f32> {
    (0..W * H)
        .map(|k| scene.at((k % W + M) as f64, (k / W + M) as f64))
        .collect()
}

/// Each of 12 bands' shift of `image` against `against`, along x and y, as phase correlation
/// finds it: the judge's own bands, 32 rows tall, not the steadier's, their bias along y
/// measured as the steadier's is and taken out.
fn shifts(against: &[f32], image: &[f32]) -> Vec<[f64; 2]> {
    let (bh, left, bw) = (32, 40, 560);
    let mut correlator = Correlator::new(bw, bh).unwrap();
    let mut band = |first: &[f32], second: &[f32], i: usize| {
        let y0 = 32 + i * bh;
        let cut = |p: &[f32]| -> Vec<f32> {
            (y0..y0 + bh)
                .flat_map(|y| p[y * W + left..y * W + left + bw].to_vec())
                .collect()
        };
        correlator
            .correlate(&cut(first), &cut(second))
            .unwrap()
            .shift
    };
    // Its gain: against itself moved half a pixel each way.
    let moved: Vec<f32> = (0..W * H)
        .map(|k| {
            let (x, y) = (k % W, k / W);
            let (l, u) = (x.saturating_sub(1), y.saturating_sub(1));
            (against[u * W + l] + against[u * W + x] + against[y * W + l] + against[k]) / 4.0
        })
        .collect();
    let gains: Vec<[f64; 2]> = (0..12)
        .map(|i| band(against, &moved, i).map(|s| s / 0.5))
        .collect();
    let gain = [0, 1].map(|a| median(gains.iter().map(|g| g[a])).unwrap());
    (0..12)
        .map(|i| {
            let s = band(against, image, i);
            [s[0] / gain[0], s[1] / gain[1]]
        })
        .collect()
}

/// The largest of the bands' shifts along each axis, pixels.
fn worst(shifts: &[[f64; 2]]) -> [f64; 2] {
    [0, 1].map(|a| shifts.iter().map(|s| s[a].abs()).fold(0.0, f64::max))
}

fn shown() -> Shown {
    Shown::of(
        0,
        (W as u32, H as u32),
        (W as u32, H as u32),
        Some(Duration::from_micros(40)),
    )
}

#[test]
fn a_vibration_is_found_steadied_then_straightened_crawling_or_jumping() {
    let fine = Scene::new(W + 2 * M, H + 2 * M, 7);
    // Smoother, its bands' shifts along y past `AGAIN` read long: registered again.
    let smooth = Scene::new(W + 2 * M, H + 2 * M, 21).blurred();
    for (name, vibration, channels, scene) in [
        ("crawling", CRAWLING, 1, &fine),
        ("jumping", JUMPING, 3, &fine),
        // Under a cycle a frame.
        ("wide", WIDE, 3, &smooth),
    ] {
        let truth = truth(scene);
        let mut steadier = Steadier::new();
        let mut states = Vec::new();
        let mut last: Option<Vec<f32>> = None;
        for i in 0..28 {
            let raw = frame(scene, &vibration, i, [0.0; 2], channels);
            let steadied = steadier.steady(raw.clone(), shown());
            let m = steadied.measure;
            states.push(m.state);
            let out = plane(&steadied.image);
            // Within 0.15 pixels, or a tenth of a wide vibration: under a cycle a frame, its
            // sine and offset alike, the phasors the reference's ripple is found from scatter
            // more, and the smoother scene registers less sharply.
            let within = vibration.amplitude.map(|a| f64::max(0.15, 0.1 * a));
            // At 40 µs a row: the frequency within 1 % from the first frame it's known.
            let hz = vibration.kappa / 40e-6;
            if m.state == State::Steady
                && states.iter().filter(|s| **s == State::Steady).count() == 1
            {
                assert!(
                    (m.frequency - hz).abs() < 0.01 * hz,
                    "{name} frame {i}: {m:?}, {hz} Hz"
                );
            }
            if m.state == State::Straight && i >= 16 && i % 3 == 0 {
                // Straight: the scene, its ripple and its offset gone.
                let left = worst(&shifts(&truth, &out));
                let raw = worst(&shifts(&truth, &plane(&raw)));
                assert!(
                    left[0] < within[0] && left[1] < within[1],
                    "{name} frame {i}: left {left:?}, raw {raw:?}"
                );
                // Its measure the vibration's, in the frame's pixels, within a tenth; a wide
                // one's within 4 %, its bands shifted far along y registered again.
                let near = if name == "wide" { 0.04 } else { 0.1 };
                for (axis, truth) in vibration.amplitude.iter().enumerate() {
                    assert!(
                        (m.amplitude[axis] - truth).abs() < near * truth,
                        "{name} frame {i}: {m:?}"
                    );
                }
                // And then within 0.5 %.
                assert!(
                    (m.frequency - hz).abs() < 0.005 * hz,
                    "{name}: {m:?}, {hz} Hz"
                );
                // Still from frame to frame.
                let moved = worst(&shifts(last.as_ref().unwrap(), &out));
                assert!(
                    moved[0] < within[0] && moved[1] < within[1],
                    "{name} {i}: {moved:?}"
                );
            }
            if i >= 15 {
                last = Some(out);
            }
        }
        let k = steadier.frequency().expect("found");
        assert!(
            (k - vibration.kappa).abs() < 0.005 * vibration.kappa,
            "{name}: {k} against {}",
            vibration.kappa
        );
        // The first its reference, and learning; then steady; straight by the 12th.
        assert_eq!(states[0], State::Learning, "{name}: {states:?}");
        assert!(
            states[1..5].iter().all(|s| *s == State::Learning),
            "{name}: {states:?}"
        );
        assert!(states.contains(&State::Steady), "{name}: {states:?}");
        assert!(
            states[12..].iter().all(|s| *s == State::Straight),
            "{name}: {states:?}"
        );
    }
}

#[test]
fn steady_matches_each_frame_to_the_reference_before_its_ripple_is_known() {
    let scene = Scene::new(W + 2 * M, H + 2 * M, 11);
    let mut steadier = Steadier::new();
    let first = frame(&scene, &JUMPING, 0, [0.0; 2], 1);
    let reference = plane(&first);
    steadier.steady(first, shown());
    for i in 1..8 {
        let raw = frame(&scene, &JUMPING, i, [0.3, -0.2], 1);
        let steadied = steadier.steady(raw.clone(), shown());
        if steadied.measure.state == State::Steady {
            // The reference's own ripple kept, the frame's against it gone.
            let left = worst(&shifts(&reference, &plane(&steadied.image)));
            let raw = worst(&shifts(&reference, &plane(&raw)));
            assert!(
                left[0] < 0.15 && left[1] < 0.15,
                "frame {i}: {left:?} from {raw:?}"
            );
            assert!(steadied.moved);
            return;
        }
    }
    panic!("never steady");
}

#[test]
fn a_still_image_is_left_as_it_came() {
    let scene = Scene::new(W + 2 * M, H + 2 * M, 3);
    let still = Vibration {
        amplitude: [0.0; 2],
        ..CRAWLING
    };
    let mut steadier = Steadier::new();
    for i in 0..12 {
        let raw = frame(&scene, &still, i, [0.0; 2], 3);
        let steadied = steadier.steady(raw.clone(), shown());
        assert_eq!(steadied.image, raw, "frame {i}");
        assert!(!steadied.moved);
        assert_eq!(steadied.measure.state, State::Learning, "frame {i}");
    }
    assert_eq!(steadier.frequency(), None);
    // And once a vibration is known and straightened, a frame of none, nor any offset, goes
    // out as it came.
    let mut steadier = Steadier::new();
    for i in 0..16 {
        steadier.steady(frame(&scene, &JUMPING, i, [0.0; 2], 3), shown());
    }
    let raw = frame(&scene, &still, 16, [0.0; 2], 3);
    let steadied = steadier.steady(raw.clone(), shown());
    assert_eq!(steadied.measure.state, State::Straight);
    assert!(!steadied.moved, "{:?}", steadied.measure);
    assert_eq!(steadied.image, raw);
}

#[test]
fn a_blank_field_and_a_moved_stage_pass_through_and_it_recovers() {
    let scene = Scene::new(W + 2 * M, H + 2 * M, 5);
    let mut steadier = Steadier::new();
    let mut i = 0;
    let mut run = |steadier: &mut Steadier, c: [f64; 2], n: usize| -> Vec<State> {
        (0..n)
            .map(|_| {
                i += 1;
                steadier
                    .steady(frame(&scene, &JUMPING, i, c, 1), shown())
                    .measure
                    .state
            })
            .collect()
    };
    let states = run(&mut steadier, [0.0; 2], 16);
    assert_eq!(states.last(), Some(&State::Straight), "{states:?}");
    // The stage moved 5 pixels: passed through; the next frame the new reference; then
    // steady at once, the frequency kept, and straight again.
    let states = run(&mut steadier, [5.0, 0.0], 14);
    assert_eq!(states[0], State::Passed, "{states:?}");
    assert_eq!(states[1], State::Learning, "{states:?}");
    assert_eq!(states[2], State::Steady, "{states:?}");
    assert_eq!(states.last(), Some(&State::Straight), "{states:?}");
    // A blank field: too few bands.
    let blank = Image::new(W as u32, H as u32, 1, vec![90; W * H]).unwrap();
    let steadied = steadier.steady(blank.clone(), shown());
    assert_eq!(steadied.measure.state, State::Passed);
    assert_eq!(steadied.image, blank);
    // And the next, no reference now: passed through too, not made the reference.
    for _ in 0..3 {
        assert_eq!(
            steadier.steady(blank.clone(), shown()).measure.state,
            State::Passed
        );
    }
    // And a field mostly blank, its top fifth the scene: still too few.
    let run_on = run(&mut steadier, [0.0; 2], 12);
    assert_eq!(run_on.last(), Some(&State::Straight), "{run_on:?}");
    let mut mostly = frame(&scene, &JUMPING, 100, [0.0; 2], 1).into_data();
    mostly[W * H / 5..].fill(90);
    let mostly = Image::new(W as u32, H as u32, 1, mostly).unwrap();
    assert_eq!(
        steadier.steady(mostly, shown()).measure.state,
        State::Passed
    );
    // And back.
    let states = run(&mut steadier, [5.0, 0.0], 12);
    assert_eq!(states[0], State::Learning, "{states:?}");
    assert_eq!(states[1], State::Steady, "{states:?}");
    assert_eq!(states.last(), Some(&State::Straight), "{states:?}");
    // Its rows torn 2 pixels one way and the other in blocks of 32, as no vibration of the
    // frequency found could: unlike the reference, though its offset, about the stage's 5
    // pixels, is none.
    let (one, other) = (
        frame(&scene, &JUMPING, 200, [7.0, 0.0], 1),
        frame(&scene, &JUMPING, 200, [3.0, 0.0], 1),
    );
    let torn: Vec<u8> = (0..W * H)
        .map(|k| {
            if (k / W / 32).is_multiple_of(2) {
                one.data()[k]
            } else {
                other.data()[k]
            }
        })
        .collect();
    let torn = Image::new(W as u32, H as u32, 1, torn).unwrap();
    assert_eq!(steadier.steady(torn, shown()).measure.state, State::Passed);
    let states = run(&mut steadier, [5.0, 0.0], 12);
    assert_eq!(states.last(), Some(&State::Straight), "{states:?}");
    // Another scene altogether: unlike the reference.
    let other = Scene::new(W + 2 * M, H + 2 * M, 99);
    let state = steadier
        .steady(frame(&other, &JUMPING, 0, [0.0; 2], 1), shown())
        .measure
        .state;
    assert_eq!(state, State::Passed);
    // Forgotten, the frequency too.
    steadier.forget();
    assert_eq!(steadier.frequency(), None);
}

#[test]
fn a_third_of_the_bands_is_the_least_that_is_steadied() {
    // 608 rows: 24 bands of 24 from row 16. The scene in the first 8, or 7, and none below.
    let scene = Scene::new(W + 2 * M, H + 2 * M, 31);
    let h = 608;
    let cut = |i: usize, rows: usize| {
        let mut data = frame(&scene, &JUMPING, i, [0.0; 2], 1).into_data();
        data.truncate(W * h);
        data[W * (16 + 24 * rows)..].fill(90);
        Image::new(W as u32, h as u32, 1, data).unwrap()
    };
    let shown = Shown::of(0, (W as u32, h as u32), (W as u32, h as u32), None);
    assert_eq!(Layout::of(W, h).map(|l| (l.n, l.height)), Some((24, 24)));
    let mut steadier = Steadier::new();
    let states: Vec<State> = (0..8)
        .map(|i| steadier.steady(cut(i, 8), shown).measure.state)
        .collect();
    assert!(!states.contains(&State::Passed), "{states:?}");
    let mut steadier = Steadier::new();
    for i in 0..3 {
        assert_eq!(
            steadier.steady(cut(i, 7), shown).measure.state,
            State::Passed
        );
    }
}

#[test]
fn a_binned_image_is_steadied_in_its_frames_rows_and_pixels() {
    // Each image row two of the frame's, and each column three, read 20 µs apart.
    let scene = Scene::new(W + 2 * M, H + 2 * M, 29);
    let binned = Shown::of(
        0,
        (3 * W as u32, 2 * H as u32),
        (W as u32, H as u32),
        Some(Duration::from_micros(20)),
    );
    // Jumping, and under a cycle a frame: the search's range in the frame's rows.
    for vibration in [JUMPING, WIDE] {
        let mut steadier = Steadier::new();
        let mut last = Measure::default();
        for i in 0..40 {
            last = steadier
                .steady(frame(&scene, &vibration, i, [0.0; 2], 1), binned)
                .measure;
        }
        assert_eq!(last.state, State::Straight, "{last:?}");
        // The circle's last 30 phasors kept, of 35.
        assert_eq!(steadier.phasors.each_ref().map(|p| p.len()), [CIRCLE; 2]);
        // The frequency a frame row half the image's, the same in Hz; the amplitude in the
        // frame's pixels three times along x and twice along y.
        let k = vibration.kappa / 2.0;
        let found = steadier.frequency().unwrap();
        assert!((found - k).abs() < 0.005 * k, "{found} against {k}");
        assert!(
            (last.frequency - k / 20e-6).abs() < 0.005 * k / 20e-6,
            "{last:?}"
        );
        for ((axis, a), times) in vibration.amplitude.iter().enumerate().zip([3.0, 2.0]) {
            assert!(
                (last.amplitude[axis] - times * a).abs() < 0.1 * times * a,
                "{last:?}"
            );
        }
    }
}

#[test]
fn another_size_region_or_mode_makes_another_reference_and_keeps_the_frequency_in_hz() {
    let scene = Scene::new(W + 2 * M, H + 2 * M, 13);
    let mut steadier = Steadier::new();
    for i in 0..10 {
        steadier.steady(frame(&scene, &JUMPING, i, [0.0; 2], 1), shown());
    }
    let k = steadier.frequency().expect("found");
    // The same image shown from another row of the frame.
    let at = |first: u32, micros: Option<u64>| {
        Shown::of(
            first,
            (W as u32, H as u32),
            (W as u32, H as u32),
            micros.map(Duration::from_micros),
        )
    };
    let s = steadier.steady(frame(&scene, &JUMPING, 10, [0.0; 2], 1), at(100, Some(40)));
    assert_eq!(s.measure.state, State::Learning);
    assert_eq!(steadier.frequency(), Some(k));
    // Another mode, its rows read twice as slowly: the frequency a frame row twice as high,
    // the same in Hz, and steady at once, not learning again.
    let s = steadier.steady(frame(&scene, &JUMPING, 11, [0.0; 2], 1), at(0, Some(80)));
    assert_eq!(s.measure.state, State::Learning);
    assert!((steadier.frequency().unwrap() - 2.0 * k).abs() < 1e-12 * k);
    // Followed there, about its evidence's frequency scaled too.
    steadier.steady(frame(&scene, &JUMPING, 12, [0.0; 2], 1), at(0, Some(80)));
    assert!((steadier.frequency().unwrap() - 2.0 * k).abs() < 0.01 * k);
    // And back, followed meanwhile, then to a camera that doesn't say: found again.
    steadier.steady(frame(&scene, &JUMPING, 12, [0.0; 2], 1), at(0, Some(40)));
    assert!((steadier.frequency().unwrap() - k).abs() < 0.01 * k);
    let s = steadier.steady(frame(&scene, &JUMPING, 13, [0.0; 2], 1), shown());
    assert_eq!(s.measure.state, State::Steady, "{s:?}");
    steadier.steady(frame(&scene, &JUMPING, 14, [0.0; 2], 1), at(0, None));
    assert_eq!(steadier.frequency(), None);
    // A row time of none is none known.
    for i in 15..21 {
        steadier.steady(frame(&scene, &JUMPING, i, [0.0; 2], 1), shown());
    }
    assert!(steadier.frequency().is_some());
    steadier.steady(frame(&scene, &JUMPING, 21, [0.0; 2], 1), at(0, Some(0)));
    assert_eq!(steadier.frequency(), None);
    // The rows' time changed while learning: the frames before it set aside, as their
    // frequency a row is another.
    let mut steadier = Steadier::new();
    let states: Vec<State> = (0..8)
        .map(|i| {
            let shown = at(0, Some(if i < 3 { 40 } else { 80 }));
            steadier
                .steady(frame(&scene, &JUMPING, i, [0.0; 2], 1), shown)
                .measure
                .state
        })
        .collect();
    assert!(
        states[..7].iter().all(|s| *s == State::Learning) && states[7] == State::Steady,
        "{states:?}"
    );
    // Shown from a region of no rows or no columns: passed.
    for (per, across) in [(0.0, 1.0), (1.0, 0.0)] {
        let none = Shown {
            first: 0.5,
            per,
            across,
            line_time: None,
        };
        let s = Steadier::new().steady(frame(&scene, &JUMPING, 0, [0.0; 2], 1), none);
        assert_eq!(s.measure.state, State::Passed);
    }
    // Too small for its bands: passed.
    let small = Image::new(64, 64, 1, vec![0; 64 * 64]).unwrap();
    let s = steadier.steady(small, Shown::of(0, (64, 64), (64, 64), None));
    assert_eq!(s.measure.state, State::Passed);
    // No frame row's time: no frequency in Hz.
    let mut steadier = Steadier::new();
    let none = Shown::of(0, (W as u32, H as u32), (W as u32, H as u32), None);
    let mut last = Measure::default();
    for i in 0..10 {
        last = steadier
            .steady(frame(&scene, &JUMPING, i, [0.0; 2], 1), none)
            .measure;
    }
    assert!(
        matches!(last.state, State::Steady | State::Straight),
        "{last:?}"
    );
    assert_eq!(last.frequency, 0.0);
}

#[test]
fn the_circle_through_points_is_kasas_and_its_centre_the_references_own() {
    // Points on a circle about (1, −0.5) through the reference's (0, 0).
    let (cx, cy, r) = (1.0, -0.5, 1.25f64.sqrt());
    let at = |t: f64| (cx + r * t.cos(), cy + r * t.sin());
    let t0 = (-cy).atan2(-cx);
    let points: Vec<(f64, f64)> = (0..8).map(|k| at(t0 + 0.4 * f64::from(k))).collect();
    let ((x, y), radius) = circle(&points).unwrap();
    assert!((x - cx).abs() < 1e-9 && (y - cy).abs() < 1e-9 && (radius - r).abs() < 1e-9);
    // As phasors against the reference, (0, 0) the first of them and left out.
    let phasors: VecDeque<(f64, f64)> = points[1..].iter().copied().collect();
    let Own::Circle(a, b) = own(&phasors) else {
        panic!("{:?}", own(&phasors));
    };
    assert!((a + cx).abs() < 1e-9 && (b + cy).abs() < 1e-9);
    // Spanning less than a quarter turn: not yet.
    let near: VecDeque<(f64, f64)> = (1..8).map(|k| at(t0 + 0.2 * f64::from(k))).collect();
    assert_eq!(own(&near), Own::Unknown);
    // Too few, or all within a tenth of a pixel of the reference's.
    assert_eq!(
        own(&phasors.iter().copied().take(4).collect()),
        Own::Unknown
    );
    let flat: VecDeque<(f64, f64)> = (0..8).map(|k| (0.01 * f64::from(k % 3), 0.02)).collect();
    assert_eq!(own(&flat), Own::Flat);
    // Straight once one axis is clear and the other clear or flat; not both flat.
    let both = straightened(&[phasors.clone(), flat.clone()]).unwrap();
    assert!((both[0].0 + cx).abs() < 1e-9 && both[1] == (0.0, 0.0));
    assert_eq!(straightened(&[flat.clone(), flat.clone()]), None);
    assert_eq!(straightened(&[phasors.clone(), near]), None);
    // Points off any one circle.
    let scattered: VecDeque<(f64, f64)> = [
        (1.0, 0.0),
        (0.2, 0.1),
        (3.0, 3.0),
        (0.1, 2.0),
        (-2.0, 0.5),
        (0.4, 0.3),
    ]
    .into_iter()
    .collect();
    assert_eq!(own(&scattered), Own::Unknown);
    // A line has none.
    assert_eq!(circle(&[(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)]), None);
    // A circle away from (0, 0): its radius, not its centre's distance.
    let away: Vec<(f64, f64)> = (0..6)
        .map(|k| {
            let t = f64::from(k);
            (2.0 + 0.5 * t.cos(), 1.0 + 0.5 * t.sin())
        })
        .collect();
    let ((x, y), radius) = circle(&away).unwrap();
    assert!((x - 2.0).abs() < 1e-9 && (y - 1.0).abs() < 1e-9 && (radius - 0.5).abs() < 1e-9);
    // Five phasors, with the reference's six points, are enough.
    let five: VecDeque<(f64, f64)> = phasors.iter().copied().take(5).collect();
    assert!(matches!(own(&five), Own::Circle(..)), "{:?}", own(&five));
    // About (−1, 0), the reference's (0, 0) at its angle 0: the arc's gap wraps round.
    let about = |r: f64, t: f64| (-r + r * t.cos(), r * t.sin());
    let short: VecDeque<(f64, f64)> = (1..8).map(|k| about(1.0, 0.2 * f64::from(k))).collect();
    assert_eq!(own(&short), Own::Unknown);
    // 109°, past a quarter turn.
    let past: VecDeque<(f64, f64)> = (1..8).map(|k| about(1.0, 0.27 * f64::from(k))).collect();
    assert!(matches!(own(&past), Own::Circle(..)), "{:?}", own(&past));
    // A circle under a tenth of a pixel across, though its points aren't all within one.
    let small: VecDeque<(f64, f64)> = (1..8).map(|k| about(0.08, 0.6 * f64::from(k))).collect();
    assert!(small.iter().any(|(a, b)| a.hypot(*b) > STILL));
    assert_eq!(own(&small), Own::Unknown);
    // Points scattered about a circle of 2: 0.45 off it is a quarter of it and a tenth of a
    // pixel; 0.8 is too far.
    let scattered = |by: f64| -> VecDeque<(f64, f64)> {
        (1..12)
            .map(|k| {
                let t = 0.5 * f64::from(k);
                let r = 2.0 + if k % 2 == 0 { by } else { -by };
                (-2.0 + r * t.cos(), r * t.sin())
            })
            .collect()
    };
    assert!(
        matches!(own(&scattered(0.45)), Own::Circle(..)),
        "{:?}",
        own(&scattered(0.45))
    );
    assert_eq!(own(&scattered(0.8)), Own::Unknown);
}

#[test]
fn each_frame_moves_the_evidence_a_200th_of_the_way_to_what_it_leaves() {
    let fitted = |residual| Fitted {
        kappa: 0.0,
        amplitude: 0.0,
        residual,
        spread: 0.0,
    };
    let mut evidence = [0.0, -1.0, -2.0];
    weigh(&mut evidence, &[fitted(1.0), fitted(0.0), fitted(2.0)]);
    let want = [-1.0 / 200.0, -1.0 + 1.0 / 200.0, -2.0 - 2.0 / 200.0];
    for (e, w) in evidence.iter().zip(want) {
        assert!((e - w).abs() < 1e-12, "{evidence:?}");
    }
    // A frame some of whose fits were refused says nothing.
    weigh(&mut evidence, &[fitted(0.0), fitted(0.0)]);
    for (e, w) in evidence.iter().zip(want) {
        assert!((e - w).abs() < 1e-12, "{evidence:?}");
    }
}

#[test]
fn the_evidences_peak_is_found_between_its_steps() {
    let about = 0.01;
    let step = about * FOLLOW / f64::from(STEPS);
    // A parabola's peak a third of a step above the third step.
    let truth = about + step * (3.0 + 1.0 / 3.0);
    let evidence: Vec<f64> = around(about)
        .map(|k| 10.0 - ((k - truth) / step).powi(2))
        .collect();
    assert_eq!(evidence.len(), 2 * STEPS as usize + 1);
    assert!((peak(about, &evidence) - truth).abs() < 1e-9 * about);
    // At an end: that end. None: the found.
    let rising: Vec<f64> = (0..evidence.len()).map(|i| i as f64).collect();
    assert!((peak(about, &rising) - about * (1.0 + FOLLOW)).abs() < 1e-12);
    assert_eq!(peak(about, &[]), about);
    // The clear best fit is found, the one that leaves the least: not one at the search's
    // lowest, nor a small one, nor one that explains less than half the shifts' variance.
    let mut fits: Vec<Fitted> = (0..50)
        .map(|i| Fitted {
            kappa: f64::from(i),
            amplitude: 0.5,
            residual: 1.0,
            spread: 1.0,
        })
        .collect();
    fits[20].residual = 0.5;
    fits[21].amplitude = 3.0;
    fits[20].spread = 0.5 * 2f64.sqrt();
    assert_eq!(found(&fits), Some(20.0));
    fits[20].spread = 0.7;
    assert_eq!(found(&fits), None);
    fits[20].spread = 1.0;
    fits[20].amplitude = 0.2;
    assert_eq!(found(&fits), None);
    fits[20].amplitude = 0.5;
    fits[0].residual = 0.4;
    assert_eq!(found(&fits), None);
    assert_eq!(best(&fits), Some((0, fits[0])));
    assert_eq!(best(&[]), None);
}

/// Bands of 24 rows from row 16, `n` of them, `shift` each one's at its centre's image row.
fn bands_of(n: usize, shift: impl Fn(usize, f64) -> [f64; 2]) -> Vec<Band> {
    (0..n)
        .map(|i| {
            let y = 16.0 + 12.0 + 24.0 * i as f64;
            Band {
                y,
                height: 24,
                shift: shift(i, y),
                counts: true,
            }
        })
        .collect()
}

#[test]
fn a_fit_takes_each_bands_shift_as_its_rows_averaged() {
    // 0.025 cycles a frame row, shown 2 frame rows an image row: 1.2 cycles down each band,
    // whose shift is the sine averaged under its window, much less than at its centre.
    let shown = Shown::of(0, (W as u32, 2 * H as u32), (W as u32, H as u32), None);
    let kappa = 0.025;
    let at = averaged(24, kappa * shown.per);
    assert!(at > 0.3 && at < 0.8, "{at}");
    let bands = bands_of(20, |_, y| {
        let phase = TAU * kappa * shown.row(y);
        [0.3 + 1.2 * at * phase.sin(), -0.2 + 0.7 * at * phase.cos()]
    });
    let fit = Fit::of(&bands, &shown, kappa, false).unwrap();
    let want = [[0.3, 1.2, 0.0], [-0.2, 0.0, 0.7]];
    for (got, want) in fit.axes.iter().flatten().zip(want.iter().flatten()) {
        assert!((got - want).abs() < 1e-9, "{fit:?}");
    }
    assert!(fit.rms < 1e-9, "{fit:?}");
}

#[test]
fn a_frequencys_fit_over_frames_is_each_measures_rms_over_them() {
    // Three frames, each with a sine of its own and a scatter of its own about it.
    let shown = shown();
    let kappa = 1.7 / H as f64;
    let frames: Vec<Banded> = (0..3)
        .map(|f| {
            let (a, scatter) = (0.5 + 0.4 * f64::from(f), 0.05 * f64::from(f + 1));
            let bands = bands_of(24, |i, y| {
                let phase = TAU * kappa * shown.row(y) + f64::from(f);
                let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                [
                    a * phase.sin() + sign * scatter,
                    0.5 * a * phase.cos() - sign * scatter,
                ]
            });
            (bands, shown)
        })
        .collect();
    let got = fits(&frames, [kappa].into_iter());
    let each: Vec<Fit> = frames
        .iter()
        .map(|(b, s)| Fit::of(b, s, kappa, false).unwrap())
        .collect();
    let rms = |v: Vec<f64>| (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt();
    // The amplitude rms over the frames and the axes.
    let amplitudes = each
        .iter()
        .flat_map(|f| f.axes.map(|[_, a, b]| a.hypot(b)))
        .collect();
    let want = Fitted {
        kappa,
        amplitude: rms(amplitudes),
        residual: rms(each.iter().map(|f| f.rms).collect()),
        spread: rms(each.iter().map(|f| f.spread).collect()),
    };
    assert_eq!(got.len(), 1);
    let g = got[0];
    for (got, want) in [
        (g.kappa, want.kappa),
        (g.amplitude, want.amplitude),
        (g.residual, want.residual),
        (g.spread, want.spread),
    ] {
        assert!((got - want).abs() < 1e-12, "{g:?} against {want:?}");
    }
    // The frames' rms differ, so their mean wouldn't do.
    assert!(each[2].rms > 2.0 * each[0].rms, "{each:?}");
    // No frames, no fit.
    assert!(fits(&[], [kappa].into_iter()).is_empty());
}

#[test]
fn a_fit_leaves_out_up_to_two_bands_far_off_the_rest_and_keeps_six() {
    // Ten bands on a sine of 2 pixels along x and 1 along y, a cycle across them, each a hair
    // off it, and one not counted.
    let shown = shown();
    let kappa = 1.0 / 400.0;
    let truth = |y: f64| {
        let phase = TAU * kappa * shown.row(y);
        [0.5 + 2.0 * phase.sin(), -0.25 + phase.cos()]
    };
    let mut bands: Vec<Band> = (0..10)
        .map(|i| {
            let y = 20.0 + 40.0 * f64::from(i);
            let hair = if i % 2 == 0 { 0.02 } else { -0.02 };
            let [x, y_] = truth(y);
            Band {
                y,
                height: 24,
                shift: [x + hair, y_ - hair],
                counts: i != 3,
            }
        })
        .collect();
    bands[3].shift = [99.0, 99.0];
    let fit = |bands: &[Band]| Fit::of(bands, &shown, kappa, true).unwrap();
    let clean = fit(&bands);
    assert!(clean.rms < 0.05, "{clean:?}");
    assert!(
        (clean.offset() - 0.5f64.hypot(0.25)).abs() < 0.05,
        "{clean:?}"
    );
    // Two far off: both left out, the fit as clean, the mean and spread the rest's.
    let mut off = bands.clone();
    off[7].shift[0] += 15.0;
    off[9].shift[1] -= 3.0;
    let kept = fit(&off);
    assert!(kept.rms < 0.05, "{kept:?}");
    for axis in 0..2 {
        for p in 0..3 {
            assert!(
                (kept.axes[axis][p] - clean.axes[axis][p]).abs() < 0.05,
                "{kept:?}"
            );
        }
    }
    let rest: Vec<[f64; 2]> = [0, 1, 2, 4, 5, 6, 8].map(|i| bands[i].shift).to_vec();
    let mean = [0, 1].map(|a| rest.iter().map(|s| s[a]).sum::<f64>() / 7.0);
    let spread = (rest
        .iter()
        .map(|s| (s[0] - mean[0]).powi(2) + (s[1] - mean[1]).powi(2))
        .sum::<f64>()
        / 7.0)
        .sqrt();
    assert!((kept.mean[0] - mean[0]).abs() < 1e-12 && (kept.mean[1] - mean[1]).abs() < 1e-12);
    assert!((kept.spread - spread).abs() < 1e-12);
    // Not sifted, as the frequency's search fits, none is left out.
    assert!(Fit::of(&off, &shown, kappa, false).unwrap().rms > 1.0);
    // A third far off is kept: the fit shows it.
    off[1].shift[0] -= 9.0;
    assert!(fit(&off).rms > 0.3, "{:?}", fit(&off));
    // One off by less than a pixel, or not three times the rest, is kept.
    let mut near = bands.clone();
    near[5].shift[0] += 0.9;
    assert!(fit(&near).rms > 0.1);
    // With seven counted, one is left out; with six, none.
    let mut few = bands.clone();
    for b in &mut few[..2] {
        b.counts = false;
    }
    few[9].shift[0] += 15.0;
    assert!(fit(&few).rms < 0.05);
    few[8].counts = false;
    assert!(fit(&few).rms > 0.3, "{:?}", fit(&few));
}

#[test]
fn bands_are_laid_out_between_the_margins_and_their_width_quick() {
    assert_eq!(smooth(608), 576);
    assert_eq!(smooth(1336), 1296);
    assert_eq!(smooth(1), 1);
    let layout = Layout::of(640, 1_280).unwrap();
    assert_eq!(
        layout,
        Layout {
            n: 32,
            top: 16,
            height: 39,
            left: 32,
            width: 576
        }
    );
    // Fewer in shorter images; too few, none.
    assert_eq!(
        Layout::of(640, 448).map(|l| (l.n, l.height)),
        Some((17, 24))
    );
    assert_eq!(Layout::of(640, 224).unwrap().n, 8);
    assert_eq!(Layout::of(640, 223), None);
    assert_eq!(Layout::of(40, 448), None);
    // The states' numbers.
    for s in [
        State::Off,
        State::Learning,
        State::Steady,
        State::Straight,
        State::Passed,
    ] {
        assert_eq!(State::from_u8(s as u8), Some(s));
    }
    assert_eq!(State::from_u8(5), None);
    // A region's rows.
    let shown = Shown::of(100, (2000, 1000), (1000, 500), None);
    assert_eq!((shown.per, shown.across), (2.0, 2.0));
    assert_eq!(shown.row(0.0), 101.0);
    assert_eq!(shown.row(10.0), 121.0);
}

#[test]
fn the_warp_moves_each_row_back_by_its_shift_bilinearly() {
    // A ramp along x, 3 channels, each row its own.
    let (w, h) = (20, 6);
    let data: Vec<u8> = (0..w * h * 3)
        .map(|k| ((k / 3) % w * 10 + (k / 3 / w) * 2 + k % 3) as u8)
        .collect();
    let mut out = vec![0u8; data.len()];
    let at = |d: &[u8], x: usize, y: usize, c: usize| d[(y * w + x) * 3 + c];
    // Row y moved by 1.5 along x and 1 along y.
    warp(&data, w, h, 3, |_| [1.5, 1.0], &mut out);
    // Inside: the next row's, a column and a half on.
    assert_eq!(at(&out, 4, 2, 1), ((5 * 10 + 6 * 10) / 2 + 3 * 2 + 1) as u8);
    // The right edge clamped to the last column; the last row clamped to itself.
    assert_eq!(at(&out, 19, 2, 0), at(&data, 19, 3, 0));
    assert_eq!(at(&out, 4, 5, 2), ((5 * 10 + 6 * 10) / 2 + 5 * 2 + 2) as u8);
    // Moved the other way, each row its own: the left edge clamped to the first column.
    warp(&data, w, h, 3, |y| [-2.0, y as f64 * 0.0], &mut out);
    assert_eq!(at(&out, 1, 1, 0), at(&data, 0, 1, 0));
    assert_eq!(at(&out, 7, 1, 0), at(&data, 5, 1, 0));
    // A quarter of a row up.
    warp(&data, w, h, 3, |_| [0.0, -0.25], &mut out);
    assert_eq!(at(&out, 3, 4, 0), (30.0f32 + 8.0 - 0.5).round() as u8);
    // No shift: as it was.
    warp(&data, w, h, 3, |_| [0.0, 0.0], &mut out);
    assert_eq!(out, data);
}

#[test]
fn equations_without_one_answer_have_none() {
    assert_eq!(solve3([[0.0; 3]; 3], [1.0; 3]), None);
    assert_eq!(
        solve3(
            [[1.0, 2.0, 3.0], [2.0, 4.0, 6.0], [0.0, 1.0, 1.0]],
            [1.0; 3]
        ),
        None
    );
    let x = solve3(
        [[2.0, 0.0, 0.0], [0.0, 0.0, 3.0], [0.0, 4.0, 0.0]],
        [2.0, 6.0, 8.0],
    )
    .unwrap();
    assert_eq!(x, [1.0, 2.0, 2.0]);
    assert_eq!(median([3.0, 1.0, 2.0].into_iter()), Some(2.0));
    assert_eq!(median(std::iter::empty()), None);
}
