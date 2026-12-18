//! Worktrees next to the main folder (`<parent>/ki-eplanung-wt/<name>`), one branch each.
//!
//! Data that is not in the repository (vendor/, Schema_A3, node_modules) is linked from the main folder. git on
//! Windows follows these links when it removes a worktree and deletes their content in the main folder, so `remove`
//! unlinks them first. Never use `git worktree remove` directly.

use crate::util::{self, Args};
use std::path::{Path, PathBuf};

/// Linked from the main folder into every worktree.
const LINKS: [&str; 3] = ["vendor", "kloxy/testdata/Schema_A3.ewf", "kloxy/desktop/node_modules"];
/// Where older worktrees, made before the code folder was renamed, have their links; `remove` unlinks these too.
const OLD_LINKS: [&str; 2] = ["macschema-rs/testdata/Schema_A3.ewf", "macschema-rs/desktop/node_modules"];

pub fn run(args: &mut Args) -> Result<(), String> {
    let what = args.next();
    let name = args.next().ok_or("usage: cargo xtask worktree new|remove <name> [--force]")?;
    let force = args.flag("--force");
    args.done()?;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c)) || name.starts_with(['.', '-']) {
        return Err(format!("invalid name {name}: lower-case letters, digits, . _ -"));
    }
    let main = util::main_folder()?;
    let dir = folder(&main, &name);
    match what.as_deref() {
        Some("new") => create(&main, &dir, &name),
        Some("remove") => {
            remove(&main, &dir, force)?;
            println!("Worktree removed. Branch {name} stays.");
            Ok(())
        }
        _ => Err("usage: cargo xtask worktree new|remove <name> [--force]".into()),
    }
}

pub fn folder(main: &Path, name: &str) -> PathBuf {
    let parent = main.parent().unwrap_or(main);
    parent.join(format!("{}-wt", main.file_name().unwrap_or_default().to_string_lossy())).join(name)
}

fn create(main: &Path, dir: &Path, name: &str) -> Result<(), String> {
    if dir.exists() {
        return Err(format!("exists already: {}", dir.display()));
    }
    let exists = !util::git_out(main, &["branch", "--list", name])?.is_empty();
    let d = dir.to_string_lossy().to_string();
    let args: Vec<&str> = if exists { vec!["worktree", "add", &d, name] } else { vec!["worktree", "add", "-b", name, &d] };
    util::git_out(main, &args)?;
    link_shared(main, dir)?;
    crate::gate::ensure();
    println!("\nWorktree ready: {} (branch {name})", dir.display());
    println!("Check:  cd {}/kloxy && cargo xtask check --crate <crates>", dir.display());
    println!("Done:   commit, cargo xtask merge {name}, then cargo xtask worktree remove {name}");
    Ok(())
}

/// Links the data that is not in the repository from the main folder.
pub fn link_shared(main: &Path, dir: &Path) -> Result<(), String> {
    for l in LINKS {
        let (src, dst) = (main.join(util::native(l)), dir.join(util::native(l)));
        if src.exists() && !dst.exists() {
            link(&src, &dst)?;
            println!("linked: {l}");
        }
    }
    Ok(())
}

fn registered(main: &Path, target: &Path) -> Result<bool, String> {
    let entries = util::git_out(main, &["worktree", "list", "--porcelain", "-z"])?;
    for entry in entries.split("\0\0").skip(1) {
        let mut fields = entry.split('\0');
        let Some(path) = fields.next().and_then(|s| s.strip_prefix("worktree ")) else { continue };
        if util::native(path).canonicalize().is_ok_and(|p| p == target) {
            if fields.any(|s| s == "locked" || s.starts_with("locked ")) {
                return Err(format!("worktree {} is locked", target.display()));
            }
            return Ok(true);
        }
    }
    Ok(false)
}

fn preflight(main: &Path, dir: &Path, force: bool) -> Result<PathBuf, String> {
    let target = dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?;
    if is_link(dir) || !registered(main, &target)? || !dir.join(".git").is_file() {
        return Err(format!("not a registered linked worktree: {}", dir.display()));
    }
    let cwd = std::env::current_dir().and_then(|p| p.canonicalize()).map_err(|e| e.to_string())?;
    if cwd.starts_with(&target) || std::env::current_exe().and_then(|p| p.canonicalize()).map_err(|e| e.to_string())?.starts_with(&target) {
        return Err("run worktree removal from the main checkout, outside the worktree being removed".into());
    }
    if !force && !util::git_out(dir, &["status", "--porcelain", "--untracked-files=normal"])?.is_empty() {
        return Err(format!("uncommitted changes in {}. Commit or stash them first.", dir.display()));
    }
    for l in LINKS.iter().chain(&OLD_LINKS) {
        let path = dir.join(util::native(l));
        if path.ancestors().skip(1).take_while(|p| *p != dir).any(is_link) {
            return Err(format!("linked parent of {}; aborted", path.display()));
        }
    }
    Ok(target)
}

