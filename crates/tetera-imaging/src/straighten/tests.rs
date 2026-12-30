//! Straightening, on mosaics of a coloured scene bent by a known vibration as a rolling shutter
//! bends them: the rows moved back exactly, each colour from its own; a frame's ripple told by
//! those after it, learnt and then known; a burst's later frames; and each reason a frame is
//! left as it came.

use super::*;
use std::cell::Cell;
use tetera_core::frame::format::BayerPattern;

const LINE: Duration = Duration::from_micros(40);
/// The scene's margin about the frame.
const M: usize = 24;

/// A uniform draw in [0, 1) from `state`, a 64-bit LCG's.
fn draw(state: &mut u64) -> f32 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*state >> 40) as f32 / (1u64 << 24) as f32
}

/// A scene of smoothed noise, values about 1 by a fifth or so, `M` wider than a frame all round.
struct Scene {
    w: usize,
    h: usize,
    v: Vec<f32>,
}

impl Scene {
    fn new((w, h): (usize, usize), mut seed: u64) -> Self {
        let (w, h) = (w + 2 * M, h + 2 * M);
        let mut v: Vec<f32> = (0..w * h).map(|_| draw(&mut seed)).collect();
        // Three box blurs along each axis, seven wide.
        for _ in 0..3 {
            for step in [1, w] {
                let was = v.clone();
                v.par_iter_mut().enumerate().for_each(|(k, o)| {
                    let near = |j: usize| was.get((k + j * step).wrapping_sub(3 * step));
                    *o = (0..7).map(|j| near(j).copied().unwrap_or(0.5)).sum::<f32>() / 7.0;
                });
            }
        }
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len() as f32).sqrt();
        v.iter_mut().for_each(|x| *x = 1.0 + (*x - mean) / sd * 0.2);
        Self { w, h, v }
    }

    /// The scene at (`x`, `y`) of the unmoved frame, bilinearly.
    fn at(&self, x: f64, y: f64) -> f64 {
        let (x, y) = (x + M as f64, y + M as f64);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let v =
            |i: usize, j: usize| f64::from(self.v[(y0 as usize + j) * self.w + x0 as usize + i]);
        (v(0, 0) * (1.0 - fx) + v(1, 0) * fx) * (1.0 - fy)
            + (v(0, 1) * (1.0 - fx) + v(1, 1) * fx) * fy
    }
}

/// A vibration as the tests bend frames by it: amplitudes along x and y, frame pixels; cycles
/// down a frame; its phase's step a frame and its phase at the first, turns; y a quarter turn on.
#[derive(Clone, Copy)]
struct Shaken {
    amplitude: [f64; 2],
    cycles: f64,
    step: f64,
    start: f64,
}

/// The camera's mode 0 at 16 bits, at the scale of a small frame.
const SHAKEN: Shaken = Shaken {
    amplitude: [4.0, 3.0],
    cycles: 6.9,
    step: 0.15,
    start: 0.1,
};

const SMALL: (usize, usize) = (480, 608);

impl Shaken {
    /// Row `r`'s displacement in frame `i` of `rows`.
    fn at(&self, i: u64, r: f64, rows: usize) -> [f64; 2] {
        let phase =
            TAU * (self.cycles * (r + 0.5) / rows as f64 + self.step * i as f64 + self.start);
        [
            self.amplitude[0] * phase.sin(),
            self.amplitude[1] * phase.cos(),
        ]
    }
}

fn layout((w, h): (usize, usize), bits: u8) -> MosaicLayout {
    MosaicLayout {
        width: w as u32,
        height: h as u32,
        pattern: BayerPattern::Rggb,
        significant_bits: bits,
    }
}

/// Each site's colour's level: the scene's light, tinted, red to blue 1 to 3.
fn level(x: usize, y: usize) -> f64 {
    [[500.0, 1_000.0], [1_000.0, 1_500.0]][y % 2][x % 2]
}

/// Frame `i` of `scene`, shaken, and moved `by` besides.
fn frame(scene: &Scene, shaken: Option<Shaken>, i: u64, by: [f64; 2]) -> Mosaic {
    let rows = scene.h - 2 * M;
    bent(scene, i, |r| {
        let [dx, dy] = shaken.map_or([0.0; 2], |s| s.at(i, r, rows));
        [dx + by[0], dy + by[1]]
    })
}

/// Frame `i` of `scene`, each row moved as `by` says, a grain of a few levels on it.
fn bent(scene: &Scene, i: u64, by: impl Fn(f64) -> [f64; 2] + Sync) -> Mosaic {
    let (w, h) = (scene.w - 2 * M, scene.h - 2 * M);
    let mut sites = vec![0u16; w * h];
    sites.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let mut grain = 0x9e37_79b9 ^ (i << 32) ^ y as u64;
        let [dx, dy] = by(y as f64);
        for (x, site) in row.iter_mut().enumerate() {
            let light = scene.at(x as f64 - dx, y as f64 - dy);
            let noise = 8.0 * (f64::from(draw(&mut grain)) - 0.5);
            *site = (light * level(x, y) + noise).round() as u16;
        }
    });
    Mosaic::new(layout((w, h), 12), sites).unwrap()
}

