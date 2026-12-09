//! Einfügen und Tauschen als Befehle: Netz (Schienen, eigene Netze), Paket (Bausatz unter den Schienen), Makro,
//! Datum und Symbol tauschen. Jeder Befehl ist ein Rückgängig-Schritt; bewirkt er nichts, wird der Schritt wieder
//! weggenommen. Die Fachlogik liegt in `kxsdk::wiring::kits` und `kxewf::session` (swap, paste, xref); hier steht nur
//! die Verdrahtung mit Bibliothek, Auswahl und Rückgängig.
//!
//! Platzieren per Zeiger (Paket, Makro): der Kern liefert Plan (`kit_plan`) und Anwendung (`apply_kit_at`,
//! `apply_macro_at`); das Werkzeug in `tools.rs` ruft sie bei „move“ und „down“ auf.

use crate::commands::CommandOut;
use crate::draw::tools::Tool;
use crate::out::{no, ok};
use crate::workspace::{Document, Workspace};
use kxewf::library::SymbolFile;
use kxewf::session::swap::compatible;
use kxewf::session::{default_line_style, Session};
use kxmodel::edit::Edit;
use kxsdk::wiring::kits::{busy_heights, crossed_by, plan_missing, rail_geometry, rails_of, strip_context, Rail, KITS, RAIL_SETS};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::rc::Rc;

type P = [f64; 2];

// -------------------------------------------------------------------- Ablage (Firmenordner)

/// Ordner der Firmenmakros (`<Firma>/Makros`). Der Firmenordner ist der Standardordner (`kxsdk::standard::company::default_dir`).
pub fn macro_dir() -> PathBuf {
    crate::base::settings::company_dir().join("Makros")
}

/// Ordner der eigenen Netze (`<Firma>/Netze`).
pub fn net_dir() -> PathBuf {
    crate::base::settings::company_dir().join("Netze")
}

/// Alle `.ewd`-Dateien eines Ordners, nach Namen sortiert.
pub fn ewd_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> =
        std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e.eq_ignore_ascii_case("ewd")).unwrap_or(false)).collect()).unwrap_or_default();
    v.sort();
    v
}

/// Datei zu einem Namen: ein vorhandener Pfad gilt, sonst `<dir>/<name>.ewd`.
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

// -------------------------------------------------------------------- Bibliothek

impl Document {
    /// Klemmensymbol für einen Leiter: N und PE haben eigene Klemmen (Rollen `klemme.n`, `klemme.pe`), sonst die
    /// gewöhnliche.
    fn terminal_for(&mut self, conductor: &str, strip: bool) -> Option<Rc<SymbolFile>> {
        let own = match conductor {
            "N" if strip => self.role_symbol("klemme.n"),
            "PE" if strip => self.role_symbol("klemme.pe"),
            _ => None,
        };
        own.or_else(|| self.terminal_syms().map(|(first, next)| if strip { next } else { first }))
    }

    /// Erste Klemme einer Leiste (`MKle_X`) und folgende (`mKle_X`): die Rollen `klemme.erste` und `klemme.folgende`.
    fn terminal_syms(&mut self) -> Option<(Rc<SymbolFile>, Rc<SymbolFile>)> {
        let (first, next) = self.terminal_infos()?;
        Some((self.book.symbol(&first.1)?, self.book.symbol(&next.1)?))
    }

