//! Befehle (Entscheid E5): eine Id, ein Ergebnis. Menüband, Befehlszeile, Tasten und später die KI rufen dasselbe auf.
//! Die Ids stimmen mit dem Register der Oberfläche überein (`desktop/src/commands/registry.ts`).

use crate::draw::tools::{follow_route, Tool};
pub use crate::out::CommandOut;
use crate::out::{no as failed, ok as done};
use crate::workspace::Workspace;
use msformat::session::Transform;
use msproject::arrange::{align_plan, arrange_units, distribute_plan, Align};
use msproject::linemode::LineMode;
use serde::Serialize;
use std::collections::BTreeSet;

/// Wo ein Befehl wirkt (Etappe E3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Scope {
    /// auf dem Blatt oder der Auswahl darauf; geht auch neben einem offenen Vorschlag der KI (Etappe E2.3c-3)
    Page,
    /// auf dem ganzen Projekt, der Blattliste oder Projektdaten neben dem Schema, dazu Speichern (es schriebe den
    /// Vorschlag mit): wartet, solange ein Vorschlag der KI offen ist
    Project,
    /// Einstellung des Programms: gehört keinem Schema, geht auch ohne offenes
    App,
}

/// Wer einen Befehl aufruft.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Caller {
    /// Menüband, Befehlszeile, Strg+K und Tasten: steht im Register der Oberfläche (`registry.ts`)
    Menu,
    /// nur Reiter, Eigenschaften und Kontextmenü, mit Argument (`core.execArg`); kein Eintrag im Menü
    Inner,
}

/// Ein Befehl im Register des Kerns: Id wie in `registry.ts`, Geltung und wer ihn aufruft. Ausgeführt wird er in
/// `exec_core`; ein Test prüft, dass jeder Befehl des Registers dort ankommt und das Register zu `registry.ts` passt.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct CommandSpec {
    pub id: &'static str,
    pub scope: Scope,
    pub caller: Caller,
    /// wirkt auf das Blatt, das der Nutzer sieht, nicht auf das, auf dem zuletzt gewählt wurde
    pub on_view: bool,
    /// darf die KI ihn aufrufen (`run_command`)?
    pub ai: Option<AiUse>,
}

/// Ein Befehl, den die KI mit `run_command` aufrufen darf. Datei-, Export-, Lösch- und Einstellungsbefehle nie.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct AiUse {
    /// Bedeutung und Angaben, für die Werkzeugbeschreibung
    pub doc: &'static str,
    /// Name im Verlauf der KI (wie im Menüband)
    pub word: &'static str,
    /// ändert nur Nummern und Verweise: auch für Agenten, die Kennzeichen setzen, aber nicht zeichnen dürfen
    pub numbering: bool,
}

impl CommandSpec {
    const fn new(id: &'static str, scope: Scope) -> Self {
        CommandSpec { id, scope, caller: Caller::Menu, on_view: false, ai: None }
    }
    const fn page(id: &'static str) -> Self {
        Self::new(id, Scope::Page)
    }
    const fn project(id: &'static str) -> Self {
        Self::new(id, Scope::Project)
    }
    const fn app(id: &'static str) -> Self {
        Self::new(id, Scope::App)
    }
    const fn inner(mut self) -> Self {
        self.caller = Caller::Inner;
        self
    }
    const fn on_view(mut self) -> Self {
        self.on_view = true;
        self
    }
    /// die KI darf ihn aufrufen, wenn sie zeichnen darf
    const fn ai(mut self, word: &'static str, doc: &'static str) -> Self {
        self.ai = Some(AiUse { doc, word, numbering: false });
        self
    }
    /// die KI darf ihn auch aufrufen, wenn sie nur Kennzeichen setzen darf
    const fn ai_numbers(mut self, word: &'static str, doc: &'static str) -> Self {
        self.ai = Some(AiUse { doc, word, numbering: true });
        self
    }
}

