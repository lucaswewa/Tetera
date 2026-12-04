//! The solve (P3.02c′): where each tile lies, from every pair's shift.
//!
//! - Each kept pair asks that the second tile's place, minus the first's, be its shift,
//!   weighted by its confidence. The places that miss least, squared and weighted, are found by
//!   conjugate gradients (Hestenes and Stiefel, 1952). Across and down are solved apart.
//! - Tiles tied together by kept pairs form a group. The shifts can't say where a whole group
//!   sits, so each is placed where the stage puts its tiles, on average. A tile with no kept pair
//!   stays where the stage put it.
//! - A pair that misses by more than [`Options::huber`] has its weight cut, for a few rounds
//!   (Huber, 1964; Holland and Welsch, 1977). Then, while a pair misses by more than
//!   [`Options::drop_over`], the one that misses most is dropped, and the solve starts again
//!   (Preibisch, Saalfeld and Tomancak, 2009).

use crate::{Frame, Options, Pair, Shift};

/// What became of a pair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fate {
    /// Used, and the places found miss its shift by `miss` pixels.
    Used {
        /// How far its shift is from the difference between the two places, in pixels.
        miss: f64,
    },
    /// Left out before the solve: it has no shift, or one not kept.
    Unsure,
    /// Dropped, because the places missed its shift by `miss` pixels, more than
    /// [`Options::drop_over`].
    Missed {
        /// How far its shift was from the difference between the two places, in pixels.
        miss: f64,
    },
}

/// A pair, its shift, and what the solve made of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tie {
    /// The two tiles.
    pub pair: Pair,
    /// Its shift, if one was measured.
    pub shift: Option<Shift>,
    /// What became of it.
    pub fate: Fate,
}

/// Where each tile lies, and what became of each pair.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// Each tile's place: where its top-left pixel lies, in the order of the frames.
    pub places: Vec<[f64; 2]>,
    /// Each pair, in the order given.
    pub ties: Vec<Tie>,
}

/// Where each of `frames` lies, from `shifts`, each pair's shift (as [`crate::shifts`] gives).
/// The pairs must be of `frames`.
pub fn solve(frames: &[Frame], shifts: &[(Pair, Option<Shift>)], options: &Options) -> Placed {
    let mut ties: Vec<Tie> = shifts
        .iter()
        .map(|&(pair, shift)| Tie {
            pair,
            shift,
            fate: match shift {
                Some(s) if s.kept => Fate::Used { miss: 0.0 },
                _ => Fate::Unsure,
            },
        })
        .collect();
    loop {
        let used: Vec<(Pair, Shift)> = ties
            .iter()
            .filter(|t| matches!(t.fate, Fate::Used { .. }))
            .filter_map(|t| t.shift.map(|s| (t.pair, s)))
            .collect();
        let mut weights: Vec<f64> = used.iter().map(|(_, s)| s.confidence).collect();
        let mut places = fit(frames, &used, &weights);
        for _ in 0..options.huber_rounds {
            for (w, (pair, shift)) in weights.iter_mut().zip(&used) {
                let miss = miss(&places, *pair, shift);
                *w = shift.confidence
                    * if miss > options.huber {
                        options.huber / miss
                    } else {
                        1.0
                    };
            }
            places = fit(frames, &used, &weights);
        }
        // The pair that misses most, if by too much, is dropped; then all again.
        let mut worst: Option<(usize, f64)> = None;
        for (k, tie) in ties.iter_mut().enumerate() {
            if let (Fate::Used { .. }, Some(shift)) = (tie.fate, tie.shift) {
                let miss = miss(&places, tie.pair, &shift);
                tie.fate = Fate::Used { miss };
                if worst.is_none_or(|(_, most)| miss > most) {
                    worst = Some((k, miss));
                }
            }
        }
        match worst {
            Some((k, miss)) if miss > options.drop_over => ties[k].fate = Fate::Missed { miss },
            _ => return Placed { places, ties },
        }
    }
}

/// How far `shift` is from the difference between its pair's two `places`, in pixels.
fn miss(places: &[[f64; 2]], pair: Pair, shift: &Shift) -> f64 {
    let (a, b) = (places[pair.first], places[pair.second]);
    (b[0] - a[0] - shift.shift[0]).hypot(b[1] - a[1] - shift.shift[1])
}

