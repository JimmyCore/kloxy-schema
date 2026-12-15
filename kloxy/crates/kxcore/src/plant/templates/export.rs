//! Sheet templates handed over to MacSchema as template pages.

use super::convert::name_of;
use super::{load, template_files, templates_dir, EWF_EXTENSION};
use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use std::path::Path;

/// What an export did, by template name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Exported {
    pub done: Vec<String>,
    /// a page of that name was in the target folder already
    pub kept: Vec<String>,
    /// name and reason
    pub failed: Vec<(String, String)>,
    /// name and what the page does not carry over
    pub left_out: Vec<(String, Vec<String>)>,
}

/// Writes the templates below `root` as `.ewd` pages below `target`, in the same folders: all of them, or only `only`
/// (the name of one, its path below `root` without extension). A page that is there is kept unless `replace`. `form` is
/// the bytes of the form for a template without one.
pub fn export_dir(root: &Path, only: Option<&str>, target: &Path, form: Option<&[u8]>, replace: bool) -> Exported {
    let mut out = Exported::default();
    let files: Vec<_> = template_files(root).into_iter().filter(|f| only.is_none_or(|n| name_of(root, f) == n)).collect();
    if let (Some(name), true) = (only, files.is_empty()) {
        out.failed.push((name.to_string(), "Die Blattvorlage gibt es nicht.".into()));
    }
    for file in files {
        let name = name_of(root, &file);
        let page = target.join(format!("{name}.{EWF_EXTENSION}"));
        if page.exists() && !replace {
            out.kept.push(name);
            continue;
        }
        let written = load(&file).and_then(|t| {
            if let Some(dir) = page.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("Ordner {} konnte nicht angelegt werden: {e}", dir.display()))?;
            }
            kxadapter::ewf::template_to_ewd(&t, form, &page)
        });
        match written {
            Ok(report) => {
                let lost: Vec<String> = report.notes.into_iter().filter(|n| n.contains("nicht übernommen")).collect();
                if !lost.is_empty() {
                    out.left_out.push((name.clone(), lost));
                }
                out.done.push(name);
            }
            Err(e) => out.failed.push((name, e)),
        }
    }
    out
}

/// The German report of an export.
fn report(e: &Exported) -> String {
    if e.done.is_empty() && e.kept.is_empty() && e.failed.is_empty() {
        return "Keine Blattvorlagen im Firmenordner.".to_string();
    }
    let mut parts = vec![format!("{} Blattvorlage(n) exportiert", e.done.len())];
    if !e.kept.is_empty() {
        parts.push(format!("{} gab es schon im Zielordner (mit ersetzen=ja überschreiben)", e.kept.len()));
    }
    if !e.left_out.is_empty() {
        let list: Vec<String> = e.left_out.iter().map(|(n, l)| format!("{n}: {}", l.join(", "))).collect();
        parts.push(format!("Nicht übernommen ({})", list.join("; ")));
    }
    if !e.failed.is_empty() {
        let list: Vec<String> = e.failed.iter().map(|(n, e)| format!("{n}: {e}")).collect();
        parts.push(format!("{} fehlgeschlagen ({})", e.failed.len(), list.join("; ")));
    }
    parts.join(", ") + "."
}

/// `tpl.export`: `ziel=<folder>` receives the templates as MacSchema pages; `name=<template>` for one (else all of the
/// company folder, `ordner=<templates folder>` for another one), `ersetzen=ja` to overwrite pages that are there.
pub fn export_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let Some(target) = get(&args, &["ziel", "target"]).filter(|d| !d.trim().is_empty()) else {
        return out(w, false, "Zielordner fehlt (ziel=…).", vec![]);
    };
    let root = get(&args, &["ordner", "dir"]).filter(|d| !d.trim().is_empty()).map(std::path::PathBuf::from).unwrap_or_else(templates_dir);
    let only = get(&args, &["name"]).filter(|n| !n.trim().is_empty());
    let replace = get(&args, &["ersetzen"]).is_some_and(yes);
    let form = w.doc.default_form().and_then(|f| std::fs::read(f).ok());
    let e = export_dir(&root, only, Path::new(target), form.as_deref(), replace);
    out(w, e.failed.is_empty(), report(&e), vec![])
}