/// Befehle, die der Kern ausführen kann. Alles andere zeigt die Oberfläche als gesperrt mit Etappe.
pub const COMMANDS: &[CommandSpec] = &[
    CommandSpec::project("proj.plant.new"),
    CommandSpec::project("proj.plant.change"),
    CommandSpec::page("proj.levels"),
    CommandSpec::project("sheet.props"),
    CommandSpec::project("sheet.kind"),
    CommandSpec::page("sheet.template"),
    CommandSpec::page("sel.set").inner(),
    CommandSpec::page("obj.text").inner(),
    CommandSpec::page("obj.style").inner(),
    CommandSpec::page("obj.pos").inner(),
    CommandSpec::page("obj.size").inner(),
    CommandSpec::project("cab.new").inner(),
    CommandSpec::project("cab.update"),
    CommandSpec::project("cab.move").inner(),
    CommandSpec::project("dev.type"),
    CommandSpec::project("dev.article"),
    CommandSpec::project("dev.aux"),
    CommandSpec::page("eval.list").inner(),
    CommandSpec::page("insert.macro.save"),
    CommandSpec::page("edit.copy"),
    CommandSpec::page("edit.cut"),
    CommandSpec::page("edit.paste"),
    CommandSpec::page("edit.paste.orig"),
    CommandSpec::page("edit.nudge").inner(),
    CommandSpec::page("edit.find"),
    CommandSpec::project("edit.replace"),
    CommandSpec::page("xlink.follow"),
    CommandSpec::page("xlink.goto").inner(),
    CommandSpec::page("nav.back"),
    CommandSpec::page("nav.forward"),
    CommandSpec::project("file.save"),
    CommandSpec::project("file.saveas"),
    CommandSpec::page("edit.undo"),
    CommandSpec::page("edit.redo"),
    CommandSpec::page("tool.select"),
    CommandSpec::page("tool.line"),
    CommandSpec::page("tool.point"),
    CommandSpec::page("mod.delete"),
    CommandSpec::page("mod.copy"),
    CommandSpec::page("arr.grid"),
    CommandSpec::page("align.left").ai("Ausgerichtet", "Auswahl an der linken Kante ausrichten. Braucht handles."),
    CommandSpec::page("align.hcenter").ai("Ausgerichtet", "Auswahl waagrecht mittig ausrichten. Braucht handles."),
    CommandSpec::page("align.right").ai("Ausgerichtet", "Auswahl an der rechten Kante ausrichten. Braucht handles."),
    CommandSpec::page("align.hdist").ai("Ausgerichtet", "Auswahl waagrecht gleichmässig verteilen. Braucht handles."),
    CommandSpec::page("align.top").ai("Ausgerichtet", "Auswahl an der oberen Kante ausrichten. Braucht handles."),
    CommandSpec::page("align.vcenter").ai("Ausgerichtet", "Auswahl senkrecht mittig ausrichten. Braucht handles."),
    CommandSpec::page("align.bottom").ai("Ausgerichtet", "Auswahl an der unteren Kante ausrichten. Braucht handles."),
    CommandSpec::page("align.vdist").ai("Ausgerichtet", "Auswahl senkrecht gleichmässig verteilen. Braucht handles."),
    CommandSpec::page("view.snap"),
    CommandSpec::page("view.track"),
    CommandSpec::page("tool.place"),
    CommandSpec::page("tool.place.rotate"),
    CommandSpec::page("tool.place.mirror"),
    CommandSpec::page("tool.place.variant"),
    CommandSpec::page("tool.place.variant.back"),
    CommandSpec::page("tool.place.article").inner(),
    CommandSpec::page("tool.feeder"),
    CommandSpec::page("tool.text"),
    CommandSpec::page("tool.text.commit").inner(),
    CommandSpec::page("tool.terminal"),
    CommandSpec::page("tool.multi"),
    CommandSpec::page("mod.array"),
    CommandSpec::page("text.set").inner(),
    CommandSpec::page("tool.shapes"),
    CommandSpec::page("tool.rect"),
    CommandSpec::page("tool.rrect"),
    CommandSpec::page("tool.oval"),
    CommandSpec::page("tool.arc"),
    CommandSpec::page("tool.poly"),
    CommandSpec::page("tool.curve"),
    CommandSpec::page("tool.arrow"),
    CommandSpec::page("dev.tag"),
    CommandSpec::page("linemode.90"),
    CommandSpec::page("linemode.auto"),
    CommandSpec::page("linemode.45"),
    CommandSpec::page("linemode.frei"),
    CommandSpec::page("edit.selectall"),
    CommandSpec::page("mod.rotate"),
    CommandSpec::page("mod.rotate.left"),
    CommandSpec::page("mod.rotate.180"),
    CommandSpec::page("mod.mirror"),
    CommandSpec::page("mod.flip"),
    CommandSpec::page("mod.front"),
    CommandSpec::page("mod.back"),
    CommandSpec::page("arr.connect").ai("Verbunden", "Gewählte Geräte untereinander verbinden (freie Anschlüsse in Flucht). Braucht handles."),
    CommandSpec::page("arr.wires").ai("Leitungen geordnet", "Leitungen der Auswahl ordnen (rechtwinklig, Abstände). Braucht handles."),
    CommandSpec::page("arr.devices").ai("Geräte geordnet", "Gewählte Geräte ordnen und verbinden. Braucht handles."),
    CommandSpec::page("auto.accept"),
    CommandSpec::page("auto.page"),
    CommandSpec::page("form.field").inner(),
    CommandSpec::page("mod.lock"),
    CommandSpec::page("mod.unlock"),
    CommandSpec::page("mod.unlock.page"),
    CommandSpec::page("mod.protect"),
    CommandSpec::project("term.number").ai_numbers(
        "Klemmen nummeriert",
        "Klemmen einer Leiste durchnummerieren: 'target' = Leiste (z. B. '-X1'), dazu 'start' und 'only_numbers'. Alle Leisten des Projekts nur mit 'all' und nur, wenn der Auftrag das verlangt.",
    ),
    CommandSpec::project("term.plan"),
    CommandSpec::project("term.breaks").ai_numbers("Unterbrechungsstellen", "Verweise der Abbruchstellen (Gegenstücke gleichen Potentials) neu zuweisen."),
    CommandSpec::page("cable.cable"),
    CommandSpec::project("cable.number").ai_numbers("Adern nummeriert", "Adern eines Kabels durchnummerieren: 'target' = Kabel (z. B. '-W1'), dazu 'start'. Alle Kabel des Projekts nur mit 'all'."),
    CommandSpec::project("cable.wirenums").ai_numbers(
        "Leiternummern",
        "Leiternummern als Texte neben die Leitungen schreiben: 'prefix' (z. B. 'W'), 'start', 'names' (benannte Leitungen behalten ihren Namen); mit 'remove' entfernen.",
    ),
    CommandSpec::project("proj.number").ai_numbers(
        "Geräte nummeriert",
        "Alle Schaltgeräte je Kennbuchstabe neu nummerieren (-K1, -K2 …), Reihenfolge Blatt, Strompfad, oben nach unten. Nur auf ausdrücklichen Wunsch: bestehende Nummern ändern sich.",
    ),
    CommandSpec::project("sheet.refresh").ai_numbers("Blatt aktualisiert", "Felder, Querverweise, Kontaktspiegel, Unterbrechungsstellen-Nummern und Listenblätter neu berechnen."),
    CommandSpec::page("check.connections"),
    CommandSpec::project("insert.net")
        .on_view()
        .ai("Netzschienen gesetzt", "Netzschienen ins Blatt setzen: 'target' = Nummer oder Name des Schienensatzes (leer = erster); mit 'own' ein Firmennetz dieses Namens."),
    CommandSpec::project("insert.kit").on_view().ai("Paket gesetzt", "Paket unter die Schienen setzen: 'target' = Paket (Abgang 1~, Abgang 3~, Motorabgang 3~, Heizung 3~), 'x' = Stelle im Blatt."),
    CommandSpec::project("insert.macro").on_view(),
    CommandSpec::page("insert.date").on_view(),
    CommandSpec::page("mod.swap"),
    CommandSpec::project("proj.data"),
    CommandSpec::project("proj.company"),
    CommandSpec::project("proj.translate"),
    CommandSpec::page("view.grid"),
    CommandSpec::project("io.module"),
    CommandSpec::project("io.assign"),
    CommandSpec::project("io.sheets").on_view(),
    CommandSpec::page("io.excel"),
    CommandSpec::page("plc.station").inner(),
    CommandSpec::page("plc.module").inner(),
    CommandSpec::page("plc.assign").inner(),
    CommandSpec::page("plc.config").inner(),
    CommandSpec::page("plc.auto").inner(),
    CommandSpec::page("plc.setting").inner(),
    CommandSpec::page("plc.place").inner(),
    CommandSpec::page("plc.sheet").inner(),
    CommandSpec::page("plc.link").inner(),
    CommandSpec::page("plc.refresh"),
    CommandSpec::page("plc.card").inner(),
    CommandSpec::page("plc.select").inner(),
    CommandSpec::page("plc.plug").inner(),
    CommandSpec::page("plc.unlink").inner(),
    CommandSpec::page("tpl.save").inner(),
    CommandSpec::project("mod.move"),
    CommandSpec::project("pr.aggregate"),
    CommandSpec::project("pr.pipe"),
    CommandSpec::project("pr.datapoint"),
    CommandSpec::page("pr.catalog"),
    CommandSpec::project("pr.reconcile"),
    CommandSpec::page("cat.edit"),
    CommandSpec::page("sym.edit"),
    CommandSpec::app("app.settings"),
    CommandSpec::project("pr.typical"),
    CommandSpec::project("tool.typical").inner(),
    CommandSpec::project("pr.rename"),
    CommandSpec::page("proj.folders"),
    CommandSpec::project("pr.assign").inner(),
    CommandSpec::project("pr.medium").inner(),
    CommandSpec::project("pr.arrow").inner(),
    CommandSpec::project("pr.label").inner(),
    CommandSpec::project("pr.link").inner(),
    CommandSpec::project("pr.chain").inner(),
    CommandSpec::project("proj.tagrule"),
    CommandSpec::page("check.designations"),
    CommandSpec::project("proj.designations.apply"),
    CommandSpec::page("check.standard"),
    CommandSpec::page("check.texts"),
    CommandSpec::page("check.pipes"),
    CommandSpec::page("sim.toggle"),
    CommandSpec::page("sim.reset"),
    CommandSpec::page("out.svg"),
    CommandSpec::page("out.revpdf"),
    CommandSpec::page("ver.save"),
];

