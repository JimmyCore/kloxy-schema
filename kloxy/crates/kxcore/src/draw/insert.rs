//! Insert and swap as commands: net (rails, own nets), kit (set of parts below the rails), macro,
//! date and swap symbol. Each command is one undo step; if it does nothing the step is taken back.
//! The domain logic is in `kxsdk::wiring::kits` and `kxewf::session` (swap, paste, xref); this file only wires it
//! to the library, the selection and undo.
//!
//! Placing with the pointer (kit, macro): the core gives the plan (`kit_plan`) and the application (`apply_kit_at`,
//! `apply_macro_at`); the tool in `tools.rs` calls them on "move" and "down".

use crate::commands::CommandOut;
use crate::draw::tools::Tool;
use crate::out::{no, ok};
use crate::workspace::{Document, Workspace};
use kxewf::library::SymbolFile;
use kxewf::session::swap::compatible;
use kxewf::session::Session;
use kxmodel::edit::Edit;
use kxsdk::wiring::kits::{busy_heights, crossed_by, plan_missing, rail_geometry, rails_of, strip_context, Rail, KITS, RAIL_SETS};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::rc::Rc;

type P = [f64; 2];

// -------------------------------------------------------------------- Storage (company folder)

/// Folder of the company macros (`<company>/Makros`). The company folder is the standard folder (`kxsdk::standard::company::default_dir`).
pub fn macro_dir() -> PathBuf {
    crate::base::settings::company_dir().join("Makros")
}

/// Folder of the own nets (`<company>/Netze`).
pub fn net_dir() -> PathBuf {
    crate::base::settings::company_dir().join("Netze")
}

/// All `.ewd` files of a folder, sorted by name.
pub fn ewd_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> =
        std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e.eq_ignore_ascii_case("ewd")).unwrap_or(false)).collect()).unwrap_or_default();
    v.sort();
    v
}

/// File for a name: an existing path counts, else `<dir>/<name>.ewd`.
fn resolve_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let direct = Path::new(name);
    if direct.is_file() {
        return Some(direct.to_path_buf());
    }
    let with_ext = if name.to_lowercase().ends_with(".ewd") { dir.join(name) } else { dir.join(format!("{name}.ewd")) };
    with_ext.is_file().then_some(with_ext)
}

fn safe_name(name: &str) -> String {
    name.trim().chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect()
}

// -------------------------------------------------------------------- Library

impl Document {
    /// Terminal symbol for a conductor: N and PE have their own terminals (roles `klemme.n`, `klemme.pe`), the others the
    /// ordinary one.
    fn terminal_for(&mut self, conductor: &str, strip: bool) -> Option<Rc<SymbolFile>> {
        let own = match conductor {
            "N" if strip => self.role_symbol("klemme.n"),
            "PE" if strip => self.role_symbol("klemme.pe"),
            _ => None,
        };
        own.or_else(|| self.terminal_syms().map(|(first, next)| if strip { next } else { first }))
    }

    /// First terminal of a strip (`MKle_X`) and the following ones (`mKle_X`): the roles `klemme.erste` and `klemme.folgende`.
    fn terminal_syms(&mut self) -> Option<(Rc<SymbolFile>, Rc<SymbolFile>)> {
        let (first, next) = self.terminal_infos()?;
        Some((self.book.symbol(&first.1)?, self.book.symbol(&next.1)?))
    }

    /// Draws the missing rails of `set` into the sheet (no undo step, the caller makes it).
    fn put_rails(&mut self, page: i64, set: usize) -> Result<Vec<Rail>, String> {
        self.rails_allowed(page)?;
        let have = self.page_rails(page);
        let g = rail_geometry(self.session.as_mut().ok_or("Kein Schema offen.")?, page);
        let (bx0, bx1) = if have.is_empty() { (g.0, g.1) } else { (have.iter().map(|r| r.x0).fold(f64::MAX, f64::min), have.iter().map(|r| r.x1).fold(f64::MIN, f64::max)) };
        let busy = self.session.as_ref().and_then(|s| s.doc(page)).map(|d| busy_heights(d, bx0, bx1)).unwrap_or_default();
        let missing = plan_missing(set, &have, g, &busy);
        if missing.is_empty() {
            return Ok(missing);
        }
        let (sp, sn) = self.break_symbols().ok_or("Keine Unterbrechungsstellen (Verweis < / >) in der Bibliothek gefunden.")?;
        // ask first: the new places of this sheet would already count otherwise
        let onward: Vec<bool> = missing.iter().map(|r| self.later_carrier(page, &r.name)).collect();
        for r in &missing {
            self.extend_earlier(page, &r.name, &sn);
        }
        let s = self.session.as_mut().ok_or("Kein Schema offen.")?;
        for (r, onward) in missing.iter().zip(onward) {
            kxsdk::ops::add_wires(s, page, &[([r.x0, r.y], [r.x1, r.y])], None, false);
            for (sym, x, next) in [(&sp, r.x0, false), (&sn, r.x1, true)] {
                if next && !onward {
                    continue;
                }
                // the tag of the counterpart on the neighbour sheet, so that the places pair up
                let tag = s.break_tag_for(page, &r.name, next);
                if let Ok(range) = kxsdk::ops::place(s, page, sym, [x, r.y], tag.as_deref()) {
                    // the name of the break point is in its pin (or a text in the symbol)
                    let pin = s.model(page).and_then(|m| m.device_of(*range.first()?)?.texts.iter().find(|t| t.field == kxmodel::Field::Pin || t.field == kxmodel::Field::Label).map(|t| t.id));
                    if let Some(i) = pin {
                        let _ = kxsdk::ops::set_text(s, page, i, &r.name);
                    }
                }
            }
        }
        // connect the break points with the neighbour sheets
        let _ = s.reassign_breaks();
        let _ = s.refresh_cross_refs();
        Ok(missing)
    }

