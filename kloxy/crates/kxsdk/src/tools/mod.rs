//! Agent tools without a window: what the AI agents may do on an open document.
//!
//! Everything an agent draws is a *proposal*: the first drawing tool takes a
//! snapshot of the project, the changes go into the live document (so they
//! are visible), and the user accepts (one undo step) or discards
//! (snapshot restored). Existing objects may be deleted, moved or retexted
//! when the user asks for it – also only as part of the proposal.
//!
//! [`run_tool`] is a plain function over a [`ToolCtx`] (session, symbol index,
//! proposal state). The editor builds the context from its document state, calls
//! `run_tool` and afterwards does the UI side (redraw, selection, status texts).
//! Tool names, parameters, result JSON and error messages are what the models know:
//! do not change them casually.

use kxewf::library::{Library, SymbolFile};
use kxewf::session::{default_line_style, Session};
use kxmodel::edit::Schematic;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub mod args;
mod draw;
mod field;
mod pages;
mod pagesummary;
mod proposal;
mod read;
pub mod registry;
mod standard;
mod style;
mod symindex;

use draw::*;
use field::*;
use pages::*;
pub use pagesummary::{page_summary, page_view, sheet_view, View};
pub use proposal::{gate_snapshot, Gate, Keep, Keeps, Proposal};
pub use read::symbol_search;
use read::*;
use standard::*;
use style::*;
pub use symindex::{build_sym_index, cached_symbol, find_symbol, sym_index, SymInfo};

/// Everything a tool call works on. Built by the editor from its document state.
pub struct ToolCtx<'a> {
    /// the open EWF project; `None` on a kloxy project
    pub session: &'a mut Option<Session>,
    /// the open kloxy project; `None` on an EWF project
    pub kloxy: &'a mut Option<kxkxp::store::Project>,
    /// the gate at the start of a proposal this call may create, when the caller computed it (a kloxy project); on EWF
    /// the tool computes it from the session
    pub gate: Option<Gate>,
    /// the result of the gate for `check_consistency` (number of findings, the new ones) when the caller checked the
    /// project (a kloxy project); EWF is checked by the tool itself
    pub checked: Option<(usize, Vec<String>)>,
    pub libs: &'a [Library],
    pub symbols: &'a mut HashMap<PathBuf, Option<Rc<SymbolFile>>>,
    pub index: &'a mut Option<Rc<Vec<SymInfo>>>,
    pub proposal: &'a mut Option<Proposal>,
    /// chat session that calls the tool, its agent name, the page it works on
    pub session_id: u64,
    pub agent: String,
    pub page: i64,
    /// snap grid for coordinates
    pub grid: f64,
    /// the company's rail sets
    pub rails: Vec<crate::wiring::kits::RailSet>,
    /// output: the document was changed (editor: redraw, caches)
    pub changed: bool,
    /// output: the editor's selection refers to objects that moved or vanished
    pub clear_selection: bool,
    /// output: the agent created a page and works on it from now on (`add_page`)
    pub switched_page: Option<i64>,
    /// output: devices whose tag the agent typed, which the path rule must leave as it is
    pub hand_tags: Vec<kxmodel::DeviceId>,
    /// the company standard (plan F2), for the standard tools and the gate; `None` = none set up
    pub standard: Option<crate::standard::drawing::Standard>,
    /// page layout of the project (height per device kind): the drawing tools place symbols on it; `None` = free as given
    pub layout: Option<crate::standard::sheet_layout::Aufbau>,
    /// the forms the company standard gives types of sheets: a new sheet of that type takes its form
    pub sheet_forms: Vec<(kxmodel::form::SheetType, PathBuf)>,
}

/// One hit of the symbol search for the model: id, name, kind, trade group, own library.
pub fn sym_hit_json(s: &SymInfo, fach: &str, own: bool, family: Option<&crate::symbols::family::Member>, variants: &[(String, String)]) -> Value {
    let group = crate::symbols::groups::by_key(fach).map(|f| f.title).unwrap_or("");
    let mut v = json!({"id": s.id, "name": s.name, "kind": s.kind, "device": s.device, "pins": s.pins.len(), "group": group, "own": own});
    // family (contactor -10/-01/-11): the other variants with id, so the AI can choose the right one
    if let Some(m) = family.filter(|_| variants.len() > 1) {
        v["family"] = json!(m.title);
        v["variants"] = json!(variants.iter().map(|(id, label)| json!({"id": id, "variant": label})).collect::<Vec<_>>());
    }
    v
}

pub use crate::tools::registry::ToolResult;
use crate::tools::registry::{Need, NoArgs, Spec, Team};

fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// A text that must not be empty.
fn filled(v: &str, k: &str) -> Result<String, String> {
    if v.trim().is_empty() {
        Err(format!("Parameter '{k}' fehlt oder ist leer"))
    } else {
        Ok(v.to_string())
    }
}

impl ToolCtx<'_> {
    fn index(&mut self) -> Rc<Vec<SymInfo>> {
        sym_index(self.index, self.libs)
    }

    /// Creates the proposal of this session (state before, starting findings of the gate) if there is none yet.
    pub fn ensure_proposal(&mut self) -> Result<(), String> {
        if let Some(p) = &*self.proposal {
            return if p.session_id == self.session_id { Ok(()) } else { Err(format!("Ein anderer Vorschlag ({}) ist offen. Der Nutzer muss ihn zuerst übernehmen oder verwerfen.", p.agent)) };
        }
        let page = self.page;
        let base = self.gate.take();
        let proposal = match (self.session.as_mut(), self.kloxy.as_ref()) {
            (Some(s), _) => {
                s.ensure_loaded(page).map_err(|e| e.to_string())?;
                s.doc(page).ok_or("Blatt nicht gefunden")?;
                let base = base.unwrap_or_else(|| Gate::of_session(s, self.standard.as_ref(), self.libs));
                let mut p = Proposal::new(self.session_id, self.agent.clone(), page, &*s, base);
                p.rails = self.rails.clone();
                p
            }
            (None, Some(k)) => {
                k.sheet_numbered(page).ok_or("Blatt nicht gefunden")?;
                let mut p = Proposal::new(self.session_id, self.agent.clone(), page, k, base.unwrap_or_default());
                p.rails = self.rails.clone();
                p
            }
            (None, None) => return Err("Kein Dokument geöffnet".into()),
        };
        *self.proposal = Some(proposal);
        Ok(())
    }

    /// The open schematic on either store.
    pub(crate) fn schematic(&mut self) -> Result<&mut dyn Schematic, String> {
        match (self.session.as_mut(), self.kloxy.as_mut()) {
            (Some(s), _) => Ok(s),
            (None, Some(k)) => Ok(k),
            (None, None) => Err("Kein Dokument geöffnet".into()),
        }
    }

    /// The open schematic with how it draws its elements.
    pub(crate) fn drawn(&mut self) -> Result<&mut dyn crate::sync::SyncStore, String> {
        match (self.session.as_mut(), self.kloxy.as_mut()) {
            (Some(s), _) => Ok(s),
            (None, Some(k)) => Ok(k),
            (None, None) => Err("Kein Dokument geöffnet".into()),
        }
    }

    /// The model of sheet `page` on either store, the sheet read first if need be.
    pub(crate) fn sheet(&mut self, page: i64) -> Result<std::sync::Arc<kxmodel::Sheet>, String> {
        let s = self.schematic()?;
        let id = s.open_sheet(page).ok_or("Blatt nicht gefunden")?;
        s.sheet(id).ok_or_else(|| "Blatt nicht gefunden".to_string())
    }

    /// The tag of `device` was typed by the agent: the path rule leaves it as typed. On a kloxy project the mark is part of
    /// the tool's change; on EWF the caller keeps it in the project file.
    pub(crate) fn typed_tag(&mut self, device: Option<kxmodel::DeviceId>) {
        let Some(d) = device else { return };
        match self.kloxy.as_mut() {
            Some(k) if self.session.is_none() => {
                k.set_tag_fixed(d, true);
            }
            _ => self.hand_tags.push(d),
        }
    }

    fn within_paper(&mut self, x: f64, y: f64) -> Result<(), String> {
        let h = self.sheet(self.page)?.header.clone();
        within_paper(&h, x, y)
    }
}

