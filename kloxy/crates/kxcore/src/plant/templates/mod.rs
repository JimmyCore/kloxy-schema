//! Sheet templates of the company: `<company folder>/Vorlagen/<folder>/<name>.kxt`, ordered in folders (e.g. "SPS",
//! "Leistung", "Feldgeräte"). `tpl.save` turns a sheet into a template; "new sheet" adds a sheet from a template and
//! places what it holds (`Workspace::page_from_template`, the devices are registered anew as when pasting). A template
//! made before in MacSchema (`<name>.ewd`) is read through the EWF adapter into the same shape; where both exist for a
//! name, the kloxy one is used. `tpl.convert` turns the old ones into kloxy templates, `tpl.export` writes kloxy templates as
//! MacSchema pages again.

use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxkxp::template::SheetTemplate;
use serde::Serialize;
use std::path::{Path, PathBuf};

mod convert;
mod export;
mod insert;

pub use convert::{convert_cmd, convert_dir, Converted};
pub use export::{export_cmd, export_dir, Exported};

/// Extension of the template pages MacSchema writes.
pub const EWF_EXTENSION: &str = "ewd";

/// Does the file have this extension, in any case?
fn has_extension(p: &Path, ext: &str) -> bool {
    p.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext))
}

/// Is the file a template in the kloxy format?
pub fn is_kloxy(p: &Path) -> bool {
    has_extension(p, kxkxp::template::EXTENSION)
}

/// A template file read into the kloxy shape: a `.kxt` as it is, an `.ewd` through the EWF adapter.
pub fn load(path: &Path) -> Result<SheetTemplate, String> {
    if is_kloxy(path) {
        SheetTemplate::load(path)
    } else {
        kxadapter::ewf::template_from_ewd(path)
    }
}

/// Folder of the company templates.
pub fn templates_dir() -> PathBuf {
    crate::base::settings::company_dir().join("Vorlagen")
}

/// A folder or a template in the tree.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TemplateNode {
    pub name: String,
    /// Path relative to the templates folder, with `/`
    pub rel: String,
    pub path: String,
    pub folder: bool,
    /// the template is kept in the kloxy format (an old MacSchema page otherwise)
    pub kloxy: bool,
    pub children: Vec<TemplateNode>,
}

/// All templates as a tree (folders first, by name). A missing folder gives an empty tree.
pub fn tree() -> Vec<TemplateNode> {
    tree_of(&templates_dir())
}

pub fn tree_of(root: &Path) -> Vec<TemplateNode> {
    fn walk(root: &Path, dir: &Path) -> Vec<TemplateNode> {
        let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
        let mut nodes: Vec<TemplateNode> = Vec::new();
        for e in rd.flatten() {
            let p = e.path();
            let Some(rel) = p.strip_prefix(root).ok().map(|r| r.to_string_lossy().replace('\\', "/")) else { continue };
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                nodes.push(TemplateNode { name, rel, path: p.display().to_string(), folder: true, kloxy: false, children: walk(root, &p) });
            } else if is_kloxy(&p) || has_extension(&p, EWF_EXTENSION) {
                let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().to_string()) else { continue };
                let node = TemplateNode { name: stem.clone(), rel, path: p.display().to_string(), folder: false, kloxy: is_kloxy(&p), children: Vec::new() };
                // for one name the kloxy template is the one in use
                match nodes.iter_mut().find(|n| !n.folder && n.name.eq_ignore_ascii_case(&stem)) {
                    Some(have) if !have.kloxy && node.kloxy => *have = node,
                    Some(_) => {}
                    None => nodes.push(node),
                }
            }
        }
        nodes.sort_by(|a, b| b.folder.cmp(&a.folder).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        nodes
    }
    walk(root, root)
}

/// The template files below `root`: every kloxy template, and every old one that has no kloxy one next to it.
pub fn template_files(root: &Path) -> Vec<PathBuf> {
    fn collect(nodes: &[TemplateNode], out: &mut Vec<PathBuf>) {
        for n in nodes {
            if n.folder {
                collect(&n.children, out);
            } else {
                out.push(PathBuf::from(&n.path));
            }
        }
    }
    let mut out = Vec::new();
    collect(&tree_of(root), &mut out);
    out
}

