//! Folders of the drafter: an own tree over the pages, independent of their order.
//!
//! Stored in `<Name>.schemagpt/ordner.json` next to the schematic, never in the `.ewf`. A page may lie in
//! several folders (collections). An entry remembers number **and** title of the page:
//! when a page is renumbered (in kloxy.ai, by undo or in EWF),
//! [`Folders::reconcile`] finds it again by its title. Smart folders store no pages
//! but a rule ([`Rule`]) and show what matches now.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Ein Blatt in einem Ordner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageRef {
    pub num: i64,
    /// title at the last reconciliation: finds the page again after renumbering
    #[serde(default)]
    pub title: String,
}

/// Rule of a smart folder. Empty fields do not count; all set ones must match.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    /// Anlage ohne `=`, z.B. `L01` (Gross/Klein egal)
    pub anl: String,
    /// Ort ohne `+`
    pub ort: String,
    /// Nummernbereich, z.B. 100 … 199
    pub from: Option<i64>,
    pub to: Option<i64>,
    /// word in the title
    pub text: String,
}

/// What a rule must know about a page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageInfo {
    pub num: i64,
    pub title: String,
    pub anl: String,
    pub ort: String,
}

impl Rule {
    pub fn is_empty(&self) -> bool {
        self.anl.trim().is_empty() && self.ort.trim().is_empty() && self.from.is_none() && self.to.is_none() && self.text.trim().is_empty()
    }

    pub fn matches(&self, p: &PageInfo) -> bool {
        let norm = |s: &str, pre: char| s.trim().trim_start_matches(pre).trim().to_lowercase();
        if !self.anl.trim().is_empty() && norm(&p.anl, '=') != norm(&self.anl, '=') {
            return false;
        }
        if !self.ort.trim().is_empty() && norm(&p.ort, '+') != norm(&self.ort, '+') {
            return false;
        }
        if self.from.map(|f| p.num < f).unwrap_or(false) || self.to.map(|t| p.num > t).unwrap_or(false) {
            return false;
        }
        let t = self.text.trim().to_lowercase();
        t.is_empty() || p.title.to_lowercase().contains(&t)
    }

    /// Short description for the list, e.g. `=L01 · 100–199 · „Pumpe“`.
    pub fn describe(&self) -> String {
        let mut v = Vec::new();
        if !self.anl.trim().is_empty() {
            v.push(format!("={}", self.anl.trim().trim_start_matches('=')));
        }
        if !self.ort.trim().is_empty() {
            v.push(format!("+{}", self.ort.trim().trim_start_matches('+')));
        }
        match (self.from, self.to) {
            (Some(a), Some(b)) => v.push(format!("{a}–{b}")),
            (Some(a), None) => v.push(format!("ab {a}")),
            (None, Some(b)) => v.push(format!("bis {b}")),
            _ => {}
        }
        if !self.text.trim().is_empty() {
            v.push(format!("„{}“", self.text.trim()));
        }
        if v.is_empty() {
            "alle Blätter".into()
        } else {
            v.join(", ")
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub id: u64,
    pub name: String,
    /// parent folder, `None` = top level
    #[serde(default)]
    pub parent: Option<u64>,
    #[serde(default)]
    pub pages: Vec<PageRef>,
    /// set = smart folder (shows the matching pages, `pages` stays empty)
    #[serde(default)]
    pub rule: Option<Rule>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Folders {
    #[serde(default)]
    pub folders: Vec<Folder>,
    #[serde(default)]
    pub next_id: u64,
}

/// Proposal for an empty folder list (until the company standard brings its own templates).
pub const DEFAULT_TREE: [&str; 5] = ["01 Leistung", "02 Steuerung", "03 SPS", "04 Feld", "05 Listen"];

/// `<folder>/<Name>.schemagpt/ordner.json` next to the schematic.
pub fn folders_path(schema: &Path) -> PathBuf {
    let name = schema.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Schema".into());
    let stem = name.trim_end_matches(".ewf").trim_end_matches(".ewd").to_string();
    schema.parent().unwrap_or(Path::new(".")).join(format!("{stem}.schemagpt")).join("ordner.json")
}

impl Folders {
    pub fn load(path: &Path) -> Folders {
        let mut f: Folders = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        f.repair();
        f
    }

    /// Writes the file; without folders it is removed (nothing is left behind).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if self.folders.is_empty() {
            if path.exists() {
                std::fs::remove_file(path)?;
            }
            return Ok(());
        }
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path)
    }

