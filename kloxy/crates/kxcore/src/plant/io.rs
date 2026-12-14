//! PLC inputs and outputs as commands: choose controllers (I/O modules), assign channels, write I/O sheets, the I/O
//! list for Excel. The domain logic is in `kxplant::io` and `kxewf::session::datapoints`. Parameters come as text in
//! `arg`: `key=value` separated by `;` (keys per function).
//!
//! Changes to the schema are one undo step (rolled back on error, taken away when nothing changed). Changes only to the
//! project file (sidecar `<name>.kx.json`) are no step, but are saved at once.

use crate::base::args::{bare, get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxplant::io::{self as pio, ControllerInfo};
use kxsdk::project::sidecar::{sidecar_path, KProject};
use kxsdk::wiring::linemode::LineMode;
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------ project file (sidecar)

impl crate::workspace::Document {
    /// The plant model: the one of the kloxy project, or the one of the sidecar of an EWF project (`None` while that
    /// does not exist).
    pub fn plant_model(&self) -> Option<&kxmodel::PlantModel> {
        match &self.kloxy {
            Some(k) => Some(k.plant()),
            None => self.kp.as_ref().map(|k| &k.plant),
        }
    }

    /// The open schematic as the store the principle commands read, on either store.
    pub fn store(&self) -> Option<&dyn kxsdk::sync::SyncStore> {
        match (&self.session, &self.kloxy) {
            (Some(s), _) => Some(s),
            (None, Some(k)) => Some(k),
            _ => None,
        }
    }

    /// The project records of an EWF project changed (plant model, settings): they are in memory and the project counts as
    /// unsaved until [`Document::write_sidecar`].
    pub(crate) fn kp_changed(&self) {
        if self.kp.is_some() && self.path.is_some() {
            self.kp_unsaved.set(true);
        }
    }

    /// Saving writes the sidecar of an EWF project when its records changed since the last save. Errors as text.
    pub(crate) fn write_sidecar(&self) -> Result<(), String> {
        if !self.records_unsaved() {
            return Ok(());
        }
        if let (Some(kp), Some(path)) = (self.kp.as_ref(), self.path.as_ref()) {
            let target = sidecar_path(path);
            kp.save(&target).map_err(|e| format!("Projektdatei {} konnte nicht gespeichert werden: {e}", target.display()))?;
        }
        self.records_saved();
        Ok(())
    }

    /// The plant model of the sidecar; when the file is missing it is made with the defaults (`None` without a
    /// schematic). It must be there before anything is written into it.
    pub fn ensure_kp(&mut self) -> Option<&mut KProject> {
        if self.kp.is_none() {
            let s = self.session.as_ref()?;
            let first = s.page_list().first().map(|p| p.0).unwrap_or(0);
            self.kp = Some(KProject::defaults(s, first));
        }
        self.kp.as_mut()
    }
}

/// The project records of the open schematic changed: they are written with the schematic.
pub(crate) fn kp_changed(w: &Workspace) {
    w.doc.kp_changed();
}

/// Drops the cached lists when the plant model changes (they belong to the state of the schema).
pub(crate) fn invalidate(w: &mut Workspace) {
    w.doc.lists.io = None;
    w.doc.lists.nav = None;
    w.doc.lists.problems = None;
    w.doc.gen += 1;
}

/// Controller patterns as the I/O list uses them: those of the project file, otherwise the defaults.
pub fn patterns(w: &Workspace) -> Vec<String> {
    pio::patterns_of(&w.doc.plc_record().controllers)
}

/// All devices of the project with channel pins (see `kxplant::io::controllers`).
pub fn controllers(w: &mut Workspace) -> Vec<ControllerInfo> {
    let pats = patterns(w);
    let Ok(pot) = w.doc.potentials() else { return vec![] };
    let (devs, tag_of) = (w.doc.devices(), |s: kxmodel::PlacementId, page: i64| w.doc.tag_of(s, page));
    pio::controllers(&pio::Wiring { pot: &pot, devs: &devs, tag_of: &tag_of }, &pats)
}

/// Changes the controller patterns of the project with `f`; an EWF project keeps them in its project file (written with the
/// schematic), a kloxy project in its file (one undo step). On an error nothing changes.
fn change_patterns(w: &mut Workspace, f: impl FnOnce(&mut Vec<String>) -> Result<bool, String>) -> Result<bool, String> {
    let mut record = w.doc.plc_record();
    if !f(&mut record.controllers)? {
        return Ok(false);
    }
    if w.doc.session.is_some() {
        if w.doc.ensure_kp().is_none() {
            return Err("Das braucht ein geöffnetes Schema.".into());
        }
        w.doc.put_plc_record(record);
        kp_changed(w);
    } else {
        let page = w.doc.page_nums().first().copied().unwrap_or(0);
        w.doc
            .edit_kloxy(page, false, |k| {
                k.set_plc(record);
                Ok(())
            })
            .map_err(|e| e.to_string())?;
    }
    invalidate(w);
    Ok(true)
}

// ------------------------------------------------------------------ choosing a module (controller)

/// `io.module` (add/change an I/O module): chooses the controllers of the I/O list. A pattern is the name in the symbol
/// or the tag (`-A1`, `DDC`); it is saved in the project file (no undo step). Without own patterns the defaults
/// apply (SPS, DDC, PLC, Regler …); with the first own pattern only the own ones apply.
///
/// `arg`: `aktion=anlegen|aendern|entfernen|liste` (default `anlegen`; without a pattern `liste`), `name=-A1` (the pattern,
/// short: `-A1`), with `aendern` also `neu=-A2`. The dialog shows `controllers(w)` (devices with channels, use) and
/// `patterns(w)` (the patterns that apply).
pub fn io_module(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let name = get(&args, &["name", "muster", "geraet", "gerät", "steuergeraet", "steuergerät"])
        .or_else(|| bare(&args).filter(|b| !matches!(b.to_lowercase().as_str(), "anlegen" | "aendern" | "ändern" | "entfernen" | "liste")))
        .unwrap_or("")
        .trim()
        .to_string();
    let act = get(&args, &["aktion", "action"])
        .map(str::to_lowercase)
        .or_else(|| bare(&args).map(str::to_lowercase).filter(|b| matches!(b.as_str(), "anlegen" | "aendern" | "ändern" | "entfernen" | "liste")))
        .unwrap_or_else(|| if name.is_empty() { "liste".into() } else { "anlegen".into() });
    match act.as_str() {
        "liste" => {
            let list = controllers(w);
            let own = w.doc.plc_record().controllers;
            out(w, true, pio::controllers_message(&own, &list), vec![])
        }
        "anlegen" => {
            if name.is_empty() {
                return out(w, false, "Kein Steuergerät angegeben (Name im Symbol oder Kennzeichen, z. B. -A1).", vec![]);
            }
            let first_own = w.doc.plc_record().controllers.is_empty();
            match change_patterns(w, |own| pio::add_pattern(own, &name)) {
                Err(e) => out(w, false, e, vec![]),
                Ok(false) => out(w, true, format!("„{name}“ ist schon als Steuergerät festgelegt."), vec![]),
                Ok(true) => {
                    let hit: Vec<String> = controllers(w)
                        .into_iter()
                        .filter(|c| pio::pattern_matches(&c.name, &c.tag, std::slice::from_ref(&name)))
                        .map(|c| format!("{} auf Blatt {} ({})", c.tag, c.page, c.counts_text()))
                        .collect();
                    let note = if first_own { " Ab jetzt gelten nur noch die eigenen Muster." } else { "" };
                    let msg = if hit.is_empty() {
                        format!("„{name}“ als Steuergerät festgelegt, aber noch kein Gerät mit Kanal-Anschlüssen (DI1, AO2 …) passt dazu.{note}")
                    } else {
                        format!("Steuergerät „{name}“ festgelegt: {}.{note}", hit.join("; "))
                    };
                    out(w, true, msg, vec![])
                }
            }
        }
        "aendern" | "ändern" => {
            let new = get(&args, &["neu", "new", "nach"]).unwrap_or("").trim().to_string();
            match change_patterns(w, |own| pio::rename_pattern(own, &name, &new).map(|_| true)) {
                Ok(_) => out(w, true, format!("Steuergerät „{name}“ in „{new}“ geändert."), vec![]),
                Err(e) => out(w, false, e, vec![]),
            }
        }
        "entfernen" => match change_patterns(w, |own| pio::remove_pattern(own, &name).map(|_| true)) {
            Ok(_) => {
                let rest = w.doc.plc_record().controllers.is_empty();
                out(w, true, format!("Steuergerät „{name}“ entfernt.{}", if rest { " Es gelten wieder die Vorgaben." } else { "" }), vec![])
            }
            Err(e) => out(w, false, e, vec![]),
        },
        other => out(w, false, format!("Unbekannte Aktion „{other}“ (anlegen, aendern, entfernen, liste)."), vec![]),
    }
}

// ------------------------------------------------------------------ assigning a channel

/// `io.assign` (assign a channel): draws the line from the free channel pin of a controller to a pin of a device on the
/// same sheet. The device is then in the I/O list (it comes from the wiring).
///
/// `arg`: `kanal=-A1:DI3` (controller and pin; also `steuergeraet=-A1;kanal=DI3`), `geraet=-B1` (tag),
/// `anschluss=2` (pin of the device; without it the only free one). A used channel is rejected, naming the device. When
/// the device is on another sheet, nothing is drawn (that needs break points). One undo step. The channels for the
/// dialog come from `controllers(w)` (`used`, `device`).
pub fn io_assign(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if !w.doc.has_project() {
        return out(w, false, "Das braucht ein Projekt mit Geräteliste (Projektschema).", vec![]);
    }
    let args = parse_args(arg);
    let mut ctrl = get(&args, &["steuergeraet", "steuergerät", "modul"]).unwrap_or("").trim().to_string();
    let mut chan = get(&args, &["kanal", "channel"]).or_else(|| bare(&args)).unwrap_or("").trim().to_string();
    if let Some((c, k)) = chan.clone().split_once(':') {
        if ctrl.is_empty() {
            ctrl = c.trim().to_string();
        }
        chan = k.trim().to_string();
    }
    let dev = get(&args, &["geraet", "gerät", "device"]).unwrap_or("").trim().to_string();
    let dpin = get(&args, &["anschluss", "pin"]).unwrap_or("").trim().to_string();
    let pats = patterns(w);
    let pot = match w.doc.potentials() {
        Ok(p) => p,
        Err(e) => return out(w, false, e, vec![]),
    };
    let plan = {
        let (devs, tag_of) = (w.doc.devices(), |s: kxmodel::PlacementId, page: i64| w.doc.tag_of(s, page));
        match pio::plan_assign(&pio::Wiring { pot: &pot, devs: &devs, tag_of: &tag_of }, &pats, &ctrl, &chan, &dev, &dpin) {
            Ok(p) => p,
            Err(e) => return out(w, false, e, vec![]),
        }
    };
    let (cpage, a, b, df) = (plan.page, plan.from, plan.to, plan.device_pin);
    let mode = match w.line_mode() {
        LineMode::Free => LineMode::Ortho,
        m => m,
    };
    let (grid, _) = w.doc.grid_of(cpage);
    let obstacles = if mode == LineMode::Auto {
        let items = w.doc.page_items(cpage);
        w.doc.model(cpage).map(|m| kxsdk::geom::device_frames(&m, &items)).unwrap_or_default()
    } else {
        Vec::new()
    };
    let path = kxsdk::wiring::linemode::route(mode, false, a, b, &obstacles, grid);
    let pieces: Vec<([f64; 2], [f64; 2])> = path.windows(2).filter(|seg| seg[0] != seg[1]).map(|seg| (seg[0], seg[1])).collect();
    // the pieces come first, the junction dots after them
    let new = match w.doc.edit(cpage, |s| Ok(kxsdk::ops::add_wires(s, cpage, &pieces, None, true))) {
        Ok(done) => done.value,
        Err(e) => return out(w, false, e.to_string(), vec![]),
    };
    if new.is_empty() {
        return out(w, false, "Es konnte keine Leitung gezogen werden.", vec![]);
    }
    let dots = new.len().saturating_sub(pieces.len());
    w.doc.touch(cpage);
    w.doc.lists.io = None;
    w.doc.lists.problems = None;
    out(w, true, format!("Kanal {chan} von {ctrl} mit {dev} (Anschluss {df}) verbunden{}.", if dots > 0 { format!(", {dots} Verbindungspunkt(e)") } else { String::new() }), vec![cpage])
}

// ------------------------------------------------------------------ list sheets and Excel

/// Form for new list sheets: the one given, otherwise the first in the forms folder, otherwise an electrical sheet of the
/// project (only size and frame count, the content is replaced).
fn list_form(w: &Workspace, wanted: Option<&str>) -> Result<PathBuf, String> {
    if let Some(f) = wanted.map(str::trim).filter(|f| !f.is_empty()) {
        let p = PathBuf::from(f);
        return if p.is_file() { Ok(p) } else { Err(format!("Formular „{f}“ gibt es nicht.")) };
    }
    if let Some(f) = crate::plant::pages::forms().first() {
        return Ok(PathBuf::from(&f.path));
    }
    let s = w.doc.session.as_ref().ok_or("Kein Schema geöffnet.")?;
    let p = s.project().ok_or("Kein Projekt geöffnet.")?;
    let num = w.info().pages.iter().find(|x| x.kind == "elektro").map(|x| x.num).ok_or("Kein Formular gefunden (Ordner „Formulare“) und kein Elektro-Blatt als Vorlage.")?;
    let f = p.page_path(num);
    if f.is_file() {
        Ok(f)
    } else {
        Err("Kein Formular gefunden (Ordner „Formulare“).".into())
    }
}

/// `io.sheets` (I/O sheets): the I/O list as list sheets at the end of the project (plant, aggregate, data point,
/// function, device with designation, channel, sheet). Running it again replaces the sheets; the sheet numbers are in
/// the project file (`table_pages["io"]`). One undo step. Without data points nothing is written.
///
/// `arg`: optional `form=<path>` (form `.ewp`/`.ewd`), `erstes=<no>` (first new sheet number, otherwise highest + 1).
pub fn io_sheets(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if w.doc.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
        return out(w, false, "Das braucht ein Projekt mit Blättern (Projektschema).", vec![]);
    }
    let args = parse_args(arg);
    let first = match get(&args, &["erstes", "first", "blatt"]).map(str::trim).filter(|s| !s.is_empty()) {
        None => w.doc.next_page_num(),
        Some(s) => match s.parse::<i64>() {
            Ok(n) => n,
            Err(_) => return out(w, false, format!("Blattnummer „{s}“ ist keine Zahl."), vec![]),
        },
    };
    if let Some(f) = get(&args, &["form", "formular"]).filter(|f| !f.trim().is_empty()) {
        if let Err(e) = crate::docs::projdata::path_guard(w, f) {
            return out(w, false, e, vec![]);
        }
    }
    let pats = patterns(w);
    let pts = match pio::data_points(w.doc.session.as_mut().expect("schema open: checked above"), &pats) {
        Ok(p) => p,
        Err(e) => return out(w, false, e, vec![]),
    };
    if pts.is_empty() {
        return out(w, false, "Keine Datenpunkte gefunden. Steuergeräte festlegen (E/A-Modul: Name im Symbol oder Kennzeichen).", vec![]);
    }
    let form = match list_form(w, get(&args, &["form", "formular"])) {
        Ok(f) => f,
        Err(e) => return out(w, false, e, vec![]),
    };
    if w.doc.ensure_kp().is_none() {
        return out(w, false, "Das braucht ein geöffnetes Schema.", vec![]);
    }
    let kp = w.doc.kp.as_ref().expect("plant model there: ensure_kp above");
    let spec = pio::io_table(&pts, kp);
    let existing = kp.table_pages.get("io").cloned().unwrap_or_default();
    w.doc.checkpoint();
    w.doc.mark_side();
    let r = w.doc.session.as_mut().expect("schema open: exec_arg checks is_open before every command").write_table_pages(first, &existing, &spec, &form);
    match r {
        Ok(list) => {
            w.doc.touch_all();
            w.doc.kp.as_mut().expect("plant model there: ensure_kp above").table_pages.insert("io".into(), list.clone());
            kp_changed(w);
            w.doc.lists.io = None;
            let nums = list.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
            out(w, true, format!("E/A-Liste auf Blatt {nums} geschrieben ({} Zeilen). Erneut ausführen ersetzt das Blatt.", spec.rows.len()), w.doc.page_nums())
        }
        Err(e) => {
            w.rollback();
            out(w, false, format!("Blatt konnte nicht geschrieben werden: {e}"), vec![])
        }
    }
}

