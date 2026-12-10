//! Net rails: storage folders of macros and own nets, the rail sets and `insert.net`.

use crate::commands::CommandOut;
use crate::out::{no, ok};
use crate::workspace::{Document, Workspace};
use kxewf::library::SymbolFile;
use kxewf::session::Session;
use kxsdk::wiring::kits::{busy_heights, crossed_by, plan_missing, rail_geometry, rails_of, Rail, RAIL_SETS};
use std::path::{Path, PathBuf};
use std::rc::Rc;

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
pub(super) fn resolve_file(dir: &Path, name: &str) -> Option<PathBuf> {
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

pub(super) fn safe_name(name: &str) -> String {
    name.trim().chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect()
}

impl Document {
    /// Terminal symbol for a conductor: N and PE have their own terminals (roles `klemme.n`, `klemme.pe`), the others the
    /// ordinary one.
    pub(super) fn terminal_for(&mut self, conductor: &str, strip: bool) -> Option<Rc<SymbolFile>> {
        let own = match conductor {
            "N" if strip => self.role_symbol("klemme.n"),
            "PE" if strip => self.role_symbol("klemme.pe"),
            _ => None,
        };
        own.or_else(|| self.terminal_syms().map(|(first, next)| if strip { next } else { first }))
    }

    /// First terminal of a strip (`MKle_X`) and the following ones (`mKle_X`): the roles `klemme.erste` and `klemme.folgende`.
    pub(super) fn terminal_syms(&mut self) -> Option<(Rc<SymbolFile>, Rc<SymbolFile>)> {
        let (first, next) = self.terminal_infos()?;
        Some((self.book.symbol(&first.1)?, self.book.symbol(&next.1)?))
    }

    /// Draws the missing rails of `set` into the sheet (no undo step, the caller makes it).
    pub(super) fn put_rails(&mut self, page: i64, set: usize) -> Result<Vec<Rail>, String> {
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

    pub(super) fn page_rails(&self, page: i64) -> Vec<Rail> {
        self.session.as_ref().and_then(|s| s.doc(page)).map(rails_of).unwrap_or_default()
    }

    /// Net and kits make no sense on a cabinet sheet (they would run through the picture).
    pub(super) fn rails_allowed(&self, page: i64) -> Result<(), String> {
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