    fn lib_info(&mut self, name: &str, kind: &str) -> Option<(String, PathBuf)> {
        let idx = self.book.index();
        // in the order of the libraries (without a setting: the own ones first), offered before hidden
        let prep = self.book.prepared();
        let pick = |f: &dyn Fn(&kxsdk::tools::SymInfo) -> bool| {
            idx.iter().enumerate().filter(|(_, s)| f(s)).min_by_key(|(i, _)| (prep[*i].off || prep[*i].shadowed_by.is_some(), prep[*i].rank)).map(|(_, s)| s)
        };
        pick(&|s| s.name.trim() == name && s.kind.trim() == kind).or_else(|| pick(&|s| s.name.trim() == name)).map(|s| (s.id.clone(), s.path.clone()))
    }

    /// Symbol of a role (`kxsdk::symbols::roles`) with its file.
    pub(crate) fn role_symbol(&mut self, key: &str) -> Option<Rc<SymbolFile>> {
        let info = self.book.role(key)?;
        self.book.symbol(&info.path)
    }

    /// Break points "Verweis <" and "Verweis >": the roles, else the first fitting kind (own first).
    pub(crate) fn break_symbols(&mut self) -> Option<(Rc<SymbolFile>, Rc<SymbolFile>)> {
        let by_role = (self.book.role("verweis.zurueck"), self.book.role("verweis.vor"));
        if let (Some(a), Some(b)) = by_role {
            if a.pins.len() == 1 && b.pins.len() == 1 {
                return Some((self.book.symbol(&a.path)?, self.book.symbol(&b.path)?));
            }
        }
        let idx = self.book.index();
        let prep = self.book.prepared();
        let pick = |k: &str| {
            let mut c: Vec<_> = idx.iter().enumerate().filter(|(_, s)| s.kind.trim() == k && s.pins.len() == 1).collect();
            // in the order of the libraries (without a setting: the own ones first)
            c.sort_by_key(|(i, _)| (prep[*i].off, prep[*i].rank));
            let c: Vec<_> = c.into_iter().map(|(_, s)| s).collect();
            c.iter().find(|s| s.frame[3] >= 8.0 && !s.name.contains("Kennz")).or(c.first()).map(|s| s.path.clone())
        };
        let (a, b) = (pick("lAbb_prv")?, pick("lAbb_nxt")?);
        Some((self.book.symbol(&a)?, self.book.symbol(&b)?))
    }

    fn page_rails(&self, page: i64) -> Vec<Rail> {
        self.session.as_ref().and_then(|s| s.doc(page)).map(rails_of).unwrap_or_default()
    }