/// Name for a file or folder: no path characters, not empty.
fn clean(part: &str) -> Result<String, String> {
    let p = part.trim();
    if p.is_empty() || p == "." || p == ".." || p.contains(['\\', ':', '*', '?', '"', '<', '>', '|']) {
        return Err(format!("„{part}“ ist als Name nicht möglich."));
    }
    Ok(p.to_string())
}

impl Document {
    /// Sheet `num` as a sheet template, on either store.
    pub fn sheet_template(&mut self, num: i64) -> Result<SheetTemplate, String> {
        let missing = || format!("Blatt {num} gibt es nicht.");
        if self.session.is_some() {
            let kind = self.chosen_kind(num);
            let s = self.session.as_mut().ok_or_else(missing)?;
            if !s.page_nums().contains(&num) {
                return Err(missing());
            }
            let mut t = kxadapter::ewf::template_of(s, num)?;
            t.kind = kind.map(kxkxp::map::sheet_kind_rec);
            return Ok(t);
        }
        let k = self.kloxy.as_mut().ok_or("Kein Schema geöffnet.")?;
        let sheet = kxmodel::edit::Book::open_sheet(k, num).ok_or_else(missing)?;
        SheetTemplate::capture(k, sheet).ok_or_else(missing)
    }
}

/// `tpl.save`: saves a sheet as a template in the company folder: `blatt=12;ordner=SPS/Saia;name=Karte W340` (`ersetzen=ja`
/// replaces an existing template). Does not change the schematic.
pub fn save(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let r = (|| {
        let num = match get(&args, &["blatt", "page"]).and_then(|v| v.trim().parse::<i64>().ok()) {
            Some(n) => n,
            None => w.view.page(),
        };
        let name = clean(get(&args, &["name"]).ok_or("Name angeben.")?)?;
        let mut dir = templates_dir();
        for part in get(&args, &["ordner", "folder"]).unwrap_or("").split(['/', '\\']).filter(|p| !p.trim().is_empty()) {
            dir.push(clean(part)?);
        }
        let file = dir.join(format!("{name}.{}", kxkxp::template::EXTENSION));
        let old = dir.join(format!("{name}.{EWF_EXTENSION}"));
        if (file.exists() || old.exists()) && !get(&args, &["ersetzen"]).is_some_and(yes) {
            return Err(format!("Die Blattvorlage „{name}“ gibt es schon. Mit ersetzen=ja überschreiben."));
        }
        let template = w.doc.sheet_template(num)?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("Ordner {} konnte nicht angelegt werden: {e}", dir.display()))?;
        template.save(&file).map_err(|e| format!("Blattvorlage konnte nicht gesichert werden: {e}"))?;
        Ok((num, file))
    })();
    match r {
        Ok((num, p)) => out(w, true, format!("Blatt {num} als Blattvorlage gespeichert: {}", p.display()), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_lists_folders_first_and_only_templates() {
        let d = std::env::temp_dir().join(format!("kxcore-tpl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("SPS/Saia")).unwrap();
        std::fs::write(d.join("SPS/Saia/Karte W340.ewd"), b"x").unwrap();
        std::fs::write(d.join("Leer.ewd"), b"x").unwrap();
        std::fs::write(d.join("notiz.txt"), b"x").unwrap();
        // one name in both formats: the kloxy template is the one listed
        std::fs::write(d.join("Doppelt.ewd"), b"x").unwrap();
        std::fs::write(d.join("Doppelt.kxt"), b"x").unwrap();
        let t = tree_of(&d);
        assert_eq!(t.len(), 3);
        assert!(t[0].folder && t[0].name == "SPS");
        assert_eq!(t[0].children[0].children[0].rel, "SPS/Saia/Karte W340.ewd");
        assert_eq!(t[1].name, "Doppelt");
        assert!(t[1].kloxy && t[1].rel == "Doppelt.kxt");
        assert_eq!(t[2].name, "Leer");
        assert!(!t[2].kloxy);
        let files: Vec<String> = template_files(&d).iter().map(|f| f.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(files, ["Karte W340.ewd", "Doppelt.kxt", "Leer.ewd"]);
        assert!(clean("..").is_err() && clean("a/b").is_ok() && clean("x:y").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod firm_templates_tests;
