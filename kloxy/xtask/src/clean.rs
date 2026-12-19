//! `cargo xtask clean`: frees disk space that agents leave behind, without disturbing anyone still working.
//!
//! - Worktrees whose branch is merged into main, with nothing uncommitted and untouched for a day, are removed
//!   (safely, see `worktree::remove`); the merged branch is deleted, the commits stay in main.
//! - Build folders (`target/debug`, with `--release` also `target/release`) of the main folder and all worktrees are
//!   deleted when idle: no build running, nothing written for `--idle` minutes, no program from them running.
//! - Leftover test profiles in the temp folder.
//!
//! `--auto` is for the session hook: runs at most every 6 hours, writes to `.git/kloxy/clean.log`.

use crate::util::{self, Args};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn run(args: &mut Args) -> Result<(), String> {
    let dry = args.flag("--dry-run");
    let release = args.flag("--release");
    let auto = args.flag("--auto");
    let idle_min: u64 = args.value("--idle").map(|v| v.parse().map_err(|_| format!("--idle {v}: minutes expected"))).transpose()?.unwrap_or(30);
    args.done()?;
    let idle = Duration::from_secs(idle_min * 60);

    let mut log = Log::default();
    if auto {
        crate::gate::ensure();
        let stamp = util::git_common_dir()?.join("kloxy").join("last-clean");
        if !util::older_than(std::fs::metadata(&stamp).and_then(|m| m.modified()).ok(), Duration::from_secs(6 * 3600)) {
            return Ok(());
        }
        std::fs::create_dir_all(stamp.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&stamp, util::now_label()).map_err(|e| e.to_string())?;
        log.file = Some(stamp.with_file_name("clean.log"));
    }

    let main = util::main_folder()?;
    let mut freed = 0;
    let mut trees = util::worktrees()?;
    let here = util::repo();

    // merged, idle worktrees
    trees.retain(|t| {
        if t == &main || same(t, &here) {
            return true;
        }
        match merged_and_idle(&main, t) {
            Some(branch) => {
                let size = util::dir_size(t);
                if dry {
                    log.line(format!("would remove worktree {} ({}, branch {branch} merged)", t.display(), util::gb(size)));
                    return true;
                }
                match crate::worktree::remove(&main, t, false) {
                    Ok(()) => {
                        freed += size;
                        let _ = util::git_out(&main, &["branch", "-d", &branch]);
                        log.line(format!("removed worktree {} ({}, branch {branch} merged)", t.display(), util::gb(size)));
                        false
                    }
                    Err(e) => {
                        log.line(format!("kept worktree {}: {e}", t.display()));
                        true
                    }
                }
            }
            None => true,
        }
    });

    // idle build folders
    let mut profiles = vec!["debug"];
    if release {
        profiles.push("release");
    }
    for target in trees.iter().flat_map(|t| CODE_DIRS.map(|d| t.join(d).join("target"))) {
        for p in &profiles {
            let dir = target.join(p);
            if !dir.exists() {
                continue;
            }
            if let Some(why) = busy(&dir, idle) {
                log.line(format!("kept     {} ({why})", dir.display()));
                continue;
            }
            let size = util::dir_size(&dir);
            if dry {
                log.line(format!("would    {} ({})", dir.display(), util::gb(size)));
                continue;
            }
            // renaming fails while a build or a program holds files in it, so nothing running is cut off
            let trash = target.join(format!("{p}.trash-{}", std::process::id()));
            if let Err(e) = std::fs::rename(&dir, &trash) {
                log.line(format!("kept     {} (in use: {e})", dir.display()));
                continue;
            }
            freed += size;
            log.line(format!("deleted  {} ({})", dir.display(), util::gb(size)));
        }
        // trash of this or an earlier, interrupted run
        for e in std::fs::read_dir(&target).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().contains(".trash-") && !dry {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }

    // Only retry deletion of test trees explicitly retired by the runner.
    let (mut n, mut temp_bytes) = (0, 0);
    for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !retired(&e.path(), &name) || !util::older_than(e.metadata().ok().and_then(|m| m.modified().ok()), idle) {
            continue;
        }
        let path = e.path();
        let size = if path.is_dir() { util::dir_size(&path) } else { e.metadata().map(|m| m.len()).unwrap_or(0) };
        if dry || if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) }.is_ok() {
            n += 1;
            temp_bytes += size;
        }
    }
    if n > 0 {
        freed += if dry { 0 } else { temp_bytes };
        log.line(format!("{} {n} test leftovers in {} ({})", if dry { "would   " } else { "deleted " }, std::env::temp_dir().display(), util::gb(temp_bytes)));
    }

    if !dry {
        log.line(format!("{}: freed {}", util::now_label(), util::gb(freed)));
    }
    Ok(())
}