    /// Net and kits make no sense on a cabinet sheet (they would run through the picture).
    fn rails_allowed(&self, page: i64) -> Result<(), String> {
        let doc = self.session.as_ref().and_then(|s| s.doc(page)).ok_or("Kein Blatt gewählt.")?;
        if kxewf::model::sheet(doc).works().next().is_some() {
            return Err("Auf einem Schaltschrank-Blatt gibt es keine Netzschienen und Pakete – bitte ein Schema-Blatt wählen.".into());
        }
        if self.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false) {
            return Err("Auf einem Prinzip-Blatt gibt es keine Netzschienen und Pakete – bitte ein Elektro-Blatt wählen.".into());
        }
        Ok(())
    }

    /// Does a later sheet carry the rail `name` (has it a break point of this potential)? Only then does the rail
    /// continue to the right; otherwise the place would have no counterpart.
    fn later_carrier(&self, page: i64, name: &str) -> bool {
        self.session.as_ref().is_some_and(|s| s.break_pages(name).iter().any(|(p, _)| *p > page))
    }

    /// The nearest earlier sheet with the rail `name` that does not yet continue to the right (so far it was the
    /// last one with this net): it gets its break point to the right where the rail ends free.
    fn extend_earlier(&mut self, page: i64, name: &str, sn: &Rc<SymbolFile>) {
        let Some(s) = self.session.as_mut() else { return };
        let pts = s.break_pages(name);
        let Some(e) = pts.iter().filter(|(p, _)| *p < page).map(|(p, _)| *p).max() else { return };
        if pts.contains(&(e, true)) || s.ensure_loaded(e).is_err() {
            return;
        }
        let Some(r) = s.doc(e).map(rails_of).and_then(|v| v.into_iter().find(|r| r.name == name)) else { return };
        let end = [r.x1, r.y];
        // free: no device connection at the end of the rail
        let taken = s.model(e).is_some_and(|m| m.devices.iter().any(|d| d.pins.iter().any(|p| kxmodel::same(p.at, end))));
        if taken {
            return;
        }
        let tag = s.break_tag_for(e, name, true);
        if let Ok(range) = kxsdk::ops::place(s, e, sn, end, tag.as_deref()) {
            let pin = s.model(e).and_then(|m| m.device_of(*range.first()?)?.texts.iter().find(|t| t.field == kxmodel::Field::Pin || t.field == kxmodel::Field::Label).map(|t| t.id));
            if let Some(i) = pin {
                let _ = kxsdk::ops::set_text(s, e, i, name);
            }
        }
    }
}

// -------------------------------------------------------------------- Net

/// Rail sets for the selection: (name, potentials).
pub fn rail_sets() -> Vec<(&'static str, &'static [&'static str])> {
    RAIL_SETS.to_vec()
}

fn rail_set_index(arg: &str) -> Option<usize> {
    let a = arg.trim();
    if let Ok(i) = a.parse::<usize>() {
        return (i < RAIL_SETS.len()).then_some(i);
    }
    let norm = |s: &str| s.to_lowercase().replace(' ', "");
    RAIL_SETS.iter().position(|(n, _)| norm(n) == norm(a))
}

/// `insert.net`: net rails into the sheet (the sheet of the selection).
/// Argument: number or name of a rail set (`RAIL_SETS`, empty = first) or `own:<name|path>` for an own net
/// from `<company>/Netze/<name>.ewd`.
pub fn insert_net(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let page = w.view.sel_page();
    if !w.doc.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    let a = arg.map(str::trim).unwrap_or("");
    if let Some(name) = a.strip_prefix("own:") {
        return insert_own_net(w, page, name);
    }
    let set = if a.is_empty() {
        0
    } else if let Some(i) = rail_set_index(a) {
        i
    } else if let Some(f) = resolve_file(&net_dir(), a) {
        return insert_own_net(w, page, &f.to_string_lossy());
    } else {
        return no(w, format!("Netz „{a}“ gibt es nicht. Schienensätze: {}.", RAIL_SETS.iter().map(|s| s.0).collect::<Vec<_>>().join(", ")));
    };
    w.doc.checkpoint();
    match w.doc.put_rails(page, set) {
        Ok(r) if r.is_empty() => {
            w.doc.drop_checkpoint();
            no(w, format!("Netz {}: ist auf diesem Blatt schon da.", RAIL_SETS[set].0))
        }
        Ok(new) => {
            w.doc.touch_all();
            let crossed = w.doc.session.as_ref().and_then(|s| s.doc(page)).map(|d| crossed_by(d, &new)).unwrap_or(0);
            let names: Vec<&str> = new.iter().map(|r| r.name.as_str()).collect();
            let refs =
                if new.iter().all(|r| w.doc.later_carrier(page, &r.name)) { "mit Verweisen auf die Nachbarblätter" } else { "ohne Weiterführung nach rechts: kein späteres Blatt hat dieses Netz" };
            let mut m = format!("Netz {}: {} eingefügt ({refs}).", RAIL_SETS[set].0, names.join(" "));
            if crossed > 0 {
                m.push_str(&format!(" Achtung: Die neuen Schienen laufen durch {crossed} Objekte (Geräte, Texte, Zeichnungen) – Rückgängig nimmt sie zurück."));
            }
            ok(w, m, w.doc.page_nums())
        }
        Err(e) => {
            w.doc.drop_checkpoint();
            no(w, e)
        }
    }
}

/// Inserts an own net (saved net plant) at the place where it was drawn.
fn insert_own_net(w: &mut Workspace, page: i64, name_or_path: &str) -> CommandOut {
    if Path::new(name_or_path.trim()).is_absolute() || name_or_path.contains(['/', '\\']) || name_or_path.contains("..") {
        if let Err(e) = crate::docs::projdata::path_guard(w, name_or_path.trim()) {
            return no(w, e);
        }
    }
    if let Err(e) = w.doc.rails_allowed(page) {
        return no(w, e);
    }
    let Some(path) = resolve_file(&net_dir(), name_or_path) else { return no(w, format!("Eigenes Netz „{}“ nicht gefunden (Ordner {}).", name_or_path.trim(), net_dir().display())) };
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let (clip, net) = match (Session::macro_clipboard(&path), kxewf::doc::Doc::load(&path)) {
        (Ok(c), Ok(d)) => (c, d),
        (Err(e), _) | (_, Err(e)) => return no(w, format!("Netz „{name}“ konnte nicht geladen werden: {e}")),
    };
    // the same rails twice on one sheet would lie on top of each other
    let have = w.doc.page_rails(page);
    let twice: Vec<String> = rails_of(&net).into_iter().filter(|r| have.iter().any(|h| h.name == r.name)).map(|r| r.name).collect();
    if !twice.is_empty() {
        return no(w, format!("Netz „{name}“: Das Blatt hat schon die Schienen {} – bitte auf einem Blatt ohne Netz einsetzen.", twice.join(" ")));
    }
    w.doc.checkpoint();
    let Some(r) = w.doc.session.as_mut().and_then(|s| s.paste(page, &clip, 0.0, 0.0)) else {
        w.doc.drop_checkpoint();
        return no(w, "Einfügen nicht möglich.");
    };
    let s = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
    let tags = s.retag_pasted(page, &r);
    s.number_pasted_terminals(page, &r);
    let fitted = s.fit_breaks(page, &r);
    w.select_ids(page, r);
    w.doc.touch_all();
    let mut m = format!("Netz „{name}“ eingesetzt");
    if tags > 0 {
        m.push_str(&format!(", {tags} Gerät(e) mit neuem Kennzeichen"));
    }
    match fitted {
        Ok(n) if n > 0 => m.push_str(&format!(", {n} Verweis(e) auf die Nachbarblätter abgestimmt.")),
        Err(e) => m.push_str(&format!(". Verweise nicht verbunden: {e}")),
        _ => m.push('.'),
    }
    ok(w, m, w.doc.page_nums())
}

/// Counterpart of `insert.net` (own:) and `insert.macro`: saves the selection (for nets without a selection the sheet without
/// form) as `.ewd`. `dir` = `net_dir()` or `macro_dir()`. No undo step, the schematic stays unchanged.
pub fn save_objects(w: &mut Workspace, dir: &Path, name: &str, whole_page_if_empty: bool) -> CommandOut {
    save_objects_with(w, dir, name, whole_page_if_empty, false)
}

/// Windows does not allow file names like `CON`, `NUL`, `COM1` (not even with an extension): a macro with such a name could
/// not be created or never be deleted again.
fn reserved_name(name: &str) -> bool {
    let stem = name.trim().split('.').next().unwrap_or("").trim().to_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit() && stem.as_bytes()[3] != b'0')
}

