//! The budgets of the core commands on a large project, and the tests that hold the core to them.
//!
//! The numbers are for the build profile `cargo xtask check` uses (debug, the program's own crates not optimized),
//! because that is where the budget test runs. The same commands in a release build are about an order of magnitude
//! faster; what the user feels is measured in release (docs/benchmarks) and is bounded by the plan's targets.

use super::commands::{measure, Cmd, FULL_REPS, QUICK};
use super::project::{firm, generated, Scale, FULL, SMALL};
use super::stats::{machine_load, Stat};

/// What a command may cost: the median, and the p95 that bounds the worst of a few repeats.
#[derive(Clone, Copy, Debug)]
pub struct Limit {
    pub median_ms: f64,
    pub p95_ms: f64,
}

/// The budget of a command at both sizes the tests run.
pub struct Row {
    pub cmd: Cmd,
    /// the project of the check (about 50 sheets)
    pub small: Limit,
    /// the reference project (about 500 sheets)
    pub full: Limit,
}

const fn row(cmd: Cmd, small: (f64, f64), full: (f64, f64)) -> Row {
    Row { cmd, small: Limit { median_ms: small.0, p95_ms: small.1 }, full: Limit { median_ms: full.0, p95_ms: full.1 } }
}

/// All budgets, in milliseconds, median and p95 for the small project, then for the large one.
pub const BUDGETS: &[Row] = &[
    row(Cmd::OpenKloxy, (2500.0, 4000.0), (20000.0, 30000.0)),
    row(Cmd::OpenTwinCold, (7000.0, 12000.0), (200000.0, 300000.0)),
    row(Cmd::OpenTwinWarm, (3500.0, 5000.0), (20000.0, 30000.0)),
    row(Cmd::FirstModel, (30.0, 100.0), (100.0, 300.0)),
    row(Cmd::Place, (550.0, 1000.0), (3000.0, 8000.0)),
    row(Cmd::Kit, (2500.0, 4500.0), (10000.0, 20000.0)),
    row(Cmd::MoveRelease, (300.0, 600.0), (1500.0, 3000.0)),
    row(Cmd::Picture, (20.0, 50.0), (100.0, 300.0)),
    row(Cmd::Connect, (1500.0, 2800.0), (20000.0, 40000.0)),
    row(Cmd::Undo, (550.0, 1000.0), (12000.0, 30000.0)),
    row(Cmd::Redo, (560.0, 1000.0), (12000.0, 30000.0)),
    row(Cmd::FollowUp, (1600.0, 3000.0), (20000.0, 30000.0)),
    row(Cmd::ProjectLists, (1500.0, 2800.0), (55000.0, 80000.0)),
    row(Cmd::Potentials, (360.0, 700.0), (1500.0, 3000.0)),
    row(Cmd::ListTables, (120.0, 400.0), (1500.0, 45000.0)),
    row(Cmd::Search, (75.0, 150.0), (300.0, 600.0)),
    row(Cmd::SaveKloxy, (700.0, 1300.0), (3000.0, 5000.0)),
    row(Cmd::SaveBehind, (700.0, 1300.0), (3000.0, 5000.0)),
    row(Cmd::SaveWriteBack, (6500.0, 11000.0), (150000.0, 200000.0)),
    row(Cmd::SaveKits, (15000.0, 25000.0), (100000.0, 150000.0)),
    row(Cmd::SaveFirstWriteBack, (7500.0, 13000.0), (150000.0, 200000.0)),
    row(Cmd::PdfSheet, (200.0, 400.0), (700.0, 1500.0)),
    row(Cmd::ReplayMove, (20.0, 50.0), (100.0, 250.0)),
    row(Cmd::ReplayPress, (500.0, 900.0), (2500.0, 4000.0)),
    row(Cmd::ReplayRelease, (1500.0, 2700.0), (20000.0, 30000.0)),
    row(Cmd::ReplayCommand, (500.0, 1000.0), (8000.0, 12000.0)),
    row(Cmd::ReplaySettle, (1600.0, 5500.0), (60000.0, 80000.0)),
    row(Cmd::ReplayPicture, (55.0, 130.0), (300.0, 600.0)),
];

/// The budget of `cmd` for a project of `scale`, as the table says it for a quiet machine.
pub fn limit(cmd: Cmd, scale: Scale) -> Option<Limit> {
    BUDGETS.iter().find(|r| r.cmd == cmd).map(|r| if scale.sheets >= FULL.sheets { r.full } else { r.small })
}

/// [`limit`] for a machine that is `load` times slower than a quiet one.
fn scaled(cmd: Cmd, scale: Scale, load: f64) -> Option<Limit> {
    limit(cmd, scale).map(|l| Limit { median_ms: l.median_ms * load, p95_ms: l.p95_ms * load })
}