    /// Zeichnet die fehlenden Schienen von `set` ins Blatt (kein Rückgängig-Schritt, der Aufrufer macht ihn).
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
        // vorher fragen: die neuen Stellen dieses Blatts zählen sonst schon mit
        let onward: Vec<bool> = missing.iter().map(|r| self.later_carrier(page, &r.name)).collect();
        for r in &missing {
            self.extend_earlier(page, &r.name, &sn);
        }
        let s = self.session.as_mut().ok_or("Kein Schema offen.")?;
        let st = default_line_style();
        for (r, onward) in missing.iter().zip(onward) {
            s.add_line(page, [r.x0, r.y], [r.x1, r.y], &st);
            for (sym, x, next) in [(&sp, r.x0, false), (&sn, r.x1, true)] {
                if next && !onward {
                    continue;
                }
                // das Kennzeichen des Gegenstücks auf dem Nachbarblatt, damit die Stellen sich paaren
                let tag = s.break_tag_for(page, &r.name, next);
                if let Some(range) = s.place_symbol(page, sym, [x, r.y], tag.as_deref()) {
                    // der Name der Unterbrechungsstelle steht in ihrem Anschluss (oder einem Text im Symbol)
                    let pin = s.model(page).and_then(|m| m.device_of(*range.first()?)?.texts.iter().find(|t| t.field == kxmodel::Field::Pin || t.field == kxmodel::Field::Label).map(|t| t.id));
                    if let Some(i) = pin {
                        s.set_object_text(page, i, &r.name);
                    }
                }
            }
        }
        // Unterbrechungsstellen mit den Nachbarblättern verbinden
        let _ = s.reassign_breaks();
        let _ = s.refresh_cross_refs();
        Ok(missing)
    }

    fn lib_info(&mut self, name: &str, kind: &str) -> Option<(String, PathBuf)> {
        let idx = self.book.index();
        // in der Reihenfolge der Bibliotheken (ohne Einstellung: die eigenen zuerst), angebotene vor ausgeblendeten
        let prep = self.book.prepared();
        let pick = |f: &dyn Fn(&kxsdk::tools::SymInfo) -> bool| {
            idx.iter().enumerate().filter(|(_, s)| f(s)).min_by_key(|(i, _)| (prep[*i].off || prep[*i].shadowed_by.is_some(), prep[*i].rank)).map(|(_, s)| s)
        };
        pick(&|s| s.name.trim() == name && s.kind.trim() == kind).or_else(|| pick(&|s| s.name.trim() == name)).map(|s| (s.id.clone(), s.path.clone()))
    }

    /// Symbol einer Rolle (`kxsdk::symbols::roles`) samt Datei.
    pub(crate) fn role_symbol(&mut self, key: &str) -> Option<Rc<SymbolFile>> {
        let info = self.book.role(key)?;
        self.book.symbol(&info.path)
    }

    /// Unterbrechungsstellen „Verweis <“ und „Verweis >“: die Rollen, sonst die erste passende Art (eigene zuerst).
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
            // in der Reihenfolge der Bibliotheken (ohne Einstellung: die eigenen zuerst)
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

    /// Netz und Pakete machen auf einem Schaltschrank-Blatt keinen Sinn (sie liefen durch das Bild).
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

    /// Trägt ein späteres Blatt die Schiene `name` (hat es eine Unterbrechungsstelle dieses Potentials)? Nur dann führt
    /// sie nach rechts weiter; sonst hätte die Stelle kein Gegenstück.
    fn later_carrier(&self, page: i64, name: &str) -> bool {
        self.session.as_ref().is_some_and(|s| s.break_pages(name).iter().any(|(p, _)| *p > page))
    }

    /// Das nächste frühere Blatt mit der Schiene `name`, das noch nicht nach rechts weiterführt (es war bisher das
    /// letzte mit diesem Netz): bekommt dort, wo die Schiene frei endet, seine Unterbrechungsstelle nach rechts.
    fn extend_earlier(&mut self, page: i64, name: &str, sn: &Rc<SymbolFile>) {
        let Some(s) = self.session.as_mut() else { return };
        let pts = s.break_pages(name);
        let Some(e) = pts.iter().filter(|(p, _)| *p < page).map(|(p, _)| *p).max() else { return };
        if pts.contains(&(e, true)) || s.ensure_loaded(e).is_err() {
            return;
        }
        let Some(r) = s.doc(e).map(rails_of).and_then(|v| v.into_iter().find(|r| r.name == name)) else { return };
        let end = [r.x1, r.y];
        // frei: kein Anschluss eines Geräts am Ende der Schiene
        let taken = s.model(e).is_some_and(|m| m.devices.iter().any(|d| d.pins.iter().any(|p| kxmodel::same(p.at, end))));
        if taken {
            return;
        }
        let tag = s.break_tag_for(e, name, true);
        if let Some(range) = s.place_symbol(e, sn, end, tag.as_deref()) {
            let pin = s.model(e).and_then(|m| m.device_of(*range.first()?)?.texts.iter().find(|t| t.field == kxmodel::Field::Pin || t.field == kxmodel::Field::Label).map(|t| t.id));
            if let Some(i) = pin {
                s.set_object_text(e, i, name);
            }
        }
    }
}