/// Like [`save_objects`]; `overwrite`: a file of the same name in the folder is replaced (else refused).
pub fn save_objects_with(w: &mut Workspace, dir: &Path, name: &str, whole_page_if_empty: bool, overwrite: bool) -> CommandOut {
    let page = w.view.sel_page();
    if safe_name(name).is_empty() {
        return no(w, "Kein Name angegeben.");
    }
    if reserved_name(&safe_name(name)) || safe_name(name).ends_with(['.', ' ']) || safe_name(name).chars().any(|c| c.is_control()) || safe_name(name).chars().count() > 100 {
        return no(w, format!("Der Name „{}“ ist als Dateiname nicht möglich (Windows-Gerätename, Punkt oder Leerzeichen am Ende, Steuerzeichen oder zu lang).", safe_name(name)));
    }
    let objs: Vec<kxmodel::ElementId> = if !w.view.selection().is_empty() {
        w.sel_ids()
    } else if whole_page_if_empty {
        let s = w.doc.session.as_ref();
        s.and_then(|s| s.doc(page).zip(s.model(page))).map(|(d, m)| d.objects.iter().zip(&m.order).filter(|(o, _)| !o.is_locked()).map(|(_, id)| *id).collect()).unwrap_or_default()
    } else {
        vec![]
    };
    if objs.is_empty() {
        return no(w, "Erst die Objekte wählen, die gespeichert werden sollen.");
    }
    let path = dir.join(format!("{}.ewd", safe_name(name)));
    if path.exists() && !overwrite {
        return no(w, format!("„{}“ gibt es schon. Zum Ersetzen ueberschreiben=ja angeben (oder einen anderen Namen wählen).", safe_name(name)));
    }
    let r = std::fs::create_dir_all(dir).and_then(|_| w.doc.session.as_ref().map(|s| s.save_macro(page, &objs, &path)).unwrap_or(Ok(0)));
    match r {
        Ok(n) => ok(w, format!("„{}“ gespeichert ({n} Objekte).", safe_name(name)), vec![]),
        Err(e) => no(w, format!("Speichern fehlgeschlagen: {e}")),
    }
}