fn meta(seq: u64, at: Duration) -> FrameMeta {
    FrameMeta {
        seq,
        exposure_start: Timestamp::from_duration(at),
        line_time: Some(LINE),
        ..FrameMeta::default()
    }
}

/// The frames after `i` by `make`, one after another, counting those asked for.
fn after<'a>(
    i: u64,
    asked: &'a Cell<usize>,
    make: impl Fn(u64) -> Option<Mosaic> + 'a,
) -> impl FnMut() -> Result<Option<(u64, Mosaic)>> + 'a {
    move || {
        asked.set(asked.get() + 1);
        let seq = i + asked.get() as u64;
        Ok(make(seq).map(|m| (seq, m)))
    }
}

/// How far `ripple` is off `shaken`'s frame `i`, rms over its rows and axes, over the
/// vibration's own.
fn off(ripple: &Ripple, shaken: &Shaken, i: u64, rows: usize) -> f64 {
    let (mut wrong, mut all) = (0.0, 0.0);
    for r in 0..rows {
        let (a, b) = (ripple.at(LINE, r as f64), shaken.at(i, r as f64, rows));
        wrong += (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
        all += b[0].powi(2) + b[1].powi(2);
    }
    (wrong / all).sqrt()
}

/// The rms difference of two mosaics' sites, 16 in from the edges.
fn apart(a: &Mosaic, b: &Mosaic) -> f64 {
    let (w, h) = (a.layout().width as usize, a.layout().height as usize);
    let (mut sum, mut n) = (0.0, 0.0);
    for y in 16..h - 16 {
        for k in y * w + 16..(y + 1) * w - 16 {
            sum += (f64::from(a.sites()[k]) - f64::from(b.sites()[k])).powi(2);
            n += 1.0;
        }
    }
    (sum / n).sqrt()
}

/// The ripple of a sine along x of amplitude `x` and a cosine along y of `y`, `cycles` down
/// `rows`.
fn ripple(x: f64, y: f64, cycles: f64, rows: usize) -> Ripple {
    Ripple {
        frequency: cycles / (rows as f64 * LINE.as_secs_f64()),
        sine: [x, 0.0],
        cosine: [0.0, y],
        offset: [0.0; 2],
    }
}

#[test]
fn rows_bent_by_a_known_sine_are_moved_back_exactly_each_colour_from_its_own() {
    // Each colour a ramp of its own, a thousand levels apart, which the cubic follows exactly.
    let (w, h) = (96, 400);
    let ramp = |x: f64, y: f64, k: usize| {
        [2_000.0, 4_000.0, 5_000.0, 7_000.0][k] + 5.0 * x + [10.0, 20.0, 30.0, 40.0][k] * y
    };
    let colour = |x: usize, y: usize| 2 * (y % 2) + x % 2;
    let bent = ripple(5.0, 3.0, 2.0, h);
    let mosaic = |by: &dyn Fn(f64) -> [f64; 2]| {
        let sites = (0..w * h).map(|k| {
            let (x, y) = (k % w, k / w);
            let [dx, dy] = by(y as f64);
            ramp(x as f64 - dx, y as f64 - dy, colour(x, y)).round() as u16
        });
        Mosaic::new(layout((w, h), 16), sites.collect()).unwrap()
    };
    let truth = mosaic(&|_| [0.0; 2]);
    let raw = mosaic(&|r| bent.at(LINE, r));
    let back = rows_moved_back(&raw, &bent, LINE).unwrap();
    for y in 16..h - 16 {
        for x in 16..w - 16 {
            let (got, want) = (back.sites()[y * w + x], truth.sites()[y * w + x]);
            assert!(got.abs_diff(want) <= 1, "({x}, {y}): {got}, not {want}");
        }
    }
    assert!(apart(&raw, &truth) > 10.0, "{}", apart(&raw, &truth));
    // At the edges, held at the colour's last site: never another colour's level.
    for (k, v) in back.sites().iter().enumerate() {
        let (x, y) = (k % w, k / w);
        let want = ramp(x as f64, y as f64, colour(x, y));
        assert!(
            (f64::from(*v) - want).abs() < 250.0,
            "({x}, {y}): {v}, not {want}"
        );
    }
    assert_eq!(back.layout(), raw.layout());
}

#[test]
fn no_ripple_moves_nothing_and_a_whole_step_moves_whole_sites() {
    let scene = Scene::new((96, 64), 3);
    let m = frame(&scene, None, 0, [0.0; 2]);
    let still = ripple(0.0, 0.0, 1.0, 64);
    assert_eq!(rows_moved_back(&m, &still, LINE).unwrap(), m);
    // A frequency of none, all cosine: every row moved alike, two along and four down.
    let whole = Ripple {
        frequency: 0.0,
        sine: [9.0; 2],
        cosine: [2.0, 4.0],
        offset: [7.0; 2],
    };
    let back = rows_moved_back(&m, &whole, LINE).unwrap();
    let site = |m: &Mosaic, x: usize, y: usize| m.sites()[y * 96 + x];
    for (x, y) in [(0, 0), (1, 1), (50, 30), (93, 59), (92, 58)] {
        assert_eq!(site(&back, x, y), site(&m, x + 2, y + 4), "({x}, {y})");
    }
    // Past the far edges, the last of its colour.
    assert_eq!(site(&back, 95, 63), site(&m, 95, 63));
    assert_eq!(site(&back, 94, 62), site(&m, 94, 62));
    // And the other way, past the near ones.
    let other = Ripple {
        cosine: [-2.0, -4.0],
        ..whole
    };
    let back = rows_moved_back(&m, &other, LINE).unwrap();
    assert_eq!(site(&back, 60, 40), site(&m, 58, 36));
    assert_eq!(site(&back, 1, 2), site(&m, 1, 0));
    assert_eq!(site(&back, 0, 3), site(&m, 0, 1));
    // Further than the frame is wide: every site its colour's last.
    let beyond = Ripple {
        cosine: [200.0, 0.0],
        ..whole
    };
    let back = rows_moved_back(&m, &beyond, LINE).unwrap();
    assert_eq!(site(&back, 0, 5), site(&m, 94, 5));
    assert_eq!(site(&back, 95, 6), site(&m, 95, 6));
}

#[test]
fn an_edge_keeps_within_the_formats_range() {
    // A step between black and the 12 bits' white, moved by part of a site: the cubic would
    // pass both.
    let (w, h) = (64, 32);
    let sites = (0..w * h)
        .map(|k| if k % w < 32 { 0 } else { 4_095 })
        .collect();
    let m = Mosaic::new(layout((w, h), 12), sites).unwrap();
    let part = Ripple {
        frequency: 0.0,
        sine: [0.0; 2],
        cosine: [0.7, 0.0],
        offset: [0.0; 2],
    };
    let back = rows_moved_back(&m, &part, LINE).unwrap();
    assert!(back.sites().iter().all(|v| *v <= 4_095));
    let row = &back.sites()[16 * w..17 * w];
    assert_eq!((row[10], row[50]), (0, 4_095));
    assert!(row[31] > 0 && row[31] < 4_095, "{row:?}");
}

#[test]
fn the_cubics_weights_are_keys_and_an_edge_holds_its_colours_last_site() {
    assert_eq!(cubic(0.0), [0.0, 1.0, 0.0, 0.0]);
    assert_eq!(cubic(0.5), [-0.0625, 0.5625, 0.5625, -0.0625]);
    let w = cubic(0.25);
    let want = [-0.0703125, 0.8671875, 0.2265625, -0.0234375];
    for (w, want) in w.iter().zip(want) {
        assert!((w - want).abs() < 1e-6, "{w} {want}");
    }
    let of = |n: usize| [-3, -2, -1, 0, 1, 7, 8, 9, 10, 11].map(|i| held(i, n));
    assert_eq!(of(9), [1, 0, 1, 0, 1, 7, 8, 7, 8, 7]);
    assert_eq!(of(10), [1, 0, 1, 0, 1, 7, 8, 9, 8, 9]);
}

#[test]
fn a_straightened_row_is_taken_from_where_the_vibration_put_it() {
    // Steep, a pixel in ten rows: where the row was read isn't where it is shown.
    let r = ripple(4.0, 5.0, 2.0, 600);
    for y in [0.0, 33.0, 150.0, 299.0, 451.0] {
        let (from, dx) = whence(&r, LINE, y);
        let [x, dy] = r.at(LINE, from);
        assert!((from - dy - y).abs() < 1e-6, "{y}: {from}");
        assert!((dx - x).abs() < 1e-9);
    }
    assert!((whence(&r, LINE, 33.0).0 - 33.0 - r.at(LINE, 33.0)[1]).abs() > 0.1);
}

#[test]
fn a_plane_is_each_blocks_mean_at_half_size_when_the_frame_is_tall() {
    let sites = |w: usize, h: usize| (0..w * h).map(|k| (k % w + 10 * (k / w)) as u16).collect();
    // Under 1,800 rows, a block every site.
    let m = Mosaic::new(layout((6, 8), 16), sites(6, 8)).unwrap();
    let p = Plane::of(&m);
    assert_eq!((p.w, p.h, p.step), (5, 7, 1));
    assert_eq!((p.values[0], p.values[7]), (5.5, 17.5));
    assert_eq!(p.shown().row(3.0), 4.0);
    // From there, every second.
    let m = Mosaic::new(layout((6, 1_800), 16), sites(6, 1_800)).unwrap();
    let p = Plane::of(&m);
    assert_eq!((p.w, p.h, p.step), (3, 900, 2));
    assert_eq!((p.values[0], p.values[1], p.values[3]), (5.5, 7.5, 25.5));
    assert_eq!(p.shown().row(3.0), 7.0);
    let m = Mosaic::new(layout((6, 1_799), 16), sites(6, 1_799)).unwrap();
    assert_eq!(Plane::of(&m).step, 1);
    // One site across holds no block.
    let m = Mosaic::new(layout((1, 8), 16), sites(1, 8)).unwrap();
    assert_eq!(Plane::of(&m).w, 0);
}

#[test]
fn a_frame_is_told_by_those_after_it_whatever_the_vibrations_step() {
    let scene = Scene::new(SMALL, 7);
    let truth = frame(&scene, None, 99, [0.0; 2]);
    // The step, and the most frames it may take: more the slower the phase moves.
    for (step, most) in [(0.15, 7), (-0.47, 7), (-0.24, 7), (0.03, 16)] {
        let shaken = Shaken { step, ..SHAKEN };
        let first = frame(&scene, Some(shaken), 5, [0.0; 2]);
        let asked = Cell::new(0);
        let make = |i| Some(frame(&scene, Some(shaken), i, [0.0; 2]));
        let told = Straightener::new()
            .tell(&first, &meta(5, Duration::ZERO), after(5, &asked, make))
            .unwrap()
            .unwrap_or_else(|why| panic!("{step}: {why:?}"));
        assert!(
            told.run.frames() >= LEARN && told.run.frames() <= most,
            "{step}: {}",
            asked.get()
        );
        assert_eq!(told.run.frames(), asked.get() + 1);
        let wrong = off(&told.ripple, &shaken, 5, SMALL.1);
        assert!(wrong < 0.1, "{step}: {wrong:.3} of the ripple off");
        let hz = 6.9 / (608.0 * LINE.as_secs_f64());
        assert!(
            (told.ripple.frequency / hz - 1.0).abs() < 0.01,
            "{:?}",
            told.ripple
        );
        assert_eq!(told.ripple.offset, [0.0; 2]);
        let back = rows_moved_back(&first, &told.ripple, LINE).unwrap();
        let (raw, left) = (apart(&first, &truth), apart(&back, &truth));
        assert!(left < raw / 5.0, "{step}: {left:.1} left of {raw:.1}");
    }
}

#[test]
fn a_tall_frames_fourteen_cycles_are_told_at_half_its_size() {
    let size = (640, 1_824);
    let scene = Scene::new(size, 11);
    // Mode 0's at 16 bits, more than the steadier's 32 bands tell; and a slow vibration's.
    for cycles in [13.8, 2.5] {
        let shaken = Shaken { cycles, ..SHAKEN };
        let first = frame(&scene, Some(shaken), 0, [0.0; 2]);
        let asked = Cell::new(0);
        let make = |i| Some(frame(&scene, Some(shaken), i, [0.0; 2]));
        let told = Straightener::new()
            .tell(&first, &meta(0, Duration::ZERO), after(0, &asked, make))
            .unwrap()
            .unwrap_or_else(|why| panic!("{cycles}: {why:?}"));
        let wrong = off(&told.ripple, &shaken, 0, size.1);
        assert!(wrong < 0.12, "{cycles}: {wrong:.3} of the ripple off");
        // A later one's offset, and the furthest it may be, are the frame's pixels too.
        let later = |x| frame(&scene, Some(shaken), 9, [x, 0.0]);
        let r = told.run.ripple_of(&later(4.0), &told.own).unwrap();
        assert!((r.offset[0] - 4.0).abs() < 0.4, "{cycles}: {:?}", r.offset);
        let far = told.run.ripple_of(&later(9.0), &told.own);
        assert_eq!(far, Err(WhyLeft::Unlike), "{cycles}");
    }
}

#[test]
fn a_second_vibration_is_borne_until_it_moves_the_rows_four_pixels() {
    // As the MIChrome 20's at 29.5 Hz beside the mains' 50: rows left `far` from the fit.
    for (size, far, borne) in [
        (SMALL, 3.4, true),
        (SMALL, 4.8, false),
        ((640, 1_824), 6.0, false),
    ] {
        let scene = Scene::new(size, 61);
        let first = frame(&scene, Some(SHAKEN), 0, [0.0; 2]);
        let asked = Cell::new(0);
        let make = |i| Some(frame(&scene, Some(SHAKEN), i, [0.0; 2]));
        let told = Straightener::new()
            .tell(&first, &meta(0, Duration::ZERO), after(0, &asked, make))
            .unwrap()
            .unwrap_or_else(|why| panic!("{size:?}: {why:?}"));
        let second = Shaken {
            amplitude: [far; 2],
            cycles: SHAKEN.cycles * 29.5 / 50.0,
            ..SHAKEN
        };
        let later = bent(&scene, 9, |r| {
            let (a, b) = (SHAKEN.at(9, r, size.1), second.at(9, r, size.1));
            [a[0] + b[0], a[1] + b[1]]
        });
        let r = told.run.ripple_of(&later, &told.own);
        assert_eq!(r.is_ok(), borne, "{size:?}, {far}: {r:?}");
    }
}

#[test]
fn a_vibration_learnt_tells_the_next_frame_by_one_or_two_until_a_minute_is_past() {
    let shaken = SHAKEN;
    let mut s = Straightener::new();
    let mut tile = |field: u64, seq: u64, at: Duration, shaken: Shaken| {
        let scene = Scene::new(SMALL, field);
        let first = frame(&scene, Some(shaken), seq, [0.0; 2]);
        let asked = Cell::new(0);
        let make = |i| Some(frame(&scene, Some(shaken), i, [0.0; 2]));
        let told = s
            .tell(&first, &meta(seq, at), after(seq, &asked, make))
            .unwrap()
            .unwrap_or_else(|why| panic!("tile {field}: {why:?}"));
        let wrong = off(&told.ripple, &shaken, seq, SMALL.1);
        assert!(wrong < 0.12, "tile {field}: {wrong:.3} of the ripple off");
        told.run.frames()
    };
    assert!(tile(1, 0, Duration::ZERO, shaken) >= LEARN);
    // Another field, another phase: 0.15 of a turn on is 0.9 of the amplitude away.
    assert_eq!(tile(2, 41, Duration::from_secs(5), shaken), 2);
    // The step's drift is followed.
    let drifted = Shaken {
        step: 0.17,
        ..shaken
    };
    assert_eq!(tile(3, 90, Duration::from_secs(59), drifted), 2);
    // From the last tile's, not from the one learnt: out to three times as far as is looked, and back.
    for (i, step) in [0.195, 0.22, 0.245, 0.22, 0.195, 0.17]
        .into_iter()
        .enumerate()
    {
        let at = Duration::from_millis(59_100 + 100 * i as u64);
        let further = Shaken { step, ..shaken };
        assert_eq!(tile(10 + i as u64, 96 + 5 * i as u64, at, further), 2);
    }
    // A minute after it was learnt, not since it was last used, it is learnt afresh.
    assert!(tile(4, 130, Duration::from_secs(60), drifted) >= LEARN);
    assert_eq!(tile(5, 170, Duration::from_secs(61), drifted), 2);
    // Another vibration, half as far: not the one learnt, so its own is.
    let calmer = Shaken {
        amplitude: [1.6, 1.2],
        ..shaken
    };
    assert!(tile(6, 200, Duration::from_secs(62), calmer) >= LEARN);
    assert_eq!(tile(7, 240, Duration::from_secs(63), calmer), 2);
}

#[test]
fn a_frame_that_cant_be_told_leaves_the_vibration_learnt_as_it_was() {
    let mut s = Straightener::new();
    let mut tile = |field: u64, seq: u64, shaken: Option<Shaken>| {
        let scene = Scene::new(SMALL, field);
        let asked = Cell::new(0);
        let make = |i| Some(frame(&scene, shaken, i, [0.0; 2]));
        let first = frame(&scene, shaken, seq, [0.0; 2]);
        let at = Duration::from_secs(field);
        let told = s.tell(&first, &meta(seq, at), after(seq, &asked, make));
        (told.unwrap().map(|_| ()), asked.get() + 1)
    };
    assert_eq!(tile(1, 0, Some(SHAKEN)).0, Ok(()));
    // Still for a while: given up sooner than when nothing was known, and not held against it.
    assert_eq!(tile(2, 40, None), (Err(WhyLeft::Still), AFRESH));
    assert_eq!(tile(3, 80, Some(SHAKEN)), (Ok(()), 2));
}

/// Phasors of frames after one whose own are `own`, their phase stepping by `step`, with up to
/// `lost` lost before each, and a noise of a twentieth of the vibration's on each frame's.
fn noisy(
    state: &mut u64,
    own: [Phasor; 2],
    step: f64,
    lost: f64,
    frames: usize,
) -> Vec<(u64, [Phasor; 2])> {
    let mut grain = || {
        let sum: f64 = (0..12).map(|_| f64::from(draw(state))).sum();
        (sum - 6.0) * 0.05 * size(&own)
    };
    let first = [0; 2].map(|_| (grain(), grain()));
    let mut n = 0;
    (0..frames)
        .map(|_| {
            n += 1 + ((grain().abs() * 1e6).fract() * (lost + 1.0)) as u64;
            let phasors = [0, 1].map(|axis| {
                let d = times(own[axis], chord(step, n));
                (d.0 + grain() - first[axis].0, d.1 + grain() - first[axis].1)
            });
            (n, phasors)
        })
        .collect()
}

#[test]
fn a_phase_is_told_only_once_no_other_fits_as_well_however_many_frames_are_lost() {
    let mut state = 11;
    let mut worst = [0.0f64; 2];
    let mut late = 0;
    for trial in 0..900 {
        let lost = f64::from([0, 2, 9][trial % 3]);
        let turn = |state: &mut u64| f64::from(draw(state)) - 0.5;
        let (sin, cos) = (TAU * turn(&mut state)).sin_cos();
        let ellipse = [(2.5, 0.0), (0.0, 1.6)];
        let own = ellipse.map(|m| times(m, (cos, sin)));
        let mut step = turn(&mut state);
        if step.abs() < 0.03 {
            step += 0.1;
        }
        let wrong = |told: &Solved| {
            let apart = [0, 1].map(|a| (told.own[a].0 - own[a].0, told.own[a].1 - own[a].1));
            size(&apart) / size(&own)
        };
        // Known, its step drifted by up to a third of what it may.
        let vibration = Vibration {
            kappa: 0.01,
            ellipse,
            step: step + 0.02 * turn(&mut state),
        };
        let all = noisy(&mut state, own, step, lost, AFRESH);
        if let Some((told, _)) =
            (1..=all.len()).find_map(|n| known(&all[..n], &vibration).filter(|k| k.1))
        {
            worst[0] = worst[0].max(wrong(&told));
        } else {
            late += 1;
        }
        // Learnt.
        let mut runs = (LEARN - 1..=all.len()).filter_map(|n| learnt(&all[..n]));
        if let Some((told, _)) = runs.find(|(_, agree)| *agree) {
            worst[1] = worst[1].max(wrong(&told));
        } else {
            late += 1;
        }
    }
    assert!(worst.iter().all(|w| *w < 0.3), "{worst:?}");
    assert!(late < 90, "{late} of 1,800 not told by {AFRESH} frames");
}

#[test]
fn frames_seen_evenly_far_apart_dont_pass_one_step_for_another() {
    // A slow machine sees every so many frames, and the vibration may come nearly whole turns
    // on in as many: the steps that fit are then many, and close together.
    let mut state = 5;
    let mut worst = [0.0f64; 2];
    let mut told = [0; 2];
    for trial in 0..240 {
        let every = [2, 5, 14, 30][trial % 4];
        let turn = |state: &mut u64| f64::from(draw(state)) - 0.5;
        let whole = (turn(&mut state) * f64::from(every)).round();
        let step = (whole + 0.12 * turn(&mut state)) / (f64::from(every) + 0.3);
        let (sin, cos) = (TAU * turn(&mut state)).sin_cos();
        let ellipse = [(2.5, 0.0), (0.0, 1.6)];
        let own = ellipse.map(|m| times(m, (cos, sin)));
        let mut n = 0;
        let grain = |state: &mut u64| {
            let sum: f64 = (0..12).map(|_| f64::from(draw(state))).sum();
            (sum - 6.0) * 0.03 * size(&own)
        };
        let all: Vec<(u64, [Phasor; 2])> = (1..MOST)
            .map(|_| {
                n += every as u64 + u64::from(draw(&mut state) < 0.3);
                let d = own.map(|p| {
                    let d = times(p, chord(step, n));
                    (d.0 + grain(&mut state), d.1 + grain(&mut state))
                });
                (n, d)
            })
            .collect();
        let vibration = Vibration {
            kappa: 0.01,
            ellipse,
            step: step + 0.02 * turn(&mut state),
        };
        let first = [
            (LEARN - 1..=all.len())
                .filter_map(|n| learnt(&all[..n]))
                .find(|(s, agree)| *agree && good(s.left, &s.own)),
            (1..=all.len())
                .filter_map(|n| known(&all[..n], &vibration))
                .find(|(s, agree)| *agree && good(s.left, &ellipse)),
        ];
        for (k, found) in first.iter().enumerate() {
            if let Some((s, _)) = found {
                let apart = [0, 1].map(|a| (s.own[a].0 - own[a].0, s.own[a].1 - own[a].1));
                worst[k] = worst[k].max(size(&apart) / size(&own));
                told[k] += 1;
            }
        }
    }
    assert!(
        worst.iter().all(|w| *w < 0.12),
        "{worst:?}, of {told:?} told"
    );
    assert!(told.iter().all(|t| *t > 200), "{told:?} told of 240");
    // As fine as the last frame is far, and past a thousand not at all.
    let to = |n: u64| steps(&[(1, [(1.0, 0.0); 2]), (n, [(1.0, 0.0); 2])]);
    assert_eq!([24, 100, 1_000].map(to), [1_440, 6_000, 60_000].map(Some));
    assert_eq!(to(1_001), None);
}

#[test]
fn frames_lost_are_counted_and_one_seen_twice_passed_over() {
    let scene = Scene::new(SMALL, 21);
    let first = frame(&scene, Some(SHAKEN), 10, [0.0; 2]);
    let mut given = [10u64, 11, 11, 13, 14, 17, 18, 19, 20, 21].into_iter();
    let told = Straightener::new()
        .tell(&first, &meta(10, Duration::ZERO), || {
            Ok(given
                .next()
                .map(|i| (i, frame(&scene, Some(SHAKEN), i, [0.0; 2]))))
        })
        .unwrap()
        .unwrap_or_else(|why| panic!("{why:?}"));
    let wrong = off(&told.ripple, &SHAKEN, 10, SMALL.1);
    assert!(wrong < 0.1, "{wrong:.3} of the ripple off");
    // The first itself, given again, isn't one of those after it.
    assert_eq!(told.run.frames[0].0, 1);
}

#[test]
fn a_bursts_later_frames_are_told_by_the_first_their_drift_said_and_kept() {
    let scene = Scene::new(SMALL, 31);
    let first = frame(&scene, Some(SHAKEN), 0, [0.0; 2]);
    let asked = Cell::new(0);
    let make = |i| Some(frame(&scene, Some(SHAKEN), i, [0.0; 2]));
    let told = Straightener::new()
        .tell(&first, &meta(0, Duration::ZERO), after(0, &asked, make))
        .unwrap()
        .unwrap_or_else(|why| panic!("{why:?}"));
    // Its own frame again: its own ripple.
    let again = told.run.ripple_of(&first, &told.own).unwrap();
    assert!(off(&again, &SHAKEN, 0, SMALL.1) < 0.1);
    let drift = [2.5, -1.5];
    let later = frame(&scene, Some(SHAKEN), 12, drift);
    let r = told.run.ripple_of(&later, &told.own).unwrap();
    let wrong = off(&r, &SHAKEN, 12, SMALL.1);
    assert!(wrong < 0.12, "{wrong:.3} of the ripple off");
    for (got, want) in r.offset.iter().zip(drift) {
        assert!((got - want).abs() < 0.4, "{:?}, not {drift:?}", r.offset);
    }
    // Moved back, it matches the scene drifted, not the scene.
    let back = rows_moved_back(&later, &r, LINE).unwrap();
    let drifted = frame(&scene, None, 98, drift);
    assert!(apart(&back, &drifted) < apart(&later, &drifted) / 4.0);
    // Nearly as far as it may have moved, it is still the run's.
    let near = frame(&scene, Some(SHAKEN), 3, [7.4, 0.0]);
    assert!(told.run.ripple_of(&near, &told.own).is_ok());
    // Moved too far, of another field, blank, or of another size: not this run's.
    let far = frame(&scene, Some(SHAKEN), 3, [9.0, 0.0]);
    let other = frame(&Scene::new(SMALL, 32), Some(SHAKEN), 3, [0.0; 2]);
    let flat = Mosaic::new(layout(SMALL, 12), vec![900; SMALL.0 * SMALL.1]).unwrap();
    let small = frame(&Scene::new((480, 480), 31), Some(SHAKEN), 3, [0.0; 2]);
    for (name, m) in [
        ("far", far),
        ("other", other),
        ("flat", flat),
        ("small", small),
    ] {
        assert_eq!(
            told.run.ripple_of(&m, &told.own),
            Err(WhyLeft::Unlike),
            "{name}"
        );
    }
}

#[test]
fn a_frame_that_cant_be_told_is_left_and_says_why() {
    let scene = Scene::new(SMALL, 41);
    let first = frame(&scene, Some(SHAKEN), 0, [0.0; 2]);
    let at = |seq| meta(seq, Duration::ZERO);
    let tell = |s: &mut Straightener, first: &Mosaic, make: &dyn Fn(u64) -> Option<Mosaic>| {
        let asked = Cell::new(0);
        let told = s.tell(first, &at(0), after(0, &asked, make)).unwrap();
        (told.map(|_| ()), asked.get())
    };
    let new = Straightener::new;
    // Too small for eight bands, and blank: said at once, no frame asked for.
    let low = frame(&Scene::new((480, 200), 1), Some(SHAKEN), 0, [0.0; 2]);
    assert_eq!(tell(&mut new(), &low, &|_| None), (Err(WhyLeft::Small), 0));
    let flat = Mosaic::new(layout(SMALL, 12), vec![900; SMALL.0 * SMALL.1]).unwrap();
    assert_eq!(tell(&mut new(), &flat, &|_| None), (Err(WhyLeft::Blank), 0));
    // The burst over too soon.
    let few = |i: u64| (i < 4).then(|| frame(&scene, Some(SHAKEN), i, [0.0; 2]));
    assert_eq!(tell(&mut new(), &first, &few), (Err(WhyLeft::Short), 4));
    // The sample changed under it: the next frame says so.
    let other = Scene::new(SMALL, 42);
    let changed = |i: u64| Some(frame(&other, Some(SHAKEN), i, [0.0; 2]));
    let (told, asked) = tell(&mut new(), &first, &changed);
    assert_eq!(told, Err(WhyLeft::Unlike));
    assert!(asked < MOST);
    // Nothing shaking: all it may take, and then not asked again for a minute.
    let mut s = new();
    let quiet = frame(&scene, None, 0, [0.0; 2]);
    let still = |i: u64| Some(frame(&scene, None, i, [0.0; 2]));
    assert_eq!(
        tell(&mut s, &quiet, &still),
        (Err(WhyLeft::Still), MOST - 1)
    );
    assert_eq!(tell(&mut s, &quiet, &still), (Err(WhyLeft::Still), 0));
    // Shaking, but by less than a quarter of a pixel.
    let slight = Shaken {
        amplitude: [0.22; 2],
        ..SHAKEN
    };
    let calm = frame(&scene, Some(slight), 0, [0.0; 2]);
    let calms = |i: u64| Some(frame(&scene, Some(slight), i, [0.0; 2]));
    assert_eq!(
        tell(&mut new(), &calm, &calms),
        (Err(WhyLeft::Still), MOST - 1)
    );
    // A phase that keeps nearly in step with the frames, a thousandth of a turn each.
    let locked = Shaken {
        step: 0.004,
        ..SHAKEN
    };
    let first = frame(&scene, Some(locked), 0, [0.0; 2]);
    let slow = |i: u64| Some(frame(&scene, Some(locked), i, [0.0; 2]));
    assert_eq!(
        tell(&mut new(), &first, &slow),
        (Err(WhyLeft::InStep), MOST - 1)
    );
}

#[test]
fn a_camera_without_a_rolling_shutter_is_refused_and_an_error_goes_through() {
    let scene = Scene::new(SMALL, 51);
    let first = frame(&scene, Some(SHAKEN), 0, [0.0; 2]);
    for line_time in [None, Some(Duration::ZERO)] {
        let global = FrameMeta {
            line_time,
            ..meta(0, Duration::ZERO)
        };
        let e = Straightener::new().tell(&first, &global, || Ok(None));
        assert!(e.is_err(), "{line_time:?}");
    }
    let e = Straightener::new()
        .tell(&first, &meta(0, Duration::ZERO), || {
            Err(Error::timeout("late"))
        })
        .map(|_| ())
        .unwrap_err();
    assert_eq!(e.kind(), tetera_core::ErrorKind::Timeout);
}

#[test]
fn phasors_an_even_step_apart_give_the_firsts_own() {
    let own = [(1.5, -0.4), (0.3, 1.1)];
    let of = |own: &[Phasor; 2], step: f64, ns: &[u64]| -> Vec<(u64, [Phasor; 2])> {
        ns.iter()
            .map(|n| (*n, own.map(|p| times(p, chord(step, *n)))))
            .collect()
    };
    let near = |a: &[Phasor; 2], b: &[Phasor; 2]| {
        a.iter()
            .zip(b)
            .all(|(p, q)| (p.0 - q.0).hypot(p.1 - q.1) < 0.01)
    };
    for step in [0.1537, -0.4021, 0.0312] {
        let p = of(&own, step, &[1, 2, 3, 5, 8, 12]);
        let (s, agree) = learnt(&p).unwrap();
        // The slowest's phases span too little yet for its size to be sure.
        assert_eq!(agree, step.abs() > 0.1, "{s:?}");
        assert!((s.step - step).abs() < 1e-4 && near(&s.own, &own), "{s:?}");
        assert!(s.left < 0.01, "{s:?}");
        // The ellipse known, whatever its phase: turned to it, by one frame.
        let ellipse = own.map(|p| times(p, (0.6, 0.8)));
        let t = turned(&p[..1], &ellipse, step).unwrap();
        assert!(near(&t.own, &own) && t.left < 1e-9, "{t:?}");
        assert!((size(&t.own) - size(&own)).abs() < 1e-12);
    }
    // Their phases span three tenths of a turn or not, whichever way they go.
    let to = |n: u64| [(1, own), (n, own)];
    assert!(spans(&to(10), 0.0301) && spans(&to(10), -0.0301));
    assert!(!spans(&to(10), 0.0299) && !spans(&to(9), -0.0301) && !spans(&[], 0.5));
    // No frame's phase away from the first's: nothing to solve by.
    assert!(solved(&of(&own, 0.0, &[1, 2, 3]), 0.0).is_none());
    assert!(turned(&of(&own, 0.0, &[1, 2, 3]), &own, 0.0).is_none());
    // What a wrong answer leaves: the rms over the frames and the axes, of 2 each way.
    let p = [(1, [(3.0, 0.0), (0.0, 1.0)])];
    assert_eq!(left(&p, &[(0.0, 0.0); 2], 0.25), (10.0f64 / 2.0).sqrt());
    // A quarter of the amplitude, or a fifth of a pixel for a small one.
    let big = [(4.0, 0.0), (0.0, 4.0)];
    assert!(good(1.0, &big) && !good(1.01, &big));
    let little = [(0.3, 0.0), (0.0, 0.3)];
    assert!(good(0.2, &little) && !good(0.21, &little));
}
