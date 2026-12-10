//! The merge gate: `main` only moves to a commit whose tree passed `cargo xtask check --deep`.
//!
//! A git `reference-transaction` hook guards every update of `refs/heads/main` (commit, merge, reset, update-ref),
//! in the main folder and in every worktree. Passed trees are marked in `.git/kloxy/passed/<tree>`. Changes that touch
//! only Markdown files pass without a mark, compared with the old main or with a passed parent (a merge of a docs
//! commit into a passed branch needs no new deep check). After main moved, the hook pushes it to `origin` in the background
//! (log in `.git/kloxy/push.log`); CI runs only when started by hand.

use crate::util::{self, Args};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const HOOK: &str = r#"#!/bin/sh
# Installed by `cargo xtask gate install`; source: kloxy/xtask/src/gate.rs.
# main only moves to a commit whose tree passed `cargo xtask check --deep`.
state="$1"
zero=0000000000000000000000000000000000000000
old=""; new=""
while read -r o n ref; do
  if [ "$ref" = "refs/heads/main" ]; then old="$o"; new="$n"; fi
done
[ -n "$new" ] && [ "$new" != "$zero" ] || exit 0
common=$(git rev-parse --git-common-dir)
if [ "$state" = "committed" ]; then
  if git remote get-url origin >/dev/null 2>&1; then
    mkdir -p "$common/kloxy"
    (git push -q origin main >>"$common/kloxy/push.log" 2>&1 &)
  fi
  exit 0
fi
[ "$state" = "prepared" ] || exit 0
tree=$(git rev-parse "$new^{tree}") || exit 1
[ -f "$common/kloxy/passed/$tree" ] && exit 0
# a passed parent plus Markdown only, e.g. main merged into a passed branch after a docs commit
for p in $(git rev-parse "$new^@"); do
  [ -f "$common/kloxy/passed/$(git rev-parse "$p^{tree}")" ] && [ -z "$(git diff --name-only "$p" "$new" -- . ':(exclude)*.md')" ] && exit 0
done
if [ "$old" != "$zero" ] && [ -n "$old" ]; then
  # moving main back, or only Markdown changed
  git merge-base --is-ancestor "$new" "$old" && exit 0
  [ -z "$(git diff --name-only "$old" "$new" -- . ':(exclude)*.md')" ] && exit 0
fi
echo "main is protected: commit $(git rev-parse --short "$new") has not passed 'cargo xtask check --deep'." >&2
echo "Merge main into your branch in a worktree, commit, run 'cargo xtask check --deep' there, then fast-forward main." >&2
exit 1
"#;

pub fn run(args: &mut Args) -> Result<(), String> {
    let what = args.next();
    args.done()?;
    match what.as_deref() {
        Some("install") => install(),
        Some("status") => status(),
        _ => Err("usage: cargo xtask gate install | status".into()),
    }
}