/// The tools on the schematic in the register: name, description for the model, permission, argument type
/// (`args`) and execution. The AI's tool list is built from it.
pub fn tools<'a>() -> Vec<Spec<'a, ToolCtx<'a>>> {
    vec![
        Spec::new("list_pages", "Listet alle Blätter des Projekts (Nummer und Titel).", Need::Read, list_pages).word("Blätter"),
        Spec::new(
            "get_page",
            "Liefert den Inhalt eines Blatts: Papier, Zeichenrahmen ('frame'), gesperrte Formularteile ('locked'), Geräte mit Handle, Kennzeichen, Rahmen und Anschlusspunkten, Leitungen und Texte. Jede Leitung nennt unter 'ends', woran ihr Leiter an beiden Enden hängt ('-K1:13', 'Punkt', 'Durchgang', 'Stoss'); 'frei' oder 'auf Leitung ohne Punkt' heisst: dort ist nichts verbunden. Ohne page das Blatt des Nutzers. Ein volles Blatt ist gross: lies zuerst mit overview=true (Geräte ohne Anschlüsse, Leitungen und Texte nur gezählt) und dann mit 'area' nur den Bereich, in dem du arbeitest.",
            Need::Read,
            get_page,
        ).word("Blatt lesen").team(Team::Read),
        Spec::new("get_symbol", "Liefert Details eines Symbols: Name, Art, Rahmen und Anschlusspunkte relativ zum Einfügepunkt.", Need::Read, get_symbol).word("Symbol").team(Team::Read),
        Spec::new(
            "check_consistency",
            "Prüft, ob dein Vorschlag übernommen werden darf: Konsistenz (Geräte gegen die Projektdatenbank), Verbindungen und Firmenstandard, einschliesslich deiner ungespeicherten Änderungen. Liefert die neuen Befunde seit Beginn des Vorschlags. Übernehmen ist nur ohne neue Befunde möglich.",
            Need::Read,
            check_consistency,
        ).word("Prüfung"),
        Spec::new(
            "list_field_devices",
            "Listet die Feldgeräte, für die place_field_feeder einen Abgang setzen kann (Pumpe, Motor, Ventilator, Fühler, Stellantrieb): Name, Anschlüsse mit Abstand von der linken Ader und die Abstände der Bänder unter der Klemmenlinie.",
            Need::Read,
            list_field_devices,
        ).word("Feldgeräte").team(Team::Read),
        Spec::new(
            "page_styles",
            "Wie ein Blatt aussieht: je Textart (Kennzeichen, Typ, Bezeichnung, Anschlüsse, freier Text …) die übliche Schriftgrösse, fett und Schriftart, was davon abweicht, und die Strichstärke der Leitungen. Nimm das, wenn der Nutzer sich auf das Aussehen eines Blatts bezieht („wie auf Blatt 130“) oder nach Schriftgrössen fragt.",
            Need::Read,
            page_styles,
        ).word("Schriften lesen"),
        Spec::new(
            "check_standard",
            "Prüft ein Blatt gegen den Firmenstandard (Textgrössen, Leitungsstärke, Raster, Klemmen auf einer Linie, Kabel unter der Klemmenlinie, Symbolstil). Liefert je Abweichung Regel, Text, Handles und ob fix_standard sie korrigieren kann.",
            Need::Read,
            check_standard,
        ).word("Firmenstandard").team(Team::Read),
        Spec::new(
            "place_symbol",
            "Platziert ein Symbol auf dem Blatt des Auftrags (Vorschlag), im Raster des Blatts. Nenne den Pfad ('path') statt x. Klemmen, Kabel, Feldgeräte, Schutz, Schütze und SPS-Kanäle kommen auf die Höhe ihrer Art nach dem Blattaufbau: y weglassen (ein anderes y gilt nicht, 'moved' im Ergebnis sagt es); y nur für Arten ohne feste Höhe (Kontakte, Kästen). Gibt Handle, Kennzeichen, Rahmen und die absoluten Anschlusspunkte zurück: schliesse immer dort an.",
            Need::Draw,
            place_symbol,
        ).word("Symbol setzen").team(Team::Add),
        Spec::new(
            "draw_wire",
            "Zeichnet eine Leitung als Linienzug durch die Punkte. Nur waagrechte oder senkrechte Segmente. Enden müssen exakt auf Anschlusspunkten liegen.",
            Need::Draw,
            draw_wire,
        ).word("Leitung").team(Team::Add),
        Spec::new(
            "connect",
            "Verbindet Anschlüsse nach Namen, mehrere in EINEM Aufruf: je Verbindung 'from' und 'to' als Kennzeichen:Anschluss wie in get_page ('-K1:13', '-X1:5'); ein Ende darf eine Schiene des Blatts sein ('L+', 'M', 'PE'): die Leitung trifft sie senkrecht, mit Verbindungspunkt. Den Weg legt das Programm: rechtwinklig um Geräte herum, andere Leitungen nur kreuzend, ohne fremde Anschlüsse zu berühren. Nimm das statt draw_wire mit Koordinaten. Was keinen freien Weg findet, steht in 'failed' (dann draw_wire).",
            Need::Draw,
            connect,
        ).word("Verbinden").team(Team::Add),
        Spec::new("add_junction", "Setzt einen Verbindungspunkt (Abzweig) auf eine Leitung.", Need::Draw, add_junction).word("Verbindungspunkt").team(Team::Add),
        Spec::new("add_text", "Setzt einen freien Text.", Need::Draw, add_text).word("Text").team(Team::Add),
        Spec::new(
            "place_field_feeder",
            "Setzt einen Feldabgang in einem Zug: Leitungen, Klemmen (setzen die Leiste des Blatts fort, nummeriert), Kabel (Adern 1…n) und das Feldgerät, übereinander auf den Höhen des Blattaufbaus (Klemmenlinie, Kabel, Feldgerät). Du nennst nur Gerät und x. Die Leitungen enden 20 pt über den Klemmen (stub_top_y): schliesse sie mit connect an, mit der Klemme als Ende ('-X5:1'); connect setzt am offenen Ende an. Bevorzuge dies gegenüber einzelnen place_symbol-Aufrufen für Klemmen, Kabel und Gerät.",
            Need::Draw,
            place_field_feeder,
        ).word("Feldabgang").team(Team::Add),
        Spec::new(
            "fix_standard",
            "Korrigiert die Abweichungen vom Firmenstandard auf dem Blatt des Nutzers (Texte, Leitungen, Raster, Klemmenlinie, Kabelbänder, Symbolstil) als Teil des Vorschlags. Mit rule nur eine Regel (z. B. 'Leitungen'). Ersetzte Symbole (Symbolstil) bekommen dabei neue Handles; die übrigen bleiben gültig.",
            Need::Draw,
            fix_standard,
        ).word("Firmenstandard korrigieren"),
        Spec::new(
            "delete_objects",
            "Löscht Objekte des Blatts (Vorschlag): Geräte komplett mit Kennzeichen-Nachführung, Leitungen, Texte, Verbindungspunkte. Die Handles der übrigen Objekte bleiben gültig.",
            Need::Draw,
            delete_objects,
        ).word("Löschen"),
        Spec::new("move_objects", "Verschiebt Objekte um dx/dy (auf Raster 10 gerundet). Angeschlossene Leitungen werden nachgezogen.", Need::Draw, move_objects).word("Verschieben"),
        Spec::new(
            "match_style",
            "Macht Blätter im Aussehen gleich wie ein Vorbild-Blatt, in EINEM Aufruf: Schriftgrösse, fett und Schriftart der Gerätetexte je Textart (Kennzeichen, Typ, Bezeichnung, Anschlüsse …) und die Strichstärke der Leitungen. Für „mach die Schrift wie auf Blatt 130“, „gleiche Schriftgrösse wie …“, „sieht anders aus als Blatt …“. Das Ergebnis nennt, was das Vorbild hat und was geändert wurde.",
            Need::Draw,
            match_style,
        ).word("Angleichen"),
        Spec::new(
            "set_style",
            "Ändert die Schrift einzelner Texte: freie Texte (Handle aus get_page 'texts') oder die Texte eines Geräts (Handle des Geräts; mit 'kind' nur eine Textart). Für ganze Blätter nimm match_style.",
            Need::Draw,
            set_style,
        ).word("Schrift"),
        Spec::new("set_text", "Ändert einen freien Text (Handle aus get_page 'texts').", Need::Draw, set_text).word("Text"),
        Spec::new(
            "list_plants",
            "Listet die Anlagen des Projekts nach den Blatttiteln (z. B. H12 Gruppe FBH: Blätter 130, 131, 132). Eine Anlage umfasst alle Blätter, deren Titel mit ihrem Kürzel beginnt.",
            Need::Any,
            list_plants,
        ).word("Anlagen lesen"),
        Spec::new(
            "add_page",
            "Legt ein neues, leeres Blatt an (Vorschlag) – mit dem Formular, das der Firmenstandard der Blattart gibt, sonst mit dem eines bestehenden Blatts (like_page). Danach arbeiten alle Zeichenwerkzeuge auf dem neuen Blatt. Liefert Nummer, Papier, Zeichenfläche und Pfade.",
            Need::Draw,
            add_page,
        ).word("Neues Blatt"),
        Spec::new(
            "read_form",
            "Liest das Formular eines Blatts: Papier, Zeichenfläche (nur dort zeichnen), Pfade (erster, Anzahl, Breite, linker Rand), die Felder des Schriftfelds mit ihrem Inhalt und welche Pflichtfelder nach ISO 7200 fehlen.",
            Need::Any,
            read_form,
        ).word("Formular lesen"),
        Spec::new(
            "copy_pages",
            "Kopiert ganze Blätter in EINEM Aufruf (Vorschlag): eine ganze Anlage ('plant': 'H12', 'new_plant': 'H13') oder einzelne Blätter ('pages'). Alle Texte, AKS und Titel bekommen den neuen Namen, Kennzeichen folgen den neuen Blattnummern, Netzschienen werden verknüpft. Ziel: der nächste freie Zehnerblock oder 'start'. Nimm das für 'mach H13 gleich wie H12' statt nachzuzeichnen.",
            Need::Draw,
            copy_pages,
        ).word("Blätter kopieren"),
        Spec::new(
            "delete_pages",
            "Löscht ganze Blätter mit allem darauf (Vorschlag; Verweise dorthin werden gelöst). Nur wenn der Auftrag das verlangt.",
            Need::Draw,
            delete_pages,
        ).word("Blätter löschen"),
        Spec::new(
            "open_page",
            "Wechselt auf ein bestehendes Blatt: danach arbeiten alle Zeichenwerkzeuge dort. Nimm das, wenn der Auftrag ein anderes Blatt betrifft als das, auf dem du stehst; für dieselbe Änderung auf vielen Blättern in einem Skript (run_script) je Blatt.",
            Need::DrawOrTag,
            open_page,
        ).word("Blatt wechseln"),
        Spec::new(
            "add_link",
            "Setzt einen Link als Text, z. B. auf ein Datenblatt. Im Editor (Doppelklick, Strg+Klick) und im PDF öffnet er die Adresse.",
            Need::Draw,
            add_link,
        ).word("Verweis").team(Team::Add),
        Spec::new(
            "link_to_device",
            "Macht Symbole zu Ansichten eines vorhandenen Geräts oder Kabels: weitere Klemmen gehören danach zur Leiste, Kontakte zur Spule, Adern zum Kabel, Teilsymbole zeigen das Kennzeichen. Kabelsymbole nur mit einem Kabel, alle anderen nur mit einem Gerät. Für Symbole ohne Gerät (Befund «Teilsymbol lose») oder um eine Ansicht einem anderen zuzuordnen.",
            Need::Draw,
            link_to_device,
        )
        .word("Verknüpfen"),
        Spec::new(
            "add_device_terminals",
            "Zeigt Anschlüsse eines vorhandenen Geräts (auch von einem anderen Blatt) auf diesem Blatt als Geräteklemmen, etwa die Störmeldung 11/14 einer Pumpe. Jede Klemme trägt das Kennzeichen des Geräts und gehört zu ihm; gibt die Anschlusspunkte zurück.",
            Need::Draw,
            add_device_terminals,
        )
        .word("Geräteklemme"),
        Spec::new("set_device_tag", "Setzt das Kennzeichen eines Geräts (auch vorhandener Geräte, Handle aus get_page). Trägt das Symbol ein Gerät mit weiteren Ansichten (Teilsymbole auf anderen Blättern), heissen alle danach so; an einem Kontakt oder Teilsymbol ordnet es nur dieses dem Gerät mit diesem Kennzeichen zu.", Need::DrawOrTag, set_device_tag).word("Kennzeichen").team(Team::Add),
    ]
}

