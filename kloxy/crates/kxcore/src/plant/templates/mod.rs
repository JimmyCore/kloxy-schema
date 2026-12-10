//! Sheet templates of the company: `<company folder>/Vorlagen/<folder>/<name>.ewd`, ordered in folders (e.g. "SPS",
//! "Leistung", "Feldgeräte"). `tpl.save` turns a sheet into a template; "new sheet" inserts a template with its devices
//! (`Workspace::page_insert` with the `.ewd` file, the devices are registered anew as when pasting).

use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use serde::Serialize;
use std::path::{Path, PathBuf};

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
    pub children: Vec<TemplateNode>,
}

/// All templates as a tree (folders first, by name). A missing folder gives an empty tree.
pub fn tree() -> Vec<TemplateNode> {
    tree_of(&templates_dir())
}

pub fn tree_of(root: &Path) -> Vec<TemplateNode> {
    fn walk(root: &Path, dir: &Path) -> Vec<TemplateNode> {
        let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
        let mut v: Vec<TemplateNode> = rd
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let rel = p.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
                if p.is_dir() {
                    let children = walk(root, &p);
                    Some(TemplateNode { name: e.file_name().to_string_lossy().into(), rel, path: p.display().to_string(), folder: true, children })
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ewd")) {
                    Some(TemplateNode { name: p.file_stem()?.to_string_lossy().into(), rel, path: p.display().to_string(), folder: false, children: Vec::new() })
                } else {
                    None
                }
            })
            .collect();
        v.sort_by(|a, b| b.folder.cmp(&a.folder).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        v
    }
    walk(root, root)
}

/// Name for a file or folder: no path characters, not empty.
fn clean(part: &str) -> Result<String, String> {
    let p = part.trim();
    if p.is_empty() || p == "." || p == ".." || p.contains(['\\', ':', '*', '?', '"', '<', '>', '|']) {
        return Err(format!("„{part}“ ist als Name nicht möglich."));
    }
    Ok(p.to_string())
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
        std::fs::create_dir_all(&dir).map_err(|e| format!("Ordner {} konnte nicht angelegt werden: {e}", dir.display()))?;
        let file = dir.join(format!("{name}.ewd"));
        if file.exists() && !get(&args, &["ersetzen"]).is_some_and(yes) {
            return Err(format!("Die Vorlage „{name}“ gibt es schon. Mit ersetzen=ja überschreiben."));
        }
        if file.exists() {
            std::fs::remove_file(&file).map_err(|e| e.to_string())?;
        }
        let p = w.doc.save_template(num, &file)?;
        Ok((num, p))
    })();
    match r {
        Ok((num, p)) => out(w, true, format!("Blatt {num} als Vorlage gespeichert: {}", p.display()), vec![]),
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
        let t = tree_of(&d);
        assert_eq!(t.len(), 2);
        assert!(t[0].folder && t[0].name == "SPS");
        assert_eq!(t[0].children[0].children[0].rel, "SPS/Saia/Karte W340.ewd");
        assert_eq!(t[1].name, "Leer");
        assert!(clean("..").is_err() && clean("a/b").is_ok() && clean("x:y").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod firm_templates_tests;