/// Ein Befehl des Registers.
pub fn spec(id: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|c| c.id == id)
}

pub fn implemented() -> Vec<&'static str> {
    COMMANDS.iter().map(|c| c.id).collect()
}

pub fn exec(w: &mut Workspace, id: &str) -> CommandOut {
    exec_arg(w, id, None)
}

/// Befehl mit Argument: `tool.place` (Symbol-Id), `dev.tag` (neues Kennzeichen des gewählten Geräts). Danach läuft der
/// Nachlauf (`plant::follow`): was der Befehl an verknüpften Texten falsch gemacht hat, folgt im selben Schritt. Ein
/// ausstehender Nachlauf einer Eingabe läuft vorher und bleibt in deren Schritt.
pub fn exec_arg(w: &mut Workspace, id: &str, arg: Option<&str>) -> CommandOut {
    w.settle_follow();
    let guard = w.rule_guard();
    let mut out = exec_core(w, id, arg);
    // Regeln an einer Stelle: ein Befehl, der eine verletzt, ist ganz zurückgenommen
    if let Some(msg) = w.enforce(guard) {
        out = failed(w, msg);
    }
    let f = w.follow_after();
    if !f.pages.is_empty() {
        for p in f.pages {
            if !out.changed.contains(&p) {
                out.changed.push(p);
            }
        }
        out.gen = w.gen;
        out.flags = Some(w.flags());
    }
    if !f.message.is_empty() {
        out.message = if out.message.is_empty() { f.message } else { format!("{} {}", out.message, f.message) };
    }
    out
}

