//! Plant, page and levels as commands; the checks are in `kxplant::structure`, the domain logic in
//! `kxewf::session::{structure, tags, pages}` and `kxsdk::project::sheetkind`:
//!
//! * `proj.plant.new` (Neue Anlage): create the pages of a plant `=H12` (with place `+SGK01`) by trade.
//! * `proj.plant.change` (Anlage/Ort ändern): `=plant` and `+place` for pages from to; the devices follow.
//! * `proj.levels` (Ebenen): `==function` per plant and `++place` per place after IEC 81346 (plant model only).
//! * `sheet.props` (Blatt-Eigenschaften): title, `=plant`, `+place`, index of a page.
//! * `sheet.kind` (Blattart): automatic, electrical, principle; `sheet.template` (save a page as a template).
//! * Recently opened projects (list in the user folder).
//!
//! Changes to the schematic are one undo step (`checkpoint`, `rollback` on error). Levels, page kind and plant names
//! are in the plant model (`<Name>.schemagpt.json`) and not part of the history.
//! Command arguments are text: `key=value` separated by `;`, lists within a value with `|`.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::docs::projdata::{company_dir, sidecar_save};
use crate::out::{current_page, out};
use crate::workspace::Document;
use crate::workspace::{Workspace, WorkspaceInfo};
use kxplant::structure::{self as st, code, template_target, LevelsInfo, PagePatch, PageProps, PlaceLevel, PlantLevel, PlantNew, StructureInfo};
use kxsdk::project::sheetkind;
use kxsdk::standard::company::CompanyProfile;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Answer of a change: message, affected pages and the new page list (with revision and flags).
#[derive(Serialize)]
pub struct StructOut {
    pub message: String,
    pub pages: Vec<i64>,
    pub changed: Vec<i64>,
    pub info: WorkspaceInfo,
}

impl Workspace {
    fn guard(&self) -> Result<(), String> {
        if self.doc.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        Ok(())
    }

    fn guard_project(&self) -> Result<(), String> {
        self.guard()?;
        if self.doc.session.as_ref().and_then(|s| s.project()).is_none() {
            return Err("Anlagen und Orte gibt es nur in Projekten (.ewf), nicht im Einzelblatt.".into());
        }
        Ok(())
    }

    fn done_out(&self, message: impl Into<String>, pages: Vec<i64>, changed: Vec<i64>) -> StructOut {
        StructOut { message: message.into(), pages, changed, info: self.info() }
    }

    /// Creates the pages of a new plant (one undo step). The plant name goes into the plant model.
    pub fn plant_new(&mut self, p: PlantNew) -> Result<StructOut, String> {
        self.guard_project()?;
        let p = st::check_plant_new(&p)?;
        self.doc.checkpoint();
        match self.doc.session.as_mut().expect("guard_project checked the project").create_plant(&p.anl, &p.ort, p.first, &p.titles, &p.form) {
            Err(e) => {
                self.rollback();
                Err(format!("Anlage konnte nicht angelegt werden: {e}"))
            }
            Ok(nums) => {
                let mut note = String::new();
                if !p.name.is_empty() {
                    self.doc.mark_side();
                    if let Some(kp) = self.doc.ensure_kp() {
                        kp.anlagen.insert(p.anl.clone(), p.name.clone());
                    }
                    if let Err(e) = sidecar_save(self) {
                        note = format!(" ({e})");
                    }
                }
                self.view.clear_selection();
                self.doc.touch_all();
                let list = nums.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
                let place = if p.ort.is_empty() { String::new() } else { format!(" +{}", p.ort) };
                let ch = self.doc.page_nums();
                Ok(self.done_out(format!("Anlage ={}{place} angelegt: Blätter {list}.{note}", p.anl), nums, ch))
            }
        }
    }

