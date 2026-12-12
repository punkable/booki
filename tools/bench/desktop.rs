//! Run with rustc --edition=2021 -O tools/bench/desktop.rs -o /tmp/booki-bench
#[path = "../../src-tauri/src/agent_windows.rs"]
mod agent_windows;
#[path = "../../src-tauri/src/approach.rs"]
mod approach;
use std::hint::black_box;
use std::time::{Duration, Instant};

const PATHS: [&str; 8] = [
    "C:/apps/ChatGPT.exe",
    "C:/apps/CLAUDE.exe",
    "C:/apps/chrome.exe",
    "C:/apps/Hermes Agent.exe",
    "opencode-rust.exe",
    "C:/apps/notepad.exe",
    "C:/apps/Code.exe",
    "C:/apps/Explorer.exe",
];

fn measure(label: &str, mut operation: impl FnMut() -> usize) {
    const PASSES: usize = 100_000;
    let mut samples = Vec::new();
    for round in 0..12 {
        let start = Instant::now();
        let mut sum = 0;
        for _ in 0..PASSES {
            sum += black_box(operation());
        }
        let elapsed = start.elapsed().as_nanos() as f64 / (PASSES * PATHS.len()) as f64;
        if round != 0 {
            samples.push(elapsed);
        }
        black_box(sum);
    }
    samples.sort_by(f64::total_cmp);
    println!("{label}: {:.1} ns/input (median of 11)", samples[5]);
}

fn main() {
    let classify = || {
        PATHS
            .iter()
            .filter(|s| agent_windows::provider(black_box(s)).is_some())
            .count()
    };
    assert_eq!(classify(), 4);
    measure("desktop provider", classify);
    let start = Instant::now();
    let mut points = [230, 160, 109, 62, 25, 30, 80, 140].map(|d| (d, start));
    for (i, (_, time)) in points.iter_mut().enumerate() {
        *time += Duration::from_millis(100 * i as u64);
    }
    for predict in [false, true] {
        measure(
            if predict {
                "predictive approach"
            } else {
                "fixed approach"
            },
            || {
                let mut tracker = approach::Approach::default();
                black_box(&points)
                    .iter()
                    .filter(|&&(d, now)| tracker.near(d, 40, black_box(predict), now))
                    .count()
            },
        );
    }
}
