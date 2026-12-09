//! Lists of a project. List sheets come in two kinds: *list objects* (EWF `List`: contents, bill of materials,
//! terminal plan, cable list, cabinet; their rows follow the project, `refresh_lists`) and *table sheets* of text and
//! lines (device list, I/O list, parts list; replaced when written again). Lists as tables point each row at its
//! devices; a change in the table goes through the same session functions as the properties on the sheet.

use crate::articles::{apply_type, ArtPaths};
use kxewf::lists::{ListSource, ProjectLists};
use kxewf::project::Project;
use kxewf::session::listrows::{terminal_entries, terminal_placement};
use kxewf::session::tables::TableSpec;
use kxewf::session::Session;
use kxmodel::edit::{Edit, Store};
use kxmodel::{Class, Devices, ElementId, Field, ListOf, PlacementId, Role};
use kxsdk::project::sidecar::KProject;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub const NOT_A_PROJECT: &str = "Listen gibt es nur für Projekte (.ewf).";

/// A kind of list.
#[derive(Serialize, Clone, Debug)]
pub struct ListKindInfo {
    pub id: &'static str,
    pub title: &'static str,
    /// "objekt": EWF list object, rows follow the project; "tabelle": sheet of text and lines (replaced)
    pub how: &'static str,
    /// family of the list object (start of `kind`: Pge, Stk, Kle, Kab, Dev), empty for tables
    pub family: &'static str,
    /// key in `table_pages` of the sidecar (table sheets)
    pub table_key: &'static str,
    /// can be added as a new sheet
    pub can_create: bool,
    /// has data for CSV and display
    pub has_data: bool,
    pub description: &'static str,
}

/// All kinds of lists.
pub fn list_kinds() -> Vec<ListKindInfo> {
    let k = |id, title, how, family, table_key, can_create, has_data, description| ListKindInfo { id, title, how, family, table_key, can_create, has_data, description };
    vec![
        k("inhalt", "Inhaltsverzeichnis", "objekt", "Pge", "", true, false, "Blätter des Projekts mit Nummer, Index, Anlage, Ort, Titel (feste Zeilen: Blattnummern)"),
        k("stueck", "Stückliste", "objekt", "Stk", "", true, true, "Artikel mit Anzahl und Bezeichnung"),
        k("klemmen", "Klemmenplan", "objekt", "Kle", "", true, true, "Klemmen mit Kabeladern und Zielen (Klemmenplan aufbauen: term.plan)"),
        k("kabel", "Kabelliste", "objekt", "Kab", "", true, true, "ein Eintrag je Kabel mit Typ und Lage"),
        k("schrank", "Schaltschrank", "objekt", "Dev", "", false, false, "Geräteliste der Schaltschrank-Ansicht (Schaltkasten-Blatt mit Gehäuse und Tragschienen)"),
        k("geraete", "Geräteliste", "tabelle", "", "devices", true, true, "ein Eintrag je Kennzeichen mit voller Kennzeichnung"),
        k("eingabe", "E/A-Liste", "tabelle", "", "io", true, true, "Datenpunkte je Steuergerät und Kanal"),
        k("bauteile", "Bauteilliste", "tabelle", "", "parts", true, true, "Bauteile je Schaltschrank mit Preis, Breite und Masse (Artikeldaten der Hersteller und Artikelstamm)"),
        k("anlagen", "Anlagenliste", "csv", "", "", false, true, "Anlagen, Orte, Blätter und Funktionen (nur als CSV)"),
    ]
}

/// The kind of the list objects that list `of`.
fn kind_of(kinds: &[ListKindInfo], of: ListOf) -> Option<&ListKindInfo> {
    kinds.iter().find(|k| k.how == "objekt" && !k.family.is_empty() && kxewf::model::list_of(k.family) == of)
}

pub fn kind_by_id(id: &str) -> Option<ListKindInfo> {
    let q = id.trim().to_lowercase();
    let alias = match q.as_str() {
        "inhaltsverzeichnis" | "pge" => "inhalt",
        "stückliste" | "stueckliste" | "stk" | "bom" => "stueck",
        "klemmenplan" | "klemmenliste" | "kle" => "klemmen",
        "kabelliste" | "kab" => "kabel",
        "schaltschrank" | "dev" => "schrank",
        "geräteliste" | "geraeteliste" | "devices" => "geraete",
        "e/a-liste" | "ealiste" | "io" | "datenpunktliste" => "eingabe",
        "bauteilliste" | "parts" => "bauteile",
        "anlagenliste" => "anlagen",
        x => x,
    };
    list_kinds().into_iter().find(|k| k.id == alias)
}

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