    /// Files edited by hand: ids unique, parents present and without a cycle.
    fn repair(&mut self) {
        let mut seen = HashSet::new();
        for f in self.folders.iter_mut() {
            if !seen.insert(f.id) {
                f.id = 0;
            }
        }
        let mut next = self.folders.iter().map(|f| f.id).max().unwrap_or(0).max(self.next_id.saturating_sub(1)) + 1;
        for f in self.folders.iter_mut().filter(|f| f.id == 0) {
            f.id = next;
            next += 1;
        }
        self.next_id = next;
        let ids: HashSet<u64> = self.folders.iter().map(|f| f.id).collect();
        for i in 0..self.folders.len() {
            let id = self.folders[i].id;
            let bad = match self.folders[i].parent {
                Some(p) => !ids.contains(&p) || self.is_inside(p, id),
                None => false,
            };
            if bad {
                self.folders[i].parent = None;
            }
        }
    }

    pub fn get(&self, id: u64) -> Option<&Folder> {
        self.folders.iter().find(|f| f.id == id)
    }

    fn get_mut(&mut self, id: u64) -> Option<&mut Folder> {
        self.folders.iter_mut().find(|f| f.id == id)
    }

    /// Unterordner von `parent` in gespeicherter Reihenfolge.
    pub fn children(&self, parent: Option<u64>) -> Vec<&Folder> {
        self.folders.iter().filter(|f| f.parent == parent).collect()
    }

    /// Does `id` lie in `ancestor` (or is it the same)?
    pub fn is_inside(&self, id: u64, ancestor: u64) -> bool {
        let mut cur = Some(id);
        let mut steps = 0;
        while let Some(c) = cur {
            if c == ancestor {
                return true;
            }
            cur = self.get(c).and_then(|f| f.parent);
            steps += 1;
            if steps > self.folders.len() + 1 {
                return false;
            }
        }
        false
    }

    /// New folder (under `parent`), returns its id. The same name on the same level
    /// gets a number appended.
    pub fn add(&mut self, name: &str, parent: Option<u64>, rule: Option<Rule>) -> u64 {
        let parent = parent.filter(|p| self.get(*p).is_some());
        let base = if name.trim().is_empty() { "Neuer Ordner".to_string() } else { name.trim().to_string() };
        let taken: HashSet<String> = self.children(parent).iter().map(|f| f.name.to_lowercase()).collect();
        let mut name = base.clone();
        let mut k = 2;
        while taken.contains(&name.to_lowercase()) {
            name = format!("{base} {k}");
            k += 1;
        }
        self.next_id = self.next_id.max(self.folders.iter().map(|f| f.id).max().unwrap_or(0) + 1);
        let id = self.next_id;
        self.next_id += 1;
        self.folders.push(Folder { id, name, parent, pages: Vec::new(), rule });
        id
    }

    pub fn rename(&mut self, id: u64, name: &str) -> bool {
        let name = name.trim();
        match self.get_mut(id) {
            Some(f) if !name.is_empty() && f.name != name => {
                f.name = name.to_string();
                true
            }
            _ => false,
        }
    }

    pub fn set_rule(&mut self, id: u64, rule: Rule) -> bool {
        match self.get_mut(id) {
            Some(f) if f.rule.as_ref() != Some(&rule) => {
                f.rule = Some(rule);
                f.pages.clear();
                true
            }
            _ => false,
        }
    }

    /// Removes the folder with all subfolders. The pages stay in the schematic.
    /// Returns the number of removed folders.
    pub fn remove(&mut self, id: u64) -> usize {
        let gone: HashSet<u64> = self.folders.iter().filter(|f| self.is_inside(f.id, id)).map(|f| f.id).collect();
        self.folders.retain(|f| !gone.contains(&f.id));
        gone.len()
    }

