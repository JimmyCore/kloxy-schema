//! Which list sheets a project has and whether their rows suffice.

use super::kinds::{kind_of, list_kinds};
use kxewf::session::Session;
use kxmodel::ListOf;
use kxsdk::project::sidecar::KProject;
use serde::Serialize;

/// A list object on a sheet.
#[derive(Serialize, Clone, Debug)]
pub struct ListObj {
    /// id of the object on the sheet
    pub obj: kxmodel::ElementId,
    /// kind of the list as in `list_kinds` (`klemmen` …), empty for an unknown one
    pub kind: String,
    /// first entry of the family this list shows
    pub first: usize,
    /// number of rows (fixed, as printed)
    pub rows: usize,
    /// of them with content
    pub filled: usize,
}

/// A list sheet.
#[derive(Serialize, Clone, Debug)]
pub struct ListSheet {
    pub page: i64,
    pub title: String,
    /// id of the kind (`list_kinds`), „unbekannt“ for foreign lists
    pub kind: String,
    pub kind_title: String,
    pub how: &'static str,
    pub lists: Vec<ListObj>,
}

/// How many entries a family needs and how many rows the sheets offer.
#[derive(Serialize, Clone, Debug)]
pub struct FamilyStat {
    pub kind: String,
    pub title: String,
    pub needed: usize,
    pub capacity: usize,
    /// everything fits
    pub fits: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct ListOverview {
    pub sheets: Vec<ListSheet>,
    pub stats: Vec<FamilyStat>,
}

/// How many entries a family has in the project (same rules as `refresh_lists`).
fn entries_needed(s: &Session, family: &str) -> Option<usize> {
    let p = s.project()?;
    Some(match family {
        "Pge" => p.pages.len(),
        "Stk" => p.main.section("TYPES").map(|t| t.records().filter(|r| r.get_str("cnt").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0) > 0).count()).unwrap_or(0),
        "Kle" => p.main.section("KLEMMEN").map(|t| t.records().count()).unwrap_or(0),
        "Kab" => {
            // one row per cable, drawn or not, and per drawn cable symbol without a tag
            let devs = s.devices();
            let untagged = devs.placements().iter().filter(|x| x.class == kxmodel::Class::Cable && x.role == kxmodel::Role::Main && x.cable.is_none()).count();
            devs.cables().len() + untagged
        }
        _ => return None,
    })
}

/// What the overview reads from a project, on either store.
pub struct OverviewSource<'a> {
    /// every sheet with its number, title and model
    pub sheets: Vec<(i64, String, std::sync::Arc<kxmodel::Sheet>)>,
    /// the sheets a list was written on, by the key of the list
    pub tables: &'a std::collections::BTreeMap<String, Vec<i64>>,
    /// how many entries a family has in the project; `None` when the store does not know
    pub needed: &'a dyn Fn(&str) -> Option<usize>,
}

pub fn overview(s: &Session, plant: Option<&KProject>) -> ListOverview {
    let sheets = s.page_list().into_iter().filter_map(|(num, title)| Some((num, title, s.model(num)?))).collect();
    let none = std::collections::BTreeMap::new();
    let tables = plant.map(|kp| &kp.table_pages).unwrap_or(&none);
    overview_of(&OverviewSource { sheets, tables, needed: &|family| entries_needed(s, family) })
}

/// The list sheets of a project (list objects, cabinet views and sheets a list was written on) and whether the rows of
/// each family suffice.
pub fn overview_of(src: &OverviewSource) -> ListOverview {
    let kinds = list_kinds();
    let mut sheets: Vec<ListSheet> = Vec::new();
    for (num, title, m) in &src.sheets {
        let lists: Vec<ListObj> =
            m.lists().map(|(t, of)| ListObj { obj: t.id, kind: kind_of(&kinds, of).map(|k| k.id).unwrap_or("").to_string(), first: t.first, rows: t.rows, filled: t.filled }).collect();
        if lists.is_empty() && m.works().next().is_none() {
            continue;
        }
        // only work areas: the cabinet view
        let k = match m.lists().next() {
            Some((_, of)) => kind_of(&kinds, of),
            None => kind_of(&kinds, ListOf::Cabinet),
        };
        sheets.push(ListSheet {
            page: *num,
            title: title.clone(),
            kind: k.map(|k| k.id).unwrap_or("unbekannt").to_string(),
            kind_title: k.map(|k| k.title).unwrap_or("Liste").to_string(),
            how: "objekt",
            lists,
        });
    }
    for (key, pages) in src.tables {
        // a list of a kloxy project that EWF keeps as list objects is stored by the id of its kind
        let Some(k) = kinds.iter().find(|k| k.table_key == key || k.id == key) else { continue };
        for p in pages {
            if let Some((_, title, _)) = src.sheets.iter().find(|x| x.0 == *p) {
                sheets.push(ListSheet { page: *p, title: title.clone(), kind: k.id.to_string(), kind_title: k.title.to_string(), how: "tabelle", lists: vec![] });
            }
        }
    }
    sheets.sort_by_key(|s| s.page);
    let mut stats = Vec::new();
    for k in kinds.iter().filter(|k| k.how == "objekt") {
        let of_kind: Vec<&ListSheet> = sheets.iter().filter(|s| s.kind == k.id).collect();
        let present = !of_kind.is_empty();
        // a table sheet takes all the rows its list has, a list object has the rows it was printed with
        let tables_only = present && of_kind.iter().all(|s| s.how == "tabelle");
        if let Some(needed) = (src.needed)(k.family) {
            let capacity: usize = if tables_only { needed } else { of_kind.iter().flat_map(|s| &s.lists).map(|l| l.rows).sum() };
            if present || needed > 0 {
                stats.push(FamilyStat { kind: k.id.to_string(), title: k.title.to_string(), needed, capacity, fits: capacity >= needed });
            }
        }
    }
    ListOverview { sheets, stats }
}

impl ListOverview {
    /// Note for the families whose rows do not suffice, empty when all fit.
    pub fn overflow_note(&self) -> String {
        let bad: Vec<String> = self.stats.iter().filter(|s| !s.fits).map(|s| format!("{}: {} Einträge, {} Zeilen", s.title, s.needed, s.capacity)).collect();
        if bad.is_empty() {
            String::new()
        } else {
            format!(" Zu wenig Zeilen – {}; „ergänzen“ hängt Listenblätter an.", bad.join("; "))
        }
    }

    /// Entries the existing lists of a kind already show: a new list starts after them.
    pub fn taken(&self, kind: &str) -> usize {
        self.sheets.iter().filter(|s| s.kind == kind).flat_map(|s| &s.lists).map(|l| l.first + l.rows - 1).max().unwrap_or(0)
    }
}