    /// Changes `=plant` and/or `+place` for the pages `from..=to`; the tags of the devices on them follow.
    pub fn plant_change(&mut self, from: i64, to: i64, anl: Option<String>, ort: Option<String>) -> Result<StructOut, String> {
        self.guard_project()?;
        let s = self.doc.session.as_ref().expect("guard_project checked the project");
        let c = st::check_plant_change(s, from, to, anl.as_deref(), ort.as_deref())?;
        let before = st::settings_of(s, &c.targets);
        self.doc.checkpoint();
        let r = self.doc.session.as_mut().expect("guard_project checked the project").change_anl_ort(from, to, c.anl.as_deref(), c.ort.as_deref());
        match r {
            Err(e) => {
                self.rollback();
                Err(format!("Anlage/Ort konnten nicht geändert werden: {e}"))
            }
            Ok(tags) => {
                let after = st::settings_of(self.doc.session.as_ref().expect("guard_project checked the project"), &c.targets);
                if before == after && tags == 0 {
                    self.doc.drop_checkpoint();
                    return Ok(self.done_out("Anlage/Ort: alles stand schon so.", vec![], vec![]));
                }
                self.view.clear_selection();
                self.doc.touch_all();
                let n = before.iter().zip(&after).filter(|(a, b)| a != b).count();
                let ch = self.doc.page_nums();
                Ok(self.done_out(format!("Anlage/Ort geändert: {n} Blätter, {tags} Kennzeichen."), c.targets, ch))
            }
        }
    }

    /// Sets the levels: empty values remove the entry. Plant model, no undo step.
    pub fn levels_set(&mut self, plants: &[PlantLevel], places: &[PlaceLevel]) -> Result<String, String> {
        self.guard()?;
        st::check_levels(plants, places)?;
        let Some(kp) = self.doc.ensure_kp() else { return Err("Kein Schema geöffnet.".into()) };
        if !st::set_levels(kp, plants, places) {
            return Ok("Ebenen unverändert.".into());
        }
        sidecar_save(self)?;
        self.doc.gen += 1;
        Ok("Ebenen gespeichert: erscheinen in Geräteliste, Bauteilliste und Datenpunktliste.".into())
    }

    /// Changes title, `=plant`, `+place` and index of a page (one undo step). If plant or place change, the tags of
    /// the devices on the page follow.
    pub fn page_props_set(&mut self, num: i64, patch: &PagePatch) -> Result<StructOut, String> {
        self.guard_project()?;
        let cur = self.doc.page_props(num).ok_or_else(|| format!("Blatt {num} gibt es nicht."))?;
        let c = st::plan_props(&cur, patch)?;
        if c.is_empty() {
            return Ok(self.done_out("Blatt unverändert.", vec![num], vec![]));
        }
        self.doc.checkpoint();
        match st::apply_props(self.doc.session.as_mut().expect("guard_project checked the project"), num, &c) {
            Err(e) => {
                self.rollback();
                Err(format!("Blatt konnte nicht geändert werden: {e}"))
            }
            Ok(()) => {
                self.doc.touch_all();
                let ch = self.doc.page_nums();
                Ok(self.done_out(format!("Blatt {num} geändert."), vec![num], ch))
            }
        }
    }

    /// Chooses the page kind: `auto`, `elektro` or `prinzip`. Kept in the plant model, no undo step.
    pub fn sheet_kind_set(&mut self, num: i64, kind: &str) -> Result<StructOut, String> {
        self.guard()?;
        let k = st::parse_kind(kind)?;
        if self.doc.session.as_ref().and_then(|s| s.doc(num)).is_none() {
            return Err(format!("Blatt {num} gibt es nicht."));
        }
        let _ = self.doc.ensure_kp();
        let (Some(kp), Some(s)) = (self.doc.kp.as_mut(), self.doc.session.as_mut()) else { return Err("Kein Schema geöffnet.".into()) };
        if sheetkind::choice(kp, num) == k {
            return Ok(self.done_out(format!("Blatt {num}: Blattart war schon {}.", k.label()), vec![num], vec![]));
        }
        sheetkind::set_kind(kp, s, num, k);
        sidecar_save(self)?;
        self.doc.touch(num);
        Ok(self.done_out(format!("Blatt {num}: Blattart {}.", k.label()), vec![num], vec![num]))
    }

