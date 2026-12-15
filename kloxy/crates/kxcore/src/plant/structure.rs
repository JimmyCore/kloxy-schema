//! Plant, page and levels as commands, on either store; the checks are in `kxplant::structure`, the sheet operations
//! in the book of the model (`kxmodel::edit::Book`) and `kxsdk::project::sheetkind`:
//!
//! * `proj.plant.new` (Neue Anlage): create the pages of a plant `=H12` (with place `+SGK01`) by trade.
//! * `proj.plant.change` (Anlage/Ort ändern): `=plant` and `+place` for pages from to; the devices follow.
//! * `proj.levels` (Ebenen): `==function` per plant and `++place` per place after IEC 81346 (plant model only).
//! * `sheet.props` (Blatt-Eigenschaften): title, `=plant`, `+place`, index of a page.
//! * `sheet.kind` (Blattart): automatic, electrical, principle; `sheet.template` (save a page as a document of its own).
//!
//! Changes to the schematic are one undo step. Where a kloxy project keeps its own record (names of plants and
//! places, kind of a sheet) the change is part of that step. On EWF the levels, the page kind and the plant names are
//! in the plant model (`<Name>.kx.json`); the levels and the page kind are no undo step there.
//! Command arguments are text: `key=value` separated by `;`, lists within a value with `|`.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::docs::projdata::sidecar_changed;
use crate::out::{current_page, out};
use crate::workspace::Document;
use crate::workspace::{Workspace, WorkspaceInfo};
use kxmodel::edit::{Book, SheetEdit};
use kxplant::structure::{self as st, code, template_target, LevelsInfo, PagePatch, PageProps, PageRow, PageSource, PlaceLevel, PlantLevel, PlantNew, StructureInfo};
use kxsdk::project::sheetkind::{self, SheetKind};
use kxsdk::project::sidecar::KProject;
use serde::Serialize;
use std::path::{Path, PathBuf};

pub use crate::docs::recent::{recent_add, recent_add_to, recent_list, recent_read, recent_remove, recent_remove_from, set_recent_file, Recent};

/// Answer of a change: message, affected pages and the new page list (with revision and flags).
#[derive(Serialize)]
pub struct StructOut {
    pub message: String,
    pub pages: Vec<i64>,
    pub changed: Vec<i64>,
    pub info: WorkspaceInfo,
}

impl Workspace {
    fn done_out(&self, message: impl Into<String>, pages: Vec<i64>, changed: Vec<i64>) -> StructOut {
        StructOut { message: message.into(), pages, changed, info: self.info() }
    }

    /// Creates the pages of a new plant (one undo step). The plant name goes into the plant model.
    pub fn plant_new(&mut self, p: PlantNew) -> Result<StructOut, String> {
        self.doc.guard_project()?;
        let p = st::check_plant_new(&p)?;
        let form = st::read_form(&p.form)?;
        let added = if self.doc.session.is_none() {
            // the plant name is part of the same step
            self.doc.edit_kloxy(p.first, false, |k| {
                let nums = st::add_plant(k, &p, &form)?;
                if !p.name.is_empty() {
                    let mut levels = k.levels().clone();
                    levels.plant_names.insert(p.anl.clone(), p.name.clone());
                    k.set_levels(levels);
                }
                Ok(nums)
            })
        } else {
            self.doc.edit(p.first, |s| st::add_plant(s, &p, &form))
        };
        let nums = added.map_err(|e| format!("Anlage konnte nicht angelegt werden: {e}"))?.value;
        if !p.name.is_empty() && self.doc.session.is_some() {
            self.doc.mark_side();
            if let Some(kp) = self.doc.ensure_kp() {
                kp.anlagen.insert(p.anl.clone(), p.name.clone());
            }
            sidecar_changed(&self.doc);
        }
        self.view.clear_selection();
        self.doc.touch_all();
        let list = nums.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
        let place = if p.ort.is_empty() { String::new() } else { format!(" +{}", p.ort) };
        let ch = self.doc.page_nums();
        Ok(self.done_out(format!("Anlage ={}{place} angelegt: Blätter {list}.", p.anl), nums, ch))
    }

