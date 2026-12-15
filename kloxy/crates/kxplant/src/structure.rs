//! Plants, places, levels and page properties: what the dialogs show and the checks before a change. The caller
//! holds the undo step, saves the sidecar and answers the UI.

use kxmodel::edit::{EditError, FormDef, HeadData, Schematic, SheetEdit, SheetInfo, SymbolBody};
use kxmodel::{Devices, PageHeader};
use kxsdk::project::sheetkind::SheetKind;
use kxsdk::project::sidecar::KProject;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

// ------------------------------------------------------------------ Trades

/// Preset for a new plant: letter, name, pages.
#[derive(Serialize, Clone, Debug)]
pub struct Trade {
    pub letter: &'static str,
    pub name: &'static str,
    pub sheets: Vec<&'static str>,
}

/// The building services trades with their usual pages.
pub fn trades() -> Vec<Trade> {
    const T: &[(&str, &str, &[&str])] = &[
        ("H", "Heizung", &["Prinzipschema", "Leistungsteil Pumpen", "Steuerung", "DDC Eingänge/Ausgänge"]),
        ("L", "Lüftung / Klima", &["Prinzipschema", "Leistungsteil Ventilatoren", "Klappen und Ventile", "Steuerung / Sicherheitskette", "DDC Eingänge/Ausgänge"]),
        ("K", "Kälte", &["Prinzipschema", "Leistungsteil", "Steuerung", "DDC Eingänge/Ausgänge"]),
        ("S", "Sanitär", &["Prinzipschema", "Leistungsteil Pumpen", "Steuerung"]),
        ("E", "Elektro", &["Einspeisung", "Hauptstromkreis", "Steuerstromkreis"]),
        ("G", "Gebäudeautomation / SGK", &["Einspeisung", "Steuerspannungen", "SPS/DDC-Übersicht", "Bus und Netzwerk"]),
    ];
    T.iter().map(|(l, n, s)| Trade { letter: l, name: n, sheets: s.to_vec() }).collect()
}

// ------------------------------------------------------------------ Pages

/// A sheet of the book with its head, as the dialogs read it (on either store).
#[derive(Clone, Debug, PartialEq)]
pub struct PageRow {
    pub info: SheetInfo,
    pub head: HeadData,
}

impl PageRow {
    pub fn num(&self) -> i64 {
        self.info.number
    }

    /// The plant of the sheet; empty for none.
    pub fn plant(&self) -> String {
        placeholder_free(&self.head.plant)
    }

    /// The place of the sheet; empty for none.
    pub fn place(&self) -> String {
        placeholder_free(&self.head.place)
    }
}

/// A value without the `-` that stands for "none".
fn placeholder_free(t: &str) -> String {
    if t.trim() == "-" {
        String::new()
    } else {
        t.trim().to_string()
    }
}

// ------------------------------------------------------------------ Overview

/// Form or page template (`.ewp`, `.ewd`).
#[derive(Serialize, Clone, Debug)]
pub struct FormInfo {
    pub name: String,
    pub path: String,
}

/// Forms and page templates in a folder, sorted by name.
pub fn forms_in(dir: Option<&Path>) -> Vec<FormInfo> {
    let mut v: Vec<FormInfo> = dir
        .and_then(|d| std::fs::read_dir(d).ok())
        .map(|r| {
            r.flatten()
                .map(|e| e.path())
                .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("ewp" | "ewd")))
                .map(|p| FormInfo { name: p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), path: p.display().to_string() })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

#[derive(Serialize, Clone, Debug)]
pub struct PageRef {
    pub num: i64,
    pub title: String,
}

/// Pages of a plant at a place.
#[derive(Serialize, Clone, Debug)]
pub struct GroupInfo {
    pub anl: String,
    pub ort: String,
    pub name: String,
    pub pages: Vec<PageRef>,
}

#[derive(Serialize, Clone, Debug, Deserialize, PartialEq)]
pub struct PlantLevel {
    pub anl: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub function: String,
}

#[derive(Serialize, Clone, Debug, Deserialize, PartialEq)]
pub struct PlaceLevel {
    pub ort: String,
    #[serde(default)]
    pub parent: String,
}