    /// Hangs the folder under `parent` (None = top level), before `before` if given.
    /// Refused if it would then lie inside itself.
    pub fn move_folder(&mut self, id: u64, parent: Option<u64>, before: Option<u64>) -> bool {
        if self.get(id).is_none() || parent.map(|p| self.get(p).is_none() || self.is_inside(p, id)).unwrap_or(false) {
            return false;
        }
        let pos = self.folders.iter().position(|f| f.id == id).expect("checked");
        let mut f = self.folders.remove(pos);
        f.parent = parent;
        let at = before.filter(|b| *b != id).and_then(|b| self.folders.iter().position(|x| x.id == b)).unwrap_or(self.folders.len());
        self.folders.insert(at, f);
        true
    }

    /// Puts a page into a folder (at the end or before `before`). If it is already there it is
    /// only moved. Smart folders take nothing.
    pub fn add_page(&mut self, id: u64, num: i64, title: &str, before: Option<i64>) -> bool {
        let Some(f) = self.get_mut(id) else { return false };
        if f.rule.is_some() {
            return false;
        }
        let entry = match f.pages.iter().position(|p| p.num == num) {
            Some(i) => f.pages.remove(i),
            None => PageRef { num, title: title.to_string() },
        };
        let at = before.filter(|b| *b != num).and_then(|b| f.pages.iter().position(|p| p.num == b)).unwrap_or(f.pages.len());
        f.pages.insert(at, entry);
        true
    }

    pub fn remove_page(&mut self, id: u64, num: i64) -> bool {
        let Some(f) = self.get_mut(id) else { return false };
        let n = f.pages.len();
        f.pages.retain(|p| p.num != num);
        f.pages.len() != n
    }

    /// Moves a page from one folder to another.
    pub fn move_page(&mut self, from: u64, to: u64, num: i64, before: Option<i64>) -> bool {
        if from == to {
            return self.add_page(to, num, "", before);
        }
        let title = self.get(from).and_then(|f| f.pages.iter().find(|p| p.num == num)).map(|p| p.title.clone()).unwrap_or_default();
        if !self.add_page(to, num, &title, before) {
            return false;
        }
        self.remove_page(from, num);
        true
    }

    /// Numbers of the pages that lie in at least one ordinary folder.
    pub fn sorted_pages(&self) -> HashSet<i64> {
        self.folders.iter().filter(|f| f.rule.is_none()).flat_map(|f| f.pages.iter().map(|p| p.num)).collect()
    }

    /// Pages of a folder in display order: ordinary folders as placed,
    /// smart ones by page number.
    pub fn pages_of(&self, id: u64, pages: &[PageInfo]) -> Vec<PageRef> {
        let Some(f) = self.get(id) else { return Vec::new() };
        match &f.rule {
            Some(r) => pages.iter().filter(|p| r.matches(p)).map(|p| PageRef { num: p.num, title: p.title.clone() }).collect(),
            None => f.pages.clone(),
        }
    }

    /// Reconciles the entries with the pages of the schematic:
    /// 1. Number and title match → nothing to do.
    /// 2. The title occurs exactly once → the page was renumbered, the number follows.
    /// 3. The number still exists → the page was renamed, the title follows.
    /// 4. Otherwise the entry stays (counts as missing, see [`Folders::missing`]).
    ///
    /// Duplicate entries in the same folder are dropped. Returns whether something changed.
    pub fn reconcile(&mut self, pages: &[(i64, String)]) -> bool {
        let by_num: BTreeMap<i64, &str> = pages.iter().map(|(n, t)| (*n, t.as_str())).collect();
        let mut by_title: BTreeMap<&str, Vec<i64>> = BTreeMap::new();
        for (n, t) in pages {
            if !t.trim().is_empty() {
                by_title.entry(t.as_str()).or_default().push(*n);
            }
        }
        let mut changed = false;
        for f in self.folders.iter_mut().filter(|f| f.rule.is_none()) {
            for e in f.pages.iter_mut() {
                if by_num.get(&e.num) == Some(&e.title.as_str()) {
                    continue;
                }
                let moved = by_title.get(e.title.as_str()).filter(|v| v.len() == 1).map(|v| v[0]);
                if let Some(n) = moved {
                    e.num = n;
                    changed = true;
                } else if let Some(t) = by_num.get(&e.num) {
                    e.title = t.to_string();
                    changed = true;
                }
            }
            let mut seen = HashSet::new();
            let n = f.pages.len();
            f.pages.retain(|p| seen.insert(p.num));
            changed |= f.pages.len() != n;
        }
        changed
    }