fn removal_error(main: &Path, dir: &Path, target: &Path, error: String) -> String {
    let state = match registered(main, target) {
        Ok(false) if dir.exists() => "Git unregistered the worktree but files remain. Close open handles and inspect the remaining files.".to_owned(),
        Ok(false) => "Git unregistered the worktree.".to_owned(),
        Ok(true) => match link_shared(main, dir) {
            Ok(()) => "The worktree is still registered. Check open handles and permissions.".to_owned(),
            Err(e) => format!("The worktree is still registered. Could not restore shared links: {e}"),
        },
        Err(e) => format!("Could not confirm removal: {e}"),
    };
    format!("{error}\n{}: {state}", dir.display())
}

/// Unlinks the shared data, then lets git remove the worktree. Without `force` git refuses uncommitted changes.
pub fn remove(main: &Path, dir: &Path, force: bool) -> Result<(), String> {
    let target = preflight(main, dir, force)?;
    for l in LINKS.iter().chain(&OLD_LINKS) {
        let p = dir.join(util::native(l));
        if is_link(&p) {
            // removes the link itself, never the target
            unlink(&p).map_err(|e| removal_error(main, dir, &target, format!("cannot unlink {}: {e}; aborted", p.display())))?;
        }
        if is_link(&p) {
            return Err(removal_error(main, dir, &target, format!("link {} still there; aborted", p.display())));
        }
    }
    let d = dir.to_string_lossy().to_string();
    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.push(&d);
    util::git_out(main, &args).map_err(|e| removal_error(main, dir, &target, e))?;
    Ok(())
}

fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink() || is_junction(&m))
}

#[cfg(windows)]
fn is_junction(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    m.file_attributes() & REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_junction(_: &std::fs::Metadata) -> bool {
    false
}

#[cfg(windows)]
fn link(src: &Path, dst: &Path) -> Result<(), String> {
    // a junction needs no admin rights, unlike a symbolic link
    let out = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(dst).arg(src).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("mklink {}: {}", dst.display(), String::from_utf8_lossy(&out.stderr)))
    }
}

#[cfg(not(windows))]
fn link(src: &Path, dst: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(src, dst).map_err(|e| e.to_string())
}

/// On Windows a junction is removed like an empty folder; this never touches its target.
fn unlink(p: &Path) -> std::io::Result<()> {
    if cfg!(windows) {
        std::fs::remove_dir(p)
    } else {
        std::fs::remove_file(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn refuses_dirty_locked_and_unregistered_trees_before_unlinking() {
        let root = std::env::temp_dir().join(format!("kloxy-worktree-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root).unwrap();
        let main = root.join("main");
        fs::create_dir(&main).unwrap();
        let git = |args: &[&str]| util::git_out(&main, args).unwrap();
        git(&["init", "-q"]);
        fs::write(main.join(".gitignore"), "/vendor\n").unwrap();
        git(&["add", ".gitignore"]);
        git(&["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "--no-gpg-sign", "-qm", "fixture"]);
        let dir = root.join("linked");
        git(&["worktree", "add", "--detach", dir.to_str().unwrap()]);
        let data = main.join("vendor");
        fs::create_dir(&data).unwrap();
        fs::write(data.join("sentinel"), "keep").unwrap();
        link(&data, &dir.join("vendor")).unwrap();
        let draft = dir.join("draft");
        fs::write(&draft, "pending").unwrap();
        assert!(remove(&main, &dir, false).unwrap_err().contains("uncommitted"));
        assert!(is_link(&dir.join("vendor")));
        fs::remove_file(draft).unwrap();
        unlink(&dir.join("vendor")).unwrap();
        let message = removal_error(&main, &dir, &dir.canonicalize().unwrap(), "busy".into());
        assert!(message.contains("still registered"));
        assert!(is_link(&dir.join("vendor")));
        git(&["worktree", "lock", dir.to_str().unwrap()]);
        assert!(remove(&main, &dir, true).unwrap_err().contains("locked"));
        assert!(is_link(&dir.join("vendor")));
        git(&["worktree", "unlock", dir.to_str().unwrap()]);
        assert!(remove(&main, &main, true).is_err());
        remove(&main, &dir, false).unwrap();
        assert!(!dir.exists());
        assert_eq!(fs::read_to_string(data.join("sentinel")).unwrap(), "keep");
        fs::create_dir(&dir).unwrap();
        assert!(remove(&main, &dir, true).unwrap_err().contains("not a registered"));
        assert!(removal_error(&main, &dir, &dir.canonicalize().unwrap(), "denied".into()).contains("unregistered"));
        fs::remove_dir_all(root).unwrap();
    }
}