    /// Changes `=plant` and/or `+place` for the pages `from..=to`; the tags of the devices on them follow.
    pub fn plant_change(&mut self, from: i64, to: i64, anl: Option<String>, ort: Option<String>) -> Result<StructOut, String> {
        self.doc.guard_project()?;
        let rows = self.doc.page_rows();
        let c = st::check_plant_change(&rows, from, to, anl.as_deref(), ort.as_deref())?;
        let (before, devices) = (st::places_of(&rows, &c.targets), self.doc.devices());
        let edit = self.doc.edit(c.targets[0], |s| {
            let sheets = c.targets.iter().filter_map(|n| s.open_sheet(*n)).collect();
            s.apply_sheet(&SheetEdit::SetPlace { sheets, plant: c.anl.clone(), place: c.ort.clone() })
        });
        edit.map_err(|e| format!("Anlage/Ort konnten nicht geändert werden: {e}"))?;
        let after = st::places_of(&self.doc.page_rows(), &c.targets);
        let tags = st::devices_moved(&devices, &self.doc.devices());
        if before == after && tags == 0 {
            return Ok(self.done_out("Anlage/Ort: alles stand schon so.", vec![], vec![]));
        }
        self.view.clear_selection();
        self.doc.touch_all();
        let n = before.iter().zip(&after).filter(|(a, b)| a != b).count();
        let ch = self.doc.page_nums();
        Ok(self.done_out(format!("Anlage/Ort geändert: {n} Blätter, {tags} Kennzeichen."), c.targets, ch))
    }

    /// Changes title, `=plant`, `+place` and index of a page (one undo step). If plant or place change, the tags of
    /// the devices on the page follow.
    pub fn page_props_set(&mut self, num: i64, patch: &PagePatch) -> Result<StructOut, String> {
        self.doc.guard_project()?;
        let cur = self.doc.page_props(num).ok_or_else(|| format!("Blatt {num} gibt es nicht."))?;
        let c = st::plan_props(&cur, patch)?;
        if c.is_empty() {
            return Ok(self.done_out("Blatt unverändert.", vec![num], vec![]));
        }
        self.doc.edit(num, |s| st::apply_props(s, num, &c)).map_err(|e| format!("Blatt konnte nicht geändert werden: {e}"))?;
        self.doc.touch_all();
        let ch = self.doc.page_nums();
        Ok(self.done_out(format!("Blatt {num} geändert."), vec![num], ch))
    }

    /// Chooses the page kind: `auto`, `elektro` or `prinzip`. A kloxy sheet keeps it in its head, one undo step; on
    /// EWF it is kept in the plant model, no undo step.
    pub fn sheet_kind_set(&mut self, num: i64, kind: &str) -> Result<StructOut, String> {
        self.doc.guard()?;
        let k = st::parse_kind(kind)?;
        let exists = match &self.doc.session {
            Some(s) => s.doc(num).is_some(),
            None => self.doc.sheet_id(num).is_some(),
        };
        if !exists {
            return Err(format!("Blatt {num} gibt es nicht."));
        }
        if self.doc.sheet_choice(num) == k {
            return Ok(self.done_out(format!("Blatt {num}: Blattart war schon {}.", k.label()), vec![num], vec![]));
        }
        if self.doc.session.is_none() {
            let chosen = match k {
                SheetKind::Auto => None,
                SheetKind::Electrical => Some(kxmodel::SheetKind::Electrical),
                SheetKind::Principle => Some(kxmodel::SheetKind::Principle),
            };
            let sheet = self.doc.sheet_id(num).ok_or_else(|| format!("Blatt {num} gibt es nicht."))?;
            self.doc.edit_kloxy(num, false, |p| p.set_sheet_kind(sheet, chosen)).map_err(|e| e.to_string())?;
        } else {
            let _ = self.doc.ensure_kp();
            let (Some(kp), Some(s)) = (self.doc.kp.as_mut(), self.doc.session.as_mut()) else { return Err("Kein Schema geöffnet.".into()) };
            sheetkind::set_kind(kp, s, num, k);
            sidecar_changed(&self.doc);
            self.doc.touch(num);
        }
        Ok(self.done_out(format!("Blatt {num}: Blattart {}.", k.label()), vec![num], vec![num]))
    }
}

/// The names of a kloxy project as a plant model, to run the rules of the levels on.
pub(crate) fn names_of(levels: &kxkxp::file::Levels) -> KProject {
    KProject { anlagen: levels.plant_names.clone(), functions: levels.plant_functions.clone(), locations: levels.place_parents.clone(), ..Default::default() }
}

/// The names of a plant model as the record of a kloxy project.
pub(crate) fn levels_of(kp: &KProject) -> kxkxp::file::Levels {
    kxkxp::file::Levels { plant_names: kp.anlagen.clone(), plant_functions: kp.functions.clone(), place_parents: kp.locations.clone() }
}

impl Document {
    /// Where a sheet template of this document goes: `.ewd` for an EWF project, `.kxt` for a kloxy project.
    pub(crate) fn template_file(&self, path: &Path) -> PathBuf {
        if self.session.is_some() {
            return template_target(path);
        }
        let ext = kxkxp::template::EXTENSION;
        match path.extension().and_then(|e| e.to_str()) {
            Some(e) if e.eq_ignore_ascii_case(ext) => path.to_path_buf(),
            Some(e) if e.eq_ignore_ascii_case("ewd") => path.with_extension(ext),
            _ => {
                let mut name = path.as_os_str().to_owned();
                name.push(format!(".{ext}"));
                PathBuf::from(name)
            }
        }
    }