/// What the dialogs "Neue Anlage", "Anlage/Ort ändern" and "Ebenen" need.
#[derive(Serialize, Clone, Debug)]
pub struct StructureInfo {
    pub is_project: bool,
    pub groups: Vec<GroupInfo>,
    pub trades: Vec<Trade>,
    pub forms: Vec<FormInfo>,
    /// default form of the company, else the first form (path); empty if there is none
    pub default_form: String,
    /// free plant code, e.g. "H03"
    pub suggest_anl: String,
    /// first free page number of a new block of a hundred
    pub suggest_first: i64,
    pub first_page: i64,
    pub last_page: i64,
}

/// The pages of the open schematic grouped by plant and place, in page order.
fn page_groups(rows: &[PageRow], names: &BTreeMap<String, String>) -> Vec<GroupInfo> {
    let mut groups: Vec<GroupInfo> = Vec::new();
    for r in rows {
        let (anl, ort) = (r.plant(), r.place());
        let page = PageRef { num: r.num(), title: r.info.title.clone() };
        match groups.iter_mut().find(|g| g.anl == anl && g.ort == ort) {
            Some(g) => g.pages.push(page),
            None => groups.push(GroupInfo { name: names.get(&anl).cloned().unwrap_or_default(), anl, ort, pages: vec![page] }),
        }
    }
    groups
}

/// The structure of the open schematic (`rows`; `None` when none is open). `names` are the plant names; `forms` and
/// `default_form` come from the caller's folders.
pub fn structure_info(rows: Option<&[PageRow]>, is_project: bool, names: &BTreeMap<String, String>, forms: Vec<FormInfo>, default_form: String) -> StructureInfo {
    let Some(rows) = rows else {
        return StructureInfo {
            is_project: false,
            groups: vec![],
            trades: trades(),
            forms: vec![],
            default_form: String::new(),
            suggest_anl: "H01".into(),
            suggest_first: 100,
            first_page: 0,
            last_page: 0,
        };
    };
    let groups = page_groups(rows, names);
    let nums: Vec<i64> = rows.iter().map(PageRow::num).collect();
    let max = nums.iter().copied().max().unwrap_or(0);
    let mut k = 1;
    while groups.iter().any(|g| g.anl == format!("H{k:02}")) {
        k += 1;
    }
    StructureInfo {
        is_project,
        groups,
        trades: trades(),
        forms,
        default_form,
        suggest_anl: format!("H{k:02}"),
        // one block per plant (100–199 …), as usual in practice
        suggest_first: ((max / 100) + 1) * 100,
        first_page: nums.iter().copied().min().unwrap_or(0),
        last_page: max,
    }
}

// ------------------------------------------------------------------ Codes

/// Code without a leading `=` or `+`.
pub fn code(s: &str, lead: char) -> String {
    s.trim().trim_start_matches(lead).trim().to_string()
}

/// Whether a plant or place code is short and has no separators.
pub fn code_ok(s: &str) -> bool {
    !s.is_empty() && s.chars().count() <= 24 && s.chars().all(|c| !c.is_whitespace() && !c.is_control() && !matches!(c, ';' | '|' | '=' | '+' | '"' | '/' | '\\'))
}

/// Text on one line, trimmed.
pub fn one_line(s: &str) -> String {
    s.replace(['\r', '\n', '\t'], " ").trim().to_string()
}

const BAD_ANL: &str = "Anlage: ein kurzes Kennzeichen ohne Leerzeichen, z. B. H12.";
const BAD_ORT: &str = "Ort: ein kurzes Kennzeichen ohne Leerzeichen, z. B. SGK01.";

/// Plant and place of a change: `None` keeps the value, an empty one removes it.
fn check_codes(anl: Option<&str>, ort: Option<&str>) -> Result<(Option<String>, Option<String>), String> {
    let anl = anl.map(|a| code(a, '='));
    let ort = ort.map(|o| code(o, '+'));
    if anl.as_deref().is_some_and(|a| !a.is_empty() && !code_ok(a)) {
        return Err(BAD_ANL.into());
    }
    if ort.as_deref().is_some_and(|o| !o.is_empty() && !code_ok(o)) {
        return Err(BAD_ORT.into());
    }
    Ok((anl, ort))
}

// ------------------------------------------------------------------ New plant

