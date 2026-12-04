//! Where each tile of a synthetic scan lies (P3.02c′): 5 × 5 tiles of 1,600 × 1,200 pixels,
//! overlapping by 10 %, each taken with a random stage error of σ = 10 pixels. Each pair's shift
//! is measured, and one pair over tissue is made 15 pixels wrong on purpose. Then the solve
//! places every tile. It prints each tile's error by the stage and after the solve. Then it
//! checks the phase's aim: each tile on tissue within 0.5 pixel of its truth, once the mosaic's
//! common shift is taken out; each tile over glass where the stage put it; and the wrong pair
//! dropped.
//!
//! Run it with `cargo run --release -p ext-stitch --example solve`. `-- --seed N` makes
//! another scan; `-- --smoke` takes smaller tiles, overlapping by 25 %, with stage errors of 5
//! pixels and less tissue.

use ext_stitch::synthetic::Grid;
use ext_stitch::{Fate, Frame, Options, Tile, shifts, solve};
use std::process::ExitCode;
use std::time::Instant;

/// The most a tile on tissue may be off, in pixels.
const WITHIN: f64 = 0.5;
/// How much tissue one of its overlaps must hold for a tile to count as on tissue.
const TISSUE: f64 = 0.25;
/// How wrong the pair made wrong on purpose is, in pixels.
const WRONG: f64 = 15.0;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let smoke = args.iter().any(|a| a == "--smoke");
    let seed = match args.iter().position(|a| a == "--seed") {
        Some(k) => match args.get(k + 1).and_then(|s| s.parse().ok()) {
            Some(seed) => seed,
            None => {
                eprintln!("--seed takes a whole number");
                return ExitCode::FAILURE;
            }
        },
        None => 1,
    };
    let grid = if smoke {
        Grid {
            size: [384, 288],
            overlap: 0.25,
            stage_error: 5.0,
            tissue: 0.5,
            seed,
            ..Grid::default()
        }
    } else {
        Grid {
            seed,
            ..Grid::default()
        }
    };
    println!(
        "{} × {} tiles of {} × {}, overlapping by {:.0} %, stage errors of σ = {} pixels, \
         seed {seed}",
        grid.columns,
        grid.rows,
        grid.size[0],
        grid.size[1],
        grid.overlap * 100.0,
        grid.stage_error
    );
    let scan = grid.scan();
    let options = Options::default();
    let mut found = shifts(&scan.tiles, &options);

    // One kept pair over tissue alone, made wrong across.
    let Some(wrong) = found
        .iter()
        .position(|(pair, s)| s.is_some_and(|s| s.kept) && scan.tissue_between(*pair) == 1.0)
    else {
        eprintln!("no kept pair lies over tissue alone, to make wrong");
        return ExitCode::FAILURE;
    };
    if let Some(s) = found[wrong].1.as_mut() {
        s.shift[0] += WRONG;
    }
    let frames: Vec<Frame> = scan.tiles.iter().map(Tile::frame).collect();
    let started = Instant::now();
    let placed = solve(&frames, &found, &options);
    let took = started.elapsed().as_secs_f64() * 1000.0;

    let tissue = scan.tissue_by_tile(found.iter().map(|(pair, _)| *pair));
    let on_tissue: Vec<usize> = (0..frames.len()).filter(|&k| tissue[k] >= TISSUE).collect();
    if on_tissue.is_empty() {
        eprintln!("no tile lies on tissue");
        return ExitCode::FAILURE;
    }
    // The mosaic's common shift: what no picture can say, the stage's average error.
    let common = [0, 1].map(|k| {
        let sum: f64 = on_tissue
            .iter()
            .map(|&t| placed.places[t][k] - scan.truth[t][k])
            .sum();
        sum / on_tissue.len() as f64
    });
    let off = |place: [f64; 2], t: usize, by: [f64; 2]| {
        (place[0] - scan.truth[t][0] - by[0]).hypot(place[1] - scan.truth[t][1] - by[1])
    };

    let name = |k: usize| format!("{},{}", k % grid.columns, k / grid.columns);
    println!(
        "\n{:<5} {:>7}  {:>14}  {:>14}",
        "tile", "tissue", "by the stage", "after solving"
    );
    let (mut worst, mut wrong_tiles) = (0.0f64, Vec::new());
    for (t, frame) in frames.iter().enumerate() {
        let stage = off(frame.expected, t, [0.0, 0.0]);
        // A tile on tissue, against the rest; any other, as it lies.
        let by = if tissue[t] >= TISSUE {
            common
        } else {
            [0.0, 0.0]
        };
        let solved = off(placed.places[t], t, by);
        let kind = if tissue[t] >= TISSUE {
            worst = worst.max(solved);
            if solved > WITHIN {
                wrong_tiles.push(format!("{} is {solved:.3} pixel off", name(t)));
            }
            ""
        } else if tissue[t] == 0.0 {
            if placed.places[t] != frame.expected {
                wrong_tiles.push(format!("{}, over glass, was moved", name(t)));
            }
            "  over glass: where the stage put it"
        } else {
            "  at tissue's edge"
        };
        println!(
            "{:<5} {:>6.0}%  {stage:>14.3}  {solved:>14.3}{kind}",
            name(t),
            tissue[t] * 100.0
        );
    }

    let count = |f: fn(&Fate) -> bool| placed.ties.iter().filter(|t| f(&t.fate)).count();
    let most = placed
        .ties
        .iter()
        .filter_map(|t| match t.fate {
            Fate::Used { miss } => Some(miss),
            _ => None,
        })
        .fold(0.0, f64::max);
    println!(
        "\n{} pairs: {} used, missing by at most {most:.3} pixel; {} unsure; {} dropped as \
         missed. Solved in {took:.1} ms",
        placed.ties.len(),
        count(|f| matches!(f, Fate::Used { .. })),
        count(|f| *f == Fate::Unsure),
        count(|f| matches!(f, Fate::Missed { .. }))
    );
    for tie in &placed.ties {
        if let Fate::Missed { miss } = tie.fate {
            println!(
                "dropped: {}–{}, missed by {miss:.2} pixels",
                name(tie.pair.first),
                name(tie.pair.second)
            );
        }
    }
    let pair = placed.ties[wrong].pair;
    let wrong_label = format!("{}–{}", name(pair.first), name(pair.second));
    if !matches!(placed.ties[wrong].fate, Fate::Missed { .. }) {
        wrong_tiles.push(format!(
            "{wrong_label}, made {WRONG} pixels wrong, was kept"
        ));
    }
    println!(
        "{} tiles on tissue, the worst {worst:.3} pixel off once the common shift of \
         ({:+.2}, {:+.2}) is taken out",
        on_tissue.len(),
        common[0],
        common[1]
    );
    if !wrong_tiles.is_empty() {
        for w in &wrong_tiles {
            println!("wrong: {w}");
        }
        return ExitCode::FAILURE;
    }
    println!(
        "each tile on tissue is within {WITHIN} pixel, each over glass is where the stage put \
         it, and {wrong_label}, made wrong, was dropped"
    );
    if smoke {
        println!("\nsmoke: ok");
    }
    ExitCode::SUCCESS
}