fn exec_core(w: &mut Workspace, id: &str, arg: Option<&str>) -> CommandOut {
    let spec = spec(id);
    // Einstellungen des Programms gehören keinem Schema: auch ohne offenes Schema (heute nur `app.settings`)
    if spec.is_some_and(|c| c.scope == Scope::App) {
        return crate::base::settings::command(w, arg);
    }
    if !w.is_open() {
        return failed(w, "Kein Schema geöffnet.");
    }
    let page = w.sel_page;
    // Ein offener KI-Vorschlag liegt neben der Arbeit des Nutzers (Etappe E2.3c-3): Zeichnen und Ändern auf den Blättern
    // gehen weiter, Verwerfen nimmt nur die Änderungen der KI zurück. Warten müssen nur Befehle für das ganze Projekt.
    if w.proposal_open() && !w.ai_command && spec.is_some_and(|c| c.scope == Scope::Project) {
        return failed(w, "Erst den Vorschlag der KI übernehmen oder verwerfen.");
    }
    // page-wide commands act on the page the user sees, not on where the selection happens to be
    if spec.is_some_and(|c| c.on_view) && w.view_page != 0 && w.sel_page != w.view_page {
        w.selection.clear();
        w.sel_page = w.view_page;
    }
    match id {
        "edit.copy" => crate::draw::clipboard::copy(w),
        "edit.cut" => crate::draw::clipboard::cut(w),
        "edit.paste" => crate::draw::clipboard::paste(w, arg, false),
        "edit.paste.orig" => crate::draw::clipboard::paste(w, arg, true),
        "edit.nudge" => crate::draw::moving::nudge(w, arg),
        "edit.find" => crate::draw::search::find(w, arg),
        "edit.replace" => crate::draw::search::replace(w, arg),
        "xlink.follow" => crate::draw::xlink::follow_selection(w),
        "xlink.goto" => crate::draw::xlink::goto_sym(w, arg),
        "nav.back" => crate::draw::xlink::navigate(w, true),
        "nav.forward" => crate::draw::xlink::navigate(w, false),
        "tool.place" => match arg.map(|a| w.start_place(a)) {
            Some(Ok(m)) => done(w, m, vec![]),
            Some(Err(e)) => failed(w, e),
            None => failed(w, "Kein Symbol angegeben."),
        },
        "tool.place.article" => match arg.map(|a| w.start_place_article(a, &crate::articles::ArtSources::default())) {
            Some(Ok(m)) => {
                let ghost = w.tool.place.clone();
                let mut r = done(w, m, vec![]);
                r.ghost = ghost;
                r
            }
            Some(Err(e)) => failed(w, e),
            None => failed(w, "Kein Artikel angegeben."),
        },
        "tool.place.rotate" => crate::draw::place::turn(w, false),
        "tool.place.mirror" => crate::draw::place::turn(w, true),
        "tool.place.variant" => crate::draw::place::variant(w, false),
        "tool.place.variant.back" => crate::draw::place::variant(w, true),
        "tool.feeder" => match arg.map(|a| w.start_feeder(a)) {
            Some(Ok((m, ghost))) => {
                let mut r = done(w, m, vec![]);
                r.ghost = Some(ghost);
                r
            }
            Some(Err(e)) => failed(w, e),
            None => failed(w, "Kein Feldgerät angegeben. Links unter „Zu platzieren“ ein Gerät wählen."),
        },
        "dev.tag" => set_tag(w, arg.unwrap_or("")),
        "file.saveas" => match arg.filter(|a| !a.trim().is_empty()).map(|a| crate::docs::projdata::path_guard(w, a).and_then(|_| w.save_as(std::path::Path::new(a)))) {
            Some(Ok(p)) => {
                let warn = w.take_message();
                let m = if warn.is_empty() { format!("Gespeichert unter {}", p.display()) } else { format!("Gespeichert unter {}. {warn}", p.display()) };
                done(w, m, vec![])
            }
            Some(Err(e)) => failed(w, format!("Speichern unter fehlgeschlagen: {e}")),
            None => failed(w, "Kein Ziel angegeben."),
        },
        "ver.save" => crate::docs::versions::ver_save_cmd(w, arg),
        "file.save" => match w.save() {
            Ok(Some(b)) => done(w, format!("Gespeichert. Sicherungskopie des Originals: {}", b.display()), vec![]),
            Ok(None) => done(w, "Gespeichert.", vec![]),
            Err(e) => failed(w, format!("Speichern fehlgeschlagen: {e}")),
        },
        "edit.undo" => {
            // mitten im Leitungzeichnen: wie Backspace, das letzte Stück zurück und von dessen Anfang weiter (sonst liefe die
            // Leitung vom zurückgenommenen Punkt aus weiter und hinge frei in der Luft)
            if w.tool.line_from.is_some() {
                let mut tmp = crate::draw::tools::InputOut::default();
                w.line_back(&mut tmp);
                let pages = all_pages(w);
                // die genauere Meldung von line_back („Letztes Stück zurückgenommen“, „Startpunkt entfernt“ …)
                let msg = w.take_message();
                return done(w, if msg.is_empty() { "Rückgängig." } else { &msg }, pages);
            }
            if w.undo() {
                let pages = all_pages(w);
                let note = w.take_step_note();
                done(w, if note.is_empty() { "Rückgängig.".to_string() } else { format!("Rückgängig: {note}.") }, pages)
            } else {
                failed(w, "Nichts zum Rückgängigmachen.")
            }
        }
        "edit.redo" => {
            // Wiederholen beendet eine laufende Leitung (ihr Startpunkt passte sonst nicht mehr zum Blatt)
            if w.tool.line_from.is_some() {
                w.end_line();
            }
            if w.redo() {
                let pages = all_pages(w);
                let note = w.take_step_note();
                done(w, if note.is_empty() { "Wiederholt.".to_string() } else { format!("Wiederholt: {note}.") }, pages)
            } else {
                failed(w, "Nichts zum Wiederholen.")
            }
        }
        "tool.select" => {
            w.set_tool(Tool::Select);
            done(w, "Auswahl", vec![])
        }
        "tool.line" => {
            w.set_tool(Tool::Line);
            done(w, "LEITUNG Startpunkt angeben", vec![])
        }
        "tool.text" => {
            w.set_tool(Tool::Text);
            done(w, "TEXT Stelle auf dem Blatt wählen", vec![])
        }
        "tool.terminal" => match w.start_terminal(arg) {
            Ok((m, ghost)) => {
                let mut r = done(w, m, vec![]);
                r.ghost = Some(ghost);
                r
            }
            Err(e) => failed(w, e),
        },
        "tool.shapes" | "tool.rect" | "tool.rrect" | "tool.oval" | "tool.arc" | "tool.poly" | "tool.curve" | "tool.arrow" => {
            let kind = match id {
                "tool.rrect" => "RRect",
                "tool.oval" => "Oval",
                "tool.arc" => "Arc",
                "tool.poly" => "Poly",
                "tool.curve" => "Curve",
                "tool.arrow" => "Line_arr",
                _ => "Rect",
            };
            match w.start_shape(kind) {
                Ok(m) => done(w, m, vec![]),
                Err(e) => failed(w, e),
            }
        }
        "text.set" => match w.commit_text_edit(arg.unwrap_or("")) {
            Ok(page) => done(w, "Text geändert.", vec![page]),
            Err(e) => failed(w, e),
        },
        "mod.array" => match w.start_array() {
            Ok(m) => done(w, m, vec![]),
            Err(e) => failed(w, e),
        },
        "tool.multi" => {
            let m = w.start_multi();
            done(w, m, vec![])
        }
        "tool.text.commit" => match w.commit_text(arg.unwrap_or("")) {
            Ok(page) => done(w, "Text eingefügt.", vec![page]),
            Err(e) => failed(w, e),
        },
        "tool.point" => {
            w.set_tool(Tool::Point);
            done(w, "PUNKT Position angeben", vec![])
        }
        "view.snap" => {
            let on = !w.grid_snap();
            w.set_grid_snap(on);
            done(w, format!("Fangen: {}", if on { "an" } else { "aus" }), vec![])
        }
        "view.track" => {
            let on = !w.track();
            w.set_track(on);
            // die Wahl gilt auch beim nächsten Start (nur im Programm: ohne `settings::init` schreibt der Kern keine Datei)
            crate::base::settings::remember_track(on);
            done(w, format!("Fang-Spur: {}", if on { "an" } else { "aus" }), vec![])
        }
        "linemode.90" | "linemode.auto" | "linemode.45" | "linemode.frei" => {
            let (m, name) = match id {
                "linemode.90" => (LineMode::Ortho, "90°"),
                "linemode.auto" => (LineMode::Auto, "Auto"),
                "linemode.45" => (LineMode::Deg45, "45°"),
                _ => (LineMode::Free, "Frei"),
            };
            w.set_line_mode(m);
            done(w, format!("Linienmodus {name}"), vec![])
        }
        "edit.selectall" => {
            let page = if page > 0 { page } else { w.session.as_ref().and_then(|s| s.page_list().first().map(|p| p.0)).unwrap_or(0) };
            let items = w.page_items(page);
            let ids = {
                let ok = w.selectable(page);
                crate::base::geometry::in_rect(&items, [f64::MIN / 4.0, f64::MIN / 4.0, f64::MAX / 4.0, f64::MAX / 4.0], false, &ok)
            };
            w.select_ids(page, ids);
            // gezählt wie in Menüband und Eigenschaften: ein Gerät mit seinen Texten ist ein Objekt
            let n = w.sel_units();
            done(w, format!("{n} {} gewählt", if n == 1 { "Objekt" } else { "Objekte" }), vec![])
        }
        "mod.delete" => {
            if w.selection.is_empty() {
                return failed(w, "Nichts gewählt.");
            }
            let sel = w.sel_ids();
            w.checkpoint();
            w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").delete_objects(page, &sel);
            w.selection.clear();
            w.touch(page);
            done(w, format!("{} Objekte gelöscht.", sel.len()), vec![page])
        }
        "mod.copy" => {
            if w.selection.is_empty() {
                return failed(w, "Nichts gewählt.");
            }
            let sel = w.sel_ids();
            let clip = w.session.as_ref().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").copy(page, &sel);
            let Some(clip) = clip else { return failed(w, "Kopieren nicht möglich.") };
            w.checkpoint();
            match w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").paste(page, &clip, 20.0, -20.0) {
                Some(range) => {
                    w.select_ids(page, range);
                    w.touch(page);
                    done(w, "Kopie eingefügt (20 pt versetzt).", vec![page])
                }
                None => {
                    w.drop_checkpoint();
                    failed(w, "Einfügen nicht möglich.")
                }
            }
        }
        "align.left" => align(w, Align::Left, "Linke Kanten bündig"),
        "align.hcenter" => align(w, Align::CenterH, "Mittig senkrecht ausgerichtet"),
        "align.right" => align(w, Align::Right, "Rechte Kanten bündig"),
        "align.top" => align(w, Align::Top, "Oberkanten bündig"),
        "align.vcenter" => align(w, Align::CenterV, "Mittig waagrecht ausgerichtet"),
        "align.bottom" => align(w, Align::Bottom, "Unterkanten bündig"),
        "align.hdist" => distribute(w, true),
        "align.vdist" => distribute(w, false),
        "arr.grid" => to_grid(w),
        "mod.rotate" => crate::draw::modify::transform(w, Transform::Rot90, "Gedreht (90° rechts)"),
        "mod.rotate.left" => crate::draw::modify::transform(w, Transform::Rot270, "Gedreht (90° links)"),
        "mod.rotate.180" => crate::draw::modify::transform(w, Transform::Rot180, "Gedreht (180°)"),
        "mod.mirror" => crate::draw::modify::transform(w, Transform::FlipH, "Waagrecht gespiegelt"),
        "mod.flip" => crate::draw::modify::transform(w, Transform::FlipV, "Senkrecht gespiegelt"),
        "mod.front" => crate::draw::modify::order(w, true),
        "mod.back" => crate::draw::modify::order(w, false),
        "arr.connect" => crate::draw::modify::connect(w),
        "arr.wires" => crate::draw::modify::tidy_wires(w),
        "arr.devices" => crate::draw::modify::arrange_devices(w),
        "auto.accept" => crate::draw::autoconnect::accept(w),
        "auto.page" => crate::draw::autoconnect::propose_page_cmd(w),
        "form.field" => crate::draw::feedback::form_field_cmd(w, arg),
        "term.number" => crate::docs::terms::term_number(w, arg),
        "term.plan" => crate::docs::terms::term_plan(w, arg),
        "term.breaks" => crate::docs::terms::term_breaks(w, arg),
        "cable.cable" => crate::docs::terms::cable_cable(w, arg),
        "cable.number" => crate::docs::terms::cable_number(w, arg),
        "cable.wirenums" => crate::docs::terms::cable_wirenums(w, arg),
        "proj.number" => crate::docs::terms::proj_number(w, arg),
        "proj.tagrule" => tag_rule(w, arg.unwrap_or("")),
        "sheet.refresh" => crate::docs::terms::sheet_refresh(w, arg),
        "check.connections" => crate::docs::terms::check_connections(w, arg),
        "proj.data" => crate::docs::projdata::proj_data(w, arg),
        "proj.company" => crate::docs::projdata::proj_company(w, arg),
        "proj.translate" => crate::docs::projdata::proj_translate(w, arg),
        "view.grid" => {
            let (on, msg) = crate::docs::projdata::grid_toggle(w.show_grid(), arg);
            w.set_show_grid(on);
            done(w, msg, vec![])
        }
        "io.module" => crate::plant::io::io_module(w, arg),
        "plc.station" => crate::plant::plc::station(w, arg),
        "plc.module" => crate::plant::plc::module(w, arg),
        "plc.assign" => crate::plant::plc::assign(w, arg),
        "plc.config" => crate::plant::plc::config(w, arg),
        "plc.auto" => crate::plant::plc::auto(w, arg),
        "plc.setting" => crate::plant::plc::setting(w, arg),
        "plc.place" => crate::plant::plc::place(w, arg),
        "plc.sheet" => crate::plant::plc::sheet(w, arg),
        "plc.link" => crate::plant::plc::link(w, arg),
        "plc.refresh" => crate::plant::plc::refresh(w, arg),
        "plc.card" => crate::plant::plcdraw::card(w, arg),
        "plc.select" => crate::plant::plcdraw::select(w, arg),
        "plc.plug" => crate::plant::plcdraw::plug_selected(w, arg),
        "plc.unlink" => crate::plant::plcdraw::unlink_selected(w, arg),
        "tpl.save" => crate::plant::templates::save(w, arg),
        "io.assign" => crate::plant::io::io_assign(w, arg),
        "io.sheets" => crate::plant::io::io_sheets(w, arg),
        "io.excel" => crate::plant::io::io_excel(w, arg),
        "pr.aggregate" => crate::plant::principle::aggregate(w, arg),
        "pr.pipe" => crate::plant::principle::pipe(w, arg),
        "pr.datapoint" => crate::plant::principle::datapoint(w, arg),
        "pr.catalog" => crate::plant::principle::catalog(w, arg),
        "pr.reconcile" => crate::plant::principle::reconcile(w, arg),
        "cat.edit" => crate::edit::catalog_edit::command(w, arg),
        "sym.edit" => crate::edit::symbol_edit::command(w, arg),
        "check.designations" => crate::check::checks::check_designations_cmd(w, arg),
        "proj.designations.apply" => crate::check::checks::designations_apply_cmd(w, arg),
        "check.standard" => crate::check::standard::check_standard_cmd(w, arg),
        "check.texts" => crate::check::checks::check_texts_cmd(w, arg),
        "check.pipes" => crate::check::checks::check_pipes_cmd(w),
        "sim.toggle" | "sim.reset" => crate::check::sim::command(w, id, arg),
        "out.svg" => crate::docs::revview::out_svg_cmd(w, arg),
        "out.revpdf" => crate::docs::revview::out_revpdf_cmd(w, arg),
        "mod.move" => match w.start_move() {
            Ok(m) => done(w, m, vec![]),
            Err(e) => failed(w, e),
        },
        "insert.net" => crate::draw::insert::insert_net(w, arg),
        "insert.kit" => crate::draw::insert::insert_kit(w, arg),
        "insert.macro" => crate::draw::insert::insert_macro(w, arg),
        "insert.date" => crate::draw::insert::insert_date(w, arg),
        "mod.swap" => crate::draw::insert::swap(w, arg),
        "mod.lock" => crate::draw::protect::protect(w, true),
        "mod.unlock" => crate::draw::protect::protect(w, false),
        "mod.unlock.page" => crate::draw::protect::unlock_page(w),
        "mod.protect" => crate::draw::protect::toggle(w),
        "proj.plant.new" => crate::plant::structure::plant_new_cmd(w, arg),
        "proj.plant.change" => crate::plant::structure::plant_change_cmd(w, arg),
        "proj.levels" => crate::plant::structure::levels_cmd(w, arg),
        "sheet.props" => crate::plant::structure::sheet_props_cmd(w, arg),
        "sheet.kind" => crate::plant::structure::sheet_kind_cmd(w, arg),
        "sheet.template" => crate::plant::structure::sheet_template_cmd(w, arg),
        "sel.set" => crate::plant::inspector::sel_set(w, arg),
        "obj.text" => crate::plant::inspector::obj_text(w, arg),
        "obj.style" => crate::plant::inspector::obj_style(w, arg),
        "obj.pos" => crate::plant::inspector::obj_pos(w, arg),
        "obj.size" => crate::plant::inspector::obj_size(w, arg),
        "cab.new" => crate::docs::cabinet::cab_new(w, arg),
        "cab.update" => crate::docs::cabinet::cab_update(w, arg),
        "cab.move" => crate::docs::cabinet::cab_move(w, arg),
        "dev.type" => crate::docs::articles::dev_type(w, arg),
        "dev.article" => crate::docs::articles::dev_article(w, arg),
        "dev.aux" => crate::docs::articles::dev_aux(w, arg),
        "eval.list" => crate::docs::evaluations::eval_command(w, arg),
        "insert.macro.save" => crate::docs::macros::command(w, arg),
        "pr.typical" => crate::plant::plantcmd::typical_cmd(w, arg),
        "tool.typical" => crate::plant::plantcmd::tool_typical(w, arg),
        "pr.rename" => crate::plant::plantcmd::rename_cmd(w, arg),
        "proj.folders" => crate::plant::plantcmd::folders_cmd(w, arg),
        "pr.assign" | "pr.medium" | "pr.arrow" | "pr.label" | "pr.link" => crate::plant::context::action(w, id, arg),
        "pr.chain" => crate::plant::chain::command(w, arg),
        _ => failed(w, format!("Befehl „{id}“ gibt es im Kern noch nicht.")),
    }
}