/// The commands that went over their budget, with what went over.
pub fn violations(scale: Scale, load: f64, results: &[(Cmd, Stat)]) -> Vec<(Cmd, String)> {
    let mut out = Vec::new();
    for (cmd, stat) in results {
        let Some(l) = scaled(*cmd, scale, load) else {
            out.push((*cmd, format!("{}: no budget", cmd.label())));
            continue;
        };
        if stat.median_ms > l.median_ms {
            out.push((*cmd, format!("{}: median {:.1} ms over the budget of {:.1} ms", cmd.label(), stat.median_ms, l.median_ms)));
        }
        if stat.p95_ms > l.p95_ms {
            out.push((*cmd, format!("{}: p95 {:.1} ms over the budget of {:.1} ms", cmd.label(), stat.p95_ms, l.p95_ms)));
        }
    }
    out
}

/// The results as a table for the output and the benchmark file.
pub fn table(scale: Scale, load: f64, results: &[(Cmd, Stat)]) -> String {
    let mut s = format!("| command | n | median ms | p95 ms | budget median / p95 ms (machine load {load:.1}x) |\n|---|---|---|---|---|\n");
    for (cmd, st) in results {
        let b = scaled(*cmd, scale, load).map_or("none".to_string(), |l| format!("{:.0} / {:.0}", l.median_ms, l.p95_ms));
        s.push_str(&format!("| {} | {} | {:.1} | {:.1} | {} |\n", cmd.label(), st.n, st.median_ms, st.p95_ms, b));
    }
    s
}

/// Measures the project of `scale`, prints the table, and fails with the commands that went over their budget in two
/// runs in a row: a shared machine can slow one run by a factor of several, a real slowdown shows twice. The budgets
/// are scaled by how busy the machine was (`machine_load`, the larger of before and after the run).
fn hold_the_budgets(scale: Scale, reps: super::commands::Reps) {
    let _firm = firm();
    let g = generated(scale);
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    let before = machine_load();
    let mut results = measure(g, reps);
    let mut load = before.max(machine_load());
    println!("\n{} sheets, {build} build\n{}", g.manifest.sheets, table(scale, load, &results));
    let mut over = violations(scale, load, &results);
    if !over.is_empty() {
        let first: Vec<Cmd> = over.iter().map(|(c, _)| *c).collect();
        println!("over the budget, measuring again:\n{}", over.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join("\n"));
        results = measure(g, reps);
        load = load.max(machine_load());
        println!("\nsecond run\n{}", table(scale, load, &results));
        over = violations(scale, load, &results);
        over.retain(|(c, _)| first.contains(c));
    }
    assert!(over.is_empty(), "over the budget in two runs:\n{}", over.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join("\n"));
}

/// The check's budget: a project of about 50 sheets. Ignored so the test pool leaves it out; `cargo xtask check` runs it
/// alone after the pool, where the machine is quiet.
#[test]
#[ignore = "budget: runs alone in cargo xtask check"]
fn budget_commands_stay_within_their_budgets_on_50_sheets() {
    hold_the_budgets(SMALL, QUICK);
}

/// The reference run: about 500 sheets, more repeats.
#[test]
#[ignore = "tief: about 500 sheets, about an hour in the debug build (the first run builds the project)"]
fn tief_commands_stay_within_their_budgets_on_500_sheets() {
    hold_the_budgets(FULL, FULL_REPS);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stat(median_ms: f64, p95_ms: f64) -> Stat {
        Stat { n: 5, median_ms, p95_ms, max_ms: p95_ms }
    }

    #[test]
    fn every_command_has_one_budget_and_the_large_project_may_take_longer() {
        for cmd in Cmd::ALL {
            let rows: Vec<&Row> = BUDGETS.iter().filter(|r| r.cmd == cmd).collect();
            assert_eq!(rows.len(), 1, "{}: one budget row", cmd.label());
            let r = rows[0];
            assert!(r.small.median_ms > 0.0 && r.small.p95_ms >= r.small.median_ms, "{}: p95 at least the median", cmd.label());
            assert!(r.full.median_ms >= r.small.median_ms && r.full.p95_ms >= r.small.p95_ms, "{}: the large project may take longer", cmd.label());
        }
        assert_eq!(BUDGETS.len(), Cmd::ALL.len());
    }

    #[test]
    fn a_command_over_its_budget_is_named_and_a_busy_machine_widens_the_budget() {
        let l = limit(Cmd::Search, SMALL).expect("a budget");
        let over_median = [(Cmd::Search, stat(l.median_ms * 1.5, l.p95_ms * 1.5))];
        let over_p95 = [(Cmd::Search, stat(l.median_ms * 0.5, l.p95_ms * 1.5))];
        let within = [(Cmd::Search, stat(l.median_ms * 0.5, l.p95_ms * 0.5))];
        assert_eq!(violations(SMALL, 1.0, &over_median).len(), 2, "median and p95 are over");
        assert_eq!(violations(SMALL, 1.0, &over_p95).len(), 1);
        assert!(violations(SMALL, 1.0, &within).is_empty());
        assert!(violations(SMALL, 2.0, &over_median).is_empty(), "twice as slow a machine allows twice the time");
    }
}