// -------------------------------------------------------------------- Netz

/// Schienensätze für die Auswahl: (Name, Potentiale).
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

/// `insert.net`: Netzschienen ins Blatt (Blatt der Auswahl).
/// Argument: Nummer oder Name eines Schienensatzes (`RAIL_SETS`, leer = erster) oder `own:<Name|Pfad>` für ein eigenes Netz
/// aus `<Firma>/Netze/<Name>.ewd`.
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

/// Eigenes Netz (gespeicherte Netzanlage) an der Stelle einsetzen, an der es gezeichnet wurde.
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
    // dieselben Schienen zweimal auf einem Blatt lägen übereinander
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

/// Gegenstück zu `insert.net` (own:) und `insert.macro`: speichert die Auswahl (ohne Auswahl bei Netzen das Blatt ohne
/// Formular) als `.ewd`. `dir` = `net_dir()` oder `macro_dir()`. Kein Rückgängig-Schritt, das Schema bleibt unverändert.
pub fn save_objects(w: &mut Workspace, dir: &Path, name: &str, whole_page_if_empty: bool) -> CommandOut {
    save_objects_with(w, dir, name, whole_page_if_empty, false)
}

/// Windows kennt Dateinamen wie `CON`, `NUL`, `COM1` nicht (auch nicht mit Endung): ein Makro mit so einem Namen liesse sich
/// nicht anlegen oder nie mehr löschen.
fn reserved_name(name: &str) -> bool {
    let stem = name.trim().split('.').next().unwrap_or("").trim().to_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit() && stem.as_bytes()[3] != b'0')
}

/// Wie [`save_objects`]; `overwrite`: eine gleichnamige Datei im Ordner wird ersetzt (sonst abgelehnt).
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

// -------------------------------------------------------------------- Paket

/// Was ein Paket an einer Stelle zeichnet (für das Schattenbild und für das Setzen).
#[derive(Serialize, Clone, Debug, Default)]
pub struct KitPlan {
    pub kit: usize,
    pub wires: Vec<(P, P)>,
    /// Geräte: Symbol-Id, Einfügepunkt
    pub syms: Vec<(String, P)>,
    /// Klemmen in Reihenfolge: Leiter, Punkt
    pub terms: Vec<(String, P)>,
    /// Kabeladern zum Verbraucher im Feld, von links nach rechts (die erste trägt das Kabel); leer ohne Kabel
    pub cores: Vec<P>,
    /// Schienensatz, der zuerst eingefügt wird (das Blatt hat noch keine Schienen)
    pub new_rails: Option<usize>,
    /// Schienen, die dabei entstehen: Name, Höhe, links, rechts
    pub rails_preview: Vec<(String, f64, f64, f64)>,
}

/// Pakete für die Auswahl: (Name, Hinweis).
pub fn kits() -> Vec<(&'static str, &'static str)> {
    KITS.iter().map(|k| (k.name, k.tip)).collect()
}

/// Nummer eines Pakets aus Nummer oder Name.
pub fn kit_index(arg: &str) -> Option<usize> {
    let a = arg.trim();
    if let Ok(i) = a.parse::<usize>() {
        return (i < KITS.len()).then_some(i);
    }
    KITS.iter().position(|k| k.name.eq_ignore_ascii_case(a))
}

/// x-Wert der ersten Leitung des Pakets, aufs Raster gerundet.
pub fn snap_kit_x(w: &Workspace, page: i64, x: f64) -> f64 {
    let (g, _) = w.grid_of(page);
    let g = g.max(1.0);
    (x / g).round() * g
}

