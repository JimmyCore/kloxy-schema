//! Folders of the pages (`proj.folders`): folder tree for the window and the maintenance command.

use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxsdk::api::project::folders::{folders_path, Folders, PageInfo, Rule, DEFAULT_TREE};
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct FolderPage {
    pub num: i64,
    pub title: String,
    /// the page no longer exists
    pub missing: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct FolderNode {
    pub id: u64,
    pub name: String,
    /// smart folder (rule instead of pages)
    pub smart: bool,
    pub rule: Option<Rule>,
    pub rule_text: String,
    pub pages: Vec<FolderPage>,
    pub children: Vec<FolderNode>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct FolderTree {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// folders exist only in projects
    pub available: bool,
    pub roots: Vec<FolderNode>,
    /// pages that are in no ordinary folder
    pub unsorted: Vec<FolderPage>,
    /// all pages (for adding)
    pub pages: Vec<FolderPage>,
    pub missing: usize,
}

impl Document {
    /// The folder tree, matched with the pages (renumbered pages are found again by title).
    pub fn folders_tree(&self) -> FolderTree {
        let pages = self.folder_pages();
        let pairs: Vec<(i64, String)> = pages.iter().map(|p| (p.num, p.title.clone())).collect();
        let Some(file) = self.folders_file() else { return FolderTree::default() };
        let mut f = match Folders::load(&file) {
            Ok(f) => f,
            Err(e) => return FolderTree { error: Some(format!("{} nicht lesbar: {e}", file.display())), ..Default::default() },
        };
        // The open document may contain unsaved page moves.
        f.reconcile(&pairs);
        let nums: std::collections::HashSet<i64> = pairs.iter().map(|p| p.0).collect();
        fn node(f: &Folders, id: u64, pages: &[PageInfo], nums: &std::collections::HashSet<i64>) -> Option<FolderNode> {
            let fo = f.get(id)?;
            Some(FolderNode {
                id,
                name: fo.name.clone(),
                smart: fo.rule.is_some(),
                rule: fo.rule.clone(),
                rule_text: fo.rule.as_ref().map(|r| r.describe()).unwrap_or_default(),
                pages: f.pages_of(id, pages).into_iter().map(|p| FolderPage { missing: !nums.contains(&p.num), num: p.num, title: p.title }).collect(),
                children: f.children(Some(id)).iter().filter_map(|c| node(f, c.id, pages, nums)).collect(),
            })
        }
        let roots = f.children(None).iter().filter_map(|c| node(&f, c.id, &pages, &nums)).collect();
        let sorted = f.sorted_pages();
        FolderTree {
            available: true,
            error: None,
            roots,
            unsorted: pages.iter().filter(|p| !sorted.contains(&p.num)).map(|p| FolderPage { num: p.num, title: p.title.clone(), missing: false }).collect(),
            pages: pages.iter().map(|p| FolderPage { num: p.num, title: p.title.clone(), missing: false }).collect(),
            missing: f.missing(&pairs).len(),
        }
    }

    fn folder_pages(&self) -> Vec<PageInfo> {
        let nums = self.page_nums();
        nums.into_iter().filter_map(|n| self.page_props(n)).map(|p| PageInfo { num: p.num, title: p.title, anl: p.anl, ort: p.ort }).collect()
    }

    /// The file of the folder tree, beside the schematic (not in it).
    fn folders_file(&self) -> Option<std::path::PathBuf> {
        self.kloxy.as_ref().and(self.path.as_deref()).map(folders_path)
    }
}

fn rule_of(args: &[(String, String)]) -> Result<Rule, String> {
    let num = |keys: &[&str]| -> Result<Option<i64>, String> {
        match get(args, keys).map(str::trim).filter(|v| !v.is_empty()) {
            None => Ok(None),
            Some(v) => v.parse::<i64>().map(Some).map_err(|_| format!("„{v}“ ist keine Blattnummer.")),
        }
    };
    Ok(Rule {
        anl: get(args, &["anl", "anlage"]).unwrap_or("").trim().to_string(),
        ort: get(args, &["ort"]).unwrap_or("").trim().to_string(),
        from: num(&["von", "from"])?,
        to: num(&["bis", "to"])?,
        text: get(args, &["text", "wort"]).unwrap_or("").trim().to_string(),
    })
}

/// `proj.folders`: maintain the folders of the pages (see the module head). Acts only on the file next to the schematic.
pub fn folders_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let Some(file) = w.doc.folders_file() else { return out(w, false, "Ordner für Blätter gibt es nur in einem Schema, nicht im Einzelblatt.", vec![]) };
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).or_else(|| crate::base::args::bare(&args)).unwrap_or("").to_lowercase();
    let id = get(&args, &["id", "ordner"]).and_then(|v| v.trim().parse::<u64>().ok());
    let name = get(&args, &["name"]).unwrap_or("").to_string();
    let page = get(&args, &["blatt", "seite", "page"]).and_then(|v| v.trim().parse::<i64>().ok());
    let pages = w.doc.folder_pages();
    let pairs: Vec<(i64, String)> = pages.iter().map(|p| (p.num, p.title.clone())).collect();
    let title_of = |n: i64| pages.iter().find(|p| p.num == n).map(|p| p.title.clone());
    let mut f = match Folders::load(&file) {
        Ok(f) => f,
        Err(e) => return out(w, false, format!("{} nicht lesbar: {e}", file.display()), vec![]),
    };
    f.reconcile(&pairs);
    let msg: Result<String, String> = (|| -> Result<String, String> {
        let target = |keys: &[&str]| -> Result<Option<u64>, String> {
            let Some(value) = get(&args, keys) else { return Ok(None) };
            let id = value.parse::<u64>().map_err(|_| format!("„{value}“ ist keine Ordnernummer."))?;
            f.get(id).map(|_| Some(id)).ok_or_else(|| format!("Ordner {id} fehlt."))
        };
        match action.as_str() {
            "neu" => {
                let parent = target(&["eltern", "parent"])?;
                let n = f.add(&name, parent, None);
                Ok(format!("Ordner „{}“ angelegt.", f.get(n).map(|x| x.name.clone()).unwrap_or_default()))
            }
            "intelligent" => {
                let parent = target(&["eltern", "parent"])?;
                let rule = rule_of(&args)?;
                if rule.is_empty() {
                    Err("Eine Regel braucht mindestens ein Merkmal (Anlage, Ort, Nummernbereich oder Wort).".to_string())
                } else {
                    let label = rule.describe();
                    let n = f.add(if name.trim().is_empty() { &label } else { &name }, parent, Some(rule));
                    Ok(format!("Intelligenter Ordner „{}“ angelegt.", f.get(n).map(|x| x.name.clone()).unwrap_or_default()))
                }
            }
            "umbenennen" => match id {
                Some(i) if f.rename(i, &name) => Ok(format!("Ordner umbenannt in „{}“.", name.trim())),
                Some(_) => Err("Der Name ist leer, unverändert oder der Ordner fehlt.".to_string()),
                None => Err("Kein Ordner angegeben (id=…).".to_string()),
            },
            "loeschen" | "löschen" | "entfernen" => match id {
                Some(i) => match f.remove(i) {
                    0 => Err("Den Ordner gibt es nicht.".to_string()),
                    n => Ok(format!("{n} Ordner entfernt (die Blätter bleiben im Schema).")),
                },
                None => Err("Kein Ordner angegeben (id=…).".to_string()),
            },
            "verschieben" => {
                let parent = target(&["eltern", "parent"])?;
                let before = target(&["vor", "before"])?;
                match id {
                    Some(i) if f.move_folder(i, parent, before) => Ok("Ordner verschoben.".to_string()),
                    Some(_) => Err("So lässt sich der Ordner nicht verschieben (nicht in sich selbst).".to_string()),
                    None => Err("Kein Ordner angegeben (id=…).".to_string()),
                }
            }
            "blatt_dazu" => match (id, page) {
                (Some(i), Some(n)) => match title_of(n) {
                    None => Err(format!("Blatt {n} gibt es nicht.")),
                    Some(t) => {
                        if f.add_page(i, n, &t, None) {
                            Ok(format!("Blatt {n} im Ordner abgelegt."))
                        } else {
                            Err("In einen intelligenten Ordner lassen sich keine Blätter legen.".to_string())
                        }
                    }
                },
                _ => Err("Ordner und Blatt angeben (id=…;blatt=…).".to_string()),
            },
            "blatt_weg" => match (id, page) {
                (Some(i), Some(n)) if f.remove_page(i, n) => Ok(format!("Blatt {n} aus dem Ordner genommen.")),
                (Some(_), Some(_)) => Err("Das Blatt liegt nicht in diesem Ordner.".to_string()),
                _ => Err("Ordner und Blatt angeben (id=…;blatt=…).".to_string()),
            },
            "blatt_umlegen" => {
                let from = get(&args, &["von_ordner", "aus"]).and_then(|v| v.trim().parse::<u64>().ok());
                match (from, id, page) {
                    (Some(a), Some(b), Some(n)) if f.move_page(a, b, n, None) => Ok(format!("Blatt {n} umgelegt.")),
                    (Some(_), Some(_), Some(_)) => Err("Das Blatt liess sich nicht umlegen.".to_string()),
                    _ => Err("Quelle, Ziel und Blatt angeben (von_ordner=…;id=…;blatt=…).".to_string()),
                }
            }
            "regel" => match id {
                Some(i) => {
                    let rule = rule_of(&args)?;
                    if rule.is_empty() {
                        Err("Eine Regel braucht mindestens ein Merkmal.".to_string())
                    } else if f.set_rule(i, rule) {
                        Ok("Regel geändert.".to_string())
                    } else {
                        Err("Die Regel ist unverändert oder der Ordner fehlt.".to_string())
                    }
                }
                None => Err("Kein Ordner angegeben (id=…).".to_string()),
            },
            "standard" => {
                if !f.folders.is_empty() {
                    Err("Es gibt schon Ordner. Der Standardbaum wird nur in eine leere Liste gelegt.".to_string())
                } else {
                    for n in DEFAULT_TREE {
                        f.add(n, None, None);
                    }
                    Ok(format!("{} Ordner angelegt.", DEFAULT_TREE.len()))
                }
            }
            "abgleich" => {
                let n = if get(&args, &["fehlende"]).map(yes).unwrap_or(false) { f.drop_missing(&pairs) } else { 0 };
                Ok(if n > 0 { format!("{n} Einträge ohne Blatt entfernt.") } else { "Ordner stimmen mit den Blättern überein.".to_string() })
            }
            "" => Err("Keine Aktion angegeben (neu, intelligent, umbenennen, loeschen, verschieben, blatt_dazu, blatt_weg, blatt_umlegen, regel, standard, abgleich).".to_string()),
            other => Err(format!("Unbekannte Aktion „{other}“.")),
        }
    })();
    match msg {
        Ok(m) => match f.save(&file) {
            Ok(()) => out(w, true, m, vec![]),
            Err(e) => out(w, false, format!("Ordneränderung konnte nicht gespeichert werden: {}: {e}", file.display()), vec![]),
        },
        Err(e) => out(w, false, e, vec![]),
    }
}