/// The places that best fit `used`, each pair weighted by `weights`, with each group of tiles
/// tied together placed where the stage puts it on average.
fn fit(frames: &[Frame], used: &[(Pair, Shift)], weights: &[f64]) -> Vec<[f64; 2]> {
    let n = frames.len();
    let ties: Vec<(usize, usize, f64)> = used
        .iter()
        .zip(weights)
        .filter(|&(_, &w)| w > 0.0)
        .map(|((pair, _), &w)| (pair.first, pair.second, w))
        .collect();
    let groups = groups(n, &ties);
    let along = |axis: usize| -> Vec<f64> {
        // Each pair adds its weighted shift to its second tile, and takes it from its first.
        let mut wanted = vec![0.0; n];
        for ((pair, shift), &w) in used.iter().zip(weights).filter(|&(_, &w)| w > 0.0) {
            wanted[pair.second] += w * shift.shift[axis];
            wanted[pair.first] -= w * shift.shift[axis];
        }
        let found = conjugate_gradients(&ties, &wanted);
        // Each group, moved so that on average it lies where the stage says.
        let mut sums = vec![(0.0, 0.0, 0usize); n];
        for ((&g, frame), here) in groups.iter().zip(frames).zip(&found) {
            sums[g].0 += frame.expected[axis];
            sums[g].1 += here;
            sums[g].2 += 1;
        }
        found
            .iter()
            .zip(&groups)
            .map(|(here, &g)| {
                let (stage, all, count) = sums[g];
                here + (stage - all) / count as f64
            })
            .collect()
    };
    along(0)
        .into_iter()
        .zip(along(1))
        .map(|(x, y)| [x, y])
        .collect()
}

/// Each of `n` tiles' group: the lowest tile tied to it, through `ties`, directly or not.
fn groups(n: usize, ties: &[(usize, usize, f64)]) -> Vec<usize> {
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(parent: &mut [usize], mut k: usize) -> usize {
        while parent[k] != k {
            parent[k] = parent[parent[k]];
            k = parent[k];
        }
        k
    }
    for &(a, b, _) in ties {
        let (a, b) = (root(&mut parent, a), root(&mut parent, b));
        parent[a.max(b)] = a.min(b);
    }
    (0..n).map(|k| root(&mut parent, k)).collect()
}