/// `io.excel` (I/O list as Excel): writes the I/O list as CSV with semicolons and BOM, which Excel opens directly
/// (`Workspace::io_export`; the core cannot write an `.xlsx` file, the extension becomes `.csv`). Changes nothing in
/// the schema. `arg`: target path (`pfad=…` or without a key; a folder takes `<project>_E-A-Liste.csv`); without it the
/// file is beside the schema.
pub fn io_excel(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let given = get(&args, &["pfad", "datei", "path", "ziel"]).or_else(|| bare(&args)).unwrap_or("").trim().to_string();
    // AI calls: only in the allowed folders (without a path the file is beside the schema)
    if !given.is_empty() {
        if let Err(e) = crate::docs::projdata::path_guard(w, &given) {
            return out(w, false, e, vec![]);
        }
    }
    let stem = w.doc.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().trim_end_matches(".ewf").trim_end_matches(".kxs").to_string()).unwrap_or_else(|| "Projekt".into());
    let dir = w.doc.path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    let file_name = format!("{stem}_E-A-Liste.csv");
    let mut target = if given.is_empty() { dir.join(&file_name) } else { PathBuf::from(&given) };
    if target.is_dir() {
        target = target.join(&file_name);
    }
    let ext = target.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let converted = matches!(ext.as_str(), "xlsx" | "xls");
    if ext != "csv" {
        target.set_extension("csv");
    }
    if w.doc.io_rows().is_empty() {
        return out(w, false, "Keine Datenpunkte gefunden: nichts zu exportieren. Steuergeräte festlegen (E/A-Modul).", vec![]);
    }
    match w.doc.io_export(&target) {
        Ok(n) => out(w, true, format!("E/A-Liste exportiert: {n} Zeilen → {}{}", target.display(), if converted { " (Excel-CSV statt .xlsx)" } else { "" }), vec![]),
        Err(e) => out(w, false, format!("Export fehlgeschlagen: {e}"), vec![]),
    }
}