    /// The chosen page kind moves with the page (`to`) or is dropped (`None`, page removed).
    pub(crate) fn sheet_kind_follow(&mut self, from: i64, to: Option<i64>) {
        let Some(kp) = self.doc.kp.as_mut() else { return };
        let Some(k) = kp.sheet_kinds.remove(&from) else { return };
        if let Some(t) = to {
            kp.sheet_kinds.insert(t, k);
        }
        if let Some(s) = self.doc.session.as_mut() {
            sheetkind::apply(kp, s);
        }
        let _ = sidecar_save(self);
    }

    /// The copy of a page gets the same page kind as the original (if set by hand there).
    pub(crate) fn sheet_kind_copy(&mut self, from: i64, to: i64) {
        let Some(kp) = self.doc.kp.as_mut() else { return };
        let Some(k) = kp.sheet_kinds.get(&from).cloned() else { return };
        kp.sheet_kinds.insert(to, k);
        if let Some(s) = self.doc.session.as_mut() {
            sheetkind::apply(kp, s);
        }
        let _ = sidecar_save(self);
    }

    /// Page numbers of the plant model follow a moved (`to`) or removed (`None`) page. Belongs to the same undo step
    /// (`mark_side`).
    pub(crate) fn plant_pages_follow(&mut self, from: i64, to: Option<i64>) {
        let Some(kp) = self.doc.kp.as_mut() else { return };
        if st::pages_follow(kp, from, to) {
            let _ = sidecar_save(self);
        }
    }
}

impl Document {
    /// Saves the page as a document of its own (`.ewd`). No undo step, the schematic stays.
    pub fn save_template(&self, num: i64, path: &Path) -> Result<PathBuf, String> {
        let Some(s) = self.session.as_ref() else { return Err("Kein Schema geöffnet.".into()) };
        let target = template_target(path);
        if let Some(dir) = target.parent().filter(|p| !p.as_os_str().is_empty() && !p.is_dir()) {
            return Err(format!("Der Ordner {} gibt es nicht.", dir.display()));
        }
        s.save_page_as_template(num, &target).map_err(|e| format!("Vorlage konnte nicht gesichert werden: {e}"))?;
        Ok(target)
    }

    /// Plants and places of the schematic with their levels from the plant model.
    pub fn levels(&self) -> LevelsInfo {
        st::levels(self.session.as_ref(), &self.kp.clone().unwrap_or_default())
    }

    pub fn page_props(&self, num: i64) -> Option<PageProps> {
        st::page_props(self.session.as_ref()?, self.kp.as_ref(), num)
    }

    /// Default form: the company's, else the first `.ewp` of the forms.
    fn default_form_path(&self) -> String {
        if let Some(f) = CompanyProfile::load(&company_dir()).and_then(|p| p.form).filter(|f| f.is_file()) {
            return f.display().to_string();
        }
        let forms = crate::plant::pages::forms();
        forms.iter().find(|f| f.name.ends_with(".ewp")).or_else(|| forms.first()).map(|f| f.path.clone()).unwrap_or_default()
    }

    pub fn structure_info(&self) -> StructureInfo {
        let (forms, default_form) = if self.session.is_some() { (crate::plant::pages::forms(), self.default_form_path()) } else { (vec![], String::new()) };
        st::structure_info(self.session.as_ref(), self.kp.as_ref(), forms, default_form)
    }
}

// ------------------------------------------------------------------ Commands

