//! `cargo xtask verify`: the full verification of main on this machine, apart from the daily work. The usual one is
//! the GitHub workflow `check` with the deep probes, started by the user; this is the same check locally.
//!
//!   verify            `check --deep` (all crates, deep probes, frontend, xtask) on the current main
//!   verify --if-new   the same, but only when main moved since the last local verification
//!   verify --status   the last local verification and how far main moved since
//!
//! It runs in a worktree of its own (`<parent>/ki-eplanung-wt/verify-main`, detached at main), so nobody's folder is
//! switched and its build stays apart. One line per run in `.git/kloxy/verify.log`, the whole output of the last run
//! in `.git/kloxy/verify-last.txt`.

use crate::util::{self, Args};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

const FOLDER: &str = "verify-main";

pub fn run(args: &mut Args) -> Result<(), String> {
    let status = args.flag("--status");
    let if_new = args.flag("--if-new");
    args.done()?;
    let main = util::main_folder()?;
    if status {
        print_status(&main);
        return Ok(());
    }
    let commit = util::git_out(&main, &["rev-parse", "main"])?;
    if if_new && last(&log_file()?).is_some_and(|r| r.commit == commit) {
        println!("main {} is verified already", short(&commit));
        return Ok(());
    }

    let wt = crate::worktree::folder(&main, FOLDER);
    if wt.exists() {
        util::git_out(&wt, &["checkout", "-q", "--force", "--detach", &commit])?;
    } else {
        util::git_out(&main, &["worktree", "add", "-q", "--detach", &wt.to_string_lossy(), &commit])?;
        crate::worktree::link_shared(&main, &wt)?;
    }
    println!("verifying main {} in {}", short(&commit), wt.display());

    let start = Instant::now();
    let (ok, output) = run_logged(Command::new("cargo").current_dir(wt.join("kloxy")).args(["xtask", "check", "--deep"]))?;
    let minutes = start.elapsed().as_secs() / 60;
    let summary = output.lines().rev().find(|l| l.contains("tests passed")).unwrap_or("").trim().to_string();
    let dir = util::git_common_dir()?.join("kloxy");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("verify-last.txt"), &output).map_err(|e| e.to_string())?;
    let line = format!("{}\t{}\t{}\t{minutes} min\t{summary}\n", util::now_label(), commit, if ok { "ok" } else { "FAILED" });
    std::fs::OpenOptions::new().create(true).append(true).open(log_file()?).and_then(|mut f| f.write_all(line.as_bytes())).map_err(|e| e.to_string())?;
    print_status(&main);
    if ok {
        Ok(())
    } else {
        Err(format!("verification of main {} FAILED: {}", short(&commit), dir.join("verify-last.txt").display()))
    }
}

/// One line for the user: last verification, its result, how many commits main moved since.
pub fn print_status(main: &Path) {
    let Ok(log) = log_file() else { return };
    match last(&log) {
        None => println!("verify main from time to time and before a release: GitHub, Actions, check, Run workflow (deep)"),
        Some(r) => {
            let since = util::git_out(main, &["rev-list", "--count", &format!("{}..main", r.commit)]).unwrap_or_else(|_| "?".into());
            if r.ok {
                println!("last verification: {} main {} ok, {since} commit(s) on main since", r.when, short(&r.commit));
            } else {
                println!("WARNING: last verification of main FAILED ({} main {}), {since} commit(s) since; see .git/kloxy/verify-last.txt", r.when, short(&r.commit));
            }
        }
    }
}

struct Run {
    when: String,
    commit: String,
    ok: bool,
}

fn log_file() -> Result<PathBuf, String> {
    Ok(util::git_common_dir()?.join("kloxy").join("verify.log"))
}

fn last(log: &Path) -> Option<Run> {
    parse(std::fs::read_to_string(log).ok()?.lines().rev().find(|l| !l.trim().is_empty())?)
}

fn parse(line: &str) -> Option<Run> {
    let mut f = line.split('\t');
    Some(Run { when: f.next()?.to_string(), commit: f.next()?.to_string(), ok: f.next()? == "ok" })
}

fn short(commit: &str) -> &str {
    &commit[..commit.len().min(9)]
}

/// Runs the command, shows its output and returns it as text as well.
fn run_logged(cmd: &mut Command) -> Result<(bool, String), String> {
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("cargo xtask check: {e}"))?;
    let err = child.stderr.take().map(|e| std::thread::spawn(move || copy(e, true)));
    let mut text = child.stdout.take().map(|o| copy(o, false)).unwrap_or_default();
    if let Some(Ok(e)) = err.map(|h| h.join()) {
        text.push_str(&e);
    }
    let ok = child.wait().map_err(|e| e.to_string())?.success();
    Ok((ok, text))
}

fn copy(from: impl std::io::Read, err: bool) -> String {
    let mut text = String::new();
    for line in BufReader::new(from).lines().map_while(Result::ok) {
        if err {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
        text.push_str(&line);
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_the_last_run_of_the_log() {
        let dir = std::env::temp_dir().join(format!("kloxy-verify-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("verify.log");
        std::fs::write(&log, "2026-12-10_0200\taaa\tok\t25 min\t1600 tests passed\n2026-12-11_0200\tbbb\tFAILED\t27 min\t\n\n").unwrap();
        let r = super::last(&log).expect("a run");
        assert_eq!((r.when.as_str(), r.commit.as_str(), r.ok), ("2026-12-11_0200", "bbb", false));
        assert!(super::last(&dir.join("none.log")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