/// Code folder of a worktree; the old name stays for worktrees made before the rename.
const CODE_DIRS: [&str; 2] = ["kloxy", "macschema-rs"];

fn retired(path: &Path, name: &str) -> bool {
    let Some(suffix) = name.strip_prefix("kloxy-retired-") else { return false };
    !suffix.is_empty()
        && suffix.bytes().all(|b| b.is_ascii_digit())
        && path.symlink_metadata().is_ok_and(|m| m.is_dir() && !m.is_symlink())
        && std::fs::read(path.join(".xtask-owner")).is_ok_and(|bytes| bytes == b"kloxy-check-v1")
}

/// Retire only a directory this invocation created, never a matching global prefix.
pub(crate) fn retire(path: &Path) {
    if std::fs::remove_dir_all(path).is_err() && path.is_dir() {
        let dest = path.with_file_name(format!("kloxy-retired-{}", std::process::id()));
        if std::fs::rename(path, &dest).is_ok() {
            let _ = std::fs::write(dest.join(".xtask-owner"), b"kloxy-check-v1");
        }
    }
}

/// Lines to the console, or appended to the log file in `--auto` mode.
#[derive(Default)]
struct Log {
    file: Option<PathBuf>,
}

impl Log {
    fn line(&self, s: String) {
        match &self.file {
            Some(f) => {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
                    let _ = writeln!(f, "{s}");
                }
            }
            None => println!("{s}"),
        }
    }
}

fn same(a: &Path, b: &Path) -> bool {
    a.canonicalize().ok() == b.canonicalize().ok()
}

/// Branch name when the worktree's branch is merged into main, nothing is uncommitted or untracked, and neither git
/// nor a build touched it for a day.
fn merged_and_idle(main: &Path, tree: &Path) -> Option<String> {
    let day = Duration::from_secs(86_400);
    let branch = util::git_out(tree, &["rev-parse", "--abbrev-ref", "HEAD"]).ok()?;
    if branch == "HEAD" || branch == "main" {
        return None;
    }
    let merged = std::process::Command::new("git").arg("-C").arg(main).args(["merge-base", "--is-ancestor", &branch, "main"]).status().ok()?.success();
    if !merged || !util::git_out(tree, &["status", "--porcelain"]).ok()?.is_empty() {
        return None;
    }
    let git_dir = util::native(&util::git_out(tree, &["rev-parse", "--absolute-git-dir"]).ok()?);
    let head_log = std::fs::metadata(git_dir.join("logs").join("HEAD")).and_then(|m| m.modified()).ok();
    let build = util::newest_write(&CODE_DIRS.iter().flat_map(|d| build_dirs(&tree.join(d).join("target").join("debug"))).collect::<Vec<_>>());
    (util::older_than(head_log, day) && util::older_than(build, day)).then_some(branch)
}

fn build_dirs(dir: &Path) -> Vec<PathBuf> {
    ["deps", "build", "incremental", ".fingerprint"].iter().map(|s| dir.join(s)).collect()
}

/// Why a build folder must stay; `None` when it may go.
fn busy(dir: &Path, idle: Duration) -> Option<String> {
    if cargo_locked(&dir.join(".cargo-lock")) {
        return Some("cargo is building".into());
    }
    if !util::older_than(util::newest_write(&build_dirs(dir)), idle) {
        return Some(format!("used in the last {} minutes", idle.as_secs() / 60));
    }
    None
}

#[cfg(windows)]
fn cargo_locked(lock: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    lock.exists() && std::fs::OpenOptions::new().read(true).share_mode(0).open(lock).is_err()
}

#[cfg(not(windows))]
fn cargo_locked(_: &Path) -> bool {
    false
}

#[cfg(test)]
mod cleanup_tests {
    use super::*;
    #[test]
    fn only_retired_owned_profiles_are_eligible() {
        let dir = std::env::temp_dir().join(format!("kloxy-clean-test-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        assert!(!retired(&dir, "kloxy-retired-1"));
        std::fs::write(dir.join(".xtask-owner"), b"kloxy-check-v1").unwrap();
        assert!(retired(&dir, "kloxy-retired-1"));
        for name in ["mat-debug-1.log", "sg-test", "kloxy-tests-1", "kloxy-retired-x"] {
            assert!(!retired(&dir, name));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