fn all_pages(w: &Workspace) -> Vec<i64> {
    w.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default()
}

/// Einheiten (Geräte, einzelne Objekte) mit ihren Verschiebungen ausführen; folgt Leitungen mit.
/// Die Kennungen bleiben beim Verschieben, die Auswahl und die übrigen Einheiten brauchen kein Nachführen.
fn move_units(w: &mut Workspace, page: i64, moves: Vec<(Vec<kxmodel::ElementId>, f64, f64)>) -> usize {
    let mut moved = 0;
    for (ids, dx, dy) in moves {
        if dx.abs() < 1e-9 && dy.abs() < 1e-9 {
            continue;
        }
        let s = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
        s.move_with_wires(page, &ids, [dx, dy], &follow_route, true);
        moved += 1;
    }
    moved
}

fn units_of(w: &mut Workspace, page: i64) -> Vec<msproject::arrange::Unit> {
    let items = w.page_items(page);
    let sel: BTreeSet<kxmodel::ElementId> = w.sel_ids().into_iter().collect();
    match w.session.as_ref().and_then(|s| s.model(page)) {
        Some(m) => arrange_units(&m, &items, &sel),
        None => vec![],
    }
}

fn align(w: &mut Workspace, a: Align, what: &str) -> CommandOut {
    let page = w.sel_page;
    let units = units_of(w, page);
    if units.len() < 2 {
        return failed(w, "Ausrichten: mindestens zwei Geräte oder Objekte wählen.");
    }
    let boxes: Vec<[f64; 4]> = units.iter().map(|u| u.b).collect();
    let plan = align_plan(&boxes, a);
    let moves = units.into_iter().zip(plan).map(|(u, (dx, dy))| (u.ids, dx, dy)).collect();
    w.checkpoint();
    let n = move_units(w, page, moves);
    w.touch(page);
    done(w, format!("{what}: {n} verschoben."), vec![page])
}

