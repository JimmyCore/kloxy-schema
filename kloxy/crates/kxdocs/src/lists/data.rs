//! The data of a list: header, widths, rows and what each row points at.

use super::edit::ListField;
use super::kinds::{kind_by_id, ListKindInfo, NOT_A_PROJECT};
use crate::articles::ArtPaths;
use kxewf::lists::{ListSource, ProjectLists};
use kxewf::session::listrows::{terminal_entries, terminal_placement};
use kxewf::session::Session;
use kxmodel::{Class, Devices, Field, PlacementId, Role};
use kxsdk::project::sidecar::KProject;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// Data of a list (header, relative column widths, rows) for display, CSV and table sheet.
#[derive(Serialize, Clone, Debug, Default)]
pub struct ListData {
    pub kind: String,
    pub title: String,
    pub headers: Vec<String>,
    pub widths: Vec<f64>,
    pub rows: Vec<Vec<String>>,
    /// per row the devices it points to (empty for lists without devices)
    pub refs: Vec<RowRef>,
    /// per column what can be edited in it (empty: nothing)
    pub edit: Vec<Option<ListField>>,
}

/// Where a row points: its devices (main device first) and the sheet of the first.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct RowRef {
    pub syms: Vec<PlacementId>,
    pub page: i64,
}

/// Sheet of a placement (0 when the register does not know it).
pub(super) fn sym_page(devs: &Devices, sym: PlacementId) -> i64 {
    devs.placement(sym).map(|p| p.page).unwrap_or(0)
}

fn row_ref(devs: &Devices, syms: Vec<PlacementId>) -> RowRef {
    let page = syms.first().map(|s| sym_page(devs, *s)).unwrap_or(0);
    RowRef { syms, page }
}

fn label(txt: &str) -> String {
    if txt.is_empty() {
        String::new()
    } else {
        format!("-{txt}")
    }
}

/// Description (`sBez`) per device from the sheet models.
fn descriptions(s: &Session) -> HashMap<PlacementId, String> {
    let mut out = HashMap::new();
    for (num, _) in s.page_list() {
        let Some(m) = s.model(num) else { continue };
        for d in &m.devices {
            if let (Some(id), Some(t)) = (d.placement, d.text(&Field::Desc)) {
                let t = t.text.trim().replace('\n', " ");
                if !t.is_empty() {
                    out.insert(id, t);
                }
            }
        }
    }
    out
}

/// Table of a list with references: `geraete`, `kabel`, `stueck`, `klemmen`. The parts list leaves out devices supplied
/// by others.
pub fn table(s: &Session, plant: Option<&KProject>, kind: &str, title: &str) -> Option<ListData> {
    let p = s.project()?;
    let devs = s.devices();
    let h = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut refs: Vec<RowRef> = Vec::new();
    let (headers, edit): (Vec<String>, Vec<Option<ListField>>) = match kind {
        "geraete" | "kabel" => {
            let want_cables = kind == "kabel";
            let bez = descriptions(s);
            for d in devs.devices() {
                // terminals have their own plan, cables their own list
                if (d.class == Class::Cable) != want_cables || d.class == Class::Terminal {
                    continue;
                }
                let list: Vec<&kxmodel::PlacementInfo> = d.placements.iter().filter_map(|x| devs.placement(*x)).collect();
                let Some(first) = list.first() else { continue };
                let m = list.iter().find(|x| x.role == Role::Main).unwrap_or(first);
                let mut ids: Vec<PlacementId> = list.iter().map(|x| x.id).filter(|i| *i != m.id).collect();
                ids.insert(0, m.id);
                let lagen: Vec<&str> = list.iter().map(|x| x.location.as_str()).filter(|l| !l.is_empty()).collect();
                let desc = ids.iter().find_map(|i| bez.get(i).cloned()).unwrap_or_default();
                rows.push(vec![label(&d.tag), d.plant.clone(), d.place.clone(), desc, m.article.clone(), lagen.join(", "), m.name.clone(), list.len().to_string()]);
                refs.push(row_ref(&devs, ids));
            }
            (h(&["Kennzeichen", "Anlage", "Ort", "Bezeichnung", "Artikel", "Lage", "Symbol", "Teile"]), vec![None, None, None, Some(ListField::Bezeichnung), Some(ListField::Typ), None, None, None])
        }
        "stueck" => {
            let mut by_typ: BTreeMap<String, (String, Vec<PlacementId>, Vec<String>)> = BTreeMap::new();
            let foreign = |x: &kxmodel::PlacementInfo| x.device.zip(plant).is_some_and(|(d, k)| k.is_foreign(d));
            for x in devs.placements().iter().filter(|x| x.role == Role::Main && !x.article.is_empty() && !foreign(x)) {
                let e = by_typ.entry(x.article.clone()).or_insert((x.name.clone(), Vec::new(), Vec::new()));
                e.1.push(x.id);
                if let Some(d) = x.device.and_then(|k| devs.device(k)) {
                    let l = label(&d.tag);
                    if !l.is_empty() && !e.2.contains(&l) {
                        e.2.push(l);
                    }
                }
            }
            for (typ, (name, ids, tags)) in by_typ {
                rows.push(vec![typ, ids.len().to_string(), name, tags.join(", ")]);
                refs.push(row_ref(&devs, ids));
            }
            (h(&["Artikel", "Anzahl", "Benennung", "Kennzeichen"]), vec![Some(ListField::Typ), None, None, None])
        }
        "klemmen" => {
            let lists = ProjectLists::new(p, &[]);
            let cols = ["kle_ken", "kle_ans", "kle_typ", "int_ken", "int_ans", "ext_ken", "ext_ans", "kab_ken", "kab_ans", "kle_lge"];
            // following terminals without a tag of their own show the strip of the terminal before (the cell stays empty on the
            // sheet as in EWF): so they can be chosen by strip
            let mut strip = String::new();
            for i in terminal_entries(p, s.terminal_order) {
                let mut row: Vec<String> = cols.iter().map(|c| lists.cell("Kle_box", i, c).unwrap_or_default()).collect();
                if row[0].is_empty() {
                    row[0].clone_from(&strip);
                } else {
                    strip.clone_from(&row[0]);
                }
                rows.push(row);
                refs.push(row_ref(&devs, terminal_placement(p, i).into_iter().collect()));
            }
            (
                h(&["Leiste", "Klemme", "Typ", "Ziel innen", "Anschluss", "Ziel aussen", "Anschluss", "Kabel", "Ader", "Lage"]),
                vec![None, Some(ListField::Klemme), Some(ListField::Typ), None, None, None, None, None, None, None],
            )
        }
        _ => return None,
    };
    let n = headers.len();
    Some(ListData { kind: kind.to_string(), title: title.to_string(), headers, widths: vec![1.0; n], rows, refs, edit })
}

