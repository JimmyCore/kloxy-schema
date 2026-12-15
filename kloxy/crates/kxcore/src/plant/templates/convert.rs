//! The templates of the company folder as a whole: old MacSchema pages turned into kloxy templates.

use super::{has_extension, load, templates_dir, EWF_EXTENSION};
use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use std::path::{Path, PathBuf};

/// What converting a folder did, by template name (the path below the templates folder without extension).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Converted {
    pub done: Vec<String>,
    /// a kloxy template stood there already
    pub kept: Vec<String>,
    /// name and reason
    pub failed: Vec<(String, String)>,
}

/// Name of a template file for lists and messages: its path below `root` without extension.
pub(super) fn name_of(root: &Path, file: &Path) -> String {
    file.strip_prefix(root).unwrap_or(file).with_extension("").to_string_lossy().replace('\\', "/")
}

/// Turns every `.ewd` template below `root` into a `.kxt` next to it. The `.ewd` files stay. A name that has a `.kxt`
/// already is left as it is.
pub fn convert_dir(root: &Path) -> Converted {
    let mut out = Converted::default();
    let mut olds: Vec<PathBuf> = Vec::new();
    collect(root, &mut olds);
    olds.sort();
    for old in olds {
        let name = name_of(root, &old);
        let target = old.with_extension(kxkxp::template::EXTENSION);
        if target.exists() {
            out.kept.push(name);
            continue;
        }
        match load(&old).and_then(|t| t.save(&target).map_err(|e| e.to_string())) {
            Ok(()) => out.done.push(name),
            Err(e) => out.failed.push((name, e)),
        }
    }
    out
}

/// The `.ewd` files below `dir`.
fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(&p, out);
        } else if has_extension(&p, EWF_EXTENSION) {
            out.push(p);
        }
    }
}

/// The German report of a conversion.
fn report(c: &Converted) -> String {
    if c.done.is_empty() && c.kept.is_empty() && c.failed.is_empty() {
        return "Keine Blattvorlagen im Firmenordner.".into();
    }
    let mut parts = vec![format!("{} Blattvorlage(n) umgewandelt", c.done.len())];
    if !c.kept.is_empty() {
        parts.push(format!("{} schon im kloxy-Format", c.kept.len()));
    }
    if !c.failed.is_empty() {
        let list: Vec<String> = c.failed.iter().map(|(n, e)| format!("{n}: {e}")).collect();
        parts.push(format!("{} fehlgeschlagen ({})", c.failed.len(), list.join("; ")));
    }
    format!("Firmenordner: {}. Die .ewd-Dateien bleiben.", parts.join(", "))
}

/// `tpl.convert`: converts the templates of the company folder (`ordner=<templates folder>` for another one).
pub fn convert_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let root = get(&args, &["ordner", "dir"]).filter(|d| !d.trim().is_empty()).map(PathBuf::from).unwrap_or_else(templates_dir);
    let c = convert_dir(&root);
    out(w, c.failed.is_empty(), report(&c), vec![])
}