/// Where a row points: its devices (main device first) and the sheet of the first.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct RowRef {
    pub syms: Vec<PlacementId>,
    pub page: i64,
}

/// What can be edited in a column.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ListField {
    /// article type (`sTyp`, bill of materials)
    Typ,
    /// description (`sBez`)
    Bezeichnung,
    /// terminal number (connection of the terminal)
    Klemme,
}

impl ListField {
    pub fn label(self) -> &'static str {
        match self {
            ListField::Typ => "Artikel",
            ListField::Bezeichnung => "Bezeichnung",
            ListField::Klemme => "Klemmennummer",
        }
    }
}

/// Sheet of a placement (0 when the register does not know it).
fn sym_page(devs: &Devices, sym: PlacementId) -> i64 {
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

/// Table sheet of the device list: tag with full designation, description, article, location.
pub fn device_spec(d: &ListData, plant: Option<&KProject>) -> TableSpec {
    // description of the device, else the name of the symbol
    let rows: Vec<Vec<String>> = d.rows.iter().map(|r| vec![designation(plant, &r[1], &r[2], &r[0]), if r[3].is_empty() { r[6].clone() } else { r[3].clone() }, r[4].clone(), r[5].clone()]).collect();
    TableSpec { title: "Geräteliste".into(), headers: ["Kennzeichen", "Bezeichnung", "Artikel", "Lage"].iter().map(|s| s.to_string()).collect(), widths: vec![3.0, 4.0, 2.5, 1.5], rows }
}

/// Table sheet of the I/O list.
pub fn io_spec(d: ListData) -> Result<TableSpec, String> {
    if d.rows.is_empty() {
        return Err("Keine Datenpunkte gefunden. Steuergeräte (DDC/SPS) müssen im Projekt benannt sein.".into());
    }
    Ok(TableSpec { title: "E/A-Liste".into(), headers: d.headers, widths: d.widths, rows: d.rows })
}

/// The list as CSV text (semicolon, UTF-8 with BOM, for Excel).
pub fn csv_text(d: &ListData) -> String {
    let mut text = String::from("\u{feff}");
    for r in std::iter::once(&d.headers).chain(d.rows.iter()) {
        text.push_str(&r.iter().map(|c| kxewf::pricelist::csv_field(c)).collect::<Vec<_>>().join(";"));
        text.push_str("\r\n");
    }
    text
}

/// Writes the list as CSV. Returns the number of data rows.
pub fn write_csv(d: &ListData, to: &Path) -> Result<usize, String> {
    std::fs::write(to, csv_text(d)).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(d.rows.len())
}

/// Writes lists as one Excel file, each list a worksheet. Returns the number of data rows.
pub fn write_xlsx(lists: Vec<ListData>, to: &Path) -> Result<usize, String> {
    if lists.is_empty() {
        return Err("Keine Liste gewählt.".into());
    }
    let n = lists.iter().map(|d| d.rows.len()).sum();
    let sheets: Vec<kxcatalog::xlsx::Sheet> = lists
        .into_iter()
        .map(|d| {
            let mut rows = vec![d.headers];
            rows.extend(d.rows);
            kxcatalog::xlsx::Sheet { name: d.title, rows }
        })
        .collect();
    std::fs::write(to, kxcatalog::xlsx_write::write(&sheets)).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(n)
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

/// Possible templates for a list sheet of the family: the open project (on disk, same look as its lists), the
/// company's own list forms (`<company>/Vorlagen/Listen/*.ewf`) and projects in the company folder. Never a foreign
/// sample project; without a template the list is built on the company form.
pub fn templates(project: Option<&Path>, company: &Path, family: &str) -> Vec<PathBuf> {
    let mut cands: Vec<PathBuf> = project.map(Path::to_path_buf).into_iter().collect();
    for dir in [company.join("Vorlagen").join("Listen"), company.to_path_buf()] {
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && p.extension().map(|e| e.eq_ignore_ascii_case("ewf")).unwrap_or(false)).collect();
            v.sort();
            cands.extend(v);
        }
    }
    cands.into_iter().filter(|c| template_page(c, family).is_some()).collect()
}

/// Where a new list sheet comes from.
pub enum SheetSource {
    /// a page of a project
    Page(PathBuf, i64),
    /// built here on this form
    Own(PathBuf),
}

