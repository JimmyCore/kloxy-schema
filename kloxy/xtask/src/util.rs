//! Small helpers shared by the tasks: arguments, paths, processes.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

/// Command line arguments after the task name.
pub struct Args(Vec<String>);

impl Args {
    pub fn new(v: Vec<String>) -> Self {
        Args(v)
    }

    /// Next positional argument.
    pub fn next(&mut self) -> Option<String> {
        let i = self.0.iter().position(|a| !a.starts_with("--"))?;
        Some(self.0.remove(i))
    }

    pub fn flag(&mut self, name: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|a| a != name);
        self.0.len() != before
    }

    pub fn value(&mut self, name: &str) -> Option<String> {
        let i = self.0.iter().position(|a| a == name)?;
        self.0.remove(i);
        (i < self.0.len()).then(|| self.0.remove(i))
    }

    /// Fails on anything not consumed, so a typo never runs a different task.
    pub fn done(&self) -> Result<(), String> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(format!("unknown arguments: {}", self.0.join(" ")))
        }
    }
}

/// `kloxy/` of the checkout this xtask was built from.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// Repository root (main folder or worktree).
pub fn repo() -> PathBuf {
    root().parent().unwrap().to_path_buf()
}

/// A command; on Windows `npm` and `npx` are batch files and need their extension.
pub fn cmd(program: &str) -> Command {
    let program = if cfg!(windows) && matches!(program, "npm" | "npx") { format!("{program}.cmd") } else { program.to_string() };
    Command::new(program)
}

/// Runs a command with inherited output and fails on a non-zero exit code.
pub fn status(cmd: &mut Command) -> Result<(), String> {
    let s = cmd.status().map_err(|e| format!("{:?}: {e}", cmd.get_program()))?;
    if s.success() {
        Ok(())
    } else {
        Err(format!("{:?} failed ({s})", cmd.get_program()))
    }
}

/// Output of a git command, trimmed.
pub fn git_out(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The `.git` folder shared by the main folder and all worktrees.
pub fn git_common_dir() -> Result<PathBuf, String> {
    let repo = repo();
    let dir = native(&git_out(&repo, &["rev-parse", "--git-common-dir"])?);
    Ok(if dir.is_absolute() { dir } else { repo.join(dir) })
}

/// A path as git prints it (`C:/a/b`) in the platform's form; `cmd` reads `/a` as an option.
pub fn native(git_path: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(git_path.replace('/', "\\"))
    } else {
        PathBuf::from(git_path)
    }
}

/// The main folder (first entry of `git worktree list`), also when called from a worktree.
pub fn main_folder() -> Result<PathBuf, String> {
    Ok(worktrees()?.into_iter().next().unwrap_or_else(repo))
}

/// Main folder and all worktrees, as git lists them.
pub fn worktrees() -> Result<Vec<PathBuf>, String> {
    let list = git_out(&repo(), &["worktree", "list", "--porcelain"])?;
    Ok(list.lines().filter_map(|l| l.strip_prefix("worktree ")).map(native).collect())
}

/// The worktree that has this branch checked out.
pub fn worktree_of(branch: &str) -> Result<Option<PathBuf>, String> {
    let list = git_out(&repo(), &["worktree", "list", "--porcelain"])?;
    Ok(branch_folder(&list, branch))
}

fn branch_folder(porcelain: &str, branch: &str) -> Option<PathBuf> {
    let want = format!("branch refs/heads/{branch}");
    porcelain
        .split(
            "

",
        )
        .find(|block| block.lines().any(|l| l.trim_end() == want))?
        .lines()
        .find_map(|l| l.strip_prefix("worktree "))
        .map(|p| native(p.trim_end()))
}

/// Whether commit `a` is an ancestor of `b` (or the same).
pub fn is_ancestor(dir: &Path, a: &str, b: &str) -> bool {
    git_out(dir, &["merge-base", "--is-ancestor", a, b]).is_ok()
}

/// Bytes in a folder, without following links.
pub fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

/// Newest modification time among the direct entries of the given folders.
pub fn newest_write(dirs: &[PathBuf]) -> Option<SystemTime> {
    dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|r| r.flatten()).filter_map(|e| e.metadata().ok()?.modified().ok()).max()
}

pub fn older_than(t: Option<SystemTime>, age: Duration) -> bool {
    t.is_none_or(|t| t.elapsed().is_ok_and(|e| e >= age))
}

pub fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

/// `YYYY-MM-DD_HHMM` in UTC, for file names.
pub fn now_label() -> String {
    let secs = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}_{:02}{:02}", rest / 3600, rest % 3600 / 60)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_folder_of_a_branch_comes_from_its_worktree_block() {
        let list = "worktree C:/repo
HEAD 1
branch refs/heads/main

worktree C:/wt/kxa
HEAD 2
branch refs/heads/kxa

worktree C:/wt/x
HEAD 3
detached
";
        assert_eq!(super::branch_folder(list, "kxa"), Some(super::native("C:/wt/kxa")));
        assert_eq!(super::branch_folder(list, "kx"), None);
    }

    #[test]
    fn now_label_has_date_and_time() {
        let l = super::now_label();
        assert_eq!(l.len(), 15, "{l}");
        assert_eq!(&l[10..11], "_");
    }
}