    /// Saves the page as a sheet template of its own: an `.ewd` document on an EWF project, a `.kxt` on a kloxy project.
    /// No undo step, the schematic stays.
    pub fn save_template(&self, num: i64, path: &Path) -> Result<PathBuf, String> {
        let target = self.template_file(path);
        if let Some(dir) = target.parent().filter(|p| !p.as_os_str().is_empty() && !p.is_dir()) {
            return Err(format!("Der Ordner {} gibt es nicht.", dir.display()));
        }
        if self.session.is_none() {
            let mut view = self.kloxy.as_ref().ok_or("Kein Schema geöffnet.")?.read_view();
            let sheet = kxmodel::edit::Book::open_sheet(&mut view, num).ok_or_else(|| format!("Blatt {num} gibt es nicht."))?;
            let template = kxkxp::template::SheetTemplate::capture(&mut view, sheet).ok_or_else(|| format!("Blatt {num} gibt es nicht."))?;
            template.save(&target).map_err(|e| format!("Blattvorlage konnte nicht gesichert werden: {e}"))?;
            return Ok(target);
        }
        let Some(s) = self.session.as_ref() else { return Err("Kein Schema geöffnet.".into()) };
        s.save_page_as_template(num, &target).map_err(|e| format!("Blattvorlage konnte nicht gesichert werden: {e}"))?;
        Ok(target)
    }

    /// The head of page `num` as the book keeps it, on either store (an EWF page need not be loaded).
    pub(crate) fn page_head(&self, num: i64) -> kxmodel::edit::HeadData {
        match (&self.session, &self.kloxy) {
            (Some(s), _) => {
                s.page_settings(num).map(|p| kxmodel::edit::HeadData { title: p.title, plant: p.anl, place: p.ort, index: p.idx, created: s.page_created(num).unwrap_or_default() }).unwrap_or_default()
            }
            (None, Some(k)) => k.sheet_numbered(num).and_then(|id| Book::head(k, id)).unwrap_or_default(),
            _ => Default::default(),
        }
    }

    /// The sheet `num` of the book with its head.
    fn page_row(&self, num: i64) -> Option<PageRow> {
        let info = self.book()?.sheets().into_iter().find(|i| i.number == num)?;
        Some(PageRow { head: self.page_head(num), info })
    }

    /// The sheets of the book with their heads, in page order.
    pub(crate) fn page_rows(&self) -> Vec<PageRow> {
        let Some(book) = self.book() else { return Vec::new() };
        book.sheets().into_iter().map(|info| PageRow { head: self.page_head(info.number), info }).collect()
    }

    /// The kind the person chose for page `num`; `None` while it is estimated from the drawing.
    pub(crate) fn chosen_kind(&self, num: i64) -> Option<kxmodel::SheetKind> {
        match self.sheet_choice(num) {
            SheetKind::Auto => None,
            SheetKind::Electrical => Some(kxmodel::SheetKind::Electrical),
            SheetKind::Principle => Some(kxmodel::SheetKind::Principle),
        }
    }

    /// The kind the user chose for page `num`; `Auto` while it is estimated from the drawing.
    pub(crate) fn sheet_choice(&self, num: i64) -> SheetKind {
        match &self.session {
            Some(_) => self.kp.as_ref().map(|k| sheetkind::choice(k, num)).unwrap_or_default(),
            None => match self.model(num).map(|m| m.kind) {
                Some(kxmodel::Known { value: kxmodel::SheetKind::Electrical, origin: kxmodel::Origin::Set }) => SheetKind::Electrical,
                Some(kxmodel::Known { value: kxmodel::SheetKind::Principle, origin: kxmodel::Origin::Set }) => SheetKind::Principle,
                _ => SheetKind::Auto,
            },
        }
    }

    /// The names of plants and places: from the plant model on EWF, from the project on kloxy.
    pub(crate) fn level_names(&self) -> KProject {
        match &self.kloxy {
            Some(k) if self.session.is_none() => names_of(k.levels()),
            _ => self.kp.clone().unwrap_or_default(),
        }
    }

    /// Plants and places of the schematic with their levels from the plant model.
    pub fn levels(&self) -> LevelsInfo {
        st::levels(&self.page_rows(), &self.level_names())
    }

    pub fn page_props(&self, num: i64) -> Option<PageProps> {
        let row = self.page_row(num)?;
        let header = self.header(num)?;
        let shown = if self.is_principle_sheet(num) {
            "prinzip"
        } else if self.model(num).is_some_and(|m| !m.tables.is_empty()) {
            "liste"
        } else {
            "elektro"
        };
        let plant_names = self.level_names().anlagen;
        Some(st::page_props(&PageSource { row: &row, header: &header, shown, choice: self.sheet_choice(num), plant_names: &plant_names, is_project: self.has_project() }))
    }