#[derive(Deserialize, Clone, Debug)]
pub struct PlantNew {
    pub anl: String,
    #[serde(default)]
    pub ort: String,
    #[serde(default)]
    pub name: String,
    pub first: i64,
    pub titles: Vec<String>,
    pub form: String,
}

/// A checked new plant: codes without lead, titles on one line, an existing form.
#[derive(Clone, Debug, PartialEq)]
pub struct NewPlant {
    pub anl: String,
    pub ort: String,
    pub name: String,
    pub first: i64,
    pub titles: Vec<String>,
    pub form: PathBuf,
}

/// Checks a new plant before its pages are created.
pub fn check_plant_new(p: &PlantNew) -> Result<NewPlant, String> {
    let anl = code(&p.anl, '=');
    let ort = code(&p.ort, '+');
    if !code_ok(&anl) {
        return Err(BAD_ANL.into());
    }
    if !ort.is_empty() && !code_ok(&ort) {
        return Err(BAD_ORT.into());
    }
    let titles: Vec<String> = p.titles.iter().map(|t| one_line(t)).filter(|t| !t.is_empty()).collect();
    if titles.is_empty() {
        return Err("Mindestens ein Blatt mit Titel angeben.".into());
    }
    if titles.len() > 60 {
        return Err("Höchstens 60 Blätter auf einmal.".into());
    }
    if p.first < 1 || p.first > 99_999 {
        return Err("Erstes Blatt: eine Nummer von 1 bis 99999.".into());
    }
    let form = PathBuf::from(p.form.trim());
    if !form.is_file() {
        return Err("Das Formular gibt es nicht. Ein Formular (.ewp) wählen.".into());
    }
    Ok(NewPlant { anl, ort, name: one_line(&p.name), first: p.first, titles, form })
}

/// The form for new sheets, read from its file.
pub fn read_form(path: &Path) -> Result<Arc<FormDef>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Das Formular {} lässt sich nicht lesen: {e}", path.display()))?;
    Ok(Arc::new(FormDef { name: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), body: SymbolBody::Ewf(bytes) }))
}

/// Adds the sheets of a new plant: the titles from `first` on at the next free numbers, each on `form`, with plant and
/// place set. Gives the numbers.
pub fn add_plant(s: &mut dyn Schematic, p: &NewPlant, form: &Arc<FormDef>) -> Result<Vec<i64>, EditError> {
    let used: Vec<i64> = s.sheets().iter().map(|i| i.number).collect();
    let mut nums: Vec<i64> = Vec::new();
    let mut n = p.first;
    for _ in &p.titles {
        while used.contains(&n) || nums.contains(&n) {
            n += 1;
        }
        nums.push(n);
        n += 1;
    }
    for (number, title) in nums.iter().zip(&p.titles) {
        let sheet = s.apply_sheet(&SheetEdit::Add { number: *number, title: title.clone(), form: form.clone() })?.ok_or_else(|| EditError::Refused(format!("Blatt {number} wurde nicht angelegt.")))?;
        let mut head = s.head(sheet).ok_or(EditError::NoSheet(sheet))?;
        (head.title, head.plant, head.place) = (title.clone(), p.anl.clone(), p.ort.clone());
        s.apply_sheet(&SheetEdit::SetHead { sheet, head })?;
    }
    Ok(nums)
}

/// A checked change of plant and place for the pages `from..=to`.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantChange {
    pub anl: Option<String>,
    pub ort: Option<String>,
    pub targets: Vec<i64>,
}

/// Checks a change of `=plant` and/or `+place` for the pages `from..=to`.
pub fn check_plant_change(rows: &[PageRow], from: i64, to: i64, anl: Option<&str>, ort: Option<&str>) -> Result<PlantChange, String> {
    if anl.is_none() && ort.is_none() {
        return Err("Nichts zu ändern: =Anlage oder +Ort angeben.".into());
    }
    let (anl, ort) = check_codes(anl, ort)?;
    if from > to {
        return Err("„Von Blatt“ darf nicht grösser sein als „Bis Blatt“.".into());
    }
    let targets: Vec<i64> = rows.iter().map(PageRow::num).filter(|n| *n >= from && *n <= to).collect();
    if targets.is_empty() {
        return Err(format!("Zwischen Blatt {from} und {to} gibt es kein Blatt."));
    }
    Ok(PlantChange { anl, ort, targets })
}