/// `proj.plant.new`: `anl=H12;ort=SGK01;name=Heizgruppe Nord;erstes=100;blaetter=Titel1|Titel2;formular=<path>`.
/// Without `blaetter` the trade's pages apply (`gewerk=H`), without `formular` the default form.
pub fn plant_new_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let info = w.doc.structure_info();
    let anl = get(&a, &["anl", "anlage", ""]).map(str::to_string).unwrap_or_else(|| info.suggest_anl.clone());
    let trade = get(&a, &["gewerk"]).map(|g| g.trim().to_uppercase());
    let titles: Vec<String> = match get(&a, &["blaetter", "blätter", "titel"]) {
        Some(t) => t.split('|').map(|s| s.to_string()).collect(),
        None => {
            let letter = trade.unwrap_or_else(|| code(&anl, '=').chars().next().map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_default());
            match info.trades.iter().find(|t| t.letter == letter) {
                Some(t) => t.sheets.iter().map(|s| s.to_string()).collect(),
                None => return out(w, false, "Blätter fehlen: „blaetter=Titel1|Titel2“ angeben oder ein Gewerk (H, L, K, S, E, G).", vec![]),
            }
        }
    };
    let first = match get(&a, &["erstes", "first", "von"]) {
        Some(v) => match v.trim().parse::<i64>() {
            Ok(n) => n,
            Err(_) => return out(w, false, format!("Erstes Blatt „{v}“ ist keine Zahl."), vec![]),
        },
        None => info.suggest_first,
    };
    let form = get(&a, &["formular", "form"]).map(str::to_string).unwrap_or(info.default_form);
    let p = PlantNew { anl, ort: get(&a, &["ort"]).unwrap_or("").to_string(), name: get(&a, &["name", "bezeichnung"]).unwrap_or("").to_string(), first, titles, form };
    match w.plant_new(p) {
        Ok(o) => out(w, true, o.message, o.changed),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `proj.plant.change`: `von=100;bis=199;anl=H13;ort=SGK02` (only the given parts change).
pub fn plant_change_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let num = |keys: &[&str]| -> Result<Option<i64>, String> {
        match get(&a, keys) {
            None => Ok(None),
            Some(v) => v.trim().parse::<i64>().map(Some).map_err(|_| format!("„{v}“ ist keine Blattnummer.")),
        }
    };
    let (from, to) = match (num(&["von", "from"]), num(&["bis", "to"]), num(&["blatt", "page"])) {
        (Ok(f), Ok(t), Ok(b)) => match (f.or(b), t.or(b)) {
            (Some(f), Some(t)) => (f, t),
            _ => return out(w, false, "Blätter fehlen: „von=100;bis=199“ oder „blatt=12“.", vec![]),
        },
        (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return out(w, false, e, vec![]),
    };
    match w.plant_change(from, to, get(&a, &["anl", "anlage"]).map(str::to_string), get(&a, &["ort"]).map(str::to_string)) {
        Ok(o) => out(w, true, o.message, o.changed),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `proj.levels`: without an argument the levels as a message; else `name:H12=Heizgruppe;fn:H12=0100;ort:SGK01=B1.E2`.
pub fn levels_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.doc.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let info = w.doc.levels();
    let a = parse_args(arg);
    if a.is_empty() {
        let p: Vec<String> = info
            .plants
            .iter()
            .map(|p| format!("={} {}{}", p.anl, if p.name.is_empty() { "–" } else { &p.name }, if p.function.is_empty() { String::new() } else { format!(" (=={})", p.function) }))
            .collect();
        let o: Vec<String> = info.places.iter().map(|o| format!("+{}{}", o.ort, if o.parent.is_empty() { String::new() } else { format!(" (++{})", o.parent) })).collect();
        return out(
            w,
            true,
            format!("Ebenen: Anlagen {}, Orte {}. Beispiel: {}", if p.is_empty() { "–".into() } else { p.join(", ") }, if o.is_empty() { "–".into() } else { o.join(", ") }, info.example),
            vec![],
        );
    }
    let (mut plants, mut places) = (info.plants, info.places);
    for (k, v) in &a {
        // "name:H12" → key and target (parse_args lowered the case, codes compare case-blind)
        let Some((what, key)) = k.split_once(':') else { return out(w, false, format!("„{k}“: erwartet name:Anlage, fn:Anlage oder ort:Ort."), vec![]) };
        let key = key.trim().trim_start_matches(['=', '+']);
        match what {
            "name" | "fn" | "funktion" => match plants.iter_mut().find(|p| p.anl.eq_ignore_ascii_case(key)) {
                Some(p) => {
                    if what == "name" {
                        p.name = v.clone();
                    } else {
                        p.function = v.clone();
                    }
                }
                None => return out(w, false, format!("Anlage ={key} gibt es in diesem Schema nicht."), vec![]),
            },
            "ort" | "parent" => match places.iter_mut().find(|o| o.ort.eq_ignore_ascii_case(key)) {
                Some(o) => o.parent = v.clone(),
                None => return out(w, false, format!("Ort +{key} gibt es in diesem Schema nicht."), vec![]),
            },
            other => return out(w, false, format!("„{other}“ kennt der Befehl nicht (name, fn, ort)."), vec![]),
        }
    }
    match w.levels_set(&plants, &places) {
        Ok(m) => out(w, true, m, vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `sheet.props`: `blatt=12;titel=…;anl=…;ort=…;index=…`; without a page the shown one.
pub fn sheet_props_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let num = match get(&a, &["blatt", "page"]) {
        Some(v) => match v.trim().parse::<i64>() {
            Ok(n) => n,
            Err(_) => return out(w, false, format!("„{v}“ ist keine Blattnummer."), vec![]),
        },
        None => current_page(w),
    };
    let patch = PagePatch {
        title: get(&a, &["titel", "title"]).map(str::to_string),
        anl: get(&a, &["anl", "anlage"]).map(str::to_string),
        ort: get(&a, &["ort"]).map(str::to_string),
        idx: get(&a, &["index", "idx"]).map(str::to_string),
    };
    if patch.title.is_none() && patch.anl.is_none() && patch.ort.is_none() && patch.idx.is_none() {
        return match w.doc.page_props(num) {
            Some(p) => out(w, true, format!("Blatt {}: „{}“, ={}, +{}, Index {}, {}", p.num, p.title, p.anl, p.ort, if p.idx.is_empty() { "–" } else { &p.idx }, p.shown), vec![]),
            None => out(w, false, format!("Blatt {num} gibt es nicht."), vec![]),
        };
    }
    match w.page_props_set(num, &patch) {
        Ok(o) => out(w, true, o.message, o.changed),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `sheet.kind`: `blatt=12;art=auto|elektro|prinzip`.
pub fn sheet_kind_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let num = match get(&a, &["blatt", "page"]).map(|v| v.trim().parse::<i64>()) {
        Some(Ok(n)) => n,
        Some(Err(_)) => return out(w, false, "Blattnummer ist keine Zahl.", vec![]),
        None => current_page(w),
    };
    let Some(kind) = get(&a, &["art", "kind", ""]) else { return out(w, false, "Blattart fehlt: art=auto, elektro oder prinzip.", vec![]) };
    match w.sheet_kind_set(num, kind) {
        Ok(o) => out(w, true, o.message, o.changed),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `sheet.template`: the argument is the target path (`.ewd`); the shown page is saved (`blatt=N;datei=…` also works).
pub fn sheet_template_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let raw = arg.unwrap_or("").trim();
    let (num, path) = if raw.contains("datei=") {
        let a = parse_args(arg);
        (get(&a, &["blatt", "page"]).and_then(|v| v.trim().parse::<i64>().ok()), get(&a, &["datei", "pfad"]).unwrap_or("").to_string())
    } else {
        (None, raw.to_string())
    };
    if path.is_empty() {
        return out(w, false, "Kein Ziel angegeben.", vec![]);
    }
    let num = num.unwrap_or_else(|| current_page(w));
    // check the path with the `.ewd` extension that is really written
    if template_target(Path::new(&path)).exists() {
        return out(w, false, "Die Datei gibt es schon; sie wird nicht überschrieben.", vec![]);
    }
    match w.doc.save_template(num, Path::new(&path)) {
        Ok(p) => out(w, true, format!("Blatt {num} als Vorlage gesichert: {}", p.display()), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

// ------------------------------------------------------------------ Recently opened

/// A recently opened project.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Recent {
    pub path: String,
    pub name: String,
    /// time of opening (Unix seconds)
    pub when: u64,
    /// the folder or file still exists
    #[serde(default, skip_deserializing)]
    pub exists: bool,
}

const RECENT_MAX: usize = 12;
static RECENT_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Changes where the list is kept, for tests and special cases (`None`: `%APPDATA%\SchemaGPT\zuletzt.json`).
pub fn set_recent_file(file: Option<PathBuf>) {
    *RECENT_FILE.lock().unwrap_or_else(|e| e.into_inner()) = file;
}

fn recent_file() -> Option<PathBuf> {
    if let Some(f) = RECENT_FILE.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Some(f);
    }
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("SchemaGPT").join("zuletzt.json"))
}

fn same_path(a: &str, b: &str) -> bool {
    let n = |s: &str| s.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    n(a) == n(b)
}

/// Reads the list from `file` (newest first); a missing or broken file gives an empty list.
pub fn recent_read(file: &Path) -> Vec<Recent> {
    let mut v: Vec<Recent> = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    v.truncate(RECENT_MAX);
    for r in &mut v {
        r.exists = Path::new(&r.path).exists();
    }
    v
}

fn recent_write(file: &Path, list: &[Recent]) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let tmp = file.with_extension("json.tmp");
    let data = serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, data).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, file).map_err(|e| format!("{}: {e}", file.display()))
}

/// Puts `path` at the start of the list in `file` (duplicates disappear, at most twelve stay).
pub fn recent_add_to(file: &Path, path: &Path, now: u64) -> Result<(), String> {
    let p = path.display().to_string();
    let mut list: Vec<Recent> = recent_read(file);
    list.retain(|r| !same_path(&r.path, &p));
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| p.clone());
    list.insert(0, Recent { path: p, name, when: now, exists: true });
    list.truncate(RECENT_MAX);
    recent_write(file, &list)
}

/// Takes an entry out of the list in `file` (`None`: clear the whole list).
pub fn recent_remove_from(file: &Path, path: Option<&str>) -> Result<(), String> {
    let mut list = recent_read(file);
    match path {
        Some(p) => list.retain(|r| !same_path(&r.path, p)),
        None => list.clear(),
    }
    recent_write(file, &list)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn recent_list() -> Vec<Recent> {
    recent_file().map(|f| recent_read(&f)).unwrap_or_default()
}

/// Remembers an opened project. Paths in the temp folder (tests, drafts) are left out, unless
/// the list location is set explicitly. Errors do not matter and stay silent.
pub fn recent_add(path: &Path) {
    let explicit = RECENT_FILE.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    if !explicit && (path.starts_with(std::env::temp_dir()) || in_dev_tree(path)) {
        return;
    }
    if let Some(f) = recent_file() {
        let _ = recent_add_to(&f, path, unix_now());
    }
}

/// Is `path` in the test data or the build folder of the source tree (tests, working copies while developing)? Those
/// do not belong in the user's list.
fn in_dev_tree(path: &Path) -> bool {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let Ok(p) = path.canonicalize() else { return false };
    ["testdata", "target"].iter().any(|d| root.join(d).canonicalize().is_ok_and(|b| p.starts_with(b)))
}

pub fn recent_remove(path: Option<&str>) -> Result<(), String> {
    match recent_file() {
        Some(f) => recent_remove_from(&f, path),
        None => Ok(()),
    }
}
