//! `cargo xtask check`: the one way to check the code, locally and in CI.
//!
//!   --crate a,b   formatting, Clippy, layers and tests of these crates only, while working (not enough for a commit)
//!   (none)        formatting, Clippy, docs, layers, all tests, TypeScript, UI tests: before every commit
//!   --deep        also the deep probes (`tief_…`); before merging into main, records the pass for the gate
//!   --fast        formatting, Clippy, docs, layers and TypeScript, without tests
//!   --all         also the parts unchanged since main (TypeScript and UI tests, xtask)
//!
//! A full or deep check waits its turn in the machine-wide queue (`queue.rs`). On a branch it skips the frontend and the
//! xtask steps when nothing in them changed since main: main only holds code that passed them.

use crate::util::{self, Args};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub fn run(args: &mut Args) -> Result<(), String> {
    let crates: Vec<String> = args.value("--crate").map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    let deep = args.flag("--deep");
    let fast = args.flag("--fast");
    let all = args.flag("--all");
    args.done()?;

    let root = util::root();
    let repo = util::repo();
    let branch = util::git_out(&repo, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
    let _turn = if crates.is_empty() && !fast { Some(crate::queue::Turn::wait(&format!("check{} {branch}", if deep { " --deep" } else { "" }))?) } else { None };
    let parts = if all { Parts::ALL } else { Parts::of(changed_since_main(&repo, &branch).as_deref()) };
    // the gate trusts a deep run only for a committed, clean state
    let pass_tree = if deep && crates.is_empty() { clean_head_tree(&repo) } else { None };

    let mut pkgs: Vec<String> = Vec::new();
    for c in &crates {
        pkgs.extend(["-p".to_string(), c.clone()]);
    }
    let scope: Vec<String> = if pkgs.is_empty() { vec!["--workspace".into()] } else { pkgs.clone() };
    let jobs = (cpus() / 2).max(2);
    let mut steps = Steps::default();

    let fmt_scope = if pkgs.is_empty() { vec!["--all".to_string()] } else { pkgs.clone() };
    steps.run("formatting", || util::status(util::cmd("cargo").current_dir(&root).arg("fmt").args(&fmt_scope).arg("--check")));
    steps.run("clippy", || util::status(util::cmd("cargo").current_dir(&root).arg("clippy").args(&scope).args(["--all-targets", "--quiet", "--", "-D", "warnings"])));
    steps.run("docs", || util::status(util::cmd("node").current_dir(&repo).arg("kloxy/tools/docs.mjs")));
    steps.run("layers", || crate::layers::check(&root));

    if !fast {
        steps.run("test data", || missing_testdata(&repo));
        steps.run("tests", || run_tests(&root, &scope, jobs, &["-q"]));
        if deep {
            steps.run("deep probes (tief_)", || run_tests(&root, &scope, jobs, &["-q", "--ignored", "tief_"]));
        }
    }

    if crates.is_empty() {
        let desktop = root.join("desktop");
        if parts.frontend {
            if !desktop.join("node_modules").exists() {
                steps.run("npm ci", || util::status(util::cmd("npm").current_dir(&desktop).args(["ci", "--silent"])));
            }
            steps.run("typescript", || util::status(util::cmd("npx").current_dir(&desktop).args(["tsc", "--noEmit"])));
            steps.run("ui tests", || util::status(util::cmd("node").current_dir(&desktop).args(["--test", "tests/*.test.ts"])));
        }
        // the tooling itself; its own workspace, so not part of the steps above
        if parts.xtask {
            let xtask = root.join("xtask");
            steps.run("xtask", || {
                util::status(util::cmd("cargo").current_dir(&xtask).args(["fmt", "--check"]))?;
                util::status(util::cmd("cargo").current_dir(&xtask).args(["clippy", "--all-targets", "--quiet", "--", "-D", "warnings"]))?;
                util::status(util::cmd("cargo").current_dir(&xtask).args(["test", "--quiet"]))
            });
        }
        let skipped = parts.skipped();
        if !skipped.is_empty() {
            println!(
                "
unchanged since main, skipped: {} (`--all` runs them)",
                skipped.join(", ")
            );
        }
    }

    steps.print();
    if !steps.ok() {
        return Err(format!("FAILED: {}", steps.failed().join(", ")));
    }
    if !crates.is_empty() {
        println!("Crates passed ({}). Before a commit run the full check.", crates.join(","));
    } else if deep {
        match pass_tree {
            Some(tree) if clean_head_tree(&repo).as_deref() == Some(tree.as_str()) => {
                crate::gate::record_pass(&tree)?;
                println!("All passed, recorded for the gate: main may move to this commit.");
            }
            _ => println!("All passed. Not recorded for the gate: the worktree had uncommitted changes or HEAD moved."),
        }
    } else {
        println!("All passed.");
    }
    Ok(())
}

/// Parts of the check that run only when something in them changed.
#[derive(Debug, PartialEq)]
struct Parts {
    frontend: bool,
    xtask: bool,
}

impl Parts {
    const ALL: Parts = Parts { frontend: true, xtask: true };

    /// From the files changed since main; without them (on main, in CI) everything runs.
    fn of(changed: Option<&[String]>) -> Parts {
        let Some(files) = changed else { return Parts::ALL };
        Parts { frontend: files.iter().any(|f| f.starts_with("kloxy/desktop/") && !f.starts_with("kloxy/desktop/src-tauri/")), xtask: files.iter().any(|f| f.starts_with("kloxy/xtask/")) }
    }

    fn skipped(&self) -> Vec<&'static str> {
        [(!self.frontend).then_some("typescript, ui tests"), (!self.xtask).then_some("xtask")].into_iter().flatten().collect()
    }
}