/// The `x` for which each tile's weighted pull from its ties, `Σ w (x_tile − x_other)`, is
/// `wanted`: by conjugate gradients (Hestenes and Stiefel, 1952). `wanted` sums to 0 over each
/// group, so there is an answer; it is found up to a constant in each group. It stops when what
/// is left is under 10⁻¹⁰ of `wanted`.
fn conjugate_gradients(ties: &[(usize, usize, f64)], wanted: &[f64]) -> Vec<f64> {
    let n = wanted.len();
    let pull = |x: &[f64]| {
        let mut out = vec![0.0; n];
        for &(a, b, w) in ties {
            out[a] += w * (x[a] - x[b]);
            out[b] += w * (x[b] - x[a]);
        }
        out
    };
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let mut x = vec![0.0; n];
    let mut left = wanted.to_vec();
    let mut direction = left.clone();
    let mut size = dot(&left, &left);
    let enough = 1e-20 * size;
    for _ in 0..10 * n.max(10) {
        if size <= enough {
            break;
        }
        let pulled = pull(&direction);
        let curve = dot(&direction, &pulled);
        if curve <= 0.0 {
            break;
        }
        let step = size / curve;
        for k in 0..n {
            x[k] += step * direction[k];
            left[k] -= step * pulled[k];
        }
        let next = dot(&left, &left);
        let keep = next / size;
        size = next;
        for k in 0..n {
            direction[k] = left[k] + keep * direction[k];
        }
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 3 × 3 grid of 100 × 80 tiles, 90 and 72 apart, each a little off; and where each truly
    /// lies.
    fn grid() -> (Vec<Frame>, Vec<[f64; 2]>) {
        let frames = (0..9)
            .map(|k| Frame {
                expected: [(k % 3) as f64 * 90.0, (k / 3) as f64 * 72.0],
                size: [100, 80],
            })
            .collect::<Vec<_>>();
        let truth = frames
            .iter()
            .enumerate()
            .map(|(k, f)| {
                let k = k as f64;
                [
                    f.expected[0] + (k * 1.7).sin() * 6.0,
                    f.expected[1] + (k * 2.3).cos() * 5.0,
                ]
            })
            .collect();
        (frames, truth)
    }

    /// Each pair of `frames`, its shift exactly the truth's, and sure at `confidence`.
    fn exact(frames: &[Frame], truth: &[[f64; 2]], confidence: f64) -> Vec<(Pair, Option<Shift>)> {
        crate::pairs(frames)
            .into_iter()
            .map(|pair| {
                let (a, b) = (truth[pair.first], truth[pair.second]);
                let shift = Shift {
                    shift: [b[0] - a[0], b[1] - a[1]],
                    confidence,
                    kept: true,
                };
                (pair, Some(shift))
            })
            .collect()
    }

    /// The stage's average error over `tiles`.
    fn common(frames: &[Frame], truth: &[[f64; 2]], tiles: &[usize]) -> [f64; 2] {
        [0, 1].map(|k| {
            tiles
                .iter()
                .map(|&t| frames[t].expected[k] - truth[t][k])
                .sum::<f64>()
                / tiles.len() as f64
        })
    }

    /// How far each of `tiles` is from its truth, moved by `by`, at the worst.
    fn worst(places: &[[f64; 2]], truth: &[[f64; 2]], by: [f64; 2], tiles: &[usize]) -> f64 {
        tiles
            .iter()
            .map(|&t| {
                (places[t][0] - truth[t][0] - by[0]).hypot(places[t][1] - truth[t][1] - by[1])
            })
            .fold(0.0, f64::max)
    }

    #[test]
    fn shifts_that_agree_are_fitted_exactly_where_the_stage_puts_them_on_average() {
        let (frames, truth) = grid();
        let shifts = exact(&frames, &truth, 0.6);
        let placed = solve(&frames, &shifts, &Options::default());
        let all: Vec<usize> = (0..9).collect();
        let by = common(&frames, &truth, &all);
        assert!(worst(&placed.places, &truth, by, &all) < 1e-6, "{placed:?}");
        assert_eq!(placed.ties.len(), 12);
        assert!(
            placed
                .ties
                .iter()
                .all(|t| matches!(t.fate, Fate::Used { miss } if miss < 1e-6))
        );
    }

    #[test]
    fn a_wrong_shift_is_dropped() {
        let (frames, truth) = grid();
        for wrong in [3.0, 20.0] {
            let mut shifts = exact(&frames, &truth, 0.6);
            // The middle tile's pair with the one to its right, wrong across.
            let k = shifts
                .iter()
                .position(|(p, _)| (p.first, p.second) == (4, 5))
                .expect("a pair");
            shifts[k].1.as_mut().expect("a shift").shift[0] += wrong;
            let placed = solve(&frames, &shifts, &Options::default());
            assert!(
                matches!(placed.ties[k].fate, Fate::Missed { miss } if miss > 1.5 && miss <= wrong),
                "{:?}",
                placed.ties[k]
            );
            let all: Vec<usize> = (0..9).collect();
            let by = common(&frames, &truth, &all);
            assert!(
                worst(&placed.places, &truth, by, &all) < 1e-6,
                "{wrong}: {placed:?}"
            );
        }
    }

    #[test]
    fn without_hubers_weights_a_wrong_shift_spreads_and_stays() {
        // 3 pixels wrong: plain least squares spreads it around the loops, so no pair misses by
        // more than 1.5 pixels, and none is dropped.
        let (frames, truth) = grid();
        let mut shifts = exact(&frames, &truth, 0.6);
        let k = shifts
            .iter()
            .position(|(p, _)| (p.first, p.second) == (4, 5))
            .expect("a pair");
        shifts[k].1.as_mut().expect("a shift").shift[0] += 3.0;
        let plain = Options {
            huber_rounds: 0,
            ..Options::default()
        };
        let placed = solve(&frames, &shifts, &plain);
        assert!(
            placed
                .ties
                .iter()
                .all(|t| matches!(t.fate, Fate::Used { miss } if miss < 1.5)),
            "{placed:?}"
        );
    }

    #[test]
    fn a_tile_with_no_kept_pair_stays_where_the_stage_put_it() {
        let (frames, truth) = grid();
        let mut shifts = exact(&frames, &truth, 0.6);
        // Tile 8, the bottom right: its pairs unsure, one not kept and one with no shift.
        for (pair, shift) in shifts.iter_mut() {
            if pair.second == 8 {
                if pair.first == 7 {
                    *shift = None;
                } else if let Some(s) = shift {
                    s.kept = false;
                }
            }
        }
        let placed = solve(&frames, &shifts, &Options::default());
        assert_eq!(placed.places[8], frames[8].expected);
        let unsure = placed
            .ties
            .iter()
            .filter(|t| t.fate == Fate::Unsure)
            .count();
        assert_eq!(unsure, 2);
        let rest: Vec<usize> = (0..8).collect();
        let by = common(&frames, &truth, &rest);
        assert!(
            worst(&placed.places, &truth, by, &rest) < 1e-6,
            "{placed:?}"
        );
        // With none kept at all, every tile stays.
        let none: Vec<(Pair, Option<Shift>)> = shifts.iter().map(|(p, _)| (*p, None)).collect();
        let placed = solve(&frames, &none, &Options::default());
        assert!(
            placed
                .places
                .iter()
                .zip(&frames)
                .all(|(p, f)| *p == f.expected)
        );
    }

    #[test]
    fn two_groups_each_lie_where_the_stage_puts_them_on_average() {
        // A row of four; the middle pair unsure.
        let frames: Vec<Frame> = (0..4)
            .map(|k| Frame {
                expected: [k as f64 * 90.0, 0.0],
                size: [100, 80],
            })
            .collect();
        let truth = [[0.0, 0.0], [93.0, 2.0], [181.0, -1.0], [268.0, 3.0]];
        let mut shifts = exact(&frames, &truth, 0.6);
        shifts[1].1 = None;
        let placed = solve(&frames, &shifts, &Options::default());
        for group in [[0, 1], [2, 3]] {
            let by = common(&frames, &truth, &group);
            assert!(
                worst(&placed.places, &truth, by, &group) < 1e-9,
                "{placed:?}"
            );
        }
        assert!((placed.places[0][0] + placed.places[1][0] - 90.0).abs() < 1e-9);
    }

    #[test]
    fn a_surer_pair_misses_less() {
        // Three tiles in a loop, whose shifts don't add up by 0.9 pixel: the misses share it in
        // inverse proportion to the confidences.
        let frames: Vec<Frame> = [[0.0, 0.0], [90.0, 0.0], [45.0, 60.0]]
            .map(|expected| Frame {
                expected,
                size: [100, 80],
            })
            .to_vec();
        let tie = |first, second, shift, confidence| {
            let shift = Shift {
                shift,
                confidence,
                kept: true,
            };
            (Pair { first, second }, Some(shift))
        };
        let shifts = [
            tie(0, 1, [90.9, 0.0], 0.3),
            tie(1, 2, [-45.0, 60.0], 0.6),
            tie(0, 2, [45.0, 60.0], 0.6),
        ];
        let placed = solve(&frames, &shifts, &Options::default());
        let misses: Vec<f64> = placed
            .ties
            .iter()
            .map(|t| match t.fate {
                Fate::Used { miss } => miss,
                other => panic!("{other:?}"),
            })
            .collect();
        for (miss, expected) in misses.iter().zip([0.45, 0.225, 0.225]) {
            assert!((miss - expected).abs() < 1e-9, "{misses:?}");
        }
    }

    #[test]
    fn conjugate_gradients_solve_a_chain() {
        // Three tiles in a chain, tied with weights 1 and 2.
        let ties = [(0, 1, 1.0), (1, 2, 2.0)];
        let x = conjugate_gradients(&ties, &[-3.0, 1.0, 2.0]);
        // x₁ − x₀ = 3, and 2 (x₂ − x₁) = 2.
        assert!(
            (x[1] - x[0] - 3.0).abs() < 1e-9 && (x[2] - x[1] - 1.0).abs() < 1e-9,
            "{x:?}"
        );
        assert_eq!(groups(5, &[(3, 1, 1.0), (1, 4, 1.0)]), [0, 1, 2, 1, 1]);
    }
}