/// Plant and place of the pages, to compare before and after a change.
pub fn places_of(rows: &[PageRow], pages: &[i64]) -> Vec<(String, String)> {
    rows.iter().filter(|r| pages.contains(&r.num())).map(|r| (r.plant(), r.place())).collect()
}

/// How many devices changed plant or place between two states of the register.
pub fn devices_moved(before: &Devices, after: &Devices) -> usize {
    after.devices().iter().filter(|d| before.devices().iter().find(|b| b.id == d.id).is_some_and(|b| (&b.plant, &b.place) != (&d.plant, &d.place))).count()
}

// ------------------------------------------------------------------ Levels

#[derive(Serialize, Clone, Debug)]
pub struct LevelsInfo {
    pub plants: Vec<PlantLevel>,
    pub places: Vec<PlaceLevel>,
    /// example of a full designation after IEC 81346
    pub example: String,
}

/// Plants and places of the schematic (`rows`) with their levels from the plant model.
pub fn levels(rows: &[PageRow], kp: &KProject) -> LevelsInfo {
    let mut plants: Vec<PlantLevel> = Vec::new();
    let mut places: Vec<PlaceLevel> = Vec::new();
    for g in page_groups(rows, &BTreeMap::new()) {
        if !g.anl.is_empty() && !plants.iter().any(|p| p.anl == g.anl) {
            plants.push(PlantLevel { name: kp.anlagen.get(&g.anl).cloned().unwrap_or_default(), function: kp.functions.get(&g.anl).cloned().unwrap_or_default(), anl: g.anl.clone() });
        }
        if !g.ort.is_empty() && !places.iter().any(|p| p.ort == g.ort) {
            places.push(PlaceLevel { parent: kp.locations.get(&g.ort).cloned().unwrap_or_default(), ort: g.ort.clone() });
        }
    }
    let example = match (plants.first(), places.first()) {
        (Some(p), Some(o)) => kp.full_designation(&p.anl, &o.ort, "-K1"),
        (Some(p), None) => kp.full_designation(&p.anl, "", "-K1"),
        _ => String::new(),
    };
    LevelsInfo { plants, places, example }
}

/// Checks the levels: valid codes, short texts without separators.
pub fn check_levels(plants: &[PlantLevel], places: &[PlaceLevel]) -> Result<(), String> {
    let bad = |s: &str| s.chars().count() > 60 || s.contains([';', '\n', '\r', '|']);
    for p in plants {
        if !code_ok(&p.anl) {
            return Err(format!("Anlage „{}“ ist kein gültiges Kennzeichen.", p.anl));
        }
        if bad(&p.name) || bad(&p.function) {
            return Err(format!("Anlage ={}: Bezeichnung oder Funktion zu lang oder mit Sonderzeichen (; | Zeilenumbruch).", p.anl));
        }
    }
    for o in places {
        if !code_ok(&o.ort) {
            return Err(format!("Ort „{}“ ist kein gültiges Kennzeichen.", o.ort));
        }
        if bad(&o.parent) {
            return Err(format!("Ort +{}: übergeordneter Ort zu lang oder mit Sonderzeichen.", o.ort));
        }
    }
    Ok(())
}

/// Writes the levels into the plant model; empty values remove the entry. Returns whether something changed.
pub fn set_levels(kp: &mut KProject, plants: &[PlantLevel], places: &[PlaceLevel]) -> bool {
    let before = (kp.anlagen.clone(), kp.functions.clone(), kp.locations.clone());
    let put = |m: &mut BTreeMap<String, String>, k: &str, v: &str| {
        let v = v.trim();
        if v.is_empty() {
            m.remove(k);
        } else {
            m.insert(k.to_string(), v.to_string());
        }
    };
    for p in plants {
        put(&mut kp.anlagen, &p.anl, &p.name);
        put(&mut kp.functions, &p.anl, &p.function);
    }
    for o in places {
        put(&mut kp.locations, &o.ort, &o.parent);
    }
    before != (kp.anlagen.clone(), kp.functions.clone(), kp.locations.clone())
}