/// Header first: the first row becomes `headers`.
fn with_head(k: &ListKindInfo, rows: Vec<Vec<String>>, widths: Vec<f64>) -> ListData {
    let mut it = rows.into_iter();
    let headers = it.next().unwrap_or_default();
    ListData { kind: k.id.to_string(), title: k.title.to_string(), headers, widths, rows: it.collect(), ..Default::default() }
}

/// Reference designation with plant function and location from the plant model (==function =plant ++location +place
/// -tag).
pub fn designation(plant: Option<&KProject>, anl: &str, ort: &str, tag: &str) -> String {
    match plant {
        Some(k) => k.full_designation(anl, ort, tag),
        None => KProject::default().full_designation(anl, ort, tag),
    }
}

/// One data point of the I/O list.
#[derive(Clone, Debug, Default)]
pub struct IoEntry {
    pub anl: String,
    pub aggregate: String,
    pub code: String,
    pub function: String,
    pub device: String,
    pub channel: String,
    pub controller: String,
    pub page: i64,
}

impl From<&kxewf::session::datapoints::DataPoint> for IoEntry {
    fn from(p: &kxewf::session::datapoints::DataPoint) -> Self {
        IoEntry {
            anl: p.anl.clone(),
            aggregate: p.aggregate.clone(),
            code: p.code.clone(),
            function: p.function.to_string(),
            device: p.device.clone(),
            channel: p.channel.code().to_string(),
            controller: p.controller.clone(),
            page: p.page,
        }
    }
}

/// The I/O list from its data points.
pub fn io_data(plant: Option<&KProject>, points: &[IoEntry]) -> ListData {
    let k = kind_by_id("eingabe").expect("the I/O list is a kind");
    let mut all: Vec<Vec<String>> = vec![["Anlage", "Aggregat", "Datenpunkt", "Funktion", "Gerät", "Kanal", "Blatt"].iter().map(|s| s.to_string()).collect()];
    all.extend(points.iter().map(|p| {
        vec![p.anl.clone(), p.aggregate.clone(), p.code.clone(), p.function.clone(), designation(plant, &p.anl, "", &p.device), format!("{} {}", p.channel, p.controller), p.page.to_string()]
    }));
    with_head(&k, all, vec![1.5, 3.0, 1.5, 2.0, 3.0, 3.0, 1.0])
}

/// Data of a list: `geraete`, `stueck`, `klemmen`, `kabel`, `anlagen`, `eingabe` (I/O list, read fresh from the
/// sheets), `bauteile`. Header in `headers`, rows without it.
pub fn data(s: &mut Session, plant: Option<&KProject>, kind: &str, src: &ArtPaths) -> Result<ListData, String> {
    let k = kind_by_id(kind).ok_or_else(|| format!("Listenart „{kind}“ gibt es nicht."))?;
    if s.project().is_none() {
        return Err(NOT_A_PROJECT.into());
    }
    match k.id {
        "geraete" | "stueck" | "klemmen" | "kabel" => table(s, plant, k.id, k.title).ok_or_else(|| NOT_A_PROJECT.to_string()),
        "anlagen" => {
            let names = plant.map(|k| k.anlagen.clone()).unwrap_or_default();
            let mut rows: Vec<Vec<String>> = vec![["Anlage", "Bezeichnung", "Ort", "Blatt", "Blatttitel", "Spalte", "Funktion / Aggregat"].iter().map(|x| x.to_string()).collect()];
            for g in s.page_groups() {
                for (n, t) in &g.pages {
                    let fns = s.page_functions(*n);
                    let base = vec![g.anl.clone(), names.get(&g.anl).cloned().unwrap_or_default(), g.ort.clone(), n.to_string(), t.clone()];
                    if fns.is_empty() {
                        rows.push([base.clone(), vec![String::new(), String::new()]].concat());
                    }
                    for f in fns {
                        rows.push([base.clone(), vec![f.column.to_string(), f.title]].concat());
                    }
                }
            }
            Ok(with_head(&k, rows, vec![1.0; 7]))
        }
        "eingabe" => {
            let pts = s.data_points(&kxsdk::project::sidecar::io_patterns(plant)).unwrap_or_default();
            Ok(io_data(plant, &pts.iter().map(IoEntry::from).collect::<Vec<_>>()))
        }
        "bauteile" => crate::evaluations::eval_data(s, plant, "bauteile", src),
        _ => Err(format!("Für „{}“ gibt es keine Daten (Listenobjekt: die Zeilen folgen dem Projekt).", k.title)),
    }
}