    /// Default form of a new circuit diagram sheet: the one the company standard gives it, else the first `.ewp` of the forms.
    fn default_form_path(&self) -> String {
        if let Some(f) = self.form_for(kxmodel::form::SheetType::Circuit).filter(|f| f.is_file()) {
            return f.display().to_string();
        }
        let forms = crate::plant::pages::forms();
        forms.iter().find(|f| f.name.ends_with(".ewp")).or_else(|| forms.first()).map(|f| f.path.clone()).unwrap_or_default()
    }

    pub fn structure_info(&self) -> StructureInfo {
        let (forms, default_form) = if self.is_open() { (crate::plant::pages::forms(), self.default_form_path()) } else { (vec![], String::new()) };
        let rows = self.is_open().then(|| self.page_rows());
        st::structure_info(rows.as_deref(), self.has_project(), &self.level_names().anlagen, forms, default_form)
    }

    pub(crate) fn guard(&self) -> Result<(), String> {
        if !self.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        self.proposal.guard()?;
        Ok(())
    }

    pub(crate) fn guard_project(&self) -> Result<(), String> {
        self.guard()?;
        if self.session.as_ref().is_some_and(|s| s.project().is_none()) {
            return Err("Anlagen und Orte gibt es nur in einem Schema, nicht im Einzelblatt.".into());
        }
        Ok(())
    }

    /// Sets the levels: empty values remove the entry. A kloxy project keeps them in its own record, one undo step;
    /// on EWF they are in the plant model, no undo step.
    pub fn levels_set(&mut self, plants: &[PlantLevel], places: &[PlaceLevel]) -> Result<String, String> {
        const UNCHANGED: &str = "Ebenen unverändert.";
        const SAVED: &str = "Ebenen gespeichert: erscheinen in Geräteliste, Bauteilliste und Datenpunktliste.";
        self.guard()?;
        st::check_levels(plants, places)?;
        if self.session.is_none() {
            let mut names = self.level_names();
            if !st::set_levels(&mut names, plants, places) {
                return Ok(UNCHANGED.into());
            }
            let page = self.page_nums().first().copied().unwrap_or(0);
            self.edit_kloxy(page, false, |k| Ok(k.set_levels(levels_of(&names)))).map_err(|e| e.to_string())?;
            return Ok(SAVED.into());
        }
        let Some(kp) = self.ensure_kp() else { return Err("Kein Schema geöffnet.".into()) };
        if !st::set_levels(kp, plants, places) {
            return Ok(UNCHANGED.into());
        }
        sidecar_changed(self);
        self.gen += 1;
        Ok(SAVED.into())
    }

    /// The chosen page kind moves with the page (`to`) or is dropped (`None`, page removed).
    pub(crate) fn sheet_kind_follow(&mut self, from: i64, to: Option<i64>) {
        let Some(kp) = self.kp.as_mut() else { return };
        let Some(k) = kp.sheet_kinds.remove(&from) else { return };
        if let Some(t) = to {
            kp.sheet_kinds.insert(t, k);
        }
        if let Some(s) = self.session.as_mut() {
            sheetkind::apply(kp, s);
        }
        sidecar_changed(self);
    }

    /// Page numbers of the plant model follow a moved (`to`) or removed (`None`) page. Belongs to the same undo step
    /// (`mark_side`).
    pub(crate) fn plant_pages_follow(&mut self, from: i64, to: Option<i64>) {
        let Some(kp) = self.kp.as_mut() else { return };
        if st::pages_follow(kp, from, to) {
            sidecar_changed(self);
        }
    }

    /// The copy of a page gets the same page kind as the original (if set by hand there).
    pub(crate) fn sheet_kind_copy(&mut self, from: i64, to: i64) {
        let Some(kp) = self.kp.as_mut() else { return };
        let Some(k) = kp.sheet_kinds.get(&from).cloned() else { return };
        kp.sheet_kinds.insert(to, k);
        if let Some(s) = self.session.as_mut() {
            sheetkind::apply(kp, s);
        }
        sidecar_changed(self);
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
    if !w.doc.is_open() {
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
    match w.doc.levels_set(&plants, &places) {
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

/// `sheet.template`: the argument is the target path (`.ewd`, on a kloxy schematic `.kxt`); the shown page
/// is saved (`blatt=N;datei=…` also works).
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
    // check the path with the extension that is really written
    if w.doc.template_file(Path::new(&path)).exists() {
        return out(w, false, "Die Datei gibt es schon; sie wird nicht überschrieben.", vec![]);
    }
    match w.doc.save_template(num, Path::new(&path)) {
        Ok(p) => out(w, true, format!("Blatt {num} als Blattvorlage gesichert: {}", p.display()), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}