/// Runs one tool call.
pub fn run_tool(ctx: &mut ToolCtx, name: &str, input: &Value) -> ToolResult {
    match tools().iter().find(|t| t.name == name) {
        Some(t) => t.call(ctx, input),
        None => Err(format!("Unbekanntes Werkzeug '{name}'")),
    }
}

fn within_paper(h: &kxmodel::PageHeader, x: f64, y: f64) -> Result<(), String> {
    let p = h.paper;
    if x < p[0] || y < p[1] || x > p[0] + p[2] || y > p[1] + p[3] {
        return Err(format!("Punkt ({x}, {y}) liegt ausserhalb des Blatts (x {}..{}, y {}..{})", p[0], p[0] + p[2], p[1], p[1] + p[3]));
    }
    Ok(())
}

/// Elements for the AI's handles (`handles: [..]`, stable ids from `get_page`); form parts are refused.
fn ids_of(m: &kxmodel::Sheet, page: i64, handles: &[u64]) -> Result<Vec<kxmodel::ElementId>, String> {
    let mut v = Vec::new();
    for &h in handles {
        let id = kxewf::model::from_handle(h).filter(|id| m.has(*id)).ok_or_else(|| format!("Handle {h} gibt es auf Blatt {page} nicht (gelöscht oder von einem anderen Blatt)"))?;
        if m.is_form(id) {
            return Err(format!("Handle {h} ist ein gesperrtes Formularteil und darf nicht geändert werden"));
        }
        v.push(id);
    }
    if v.is_empty() {
        return Err("Keine Handles angegeben".into());
    }
    Ok(v)
}
