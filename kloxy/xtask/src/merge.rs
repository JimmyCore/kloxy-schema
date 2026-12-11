//! `cargo xtask merge <branch>`: brings a committed branch into main, in the machine-wide queue.
//!
//! In the branch's worktree it merges main when main moved, runs `check` (what the branch changed, and every crate
//! using it) only when the gate does not already let the commit pass, and fast-forwards main in the main folder. The gate hook stays the one judge; it is asked in a
//! dry run first, because a refused fast-forward leaves the branch's files staged in the main folder.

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
    let mut checked: Option<String> = None;
    // main can move meanwhile (Markdown commits pass the gate directly), so merging it may repeat
    for _ in 0..4 {
        if !util::is_ancestor(&wt, "main", "HEAD") {
            println!("merging main into {branch}");
            if let Err(e) = git(&wt, &["merge", "-q", "--no-edit", "main"]) {
                let _ = git(&wt, &["merge", "--abort"]);
                return Err(format!("{e}\nmain does not merge cleanly into {branch}: merge it there by hand, then run this again"));
            }
        }
        let old = util::git_out(&main_dir, &["rev-parse", "main"])?;
        let new = util::git_out(&wt, &["rev-parse", "HEAD"])?;
        if !crate::gate::lets_main_move(&main_dir, &old, &new) {
            if checked.as_deref() == Some(new.as_str()) {
                return Err(format!("check passed, but the gate still refuses {new}: see `cargo xtask gate status` in {}", wt.display()));
            }
            check(&wt)?;
            checked = Some(new);
            continue;
        }
        // refused only when main moved since `old`, before any file is touched
        if git(&main_dir, &["merge", "-q", "--ff-only", &new]).is_ok() {
            let head = util::git_out(&main_dir, &["log", "--oneline", "-1"])?;
            println!("main is at {head}");
            crate::verify::print_status(&main_dir);
            println!("Done. Remove the worktree with: cargo xtask worktree remove {branch}");
            return Ok(());
        }
        if util::git_out(&main_dir, &["rev-parse", "main"])? == old {
            return Err("fast-forward of main failed (local changes in the main folder in the same files?)".into());
        }
    }
    Err("main kept moving; run this again".into())
}

/// The check of what the branch changed, built from the branch itself, inside the turn this process holds.
fn check(wt: &Path) -> Result<(), String> {
    println!("running check in {}", wt.display());
    util::status(Command::new("cargo").current_dir(wt.join("kloxy")).args(["xtask", "check"]).env(queue::HELD, "1"))
        .map_err(|e| format!("{e}\ncheck failed: fix it on the branch, commit, run this again"))
}

fn git(dir: &Path, args: &[&str]) -> Result<(), String> {
    util::status(Command::new("git").arg("-C").arg(dir).args(args))
}