/// Writes the hook into the shared hooks folder, so it guards the main folder and all worktrees.
pub fn install() -> Result<(), String> {
    let hooks = util::git_common_dir()?.join("hooks");
    std::fs::create_dir_all(&hooks).map_err(|e| e.to_string())?;
    let path = hooks.join("reference-transaction");
    std::fs::write(&path, HOOK.replace("\r\n", "\n")).map_err(|e| format!("{}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    println!("gate installed: {}", path.display());
    Ok(())
}

fn status() -> Result<(), String> {
    let hook = util::git_common_dir()?.join("hooks").join("reference-transaction");
    let installed = std::fs::read_to_string(&hook).is_ok_and(|t| t.replace("\r\n", "\n") == HOOK);
    println!("hook: {}", if installed { "installed, current" } else { "missing or outdated: run `cargo xtask gate install`" });
    let repo = util::repo();
    let tree = util::git_out(&repo, &["rev-parse", "HEAD^{tree}"])?;
    let passed = passed_dir()?.join(&tree).exists();
    println!("HEAD: {}", if passed { "passed check --deep" } else { "not passed" });
    if installed {
        Ok(())
    } else {
        Err("gate not installed".into())
    }
}

fn passed_dir() -> Result<std::path::PathBuf, String> {
    Ok(util::git_common_dir()?.join("kloxy").join("passed"))
}

/// Marks a tree as passed. Old marks are pruned after 60 days.
pub fn record_pass(tree: &str) -> Result<(), String> {
    let dir = passed_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(tree), util::now_label()).map_err(|e| e.to_string())?;
    let old = std::time::Duration::from_secs(60 * 86_400);
    for e in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
        if util::older_than(e.metadata().ok().and_then(|m| m.modified().ok()), old) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    Ok(())
}

/// Whether the gate lets main move from `old` to `new`. Asks the hook itself in a transaction that is prepared and
/// then aborted: nothing moves and no file is checked out, unlike a refused `merge --ff-only`, which leaves the new
/// files staged in the main folder.
pub fn lets_main_move(dir: &Path, old: &str, new: &str) -> bool {
    let Ok(mut git) = Command::new("git").arg("-C").arg(dir).args(["update-ref", "--stdin"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let script = format!(
        "start
update refs/heads/main {new} {old}
prepare
abort
"
    );
    let sent = git.stdin.take().is_some_and(|mut i| i.write_all(script.as_bytes()).is_ok());
    git.wait().is_ok_and(|s| s.success()) && sent
}

/// Installs or updates the hook quietly when it is missing or outdated; called by other tasks so a fresh clone or a
/// changed hook takes effect without anyone remembering it.
pub fn ensure() {
    let Ok(dir) = util::git_common_dir() else { return };
    let path = dir.join("hooks").join("reference-transaction");
    if std::fs::read_to_string(&path).map(|t| t.replace("\r\n", "\n")).ok().as_deref() != Some(HOOK) {
        let _ = install();
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) -> bool {
        Command::new("git").arg("-C").arg(dir).args(args).output().expect("git").status.success()
    }

    fn commit(dir: &Path, file: &str, msg: &str) -> bool {
        std::fs::write(dir.join(file), msg).unwrap();
        git(dir, &["add", file]) && git(dir, &["commit", "-q", "-m", msg])
    }

    fn pass(dir: &Path) {
        let tree = crate::util::git_out(dir, &["rev-parse", "HEAD^{tree}"]).unwrap();
        let passed = dir.join(".git").join("kloxy").join("passed");
        std::fs::create_dir_all(&passed).unwrap();
        std::fs::write(passed.join(tree), "").unwrap();
    }

    #[test]
    fn hook_lets_main_move_only_to_passed_code() {
        let dir = std::env::temp_dir().join(format!("kloxy-gate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(git(&dir, &["init", "-q", "-b", "main"]));
        for (k, v) in [("user.name", "t"), ("user.email", "t@t"), ("core.autocrlf", "false")] {
            assert!(git(&dir, &["config", k, v]));
        }
        assert!(commit(&dir, "a.rs", "init"));
        std::fs::write(dir.join(".git").join("hooks").join("reference-transaction"), super::HOOK).unwrap();

        assert!(git(&dir, &["checkout", "-q", "-b", "feat"]) && commit(&dir, "a.rs", "code"));
        pass(&dir);
        assert!(git(&dir, &["checkout", "-q", "main"]));
        assert!(commit(&dir, "doc.md", "docs"), "Markdown only may go to main");
        assert!(!commit(&dir, "a.rs", "direct"), "code on main without a pass is blocked");
        assert!(git(&dir, &["checkout", "-q", "HEAD", "--", "a.rs"]));

        assert!(git(&dir, &["checkout", "-q", "feat"]) && git(&dir, &["merge", "-q", "--no-edit", "main"]));
        assert!(git(&dir, &["checkout", "-q", "main"]) && git(&dir, &["merge", "-q", "--ff-only", "feat"]), "passed parent plus Markdown");

        assert!(git(&dir, &["checkout", "-q", "feat"]) && commit(&dir, "a.rs", "code2"));
        assert!(git(&dir, &["checkout", "-q", "main"]));
        let (main, feat) = (crate::util::git_out(&dir, &["rev-parse", "main"]).unwrap(), crate::util::git_out(&dir, &["rev-parse", "feat"]).unwrap());
        assert!(!super::lets_main_move(&dir, &main, &feat), "the dry run sees the refusal");
        assert!(!git(&dir, &["merge", "-q", "--ff-only", "feat"]), "new code without a pass is blocked");
        assert!(!crate::util::git_out(&dir, &["status", "--porcelain"]).unwrap().is_empty(), "a refused fast-forward leaves the new files staged");
        assert!(git(&dir, &["checkout", "-q", "HEAD", "--", "."]));
        pass_head_of(&dir, "feat");
        assert!(super::lets_main_move(&dir, &main, &feat), "the dry run sees the pass");
        assert_eq!(crate::util::git_out(&dir, &["rev-parse", "main"]).unwrap(), main, "the dry run moves nothing");
        assert!(git(&dir, &["merge", "-q", "--ff-only", "feat"]), "passed code may go");
        assert!(git(&dir, &["reset", "-q", "--hard", "HEAD~1"]), "moving main back is allowed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn pass_head_of(dir: &Path, branch: &str) {
        let tree = crate::util::git_out(dir, &["rev-parse", &format!("{branch}^{{tree}}")]).unwrap();
        std::fs::write(dir.join(".git").join("kloxy").join("passed").join(tree), "").unwrap();
    }
}