// -------------------------------------------------------------------- Kit

/// What a kit draws at a place (for the shadow image and for placing).
#[derive(Serialize, Clone, Debug, Default)]
pub struct KitPlan {
    pub kit: usize,
    pub wires: Vec<(P, P)>,
    /// devices: symbol id, insertion point
    pub syms: Vec<(String, P)>,
    /// terminals in order: conductor, point
    pub terms: Vec<(String, P)>,
    /// cable cores to the consumer in the field, left to right (the first carries the cable); empty without a cable
    pub cores: Vec<P>,
    /// rail set that is inserted first (the sheet has no rails yet)
    pub new_rails: Option<usize>,
    /// rails that come into being: name, height, left, right
    pub rails_preview: Vec<(String, f64, f64, f64)>,
}

/// Kits for the selection: (name, hint).
pub fn kits() -> Vec<(&'static str, &'static str)> {
    KITS.iter().map(|k| (k.name, k.tip)).collect()
}

/// Number of a kit from a number or a name.
pub fn kit_index(arg: &str) -> Option<usize> {
    let a = arg.trim();
    if let Ok(i) = a.parse::<usize>() {
        return (i < KITS.len()).then_some(i);
    }
    KITS.iter().position(|k| k.name.eq_ignore_ascii_case(a))
}

/// x value of the first wire of the kit, rounded to the grid.
pub fn snap_kit_x(w: &Workspace, page: i64, x: f64) -> f64 {
    let (g, _) = w.doc.grid_of(page);
    let g = g.max(1.0);
    (x / g).round() * g
}

/// Plan of kit `k` with the first wire at `x0`; the error says why it does not work there.
pub fn kit_plan(w: &mut Workspace, page: i64, k: usize, x0: f64) -> Result<KitPlan, String> {
    w.doc.rails_allowed(page)?;
    let kit = KITS.get(k).ok_or("Paket gibt es nicht.")?;
    let mut plan = KitPlan { kit: k, ..Default::default() };
    let mut rails = w.doc.page_rails(page);
    if rails.is_empty() {
        let set = kit.rail_set_for(0);
        let g = rail_geometry(w.doc.session.as_mut().ok_or("Kein Schema offen.")?, page);
        rails = kxsdk::wiring::kits::plan_rails(set, g);
        plan.new_rails = Some(set);
        plan.rails_preview = rails.iter().map(|r| (r.name.clone(), r.y, r.x0, r.x1)).collect();
    }
    // by the sheet layout of the project: terminals on the terminal line, the consumer below (field at the bottom of the sheet),
    // the protection at its height
    let line = w.terminal_line(page);
    let protect = w.protect_line(page);
    let g = kxsdk::wiring::kits::kit_geometry_at(k, &rails, x0, line, protect)?;
    plan.wires = g.wires;
    plan.terms = g.terms;
    plan.cores = g.cores;
    let (pname, pkind, pat) = g.protect;
    let p = w.doc.lib_info(pname, pkind).ok_or_else(|| format!("Symbol „{pname}“ nicht in der Bibliothek."))?;
    plan.syms.push((p.0, pat));
    let (lname, lkind, lat) = g.load;
    let l = w.doc.lib_info(lname, lkind).ok_or_else(|| format!("Symbol „{lname}“ nicht in der Bibliothek."))?;
    plan.syms.push((l.0, lat));
    Ok(plan)
}

/// `insert.kit`: choose a kit. Argument: name or number of the kit (`KITS`). Only checks whether the kit is possible on this sheet;
/// it is placed with the pointer through `apply_kit_at`. `Name@x` places the kit at once with the first wire at x
/// (for tests and the AI).
pub fn insert_kit(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let page = w.view.sel_page();
    if !w.doc.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    let a = arg.map(str::trim).unwrap_or("");
    if a.is_empty() {
        return no(w, format!("Kein Paket angegeben. Pakete: {}.", KITS.iter().map(|k| k.name).collect::<Vec<_>>().join(", ")));
    }
    let (name, at) = match a.rsplit_once('@') {
        Some((n, x)) => match crate::base::num::parse_f64(x) {
            Some(v) => (n.trim(), Some(v)),
            None => return no(w, format!("Stelle „{}“ ist keine endliche Zahl.", x.trim())),
        },
        None => (a, None),
    };
    let Some(k) = kit_index(name) else { return no(w, format!("Paket „{name}“ gibt es nicht. Pakete: {}.", KITS.iter().map(|k| k.name).collect::<Vec<_>>().join(", "))) };
    if let Err(e) = w.doc.rails_allowed(page) {
        return no(w, e);
    }
    match at {
        Some(x) => apply_kit_at(w, page, [x, 0.0], k),
        None => {
            w.set_tool(crate::draw::tools::Tool::Kit);
            w.tool.kit = Some(k);
            ok(w, format!("{}: unter die Schienen fahren und klicken, weiter klicken setzt den nächsten, Esc beendet.", KITS[k].name), vec![])
        }
    }
}