/// Files changed against the last common commit with main, committed or not; none on main itself, on a detached HEAD
/// or without a local main.
fn changed_since_main(repo: &Path, branch: &str) -> Option<Vec<String>> {
    if branch.is_empty() || branch == "main" || branch == "HEAD" {
        return None;
    }
    let base = util::git_out(repo, &["merge-base", "HEAD", "main"]).ok()?;
    let mut files: Vec<String> = util::git_out(repo, &["diff", "--name-only", &base]).ok()?.lines().map(str::to_string).collect();
    files.extend(util::git_out(repo, &["ls-files", "--others", "--exclude-standard"]).ok()?.lines().map(str::to_string));
    Some(files)
}

/// Tree id of HEAD when nothing is changed or untracked.
fn clean_head_tree(repo: &Path) -> Option<String> {
    let dirty = util::git_out(repo, &["status", "--porcelain"]).ok()?;
    if !dirty.is_empty() {
        return None;
    }
    util::git_out(repo, &["rev-parse", "HEAD^{tree}"]).ok()
}

fn cpus() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get())
}

#[derive(Default)]
struct Steps(Vec<(String, bool, Duration)>);

impl Steps {
    fn run(&mut self, name: &str, f: impl FnOnce() -> Result<(), String>) {
        println!("\n=== {name}");
        let t = Instant::now();
        let ok = match f() {
            Ok(()) => true,
            Err(e) => {
                eprintln!("{e}");
                false
            }
        };
        self.0.push((name.to_string(), ok, t.elapsed()));
    }

    fn ok(&self) -> bool {
        self.0.iter().all(|s| s.1)
    }

    fn failed(&self) -> Vec<String> {
        self.0.iter().filter(|s| !s.1).map(|s| s.0.clone()).collect()
    }

    fn print(&self) {
        println!();
        for (name, ok, t) in &self.0 {
            println!("{:<24} {:<6} {:>6} s", name, if *ok { "ok" } else { "FAILED" }, t.as_secs());
        }
        println!();
    }
}

/// Test data without which tests would fail; an empty folder counts as missing.
fn missing_testdata(repo: &Path) -> Result<(), String> {
    let needed = [
        ("vendor/ewf/referenz/MacSchema_Data/Symbols.ewl", "third-party libraries"),
        ("vendor/ewf/referenz/MacSchema_Package", "EWF sample projects"),
        ("kloxy/testdata/Schema_A3.ewf/main.ewm", "test project Schema_A3"),
        ("marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf", "sample project Mehrzweckhalle Nord"),
    ];
    let missing: Vec<String> = needed
        .iter()
        .filter(|(p, _)| {
            let p = repo.join(p);
            if p.is_dir() {
                std::fs::read_dir(&p).map_or(true, |mut r| r.next().is_none())
            } else {
                !p.is_file()
            }
        })
        .map(|(p, what)| format!("missing: {p} ({what})"))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("{}\nRestore with `cargo xtask testdata` (docs/guides/test-data.md).", missing.join("\n")))
    }
}