// ------------------------------------------------------------------ Page properties

/// Properties of a page.
#[derive(Serialize, Clone, Debug)]
pub struct PageProps {
    pub num: i64,
    pub title: String,
    pub anl: String,
    pub ort: String,
    pub idx: String,
    /// the user's choice: `auto`, `elektro`, `prinzip`
    pub kind: &'static str,
    /// what follows from it: `prinzip`, `elektro` or `liste`
    pub shown: &'static str,
    pub number: String,
    pub format: String,
    pub is_project: bool,
    /// name of the plant from the plant model
    pub plant_name: String,
}

/// Partial change of a page: only set fields change.
#[derive(Deserialize, Default, Clone, Debug)]
pub struct PagePatch {
    pub title: Option<String>,
    pub anl: Option<String>,
    pub ort: Option<String>,
    pub idx: Option<String>,
}

/// What the properties of a page are read from: its row in the book, its head, what it shows, the user's choice of
/// its kind and the plant names.
pub struct PageSource<'a> {
    pub row: &'a PageRow,
    pub header: &'a PageHeader,
    /// `prinzip`, `elektro` or `liste`
    pub shown: &'static str,
    pub choice: SheetKind,
    pub plant_names: &'a BTreeMap<String, String>,
    pub is_project: bool,
}

/// Properties of a page.
pub fn page_props(src: &PageSource) -> PageProps {
    let (row, h) = (src.row, src.header);
    let anl = row.plant();
    PageProps {
        num: row.num(),
        title: if row.head.title.trim().is_empty() { row.info.title.clone() } else { row.head.title.clone() },
        plant_name: src.plant_names.get(&anl).cloned().unwrap_or_default(),
        anl,
        ort: row.place(),
        idx: row.head.index.trim().to_string(),
        kind: match src.choice {
            SheetKind::Auto => "auto",
            SheetKind::Electrical => "elektro",
            SheetKind::Principle => "prinzip",
        },
        shown: src.shown,
        number: h.number.to_string(),
        format: h.format.to_string(),
        is_project: src.is_project,
    }
}

/// What a patch really changes on a page (fields equal to the current value are left out).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PropsChange {
    pub title: Option<String>,
    pub anl: Option<String>,
    pub ort: Option<String>,
    pub idx: Option<String>,
}

impl PropsChange {
    pub fn is_empty(&self) -> bool {
        self == &PropsChange::default()
    }
}

/// Checks a patch against the current properties.
pub fn plan_props(cur: &PageProps, patch: &PagePatch) -> Result<PropsChange, String> {
    let (title, idx) = check_title_index(patch)?;
    let (anl, ort) = check_codes(patch.anl.as_deref(), patch.ort.as_deref())?;
    Ok(PropsChange { title: title.filter(|t| *t != cur.title), anl: anl.filter(|a| *a != cur.anl), ort: ort.filter(|o| *o != cur.ort), idx: idx.filter(|i| *i != cur.idx) })
}

/// The title and index of a patch as one line each; a title may not be empty, an index has at most 12 characters.
fn check_title_index(patch: &PagePatch) -> Result<(Option<String>, Option<String>), String> {
    let title = patch.title.as_ref().map(|t| one_line(t));
    if title.as_deref() == Some("") {
        return Err("Der Titel darf nicht leer sein.".into());
    }
    let idx = patch.idx.as_ref().map(|i| one_line(i));
    if idx.as_deref().is_some_and(|i| i.chars().count() > 12) {
        return Err("Index: höchstens 12 Zeichen.".into());
    }
    Ok((title, idx))
}

/// The head of a sheet with the title and index of `patch` (plant and place of a patch are not looked at, they move the
/// tags of the devices). `None` when nothing changes.
pub fn plan_head(cur: &kxmodel::edit::HeadData, patch: &PagePatch) -> Result<Option<kxmodel::edit::HeadData>, String> {
    let (title, idx) = check_title_index(patch)?;
    let mut head = cur.clone();
    head.title = title.unwrap_or_else(|| cur.title.clone());
    head.index = idx.unwrap_or_else(|| cur.index.clone());
    Ok((head != *cur).then_some(head))
}