/// Plan des Pakets `k` mit der ersten Leitung bei `x0`; Fehler sagt, warum es dort nicht geht.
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
    // nach dem Blattaufbau des Projekts: Klemmen auf die Klemmenlinie, der Verbraucher darunter (Feld unten im Blatt),
    // der Schutz auf seine Höhe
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

/// `insert.kit`: Paket wählen. Argument: Name oder Nummer des Pakets (`KITS`). Prüft nur, ob das Paket auf diesem Blatt
/// möglich ist; gesetzt wird per Zeiger über `apply_kit_at`. `Name@x` setzt das Paket sofort mit der ersten Leitung bei x
/// (für Tests und die KI).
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

/// Liegen alle Leitungen des Plans (in beliebiger Richtung) schon als Leitungen auf dem Blatt?
fn kit_already_there(w: &Workspace, page: i64, plan: &KitPlan) -> bool {
    if plan.wires.is_empty() {
        return false;
    }
    let Some(m) = w.doc.session.as_ref().and_then(|s| s.model(page)) else { return false };
    let lines: Vec<[f64; 4]> = m.lines().into_iter().map(|(_, a, b)| [a[0], a[1], b[0], b[1]]).collect();
    let near = |a: P, b: P| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01;
    plan.wires.iter().all(|(a, b)| lines.iter().any(|l| (near(*a, [l[0], l[1]]) && near(*b, [l[2], l[3]])) || (near(*a, [l[2], l[3]]) && near(*b, [l[0], l[1]]))))
}

/// Paket `k` setzen; `pt[0]` ist die erste Leitung (aufs Raster gerundet), `pt[1]` wird nicht gebraucht (die Schienen
/// bestimmen die Höhe). Ein Rückgängig-Schritt; fehlende Schienen kommen dazu.
pub fn apply_kit_at(w: &mut Workspace, page: i64, pt: P, k: usize) -> CommandOut {
    let x0 = snap_kit_x(w, page, pt[0]);
    let plan = match kit_plan(w, page, k, x0) {
        Ok(p) => p,
        Err(e) => return no(w, e),
    };
    // doppeltes Setzen (zweimal Klick am gleichen Ort): liegen alle Leitungen des Pakets schon da, ist es schon gesetzt
    if kit_already_there(w, page, &plan) {
        return no(w, format!("{} steht dort schon. Weiter nach rechts oder links klicken.", KITS[k].name));
    }
    // Symbole vorab laden, damit nichts halb gezeichnet wird
    let mut syms = Vec::new();
    for (id, at) in &plan.syms {
        let Some(info) = w.doc.book.find(id) else { return no(w, format!("Symbol „{id}“ nicht gefunden.")) };
        let Some(sym) = w.doc.book.symbol(&info.path) else { return no(w, format!("Symbol „{id}“ ist defekt.")) };
        syms.push((sym, *at));
    }
    // das Kabel zum Verbraucher im Feld: dieselben Adern wie beim Feldabgang (Rollen des Firmenstandards)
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
    // zuerst die Leitungen (mit Punkten an den Schienen), dann die Geräte, dann die Klemmen auf die Leitungen
    {
        let s = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
        let mut new = Vec::new();
        for (a, b) in &plan.wires {
            new.extend(s.add_line(page, *a, *b, &default_line_style()));
        }
        s.auto_junctions(page, &new);
        for (sym, at) in &syms {
            s.place_symbol(page, sym, *at, None);
        }
        if let Some((first, next)) = &cable {
            kxsdk::wiring::feeder::place_cable(s, page, &plan.cores, first, next);
        }
    }
    // Klemmen: links auf gleicher Höhe setzt sie fort; die erste einer neuen Gruppe trägt das Kennzeichen der Leiste
    for (n, (cond, at)) in plan.terms.iter().enumerate() {
        let (left, strip_tag) = w.doc.session.as_ref().and_then(|s| s.doc(page)).map(|d| strip_context(d, *at)).unwrap_or((false, None));
        let follow = left || n > 0;
        let (sym, bmk) = if follow { (w.doc.terminal_for(cond, true), None) } else { (w.doc.terminal_syms().map(|t| t.0), strip_tag) };
        let Some(sym) = sym else { continue };
        w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").place_symbol(page, &sym, *at, bmk.as_deref());
    }
    let new = w.doc.session.as_ref().map(|s| s.added_since(page, start)).unwrap_or_default();
    w.select_ids(page, new);
    w.doc.touch_all();
    ok(w, format!("{} gesetzt. Weiter klicken setzt den nächsten, Esc beendet.", KITS[k].name), w.doc.page_nums())
}