fn distribute(w: &mut Workspace, horizontal: bool) -> CommandOut {
    let page = w.sel_page;
    let units = units_of(w, page);
    if units.len() < 3 {
        return failed(w, "Verteilen: mindestens drei Geräte oder Objekte wählen.");
    }
    let boxes: Vec<[f64; 4]> = units.iter().map(|u| u.b).collect();
    let plan = distribute_plan(&boxes, horizontal);
    let moves = units.into_iter().zip(plan).map(|(u, (dx, dy))| (u.ids, dx, dy)).collect();
    w.checkpoint();
    let n = move_units(w, page, moves);
    w.touch(page);
    done(w, format!("Gleichmässig verteilt: {n} verschoben."), vec![page])
}

/// Auswahl aufs Raster: jede Einheit mit ihrer linken unteren Ecke.
fn to_grid(w: &mut Workspace) -> CommandOut {
    let page = w.sel_page;
    let units = units_of(w, page);
    if units.is_empty() {
        return failed(w, "Am Raster: Objekte wählen.");
    }
    let h = w.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.header()).unwrap_or_default();
    let grid = if h.grid > 0.0 { h.grid } else { 10.0 };
    let moves = units
        .into_iter()
        .map(|u| {
            let x = h.zero[0] + ((u.b[0] - h.zero[0]) / grid).round() * grid;
            let y = h.zero[1] + ((u.b[1] - h.zero[1]) / grid).round() * grid;
            (u.ids, x - u.b[0], y - u.b[1])
        })
        .collect();
    w.checkpoint();
    let n = move_units(w, page, moves);
    w.touch(page);
    done(w, format!("Am Raster: {n} verschoben."), vec![page])
}

/// Was der Eigenschaften-Kopf zur Auswahl zeigt.
#[derive(Serialize, Default)]
pub struct Inspect {
    pub count: usize,
    pub page: i64,
    pub device: Option<DeviceInfo>,
    /// Abschnitte des Inspektors (nur von `inspector::inspect_full` gefüllt)
    pub detail: Option<crate::plant::inspector::InspectDetail>,
}

#[derive(Serialize)]
pub struct DeviceInfo {
    pub tag: String,
    pub handle: kxmodel::ElementId,
    pub parts: usize,
}

/// Erstes gewähltes Gerät (Gruppe mit Kennzeichenfeld): Blatt, Gerät, Zahl der Teile, Kennzeichentext, Kennzeichen.
fn selected_device(w: &Workspace) -> Option<(i64, kxmodel::ElementId, usize, kxmodel::ElementId, String)> {
    let page = w.sel_page;
    let m = w.session.as_ref()?.model(page)?;
    for i in w.sel_ids() {
        if let Some(d) = m.device_of(i) {
            if let Some(t) = d.text(&kxmodel::Field::Tag) {
                return Some((page, d.id, d.members.len(), t.id, t.text.replace('\n', " ")));
            }
        }
    }
    None
}

pub fn inspect(w: &Workspace) -> Inspect {
    let device = selected_device(w).map(|(_, a, b, _, tag)| DeviceInfo { tag, handle: a, parts: b });
    Inspect { count: w.selection.len(), page: w.sel_page, device, detail: None }
}

