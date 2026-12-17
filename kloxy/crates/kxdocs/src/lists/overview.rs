//! Which list sheets a project has and whether their rows suffice.

use super::kinds::{kind_of, list_kinds};
use kxmodel::ListOf;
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

/// What the overview reads from a project, on either store.
pub struct OverviewSource<'a> {
    /// every sheet with its number, title and model
    pub sheets: Vec<(i64, String, std::sync::Arc<kxmodel::Sheet>)>,
    /// the sheets a list was written on, by the key of the list
    pub tables: &'a std::collections::BTreeMap<String, Vec<i64>>,
    /// how many entries a family has in the project; `None` when the store does not know
    pub needed: &'a dyn Fn(&str) -> Option<usize>,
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

#[test]
fn list_kinds_and_capacity_include_multiple_tables_and_cabinet_views() {
    use kxmodel::{ElementId, Sheet, Table, TableKind};
    let table = |id, kind, first, rows| Table { id: ElementId::from_u32(id), kind, first, rows, filled: 0, place: String::new() };
    let list = |of| table(1, TableKind::List(of), 1, 40);
    let sheets = [
        (2, vec![table(1, TableKind::List(ListOf::Pages), 1, 50), table(2, TableKind::List(ListOf::Pages), 51, 50)]),
        (18, vec![table(1, TableKind::Work, 0, 0)]),
        (20, vec![list(ListOf::Terminals)]),
        (21, vec![list(ListOf::Cables)]),
        (22, vec![list(ListOf::Parts)]),
    ]
    .into_iter()
    .map(|(n, tables)| (n, String::new(), Sheet { tables, ..Default::default() }.into()))
    .collect();
    let ov = overview_of(&OverviewSource { sheets, tables: &Default::default(), needed: &|_| Some(5) });
    let kind_of = |p: i64| ov.sheets.iter().find(|s| s.page == p).map(|s| s.kind.clone());
    assert_eq!(kind_of(2).as_deref(), Some("inhalt"));
    assert_eq!(kind_of(18).as_deref(), Some("schrank"));
    assert_eq!(kind_of(20).as_deref(), Some("klemmen"));
    assert_eq!(kind_of(21).as_deref(), Some("kabel"));
    assert_eq!(kind_of(22).as_deref(), Some("stueck"));
    let inhalt = ov.sheets.iter().find(|s| s.page == 2).unwrap();
    assert_eq!(inhalt.lists.len(), 2);
    assert_eq!((inhalt.lists[0].first, inhalt.lists[0].rows, inhalt.lists[1].first), (1, 50, 51));
    let rows_of = |kind: &str| ov.sheets.iter().filter(|s| s.kind == kind).flat_map(|s| &s.lists).map(|l| l.rows).sum::<usize>();
    assert_eq!(rows_of("stueck"), 40);
    let pge = ov.stats.iter().find(|s| s.kind == "inhalt").unwrap();
    assert_eq!((pge.needed, pge.capacity), (5, rows_of("inhalt")));
}