// -------------------------------------------------------------------- Makro

/// `insert.macro`: Makro einsetzen. Argument: Pfad einer `.ewd`-Datei oder Name eines Firmenmakros
/// (`<Firma>/Makros/<Name>.ewd`); optional `@x,y` hinten dran: linke untere Ecke des Makros an diese Stelle (aufs Raster
/// gerundet), sonst an der gezeichneten Stelle.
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

/// Makro aus Datei einsetzen; `at` = Stelle für die linke untere Ecke, `None` = wie gezeichnet. Neue Geräte bekommen
/// frische Kennzeichen, Klemmen die nächsten Nummern. Ein Rückgängig-Schritt.
pub fn apply_macro_at(w: &mut Workspace, page: i64, path: &Path, at: Option<P>) -> CommandOut {
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let clip = match Session::macro_clipboard(path) {
        Ok(c) => c,
        Err(e) => return no(w, format!("Makro konnte nicht geladen werden: {e}")),
    };
    let (dx, dy) = match at {
        Some(p) => {
            let (g, _) = w.grid_of(page);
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

// -------------------------------------------------------------------- Datum

/// Datum im Format des Blatts (`date` im Kopf, sonst `d.M.yy`).
pub fn date_text(w: &Workspace, page: i64) -> String {
    w.doc.session.as_ref().map(|s| s.date_text(page)).unwrap_or_default()
}

/// `insert.date`: Datum als Text. Ohne Argument: Text-Werkzeug einschalten; die Oberfläche belegt das Textfeld mit
/// `date_text` vor (Meldung nennt das Datum). Mit Argument `x,y`: Datum sofort dort einfügen (ein Rückgängig-Schritt).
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
    let (g, _) = w.grid_of(page);
    let g = g.max(1.0);
    let at = [(x / g).round() * g, (y / g).round() * g];
    w.doc.checkpoint();
    let Some(i) = w.doc.session.as_mut().and_then(|s| crate::base::edits::apply(s, page, |sheet| Edit::AddText { sheet, at, text: d.clone(), size: 12.0 }).ok()).and_then(|a| a.new.first().copied())
    else {
        w.doc.drop_checkpoint();
        return no(w, "Datum einfügen nicht möglich.");
    };
    w.select_ids(page, [i]);
    w.doc.touch(page);
    ok(w, format!("Datum {d} eingefügt."), vec![page])
}

// -------------------------------------------------------------------- Tauschen

/// Ein Symbol, das das gewählte Gerät ersetzen kann.
#[derive(Serialize, Clone, Debug)]
pub struct SwapCandidate {
    pub id: String,
    pub name: String,
    pub group: String,
    pub kind: String,
}

/// Das einzelne gewählte Gerät: (Blatt, erstes Objekt der Gruppe, Art, Name, Kennzeichen).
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

/// Symbole, die das gewählte Gerät ersetzen können: dieselbe Gruppe; `wide` = auch andere Geräteart derselben Gruppe
/// (das Kennzeichen bekommt dann den passenden Buchstaben). Für den Dialog von `mod.swap`.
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

/// `mod.swap`: das gewählte Gerät durch ein anderes Symbol ersetzen. Argument: Symbol-Id. Kennzeichen, Artikeltyp,
/// Anschlusstexte, Kontakte und Leitungen bleiben (`Session::swap_symbol`); nur Symbole derselben Gruppe.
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
            // frühe Ablehnung: nichts geändert, Schritt wegnehmen; sonst vom Schnappschuss zurückholen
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
    /// Paket-Werkzeug: Vorschau der Leitungen unter dem Zeiger, Klick setzt das Paket, Esc beendet.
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