/// One test binary or a slice of its tests.
struct Work {
    key: String,
    exe: PathBuf,
    dir: PathBuf,
    args: Vec<String>,
    estimate: f64,
}

struct Done {
    key: String,
    ok: bool,
    secs: f64,
    text: String,
    passed: u64,
    failed: u64,
}

/// Builds the test binaries and runs them in parallel, each once with all its tests and its own empty `APPDATA`.
/// Not one process per test: on Windows a process start costs 0.2–1.5 s, more than most tests. Binaries that took
/// over 30 s last time are split into up to four processes, slowest first. Times per binary: `target/check-times.json`.
fn run_tests(root: &Path, scope: &[String], jobs: usize, test_args: &[&str]) -> Result<(), String> {
    let out = util::cmd("cargo")
        .current_dir(root)
        .arg("test")
        .args(scope)
        .args(["--no-run", "--jobs", &jobs.to_string(), "--message-format=json-render-diagnostics"])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("cargo test: {e}"))?;
    if !out.status.success() {
        return Err("build of the test binaries failed".into());
    }
    let mut bins = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Ok(j) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        if j["reason"] != "compiler-artifact" || j["profile"]["test"] != true {
            continue;
        }
        let Some(exe) = j["executable"].as_str() else { continue };
        let manifest = PathBuf::from(j["manifest_path"].as_str().unwrap_or_default());
        let dir = manifest.parent().unwrap_or(root).to_path_buf();
        let key = format!("{}/{}", dir.file_name().unwrap_or_default().to_string_lossy(), j["target"]["name"].as_str().unwrap_or("?"));
        bins.push((key, PathBuf::from(exe), dir));
    }

    let times_file = root.join("target").join("check-times.json");
    let mut times: BTreeMap<String, f64> = std::fs::read_to_string(&times_file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let ignored_run = test_args.contains(&"--ignored");
    let mut work = Vec::new();
    for (key, exe, dir) in bins {
        let t = times.get(&key).copied();
        let mut parts = match t {
            Some(t) if !ignored_run => ((t / 30.0).ceil() as usize).clamp(1, 4),
            _ => 1,
        };
        let names = if parts > 1 { list_tests(&exe, &dir) } else { Vec::new() };
        if names.len() < 2 {
            parts = 1;
        }
        for s in 0..parts {
            let mut args: Vec<String> = test_args.iter().map(|a| a.to_string()).collect();
            if parts > 1 {
                args.push("--exact".into());
                args.extend(names.iter().skip(s).step_by(parts).cloned());
            }
            work.push(Work { key: key.clone(), exe: exe.clone(), dir: dir.clone(), args, estimate: t.unwrap_or(1e6) / parts as f64 });
        }
    }
    work.sort_by(|a, b| b.estimate.total_cmp(&a.estimate));

    let done = run_pool(work, (cpus() / 2).max(2))?;
    let bad: Vec<&Done> = done.iter().filter(|d| !d.ok).collect();
    for d in &bad {
        println!("\n--- FAILED in {}\n{}", d.key, d.text);
    }
    if !ignored_run {
        let mut sums: BTreeMap<String, f64> = BTreeMap::new();
        for d in &done {
            *sums.entry(d.key.clone()).or_default() += d.secs;
        }
        for (k, v) in sums {
            times.insert(k, (v * 10.0).round() / 10.0);
        }
        let _ = std::fs::write(&times_file, serde_json::to_string_pretty(&times).unwrap_or_default());
    }
    let mut slow: Vec<&Done> = done.iter().collect();
    slow.sort_by(|a, b| b.secs.total_cmp(&a.secs));
    let slowest: Vec<String> = slow.iter().take(3).map(|d| format!("{} {:.0} s", d.key, d.secs)).collect();
    let programs: std::collections::BTreeSet<&str> = done.iter().map(|d| d.key.as_str()).collect();
    println!(
        "{} processes ({} binaries), {} tests passed, {} failed; slowest: {}",
        done.len(),
        programs.len(),
        done.iter().map(|d| d.passed).sum::<u64>(),
        done.iter().map(|d| d.failed).sum::<u64>(),
        slowest.join(", ")
    );
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("{} test process(es) failed", bad.len()))
    }
}