/// `proj.tagrule` (Kennzeichnung): `pfad` = Kennzeichen aus Blatt, Kennbuchstabe und Pfad (`-101M2`, mehrere im Pfad
/// `-101X2.1`, `.2`), live nachgeführt, auch Klemmenleisten (eine Leiste je Pfad); `nummer` = fortlaufend wie bisher (die
/// Kennzeichen bleiben, wie sie sind); `muster=…` stellt das Muster ein (`{blatt}`, `{bk}`, `{pfad}`; leer = Standard).
/// Einschalten oder ein neues Muster benennt sofort um, ein Rückgängig-Schritt.
fn tag_rule(w: &mut Workspace, arg: &str) -> CommandOut {
    if let Some(p) = arg.trim().strip_prefix("muster=") {
        return tag_pattern(w, p.trim());
    }
    if let Some((k, v)) = arg.trim().split_once('=') {
        return tag_option(w, k.trim(), v.trim());
    }
    let want = match arg.trim().to_lowercase().as_str() {
        "pfad" | "nach pfad" | "path" => "pfad",
        "nummer" | "fortlaufend" | "" => "",
        other => return failed(w, format!("Regel „{other}“ unbekannt: pfad oder nummer.")),
    };
    if w.session.as_ref().and_then(|s| s.project()).is_none() {
        return failed(w, "Das braucht ein Projekt mit Blättern.");
    }
    if !crate::plant::io::ensure_kp(w) {
        return failed(w, "Kein Schema geöffnet.");
    }
    if w.tag_rule_on() == (want == "pfad") {
        return done(w, if want.is_empty() { "Kennzeichnung ist schon fortlaufend." } else { "Kennzeichnung ist schon nach Pfad." }, vec![]);
    }
    w.checkpoint();
    w.mark_side();
    if let Some(k) = w.kp.as_mut() {
        k.tag_rule = want.to_string();
    }
    // im Kopf wie EWF: bks (Blatt vorne, 101M2) oder kbs (M1012); aus = fortlaufend
    let mode = if want.is_empty() {
        "knn"
    } else if w.kp.as_ref().is_some_and(|k| k.tag_pattern.trim().starts_with("{bk}")) {
        "kbs"
    } else {
        "bks"
    };
    set_tag_mode_header(w, mode);
    let mut msg = if want.is_empty() { "Kennzeichnung fortlaufend: die Kennzeichen bleiben, wie sie sind.".to_string() } else { "Kennzeichnung nach Blatt und Pfad eingeschaltet.".to_string() };
    if want == "pfad" {
        if w.tags_frozen() {
            msg.push_str(" Ein Stand ist schon freigegeben: bestehende Kennzeichen bleiben, bis die Regel nach einer neuen Revision gilt.");
        } else if let Some(rep) = w.apply_tag_rule() {
            let shown: Vec<String> = rep.renamed.iter().take(3).map(|(a, b)| format!("{a} → {b}")).collect();
            msg = format!(
                "Kennzeichnung nach Blatt und Pfad: {} Kennzeichen umbenannt ({}{}), {} Klemmen neu nummeriert. Rückgängig mit Strg+Z.",
                rep.renamed.len(),
                shown.join(", "),
                if rep.renamed.len() > 3 { " …" } else { "" },
                rep.terminals
            );
        }
    }
    if let Err(e) = crate::plant::io::save_kp(w) {
        msg = e;
    }
    w.touch_all();
    let pages = all_pages(w);
    done(w, msg, pages)
}

/// `proj.tagrule muster=…`: Muster der Pfadregel setzen; läuft die Regel, gilt es sofort.
fn tag_pattern(w: &mut Workspace, pattern: &str) -> CommandOut {
    let std = msformat::session::pathtags::DEFAULT_PATTERN;
    let value = if pattern == std { "" } else { pattern };
    if !value.is_empty() {
        if let Err(e) = msformat::session::pathtags::check_pattern(value) {
            return failed(w, e);
        }
    }
    if w.session.as_ref().and_then(|s| s.project()).is_none() {
        return failed(w, "Das braucht ein Projekt mit Blättern.");
    }
    if !crate::plant::io::ensure_kp(w) {
        return failed(w, "Kein Schema geöffnet.");
    }
    if w.kp.as_ref().is_some_and(|k| k.tag_pattern == value) {
        return done(w, format!("Muster ist schon {}.", w.tag_pattern()), vec![]);
    }
    w.checkpoint();
    w.mark_side();
    if let Some(k) = w.kp.as_mut() {
        k.tag_pattern = value.to_string();
    }
    if w.tag_rule_on() {
        set_tag_mode_header(w, if value.starts_with("{bk}") { "kbs" } else { "bks" });
    }
    let example = msformat::session::pathtags::path_base(&w.tag_pattern(), "M", 101, 2);
    let mut msg = format!("Muster der Kennzeichnung nach Pfad: {} (Motor auf Blatt 101, Pfad 2: -{example}).", w.tag_pattern());
    if let Some(rep) = w.apply_tag_rule() {
        msg.push_str(&format!(" {} Kennzeichen umbenannt. Rückgängig mit Strg+Z.", rep.renamed.len()));
    }
    if let Err(e) = crate::plant::io::save_kp(w) {
        msg = e;
    }
    w.touch_all();
    let pages = all_pages(w);
    done(w, msg, pages)
}

/// Nummerierungsart im Kopf `bmk` setzen (erster Teil; Zusätze wie `_pre_upr` bleiben). `false`: nichts geändert.
pub(crate) fn set_tag_mode_header(w: &mut Workspace, mode: &str) -> bool {
    let Some(p) = w.session.as_mut().and_then(|s| s.project_mut()) else { return false };
    let cur = p.header("bmk").unwrap_or_else(|| "knn_pre_upr".into());
    let mut parts: Vec<&str> = cur.trim().split('_').collect();
    if parts.first() == Some(&mode) {
        return false;
    }
    if parts.is_empty() || parts[0].is_empty() {
        parts = vec!["knn", "pre", "upr"];
    }
    parts[0] = mode;
    let v = parts.join("_");
    if let Some(h) = p.main_mut().section_mut("HEADER") {
        h.set("bmk", &v);
    }
    p.mark_modified();
    true
}

