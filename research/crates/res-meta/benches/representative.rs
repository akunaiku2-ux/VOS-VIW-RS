//! Representative-load benchmarks (§31.1.9), std-only harness (no criterion).
//! Run: `cargo bench -p res-meta --bench representative`
//! Prints median/min/max wall time per case; the CI `performance` job runs
//! this in release mode and the numbers are recorded in
//! `docs/benchmarks/representative.md`.

use res_meta::bias::forest_rows;
use res_meta::bias::leave_one_out_observed;
use res_meta::effect::Effect;
use res_meta::plot::{ScaleKind, forest_svg};
use res_meta::pool::{heterogeneity, random_effects_dl};
use res_model::CancellationToken;
use std::time::Instant;

fn bench<F: FnMut()>(name: &str, iterations: u32, mut work: F) {
    work(); // warmup
    let mut samples: Vec<f64> = Vec::with_capacity(iterations as usize);
    for _ in 0..iterations {
        let start = Instant::now();
        work();
        samples.push(start.elapsed().as_secs_f64() * 1e3);
    }
    samples.sort_by(f64::total_cmp);
    let median = samples[samples.len() / 2];
    println!(
        "BENCH {name}: median {median:.2} ms (min {:.2} ms, max {:.2} ms, n={iterations})",
        samples[0],
        samples[samples.len() - 1]
    );
}

fn main() {
    if let Err(err) = run() {
        eprintln!("benchmark failed: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    // 200 deterministic synthetic effects with mild heterogeneity.
    let labels: Vec<String> = (0..200).map(|i| format!("Study {i}")).collect();
    let effects: Vec<Effect> = (0..200)
        .map(|i| {
            let f = i as f64;
            Effect {
                y: 0.25 + 0.15 * ((f * 0.7).sin()),
                v: 0.02 + 0.001 * (i % 17) as f64,
            }
        })
        .collect();
    let token = CancellationToken::new();

    bench("leave_one_out_200", 10, || {
        let rows = leave_one_out_observed(&labels, &effects, &token, &mut |_| {});
        let _ = std::hint::black_box(rows.map(|r| r.len()));
    });

    bench("pool_and_heterogeneity_200", 20, || {
        let pooled = random_effects_dl(&effects);
        let het = heterogeneity(&effects);
        let _ = std::hint::black_box((pooled.is_ok(), het.is_ok()));
    });

    // Forest plot rendering on the first 50 studies.
    let labels50 = labels[..50].to_vec();
    let effects50 = effects[..50].to_vec();
    let re = random_effects_dl(&effects50)?;
    let rows = forest_rows(&labels50, &effects50, re.tau2)?;
    let het = heterogeneity(&effects50)?;
    bench("forest_svg_50", 20, || {
        let svg = forest_svg(&rows, &re, &het, ScaleKind::Linear, "Forest");
        let _ = std::hint::black_box(svg.map(|s| s.len()));
    });

    Ok(())
}