/// Do all wires of the plan (in any direction) already lie as wires on the sheet?
fn kit_already_there(w: &Workspace, page: i64, plan: &KitPlan) -> bool {
    if plan.wires.is_empty() {
        return false;
    }
    let Some(m) = w.doc.session.as_ref().and_then(|s| s.model(page)) else { return false };
    let lines: Vec<[f64; 4]> = m.lines().into_iter().map(|(_, a, b)| [a[0], a[1], b[0], b[1]]).collect();
    let near = |a: P, b: P| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01;
    plan.wires.iter().all(|(a, b)| lines.iter().any(|l| (near(*a, [l[0], l[1]]) && near(*b, [l[2], l[3]])) || (near(*a, [l[2], l[3]]) && near(*b, [l[0], l[1]]))))
}

/// Places kit `k`; `pt[0]` is the first wire (rounded to the grid), `pt[1]` is not needed (the rails
/// determine the height). One undo step; missing rails are added.
pub fn apply_kit_at(w: &mut Workspace, page: i64, pt: P, k: usize) -> CommandOut {
    let x0 = snap_kit_x(w, page, pt[0]);
    let plan = match kit_plan(w, page, k, x0) {
        Ok(p) => p,
        Err(e) => return no(w, e),
    };
    // placing twice (two clicks at the same place): if all wires of the kit are already there, it is already placed
    if kit_already_there(w, page, &plan) {
        return no(w, format!("{} steht dort schon. Weiter nach rechts oder links klicken.", KITS[k].name));
    }
    // load the symbols first, so that nothing is drawn halfway
    let mut syms = Vec::new();
    for (id, at) in &plan.syms {
        let Some(info) = w.doc.book.find(id) else { return no(w, format!("Symbol „{id}“ nicht gefunden.")) };
        let Some(sym) = w.doc.book.symbol(&info.path) else { return no(w, format!("Symbol „{id}“ ist defekt.")) };
        syms.push((sym, *at));
    }
    // the cable to the consumer in the field: the same cores as with the field feeder (roles of the company standard)
    let cable = if plan.cores.is_empty() {
        None
    } else {
        match (w.doc.role_symbol("leiter.erste"), w.doc.role_symbol("leiter.folgende")) {
            (Some(a), Some(b)) => Some((a, b)),
            _ => return no(w, format!("{}: kein Kabelsymbol (Rollen «leiter.erste» und «leiter.folgende») in den Bibliotheken.", KITS[k].name)),
        }
    };
    w.doc.checkpoint();
    if let Some(set) = plan.new_rails {
        if let Err(e) = w.doc.put_rails(page, set) {
            w.doc.drop_checkpoint();
            return no(w, e);
        }
    }
    let start = w.doc.session.as_ref().map(|s| s.next_id(page)).unwrap_or(kxmodel::ElementId::from_u32(1));
    // first the wires (with dots at the rails), then the devices, then the terminals onto the wires
    {
        let s = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
        kxsdk::ops::add_wires(s, page, &plan.wires, None, true);
        for (sym, at) in &syms {
            let _ = kxsdk::ops::place(s, page, sym, *at, None);
        }
        if let Some((first, next)) = &cable {
            kxsdk::wiring::feeder::place_cable(s, page, &plan.cores, first, next);
        }
    }
    // terminals: one to the left at the same height continues it; the first of a new group carries the tag of the strip
    for (n, (cond, at)) in plan.terms.iter().enumerate() {
        let (left, strip_tag) = w.doc.session.as_ref().and_then(|s| s.doc(page)).map(|d| strip_context(d, *at)).unwrap_or((false, None));
        let follow = left || n > 0;
        let (sym, bmk) = if follow { (w.doc.terminal_for(cond, true), None) } else { (w.doc.terminal_syms().map(|t| t.0), strip_tag) };
        let Some(sym) = sym else { continue };
        let _ = kxsdk::ops::place(w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl"), page, &sym, *at, bmk.as_deref());
    }
    let new = w.doc.session.as_ref().map(|s| s.added_since(page, start)).unwrap_or_default();
    w.select_ids(page, new);
    w.doc.touch_all();
    ok(w, format!("{} gesetzt. Weiter klicken setzt den nächsten, Esc beendet.", KITS[k].name), w.doc.page_nums())
}

// -------------------------------------------------------------------- Macro

/// `insert.macro`: inserts a macro. Argument: path of an `.ewd` file or name of a company macro
/// (`<company>/Makros/<name>.ewd`); optionally `@x,y` at the end: lower left corner of the macro at this place (rounded to the
/// grid), else at the drawn place.
pub fn insert_macro(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    let a = arg.map(str::trim).unwrap_or("");
    if a.is_empty() {
        return no(w, "Kein Makro angegeben.");
    }
    let (name, at) = match a.rsplit_once('@') {
        Some((n, xy)) => match xy
            .split_once(',')
            .map(|(x, y)| (crate::base::num::parse_f64(x), crate::base::num::parse_f64(y), crate::base::num::is_nonfinite_number(x) || crate::base::num::is_nonfinite_number(y)))
        {
            Some((Some(x), Some(y), _)) => (n.trim(), Some([x, y])),
            Some((_, _, true)) => return no(w, format!("Stelle „{}“ ist keine endliche Zahl.", xy.trim())),
            _ => (a, None),
        },
        None => (a, None),
    };
    let Some(path) = resolve_file(&macro_dir(), name) else { return no(w, format!("Makro „{name}“ nicht gefunden (Ordner {}).", macro_dir().display())) };
    let page = w.view.sel_page();
    apply_macro_at(w, page, &path, at)
}

/// Inserts a macro from a file; `at` = place for the lower left corner, `None` = as drawn. New devices get
/// fresh tags, terminals the next numbers. One undo step.
pub fn apply_macro_at(w: &mut Workspace, page: i64, path: &Path, at: Option<P>) -> CommandOut {
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let clip = match Session::macro_clipboard(path) {
        Ok(c) => c,
        Err(e) => return no(w, format!("Makro konnte nicht geladen werden: {e}")),
    };
    let (dx, dy) = match at {
        Some(p) => {
            let (g, _) = w.doc.grid_of(page);
            let g = g.max(1.0);
            let snap = |v: f64| (v / g).round() * g;
            (snap(p[0]) - clip.bbox[0], snap(p[1]) - clip.bbox[1])
        }
        None => (0.0, 0.0),
    };
    w.doc.checkpoint();
    let Some(r) = w.doc.session.as_mut().and_then(|s| s.paste(page, &clip, dx, dy)) else {
        w.doc.drop_checkpoint();
        return no(w, "Einfügen nicht möglich.");
    };
    let s = w.doc.session.as_mut().expect("Schema offen: der Plan weiter oben kam aus derselben Sitzung");
    let tags = s.retag_pasted(page, &r);
    let terms = s.number_pasted_terminals(page, &r);
    w.select_ids(page, r);
    w.doc.touch_all();
    let mut m = format!("Makro {name} eingesetzt");
    if tags > 0 {
        m.push_str(&format!(", {tags} Gerät(e) mit neuem Kennzeichen"));
    }
    if terms > 0 {
        m.push_str(&format!(", {terms} Klemme(n) nummeriert"));
    }
    m.push('.');
    ok(w, m, w.doc.page_nums())
}

// -------------------------------------------------------------------- Date

/// Date in the format of the sheet (`date` in the header, else `d.M.yy`).
pub fn date_text(w: &Workspace, page: i64) -> String {
    w.doc.session.as_ref().map(|s| s.date_text(page)).unwrap_or_default()
}

/// `insert.date`: date as text. Without argument: switches the text tool on; the UI fills the text field with
/// `date_text` (the message names the date). With argument `x,y`: inserts the date there at once (one undo step).
pub fn insert_date(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    let page = w.view.sel_page();
    let d = date_text(w, page);
    if d.trim().is_empty() {
        return no(w, "Das Datum ist nicht verfügbar.");
    }
    let a = arg.map(str::trim).unwrap_or("");
    if a.is_empty() {
        w.set_tool(Tool::Text);
        return ok(w, format!("DATUM {d}: auf die Stelle für das Datum klicken"), vec![]);
    }
    let Some((x, y)) = a.split_once(',').and_then(|(x, y)| Some((crate::base::num::parse_f64(x)?, crate::base::num::parse_f64(y)?))) else {
        return no(w, "Stelle für das Datum erwartet als „x,y“.");
    };
    let (g, _) = w.doc.grid_of(page);
    let g = g.max(1.0);
    let at = [(x / g).round() * g, (y / g).round() * g];
    w.doc.checkpoint();
    let Some(i) = w.doc.session.as_mut().and_then(|s| kxsdk::ops::apply(s, page, |sheet| Edit::AddText { sheet, at, text: d.clone(), size: 12.0 }).ok()).and_then(|a| a.new.first().copied()) else {
        w.doc.drop_checkpoint();
        return no(w, "Datum einfügen nicht möglich.");
    };
    w.select_ids(page, [i]);
    w.doc.touch(page);
    ok(w, format!("Datum {d} eingefügt."), vec![page])
}

// -------------------------------------------------------------------- Swap

/// A symbol that can replace the selected device.
#[derive(Serialize, Clone, Debug)]
pub struct SwapCandidate {
    pub id: String,
    pub name: String,
    pub group: String,
    pub kind: String,
}

/// The single selected device: (sheet, first object of the group, kind, name, tag).
fn selected_device(w: &Workspace) -> Result<(i64, kxmodel::ElementId, String, String, String), String> {
    let page = w.view.sel_page();
    let s = w.doc.session.as_ref().ok_or("Kein Schema geöffnet.")?;
    if s.project().is_none() {
        return Err("Symbol tauschen gibt es nur in Projekten.".into());
    }
    let (m, x) = s.model(page).zip(s.ewf(page)).ok_or("Kein Blatt gewählt.")?;
    let first = *w.view.selection().first().ok_or("Symbol tauschen: genau ein Gerät auswählen.")?;
    let d = m.device_of(first).ok_or("Symbol tauschen: genau ein Gerät auswählen.")?;
    if w.view.selection().iter().any(|i| !d.contains(*i)) {
        return Err("Symbol tauschen: genau ein Gerät auswählen.".into());
    }
    if x.kind(d.id).is_empty() {
        return Err("Gerät ohne Art.".into());
    }
    let tag = d.text(&kxmodel::Field::Tag).map(|t| t.text.clone()).unwrap_or_default();
    let name = d.placement.and_then(|id| s.devices().placement(id).map(|p| p.name.clone())).unwrap_or_default();
    Ok((page, d.id, x.kind(d.id).to_string(), name, tag))
}

/// Symbols that can replace the selected device: the same group; `wide` = also other device kinds of the same group
/// (the tag then gets the fitting letter). For the dialog of `mod.swap`.
pub fn swap_candidates(w: &mut Workspace, query: &str, wide: bool, max: usize) -> Vec<SwapCandidate> {
    let Ok((_, _, old_kind, _, _)) = selected_device(w) else { return vec![] };
    let q: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    w.doc
        .book
        .index()
        .iter()
        .filter(|s| compatible(&old_kind, &s.kind) && (wide || s.kind.trim() == old_kind.trim()))
        .filter(|s| {
            let hay = format!("{} {} {}", s.id, s.name, s.group).to_lowercase();
            q.iter().all(|x| hay.contains(x))
        })
        .take(max)
        .map(|s| SwapCandidate { id: s.id.clone(), name: s.name.clone(), group: s.group.clone(), kind: s.kind.clone() })
        .collect()
}

/// `mod.swap`: replaces the selected device with another symbol. Argument: symbol id. Tag, article type,
/// pin texts, contacts and wires stay (`Session::swap_symbol`); only symbols of the same group.
pub fn swap(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    let id = arg.map(str::trim).unwrap_or("");
    if id.is_empty() {
        return no(w, "Kein Symbol angegeben.");
    }
    let (page, idx, _, _, tag) = match selected_device(w) {
        Ok(d) => d,
        Err(e) => return no(w, e),
    };
    let Some(info) = w.doc.book.find(id) else { return no(w, format!("Symbol „{id}“ nicht gefunden.")) };
    let Some(sym) = w.doc.book.symbol(&info.path) else { return no(w, format!("Symbol „{id}“ ist defekt.")) };
    let before = w.doc.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.to_bytes());
    w.doc.checkpoint();
    let r = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").swap_symbol(page, idx, &sym);
    match r {
        Ok(range) => {
            w.select_ids(page, range);
            w.doc.touch(page);
            w.doc.book.remember(&info.id);
            ok(w, format!("{} ersetzt durch {}.", tag.trim(), sym.name()), vec![page])
        }
        Err(e) => {
            // early refusal: nothing changed, take the step back; otherwise fetch back from the snapshot
            let after = w.doc.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.to_bytes());
            if before == after {
                w.doc.drop_checkpoint();
            } else {
                w.rollback();
            }
            no(w, e)
        }
    }
}

impl Workspace {
    /// Kit tool: preview of the wires under the pointer, a click places the kit, Esc ends.
    pub(crate) fn input_kit(&mut self, ev: &crate::draw::tools::InputEv, out: &mut crate::draw::tools::InputOut) {
        let Some(k) = self.tool.kit else { return };
        let x = snap_kit_x(self, ev.page, ev.x);
        match ev.kind.as_str() {
            "move" => match kit_plan(self, ev.page, k, x) {
                Ok(plan) => {
                    out.snap = Some([x, ev.y]);
                    out.preview = plan.wires.iter().map(|(a, b)| [a[0], a[1], b[0], b[1]]).collect();
                }
                Err(e) => out.hint = Some(e),
            },
            "down" => {
                let r = apply_kit_at(self, ev.page, [ev.x, ev.y], k);
                if r.ok {
                    out.committed = Some(self.doc.gen);
                }
                self.set_message(r.message);
            }
            "cancel" => {
                self.tool.cancel();
                self.tool.tool = crate::draw::tools::Tool::Select;
                self.tool.kit = None;
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }
}
