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
    if !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c)) || name.starts_with(['.', '-']) {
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

/// Unlinks the shared data, then lets git remove the worktree. Without `force` git refuses uncommitted changes.
pub fn remove(main: &Path, dir: &Path, force: bool) -> Result<(), String> {
    if !dir.exists() {
        return Err(format!("no worktree {}", dir.display()));
    }
    for l in LINKS.iter().chain(&OLD_LINKS) {
        let p = dir.join(util::native(l));
        if is_link(&p) {
            // removes the link itself, never the target
            unlink(&p).map_err(|e| format!("cannot unlink {}: {e}; aborted", p.display()))?;
        }
        if is_link(&p) {
            return Err(format!("link {} still there; aborted", p.display()));
        }
    }
    let d = dir.to_string_lossy().to_string();
    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.push(&d);
    util::git_out(main, &args).map_err(|e| format!("{e}\nNot removed. Commit first, or pass --force (uncommitted changes are lost)."))?;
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
