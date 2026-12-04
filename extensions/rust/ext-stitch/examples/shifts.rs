//! Each pair's shift in a synthetic scan (P3.02c): 5 × 5 tiles of 1,600 × 1,200 pixels,
//! overlapping by 10 %, each taken with a random stage error of σ = 10 pixels, with noise. It
//! prints each pair's shift beside its truth, and how sure it is. Then it checks the phase's
//! aim: each pair over tissue is within 0.25 pixel of its truth, and each pair over glass is
//! dropped.
//!
//! Run it with `cargo run --release -p ext-stitch --example shifts`. `-- --seed N` makes
//! another scan; `-- --smoke` takes smaller tiles, overlapping by 25 %, with stage errors of 5
//! pixels and less tissue.

use ext_stitch::synthetic::Grid;
use ext_stitch::{Options, shifts};
use std::process::ExitCode;
use std::time::Instant;

/// The most a pair over tissue may be off, in pixels.
const WITHIN: f64 = 0.25;
/// How much of its overlap must be tissue for a pair to count as over tissue.
const TISSUE: f64 = 0.25;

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
         noise {}, seed {seed}",
        grid.columns,
        grid.rows,
        grid.size[0],
        grid.size[1],
        grid.overlap * 100.0,
        grid.stage_error,
        grid.noise
    );
    let started = Instant::now();
    let scan = grid.scan();
    println!("drawn in {:.1} s\n", started.elapsed().as_secs_f64());

    let options = Options::default();
    let started = Instant::now();
    let found = shifts(&scan.tiles, &options);
    let took = started.elapsed().as_secs_f64();

    let name = |k: usize| format!("{},{}", k % grid.columns, k / grid.columns);
    println!(
        "{:<9} {:>7}  {:>18}  {:>18}  {:>6}  {:>10}",
        "pair", "tissue", "truth", "found", "error", "confidence"
    );
    let (mut worst, mut tissue_pairs, mut glass_pairs, mut wrong) = (0.0f64, 0, 0, Vec::new());
    for (pair, shift) in &found {
        let (a, b) = (scan.truth[pair.first], scan.truth[pair.second]);
        let truth = [b[0] - a[0], b[1] - a[1]];
        // The overlap's share of tissue, where the two truly overlap.
        let from = [a[0].max(b[0]), a[1].max(b[1])];
        let size = [0, 1].map(|k| (a[k].min(b[k]) + grid.size[k] as f64 - from[k]).max(0.0));
        let tissue = scan.scene.tissue_in(from, size);
        let label = format!("{}–{}", name(pair.first), name(pair.second));
        let (found_text, error, confidence) = match shift {
            Some(s) => {
                let error = (s.shift[0] - truth[0]).hypot(s.shift[1] - truth[1]);
                let mark = if s.kept { "" } else { " dropped" };
                (
                    format!("{:+8.2} {:+8.2}", s.shift[0], s.shift[1]),
                    format!("{error:6.3}"),
                    format!("{:10.3}{mark}", s.confidence),
                )
            }
            None => ("none".to_string(), String::new(), "dropped".to_string()),
        };
        println!(
            "{label:<9} {:>6.0}%  {:+8.2} {:+8.2}  {found_text:>18}  {error:>6}  {confidence}",
            tissue * 100.0,
            truth[0],
            truth[1]
        );
        let kept = shift.filter(|s| s.kept);
        if tissue >= TISSUE {
            tissue_pairs += 1;
            match kept {
                Some(s) => {
                    let error = (s.shift[0] - truth[0]).hypot(s.shift[1] - truth[1]);
                    worst = worst.max(error);
                    if error > WITHIN {
                        wrong.push(format!("{label} is {error:.3} pixel off"));
                    }
                }
                None => wrong.push(format!("{label}, over tissue, was dropped")),
            }
        } else if tissue == 0.0 {
            glass_pairs += 1;
            if kept.is_some() {
                wrong.push(format!("{label}, over glass, was kept"));
            }
        }
    }
    println!(
        "\n{} pairs in {took:.2} s: {tissue_pairs} over tissue, the worst {worst:.3} pixel off; \
         {glass_pairs} over glass",
        found.len()
    );
    if wrong.is_empty() {
        println!("each pair over tissue is within {WITHIN} pixel, and each over glass is dropped");
    } else {
        for w in &wrong {
            println!("wrong: {w}");
        }
        return ExitCode::FAILURE;
    }
    if smoke {
        println!("\nsmoke: ok");
    }
    ExitCode::SUCCESS
}
