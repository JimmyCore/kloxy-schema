//! Timing statistics: repeat a piece of work and say what it cost, median and p95.

use std::time::{Duration, Instant};

/// What a command cost over its repeats, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stat {
    pub n: usize,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub max_ms: f64,
}

impl Stat {
    /// The statistic of the durations `ms`; at least one is needed.
    pub fn of(mut ms: Vec<f64>) -> Stat {
        assert!(!ms.is_empty(), "a statistic needs at least one sample");
        ms.sort_by(f64::total_cmp);
        let at = |p: f64| ms[((ms.len() - 1) as f64 * p).round() as usize];
        Stat { n: ms.len(), median_ms: at(0.5), p95_ms: at(0.95), max_ms: ms[ms.len() - 1] }
    }
}

/// Milliseconds of a duration.
pub fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// Runs `f` and gives its result and how long it took.
pub fn timed<R>(f: impl FnOnce() -> R) -> (R, f64) {
    let t = Instant::now();
    let r = f();
    (r, ms(t.elapsed()))
}

/// Repeats `work` `n` times; each call prepares what it needs, then returns the milliseconds of the part to measure.
pub fn repeat(n: usize, mut work: impl FnMut(usize) -> f64) -> Stat {
    Stat::of((0..n).map(&mut work).collect())
}

/// What the fixed piece of work of [`machine_load`] takes on a machine that is not busy, in milliseconds, in the debug
/// and in the release build.
const CALIBRATION_MS: f64 = if cfg!(debug_assertions) { 5.5 } else { 1.0 };

/// How much slower the machine is now than when it is quiet: a fixed piece of work (a hash over a buffer, in the same
/// build profile as the tests) is timed a few times and its median compared with its time on a quiet machine. Other
/// programs that build or test beside the budget run make every command slower by this factor; the budgets are scaled
/// by it. Never below 1, never above 10.
pub fn machine_load() -> f64 {
    (calibration_ms() / CALIBRATION_MS).clamp(1.0, 10.0)
}

/// The median time of the fixed piece of work, in milliseconds.
fn calibration_ms() -> f64 {
    let buffer: Vec<u8> = (0..1usize << 18).map(|i| (i.wrapping_mul(31) >> 3) as u8).collect();
    let work = || {
        let t = Instant::now();
        let mut h = 0xcbf29ce484222325u64;
        for _ in 0..4 {
            for b in &buffer {
                h = (h ^ u64::from(*b)).wrapping_mul(0x100000001b3);
            }
        }
        std::hint::black_box(h);
        ms(t.elapsed())
    };
    Stat::of((0..9).map(|_| work()).collect()).median_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_machine_load_is_between_one_and_ten() {
        let load = machine_load();
        assert!((1.0..=10.0).contains(&load), "{load}");
    }

    /// Prints the time of the calibration work, to set `CALIBRATION_MS` from the least of several runs on a quiet machine.
    #[test]
    #[ignore = "tool for humans: prints the calibration time"]
    fn print_the_calibration_time() {
        let runs: Vec<f64> = (0..30).map(|_| calibration_ms()).collect();
        println!("calibration ms: min {:.1} median {:.1} max {:.1}", runs.iter().cloned().fold(f64::MAX, f64::min), Stat::of(runs.clone()).median_ms, runs.iter().cloned().fold(0.0, f64::max));
    }

    #[test]
    fn median_and_p95_come_from_the_sorted_samples() {
        let s = Stat::of((1..=100).map(f64::from).rev().collect());
        assert_eq!((s.n, s.median_ms, s.p95_ms, s.max_ms), (100, 51.0, 95.0, 100.0));
        assert_eq!(Stat::of(vec![7.0]).p95_ms, 7.0);
    }
}