/// Adds the list sheet `num` from `src`; a list that does not start at the first entry begins after `taken`. Then the
/// rows of all lists are rebuilt.
pub fn add_sheet(s: &mut Session, family: &str, num: i64, title: &str, src: &SheetSource, taken: usize) -> Result<(), String> {
    match src {
        SheetSource::Page(p, n) => s.insert_page_from(num, p, Some(*n), title).map_err(|e| e.to_string())?,
        SheetSource::Own(form) => {
            let fam = kxewf::session::listobj::ListFamily::from_code(family).ok_or("Diese Liste lässt sich nicht selbst bauen.")?;
            s.add_list_page(num, form, title, fam, 1).map_err(|e| e.to_string())?
        }
    }
    if taken > 0 {
        s.ensure_loaded(num).map_err(|e| e.to_string())?;
        s.set_list_first(num, family, taken + 1);
    }
    s.refresh_lists().map_err(|e| e.to_string())?;
    Ok(())
}

/// What setting a value in list rows will touch: per device its sheet, the first object of its group and the object
/// carrying the field.
#[derive(Clone, Debug)]
pub struct SetPlan {
    pub field: ListField,
    pub todo: Vec<(PlacementId, i64, ElementId, Option<ElementId>)>,
    /// devices without this field
    pub missing: usize,
}

/// Plans setting `value` in the rows of the devices `syms`; changes nothing.
pub fn plan_set(s: &Session, field: ListField, syms: &[PlacementId], value: &str) -> Result<SetPlan, String> {
    if s.project().is_none() {
        return Err(NOT_A_PROJECT.into());
    }
    if field == ListField::Klemme && value.trim().is_empty() {
        return Err("Eine Klemmennummer darf nicht leer sein.".into());
    }
    let devs = s.devices();
    let mut todo = Vec::new();
    let mut missing = 0usize;
    for &id in syms {
        let page = sym_page(&devs, id);
        let Some(d) = s.model(page).and_then(|m| m.devices.iter().find(|d| d.placement == Some(id)).cloned()) else {
            missing += 1;
            continue;
        };
        let target = match field {
            ListField::Typ => d.text(&Field::Type).map(|t| t.id),
            ListField::Bezeichnung => d.text(&Field::Desc).map(|t| t.id),
            ListField::Klemme => d.pins.first().map(|p| p.id),
        };
        // without a terminal number there is nothing to set; a missing description gets its field (below)
        if target.is_none() && field == ListField::Klemme {
            missing += 1;
            continue;
        }
        todo.push((id, page, d.id, target));
    }
    if todo.is_empty() {
        return Err(format!("{}: kein Gerät mit diesem Feld gefunden.", field.label()));
    }
    Ok(SetPlan { field, todo, missing })
}

/// Sets the value as the properties on the sheet would, then the list sheets follow. Returns the message.
pub fn apply_set(s: &mut Session, plan: &SetPlan, value: &str, src: &ArtPaths) -> String {
    let value = value.trim();
    let mut failed = 0usize;
    for (id, page, first, target) in &plan.todo {
        match (plan.field, target) {
            // the type as in the field „Artikel“ of the properties (also without a visible type field)
            (ListField::Typ, _) => {
                apply_type(s, *page, *id, *first, value, src);
            }
            // description and terminal number as a text on the sheet (the terminal number goes into the project data)
            (field, Some(obj)) => {
                let set = s.sheet_id(*page).map(|sheet| match field {
                    ListField::Klemme => Edit::SetPinName { sheet, pin: *obj, name: value.to_string() },
                    _ => Edit::SetDeviceText { sheet, device: *obj, field: Field::Desc, text: value.to_string() },
                });
                if set.is_none_or(|e| s.apply(&e).is_err()) {
                    failed += 1;
                }
            }
            // the symbol has no field „Bezeichnung“: add one below the tag
            (ListField::Bezeichnung, None) if !value.is_empty() => {
                s.add_device_field(*id, &Field::Desc, value);
            }
            (_, None) => {}
        }
    }
    let _ = s.refresh_lists();
    let skipped = if plan.missing > 0 { format!(" {} ohne dieses Feld übersprungen.", plan.missing) } else { String::new() };
    let failed = if failed > 0 { format!(" {failed} liessen sich nicht setzen.") } else { String::new() };
    format!("{} bei {} Geräten auf „{value}“ gesetzt.{skipped}{failed}", plan.field.label(), plan.todo.len())
}

/// First page of a project with a list object of the family: sheet number and title.
pub fn template_page(project: &Path, family: &str) -> Option<(i64, String)> {
    if !project.is_dir() || !project.join("main.ewm").is_file() {
        return None;
    }
    let p = Project::open(project).ok()?;
    for info in &p.pages {
        let Ok(doc) = p.load_page(info.num) else { continue };
        if kxewf::model::sheet(&doc).lists().any(|(_, of)| of == kxewf::model::list_of(family)) {
            return Some((info.num, info.txt.trim().to_string()));
        }
    }
    None
}
