//! `cargo xtask merge <branch>`: brings a committed branch into main, in the machine-wide queue.
//!
//! In the branch's worktree it merges main when main moved, runs `check --deep` only when the gate does not already
//! let the commit pass, and fast-forwards main in the main folder. The gate hook stays the one judge.

use crate::queue::{self, Turn};
use crate::util::{self, Args};
use std::path::Path;
use std::process::Command;

pub fn run(args: &mut Args) -> Result<(), String> {
    let branch = args.next().ok_or("usage: cargo xtask merge <branch>")?;
    args.done()?;
    if branch == "main" {
        return Err("merge a branch into main, not main itself".into());
    }
    let wt = util::worktree_of(&branch)?.ok_or_else(|| format!("no worktree has {branch} checked out: cargo xtask worktree new {branch}"))?;
    let main_dir = util::main_folder()?;
    if util::git_out(&main_dir, &["rev-parse", "--abbrev-ref", "HEAD"])? != "main" {
        return Err(format!("the main folder {} is not on main", main_dir.display()));
    }
    if !util::git_out(&wt, &["status", "--porcelain"])?.is_empty() {
        return Err(format!("{} has uncommitted changes: commit first", wt.display()));
    }

    let _turn = Turn::wait(&format!("merge {branch}"))?;
    let mut checked = false;
    // main can move meanwhile (Markdown commits pass the gate directly), so merging it may repeat
    for _ in 0..3 {
        if !util::is_ancestor(&wt, "main", "HEAD") {
            println!("merging main into {branch}");
            if let Err(e) = git(&wt, &["merge", "-q", "--no-edit", "main"]) {
                let _ = git(&wt, &["merge", "--abort"]);
                return Err(format!("{e}\nmain does not merge cleanly into {branch}: merge it there by hand, then run this again"));
            }
            checked = false;
        }
        let out = Command::new("git").arg("-C").arg(&main_dir).args(["merge", "-q", "--ff-only", &branch]).output().map_err(|e| format!("git: {e}"))?;
        if out.status.success() {
            let head = util::git_out(&main_dir, &["log", "--oneline", "-1"])?;
            println!("main is at {head}\nDone. Remove the worktree with: cargo xtask worktree remove {branch}");
            return Ok(());
        }
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        if err.contains("main is protected") && !checked {
            deep_check(&wt)?;
            checked = true;
        } else if util::is_ancestor(&wt, "main", "HEAD") {
            return Err(format!("fast-forward of main failed:\n{err}"));
        }
    }
    Err("main kept moving; run this again".into())
}

/// The deep check of the branch, built from the branch itself, inside the turn this process holds.
fn deep_check(wt: &Path) -> Result<(), String> {
    println!("running check --deep in {}", wt.display());
    util::status(Command::new("cargo").current_dir(wt.join("kloxy")).args(["xtask", "check", "--deep"]).env(queue::HELD, "1"))
        .map_err(|e| format!("{e}\ncheck --deep failed: fix it on the branch, commit, run this again"))
}

fn git(dir: &Path, args: &[&str]) -> Result<(), String> {
    util::status(Command::new("git").arg("-C").arg(dir).args(args))
}