/// `proj.tagrule index=stabil|neu`, `leisten=ganz|aufteilen`, `kabel=pfad|fortlaufend`: wie die Pfadregel arbeitet
/// (Projekt-Einstellungen). Läuft die Regel, gilt es sofort, ein Rückgängig-Schritt.
fn tag_option(w: &mut Workspace, key: &str, val: &str) -> CommandOut {
    let v = val.to_lowercase();
    let (field, on): (u8, bool) = match (key.to_lowercase().as_str(), v.as_str()) {
        ("index", "stabil" | "bleibt") => (0, false),
        ("index", "neu" | "lesereihenfolge" | "ordnen") => (0, true),
        ("leisten", "ganz" | "eine") => (1, false),
        ("leisten", "aufteilen" | "pfad") => (1, true),
        ("kabel", "pfad" | "nach pfad") => (2, false),
        ("kabel", "fortlaufend" | "nummer") => (2, true),
        _ => return failed(w, format!("„{key}={val}“ unbekannt: index=stabil|neu, leisten=ganz|aufteilen, kabel=pfad|fortlaufend.")),
    };
    if w.session.as_ref().and_then(|s| s.project()).is_none() {
        return failed(w, "Das braucht ein Projekt mit Blättern.");
    }
    if !crate::plant::io::ensure_kp(w) {
        return failed(w, "Kein Schema geöffnet.");
    }
    let cur = w.kp.as_ref().map(|k| [k.tag_reorder, k.tag_split_strips, k.tag_cables_serial][field as usize]).unwrap_or(false);
    if cur == on {
        return done(w, "Kennzeichnung: schon so eingestellt.", vec![]);
    }
    w.checkpoint();
    w.mark_side();
    if let Some(k) = w.kp.as_mut() {
        match field {
            0 => k.tag_reorder = on,
            1 => k.tag_split_strips = on,
            _ => k.tag_cables_serial = on,
        }
    }
    let what = match (field, on) {
        (0, false) => "Index stabil: passende Kennzeichen bleiben, neue bekommen den nächsten freien Index",
        (0, true) => "Index neu ordnen: je Pfad .1, .2 in Lesereihenfolge",
        (1, false) => "Klemmenleisten bleiben ganz",
        (1, true) => "abgesetzte Klemmen werden eine eigene Leiste",
        (_, false) => "Kabel nach Pfad",
        _ => "Kabel fortlaufend",
    };
    let mut msg = format!("Kennzeichnung: {what}.");
    if let Some(rep) = w.apply_tag_rule() {
        if !rep.renamed.is_empty() {
            msg.push_str(&format!(" {} Kennzeichen umbenannt. Rückgängig mit Strg+Z.", rep.renamed.len()));
        }
    }
    if let Err(e) = crate::plant::io::save_kp(w) {
        msg = e;
    }
    w.touch_all();
    let pages = all_pages(w);
    done(w, msg, pages)
}

fn set_tag(w: &mut Workspace, tag: &str) -> CommandOut {
    let tag = tag.trim().to_string();
    if tag.is_empty() {
        return failed(w, "Kennzeichen darf nicht leer sein.");
    }
    let Some((page, _, _, k, _)) = selected_device(w) else { return failed(w, "Kein Gerät gewählt.") };
    // mit der Pfadregel: ein von Hand gesetztes Kennzeichen bleibt (fixiert); „auto“ gibt es der Regel zurück
    if w.tag_rule_on() {
        let sym = w.session.as_ref().and_then(|s| s.model(page)).and_then(|m| m.device_of(k).and_then(|d| d.placement));
        let ken = sym.and_then(|s| msproject::xrefs::ken_of_sym(w.session.as_ref()?, s));
        if tag.eq_ignore_ascii_case("auto") {
            let Some(ken) = ken else { return failed(w, "Das Gerät hat kein Kennzeichen.") };
            w.checkpoint();
            w.mark_side();
            if let Some(kp) = w.kp.as_mut() {
                kp.fixed_tags.retain(|x| *x != ken);
            }
            let _ = crate::plant::io::save_kp(w);
            // ein kleiner Stand-Sprung, damit der Nachlauf die Regel gleich anwendet
            w.touch(page);
            return done(w, "Kennzeichen wieder automatisch (nach Pfad).", vec![page]);
        }
        w.checkpoint();
        w.mark_side();
        let tagtxt = if tag.starts_with(['-', '=', '+']) { tag.clone() } else { w.session.as_ref().expect("Schema offen").tag_text(&tag) };
        w.session.as_mut().expect("Schema offen").set_object_text(page, k, &tagtxt);
        // der Datensatz nach dem Setzen (das Gerät kann einem anderen Kennzeichen zugeordnet worden sein)
        let ken = sym.and_then(|s| msproject::xrefs::ken_of_sym(w.session.as_ref()?, s)).or(ken);
        if let (Some(ken), Some(kp)) = (ken, w.kp.as_mut()) {
            if !kp.fixed_tags.contains(&ken) {
                kp.fixed_tags.push(ken);
            }
        }
        let _ = crate::plant::io::save_kp(w);
        w.touch(page);
        return done(w, format!("Kennzeichen {tagtxt} (von Hand, bleibt fest; „auto“ gibt es der Pfadregel zurück)"), vec![page]);
    }
    let tag = if tag.starts_with(['-', '=', '+']) { tag } else { w.session.as_ref().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").tag_text(&tag) };
    w.checkpoint();
    w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").set_object_text(page, k, &tag);
    w.touch(page);
    done(w, format!("Kennzeichen {tag}"), vec![page])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Ids im Register der Oberfläche (`registry.ts`, Liste `COMMANDS`).
    fn ui_ids() -> BTreeSet<String> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../desktop/src/commands/registry.ts");
        let ts = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let list = &ts[ts.find("export const COMMANDS").expect("COMMANDS in registry.ts")..];
        list.split("{ id: \"").skip(1).filter_map(|r| r.split('"').next()).map(str::to_string).collect()
    }

    #[test]
    fn the_register_matches_the_one_of_the_ui() {
        let ui = ui_ids();
        assert!(ui.len() > 150, "registry.ts nicht gelesen: {}", ui.len());
        let mut seen = BTreeSet::new();
        for c in COMMANDS {
            assert!(seen.insert(c.id), "{} doppelt im Register", c.id);
            match c.caller {
                Caller::Menu => assert!(ui.contains(c.id), "{}: im Menü, aber nicht in registry.ts (sonst .inner())", c.id),
                Caller::Inner => assert!(!ui.contains(c.id), "{}: steht in registry.ts, also kein innerer Befehl", c.id),
            }
        }
        // was das Ganze ändert, wartet auf den Vorschlag; Einstellungen gehen ohne Schema
        assert_eq!(spec("term.number").map(|c| c.scope), Some(Scope::Project));
        assert_eq!(spec("file.save").map(|c| c.scope), Some(Scope::Project));
        assert_eq!(spec("mod.delete").map(|c| c.scope), Some(Scope::Page));
        assert_eq!(spec("app.settings").map(|c| c.scope), Some(Scope::App));
        assert!(spec("insert.kit").is_some_and(|c| c.on_view) && spec("obj.text").is_some_and(|c| c.caller == Caller::Inner));
        assert!(spec("gibt.es.nicht").is_none());
    }
}