/// Sets the day sheet `num` was made, `yyyy-mm-dd`, through the book; its created-date fields follow. Gives whether the
/// day changed.
pub fn set_created(s: &mut dyn Schematic, num: i64, day: &str) -> Result<bool, EditError> {
    let sheet = s.open_sheet(num).ok_or_else(|| EditError::Refused(format!("Blatt {num} gibt es nicht.")))?;
    let head = s.head(sheet).ok_or(EditError::NoSheet(sheet))?;
    if head.created == day {
        return Ok(false);
    }
    s.apply_sheet(&SheetEdit::SetHead { sheet, head: HeadData { created: day.to_string(), ..head } })?;
    Ok(true)
}

/// Applies a page change through the book; devices follow a new plant or place.
pub fn apply_props(s: &mut dyn Schematic, num: i64, c: &PropsChange) -> Result<(), EditError> {
    let sheet = s.open_sheet(num).ok_or_else(|| EditError::Refused(format!("Blatt {num} gibt es nicht.")))?;
    if c.title.is_some() || c.idx.is_some() {
        let mut head = s.head(sheet).ok_or(EditError::NoSheet(sheet))?;
        if let Some(t) = &c.title {
            head.title = t.clone();
        }
        if let Some(i) = &c.idx {
            head.index = i.clone();
        }
        s.apply_sheet(&SheetEdit::SetHead { sheet, head })?;
    }
    if c.anl.is_some() || c.ort.is_some() {
        s.apply_sheet(&SheetEdit::SetPlace { sheets: vec![sheet], plant: c.anl.clone(), place: c.ort.clone() })?;
    }
    Ok(())
}

// ------------------------------------------------------------------ Page kind and page numbers

/// Page kind from its name: `auto`, `elektro` or `prinzip` (and their long forms).
pub fn parse_kind(kind: &str) -> Result<SheetKind, String> {
    match kind.trim().to_lowercase().as_str() {
        "auto" | "automatisch" => Ok(SheetKind::Auto),
        "elektro" | "stromlauf" | "stromlaufplan" => Ok(SheetKind::Electrical),
        "prinzip" | "prinzipschema" => Ok(SheetKind::Principle),
        other => Err(format!("Blattart „{other}“ gibt es nicht (auto, elektro, prinzip).")),
    }
}

/// Page numbers of the plant model follow a moved (`to`) or removed (`None`) page: list pages, principle labels and
/// data point marks. Returns whether something changed.
pub fn pages_follow(kp: &mut KProject, from: i64, to: Option<i64>) -> bool {
    let mut changed = false;
    for list in kp.table_pages.values_mut() {
        if list.contains(&from) {
            changed = true;
            match to {
                Some(t) => {
                    for p in list.iter_mut().filter(|p| **p == from) {
                        *p = t;
                    }
                    list.dedup();
                }
                None => list.retain(|p| *p != from),
            }
        }
    }
    kp.table_pages.retain(|_, v| !v.is_empty());
    changed | plant_pages_follow(&mut kp.plant, from, to)
}

/// The principle labels and data point marks of the plant model follow a moved (`to`) or removed (`None`) page. Returns
/// whether something changed.
pub fn plant_pages_follow(plant: &mut kxmodel::PlantModel, from: i64, to: Option<i64>) -> bool {
    let mut changed = false;
    if plant.princ_labels.iter().any(|l| l.page == from) {
        changed = true;
        match to {
            Some(t) => plant.princ_labels.iter_mut().filter(|l| l.page == from).for_each(|l| l.page = t),
            None => plant.princ_labels.retain(|l| l.page != from),
        }
    }
    if plant.dp_marks.iter().any(|m| m.page == from) {
        changed = true;
        match to {
            Some(t) => plant.dp_marks.iter_mut().filter(|m| m.page == from).for_each(|m| m.page = t),
            None => plant.dp_marks.retain(|m| m.page != from),
        }
    }
    changed
}

/// Target path of a page template: always with the extension `.ewd`.
pub fn template_target(path: &Path) -> PathBuf {
    let mut target = path.to_path_buf();
    if target.extension().map(|e| !e.eq_ignore_ascii_case("ewd")).unwrap_or(true) {
        let mut n = target.as_os_str().to_owned();
        n.push(".ewd");
        target = PathBuf::from(n);
    }
    target
}