    /// Entries whose page no longer exists: (folder, entry).
    pub fn missing(&self, pages: &[(i64, String)]) -> Vec<(u64, PageRef)> {
        let nums: HashSet<i64> = pages.iter().map(|p| p.0).collect();
        self.folders.iter().filter(|f| f.rule.is_none()).flat_map(|f| f.pages.iter().filter(|p| !nums.contains(&p.num)).map(move |p| (f.id, p.clone()))).collect()
    }

    /// Removes all missing entries. Returns their number.
    pub fn drop_missing(&mut self, pages: &[(i64, String)]) -> usize {
        let nums: HashSet<i64> = pages.iter().map(|p| p.0).collect();
        let mut n = 0;
        for f in self.folders.iter_mut() {
            let before = f.pages.len();
            f.pages.retain(|p| nums.contains(&p.num));
            n += before - f.pages.len();
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages(v: &[(i64, &str)]) -> Vec<(i64, String)> {
        v.iter().map(|(n, t)| (*n, t.to_string())).collect()
    }

    #[test]
    fn add_rename_nest_and_remove() {
        let mut f = Folders::default();
        let a = f.add("Steuerung", None, None);
        let b = f.add("Steuerung", None, None);
        assert_eq!(f.get(b).unwrap().name, "Steuerung 2");
        let c = f.add("Pumpen", Some(a), None);
        assert!(!f.move_folder(a, Some(c), None), "Ordner darf nicht in sich selbst liegen");
        assert!(f.move_folder(b, Some(a), None));
        assert!(f.rename(c, "Pumpen L01"));
        assert_eq!(f.children(Some(a)).len(), 2);
        assert_eq!(f.remove(a), 3);
        assert!(f.folders.is_empty());
        // Ids werden nach dem Löschen nicht wieder vergeben
        assert!(f.add("Neu", None, None) > c);
    }

    #[test]
    fn pages_in_several_folders_and_order() {
        let mut f = Folders::default();
        let a = f.add("A", None, None);
        let b = f.add("B", None, None);
        f.add_page(a, 10, "Einspeisung", None);
        f.add_page(a, 12, "Steuerung", None);
        f.add_page(a, 11, "Hauptstrom", Some(12));
        assert_eq!(f.get(a).unwrap().pages.iter().map(|p| p.num).collect::<Vec<_>>(), vec![10, 11, 12]);
        f.add_page(b, 12, "Steuerung", None);
        assert_eq!(f.sorted_pages().len(), 3);
        assert!(f.move_page(a, b, 10, Some(12)));
        assert_eq!(f.get(b).unwrap().pages.iter().map(|p| p.num).collect::<Vec<_>>(), vec![10, 12]);
        assert!(f.remove_page(a, 11));
        assert_eq!(f.get(a).unwrap().pages.len(), 1);
    }

    #[test]
    fn reconcile_follows_renumber_and_rename() {
        let mut f = Folders::default();
        let a = f.add("A", None, None);
        f.add_page(a, 12, "Querschlepper Steuerung", None);
        f.add_page(a, 13, "Lampen", None);
        f.add_page(a, 20, "Klemmenplan", None);
        // 12 → 14 umnummeriert, 13 umbenannt, 20 gelöscht
        let now = pages(&[(13, "Betriebs- und Störungslampen"), (14, "Querschlepper Steuerung"), (21, "Kabelliste")]);
        assert!(f.reconcile(&now));
        let got: Vec<(i64, String)> = f.get(a).unwrap().pages.iter().map(|p| (p.num, p.title.clone())).collect();
        assert_eq!(got, vec![(14, "Querschlepper Steuerung".into()), (13, "Betriebs- und Störungslampen".into()), (20, "Klemmenplan".into())]);
        assert_eq!(f.missing(&now).len(), 1);
        assert!(!f.reconcile(&now), "zweiter Lauf ändert nichts");
        assert_eq!(f.drop_missing(&now), 1);
    }

    #[test]
    fn reconcile_ambiguous_title_keeps_number() {
        let mut f = Folders::default();
        let a = f.add("A", None, None);
        f.add_page(a, 5, "Steuerung", None);
        // zwei Blätter heissen gleich, Nummer 5 gibt es noch mit neuem Titel
        let now = pages(&[(5, "Steuerung Pumpe"), (6, "Steuerung"), (7, "Steuerung")]);
        f.reconcile(&now);
        assert_eq!(f.get(a).unwrap().pages[0], PageRef { num: 5, title: "Steuerung Pumpe".into() });
    }

    #[test]
    fn reconcile_swap_drops_duplicates() {
        let mut f = Folders::default();
        let a = f.add("A", None, None);
        f.add_page(a, 1, "X", None);
        f.add_page(a, 2, "Y", None);
        // beide zeigen jetzt auf dasselbe Blatt (Y gelöscht, X auf 2)
        f.reconcile(&pages(&[(2, "X")]));
        assert_eq!(f.get(a).unwrap().pages.len(), 1);
    }

    #[test]
    fn smart_folder_rules() {
        let info = |num, title: &str, anl: &str, ort: &str| PageInfo { num, title: title.into(), anl: anl.into(), ort: ort.into() };
        let all = vec![info(100, "Pumpe Heizung", "L01", "ZS1"), info(150, "Ventilator", "=l01", ""), info(210, "Pumpe Kälte", "L02", "")];
        let mut f = Folders::default();
        let r = Rule { anl: "=L01".into(), ..Default::default() };
        let s = f.add("L01", None, Some(r.clone()));
        assert_eq!(f.pages_of(s, &all).iter().map(|p| p.num).collect::<Vec<_>>(), vec![100, 150]);
        assert!(!f.add_page(s, 210, "", None), "intelligenter Ordner nimmt keine Blätter auf");
        f.set_rule(s, Rule { text: "pumpe".into(), from: Some(200), ..Default::default() });
        assert_eq!(f.pages_of(s, &all).iter().map(|p| p.num).collect::<Vec<_>>(), vec![210]);
        assert_eq!(f.get(s).unwrap().rule.as_ref().unwrap().describe(), "ab 200, „pumpe“");
        assert!(Rule::default().is_empty());
        assert_eq!(r.describe(), "=L01");
    }

    #[test]
    fn save_load_roundtrip_and_cleanup() {
        let dir = std::env::temp_dir().join(format!("sg-folders-{}", std::process::id()));
        let path = folders_path(&dir.join("Projekt.ewf"));
        assert!(path.ends_with("Projekt.schemagpt/ordner.json"));
        let mut f = Folders::default();
        let a = f.add("A", None, None);
        f.add_page(a, 3, "Drei", None);
        f.add("Filter", Some(a), Some(Rule { anl: "L01".into(), ..Default::default() }));
        f.save(&path).unwrap();
        assert_eq!(Folders::load(&path), f);
        Folders::default().save(&path).unwrap();
        assert!(!path.exists(), "leere Liste hinterlässt keine Datei");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repair_hand_edited_file() {
        let json = r#"{"folders":[{"id":1,"name":"A","parent":2},{"id":2,"name":"B","parent":1},{"id":2,"name":"C"}]}"#;
        let dir = std::env::temp_dir().join(format!("sg-folders-r-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("ordner.json");
        std::fs::write(&p, json).unwrap();
        let f = Folders::load(&p);
        let ids: HashSet<u64> = f.folders.iter().map(|x| x.id).collect();
        assert_eq!(ids.len(), 3, "Ids eindeutig");
        assert!(f.folders.iter().all(|x| x.parent.map(|p| !f.is_inside(p, x.id)).unwrap_or(true)), "kein Kreis");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
