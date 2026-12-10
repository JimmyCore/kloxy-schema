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
            // one row per cable: main symbols of the cables by device, without a device each on its own
            let devs = s.devices();
            let keys: std::collections::BTreeSet<Result<kxmodel::DeviceId, kxmodel::PlacementId>> =
                devs.placements().iter().filter(|x| x.class == kxmodel::Class::Cable && x.role == kxmodel::Role::Main).map(|x| x.device.ok_or(x.id)).collect();
            keys.len()
        }
        _ => return None,
    })
}

pub fn overview(s: &Session, plant: Option<&KProject>) -> ListOverview {
    let kinds = list_kinds();
    let mut sheets: Vec<ListSheet> = Vec::new();
    for (num, title) in s.page_list() {
        let Some(m) = s.model(num) else { continue };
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
        sheets.push(ListSheet { page: num, title, kind: k.map(|k| k.id).unwrap_or("unbekannt").to_string(), kind_title: k.map(|k| k.title).unwrap_or("Liste").to_string(), how: "objekt", lists });
    }
    if let Some(kp) = plant {
        for (key, pages) in &kp.table_pages {
            let Some(k) = kinds.iter().find(|k| k.table_key == key) else { continue };
            for p in pages {
                if let Some((_, title)) = s.page_list().into_iter().find(|x| x.0 == *p) {
                    sheets.push(ListSheet { page: *p, title, kind: k.id.to_string(), kind_title: k.title.to_string(), how: "tabelle", lists: vec![] });
                }
            }
        }
    }
    sheets.sort_by_key(|s| s.page);
    let mut stats = Vec::new();
    for k in kinds.iter().filter(|k| k.how == "objekt") {
        let capacity: usize = sheets.iter().filter(|s| s.kind == k.id).flat_map(|s| &s.lists).map(|l| l.rows).sum();
        let present = sheets.iter().any(|s| s.kind == k.id);
        if let Some(needed) = entries_needed(s, k.family) {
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
