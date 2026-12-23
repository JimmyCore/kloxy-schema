//! Project tasks, run from `kloxy/` as `cargo xtask <task>`.
//!
//!   check [--crate a,b [--filter f]] [--fast] [--all] [--deep]
//!                                           formatting, Clippy, docs, tests, TypeScript; by default what changed
//!   merge <branch>                          merge main in, check if needed, fast-forward main; queued
//!   verify [--if-new] [--status]            everything incl. deep probes on main, in its own worktree
//!   worktree new <name>                     own branch and folder next to the main folder
//!   worktree remove <name> [--force]        unlink shared data first, then remove
//!   clean [--dry-run] [--release] [--idle <min>] [--auto]
//!                                           delete idle build folders and merged, idle worktrees
//!   testdata                                restore vendor/ and Schema_A3 from the public download
//!   gate install | status                   main only moves to a commit that passed `check`
//!   benchmark [--only a,b] [--limit <usd>] [--max-cost <usd>] [--repeat <n>] [--compare <report.json>]
//!                                           AI benchmark with a real model (costs money)

mod affected;
mod check;
mod clean;
mod gate;
mod layers;
mod merge;
mod package;
mod queue;
mod testdata;
mod util;
mod verify;
mod worktree;

use std::process::ExitCode;
use util::Args;

const USAGE: &str = "usage: cargo xtask <check|merge|verify|worktree|clean|testdata|gate|package|benchmark> [options]
  check [--crate a,b [--filter f]] [--fast] [--all] [--deep]
  merge <branch>
  verify [--if-new] [--status]
  worktree new <name> | worktree remove <name> [--force]
  clean [--dry-run] [--release] [--idle <minutes>] [--auto]
  testdata
  gate install | gate status
  package [--verify <directory> --id <digest>]
  benchmark [--only a,b] [--limit <usd>] [--max-cost <usd>] [--repeat <n>] [--compare <report.json>]";

fn main() -> ExitCode {
    let mut args = Args::new(std::env::args().skip(1).collect());
    let result = match args.next().as_deref() {
        Some("check") => check::run(&mut args),
        Some("merge") => merge::run(&mut args),
        Some("verify") => verify::run(&mut args),
        Some("worktree") => worktree::run(&mut args),
        Some("clean") => clean::run(&mut args),
        Some("testdata") => testdata::run(&mut args),
        Some("gate") => gate::run(&mut args),
        Some("package") => package::run(&mut args),
        Some("benchmark") => benchmark(&mut args),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::FAILURE
        }
    }
}

/// Runs the fixed AI tasks of `kxcore/examples/messlatte` on the sample project and writes the report to
/// `docs/benchmarks/`. Uses the user's AI provider, so it costs money.
fn benchmark(args: &mut Args) -> Result<(), String> {
    let only = args.value("--only");
    let limit = args.value("--limit").unwrap_or_else(|| "3".into());
    let max_cost = args.value("--max-cost").unwrap_or_else(|| "15".into());
    let repeat = args.value("--repeat").unwrap_or_else(|| "1".into());
    let compare = args.value("--compare");
    args.done()?;
    let repo = util::repo();
    let mut commit = util::git_out(&repo, &["rev-parse", "--short", "HEAD"])?;
    if !util::git_out(&repo, &["status", "--porcelain", "--untracked-files=no"])?.is_empty() {
        commit.push_str("-changed");
    }
    let label = format!("{}_{commit}", util::now_label());
    let mut cmd = util::cmd("cargo");
    cmd.current_dir(util::root()).args(["run", "-q", "-p", "kxcore", "--example", "messlatte", "--", "--label", &label, "--limit", &limit, "--max-cost", &max_cost, "--repeat", &repeat]);
    if let Some(only) = only {
        cmd.args(["--only", &only]);
    }
    if let Some(compare) = compare {
        cmd.args(["--compare", &compare]);
    }
    util::status(&mut cmd)
}