fn list_tests(exe: &Path, dir: &Path) -> Vec<String> {
    let Ok(out) = Command::new(exe).arg("--list").current_dir(dir).stderr(Stdio::null()).output() else { return Vec::new() };
    String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.strip_suffix(": test")).map(str::to_string).collect()
}

/// Runs the work items, at most `max` at a time, each with its own empty profile.
fn run_pool(work: Vec<Work>, max: usize) -> Result<Vec<Done>, String> {
    let tmp = std::env::temp_dir().join(format!("kloxy-tests-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    let mut queue: VecDeque<Work> = work.into();
    let mut running: Vec<(Work, Child, PathBuf, Instant)> = Vec::new();
    let mut done = Vec::new();
    let mut n = 0;
    while !queue.is_empty() || !running.is_empty() {
        while running.len() < max {
            let Some(w) = queue.pop_front() else { break };
            n += 1;
            let profile = tmp.join(format!("profile-{n}"));
            // own temp folder: tests that leave files behind cannot fill the user's %TEMP%
            let temp = tmp.join(format!("temp-{n}"));
            let log = tmp.join(format!("{n}.log"));
            std::fs::create_dir_all(&profile).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
            let file = std::fs::File::create(&log).map_err(|e| e.to_string())?;
            let child = Command::new(&w.exe)
                .args(&w.args)
                .current_dir(&w.dir)
                .env("APPDATA", &profile)
                // never the user's real API keys: keychain in memory, no keys from the environment
                .env("KLOXY_KEYRING", "off")
                .env_remove("ANTHROPIC_API_KEY")
                .env_remove("OPENAI_API_KEY")
                .env("TEMP", &temp)
                .env("TMP", &temp)
                .stdout(file.try_clone().map_err(|e| e.to_string())?)
                .stderr(file)
                .spawn()
                .map_err(|e| format!("{}: {e}", w.exe.display()))?;
            running.push((w, child, log, Instant::now()));
        }
        std::thread::sleep(Duration::from_millis(200));
        let mut i = 0;
        while i < running.len() {
            if let Ok(Some(code)) = running[i].1.try_wait() {
                let (w, _, log, start) = running.remove(i);
                let text = std::fs::read_to_string(&log).unwrap_or_default();
                let (passed, failed) = summary(&text);
                done.push(Done { key: w.key, ok: code.success(), secs: start.elapsed().as_secs_f64(), text, passed, failed });
            } else {
                i += 1;
            }
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(done)
}

/// Sums the `test result: … N passed; M failed` lines of a test binary.
fn summary(text: &str) -> (u64, u64) {
    let mut sum = (0, 0);
    for line in text.lines().filter(|l| l.starts_with("test result:")) {
        let num = |word: &str| line.split(';').find(|p| p.trim_end().ends_with(word)).and_then(|p| p.split_whitespace().rev().nth(1)?.parse::<u64>().ok()).unwrap_or(0);
        sum.0 += num("passed");
        sum.1 += num("failed");
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::Parts;

    #[test]
    fn only_changed_parts_run_on_a_branch() {
        let files = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(Parts::of(None), Parts::ALL, "on main everything runs");
        assert_eq!(Parts::of(Some(&files(&["kloxy/crates/kxmodel/src/lib.rs", "kloxy/desktop/src-tauri/src/main.rs"]))), Parts { frontend: false, xtask: false });
        assert_eq!(Parts::of(Some(&files(&["kloxy/desktop/src/app.tsx"]))), Parts { frontend: true, xtask: false });
        assert_eq!(Parts::of(Some(&files(&["kloxy/xtask/src/check.rs"]))), Parts { frontend: false, xtask: true });
        assert_eq!(Parts::of(Some(&[])).skipped(), vec!["typescript, ui tests", "xtask"]);
    }

    #[test]
    fn summary_counts_passed_and_failed() {
        let text = "test result: ok. 12 passed; 0 failed; 1 ignored; 0 measured\ntest result: FAILED. 3 passed; 2 failed; 0 ignored";
        assert_eq!(super::summary(text), (15, 2));
    }
}
