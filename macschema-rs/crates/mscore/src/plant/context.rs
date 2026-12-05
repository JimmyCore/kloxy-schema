//! Kontextmenü im Blatt (Rechtsklick im Auswahl-Werkzeug, Paket E). Der Kern sagt, was unter dem Zeiger liegt und welche
//! Einträge es dazu gibt; die Oberfläche zeigt sie nur an und ruft den Befehl eines Eintrags (`cmd`, bei `arg` mit dessen
//! Argument). Ein Eintrag mit `cmd` `ui.…` ist eine Handlung der Oberfläche (Fenster öffnen, Potential zeigen).
//!
//! Der Rechtsklick wählt das Objekt unter dem Zeiger, wenn es noch nicht gewählt ist (ein Gerät mit allen Teilen), wie ein
//! Linksklick. Auf der leeren Fläche bleibt die Auswahl. Ein gesperrtes Objekt (nicht wählbar) bietet „Entsperren“.
//!
//! Eigene Befehle dieses Moduls (Prinzip-Blätter), jeder ein Rückgängig-Schritt:
//! * `pr.assign`: `aks=H12.PU001` beschriftet das gewählte Prinzip-Symbol mit dem Aggregat (die alte Beschriftung wird ersetzt);
//!   `aktion=entfernen` nimmt die Beschriftung weg; `ziel=text1;aks=…` schreibt die AKS in das Textfeld 1 des gewählten Geräts.
//! * `pr.medium`: `medium=<Name|Kürzel|Nummer|leitung>`: die gewählten Leitungen (samt ihrem Zug) bekommen Farbe, Stärke und
//!   Strichart des Mediums.
//! * `pr.arrow`: `obj=N;x=..;y=..;weg=1|0`: Fliesspfeil auf der Leitung (in oder gegen ihre Richtung).
//! * `pr.label`: `obj=N;x=..;y=..`: Kürzel des Mediums neben die Leitung.
//! * `pr.link`: `bmk=-B7` verknüpft das gewählte Prinzip-Symbol mit dem Elektro-Gerät (auch ohne AKS); im Prinzip steht dann
//!   „-B7“ und „/12.3“, am Gerät „/3.4“ (`msproject::xrefs`). `aktion=entfernen` löst die Verknüpfung.

use crate::base::args::{get, parse_args};
use crate::base::geometry::hit;
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::inspector::detail;
use crate::plant::principle::{dirty, pick_medium, plant_edit, Touch};
use crate::workspace::Workspace;
use msformat::session::chantext::{parse_aks, AksRule};
use msformat::style::Attr;
use msproject::media::{self, MediaTable};
use msproject::{devnav, pipearrow, princlabel};
use serde::Serialize;

type P = [f64; 2];

/// Eingabe, die ein Eintrag von der Person verlangt (die Oberfläche zeigt ein kleines Fenster mit einem Textfeld).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Prompt {
    pub title: String,
    /// Schlüssel im Argument: `schlüssel=Eingabe`
    pub key: String,
    pub label: String,
    pub value: String,
    pub action: String,
}

/// Ein Eintrag des Menüs.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct MenuItem {
    /// `item`, `sep`, `note` (nur Text), `sub` (Untermenü)
    pub kind: &'static str,
    pub label: String,
    /// Befehl-Id (Register der Oberfläche und des Kerns), `ui.…` = Handlung der Oberfläche
    pub cmd: String,
    /// Argument des Befehls
    pub arg: Option<String>,
    /// Tastenkürzel zur Anzeige
    pub keys: String,
    pub enabled: bool,
    pub items: Vec<MenuItem>,
    /// Eingabe, bevor der Befehl läuft
    pub prompt: Option<Prompt>,
}

impl MenuItem {
    fn new(kind: &'static str, label: impl Into<String>) -> MenuItem {
        MenuItem { kind, label: label.into(), cmd: String::new(), arg: None, keys: String::new(), enabled: true, items: vec![], prompt: None }
    }
    fn item(label: &str, cmd: &str, keys: &str) -> MenuItem {
        MenuItem { cmd: cmd.into(), keys: keys.into(), ..MenuItem::new("item", label) }
    }
    fn with_arg(label: impl Into<String>, cmd: &str, arg: impl Into<String>) -> MenuItem {
        MenuItem { cmd: cmd.into(), arg: Some(arg.into()), ..MenuItem::new("item", label) }
    }
    fn sep() -> MenuItem {
        MenuItem::new("sep", "")
    }
    fn note(text: impl Into<String>) -> MenuItem {
        MenuItem { enabled: false, ..MenuItem::new("note", text) }
    }
    fn sub(label: impl Into<String>, items: Vec<MenuItem>) -> MenuItem {
        MenuItem { items, ..MenuItem::new("sub", label) }
    }
    fn off(mut self) -> MenuItem {
        self.enabled = false;
        self
    }
    fn asks(mut self, title: &str, key: &str, label: &str, value: &str, action: &str) -> MenuItem {
        self.prompt = Some(Prompt { title: title.into(), key: key.into(), label: label.into(), value: value.into(), action: action.into() });
        self
    }
}

/// Das Menü zu einer Stelle des Blatts.
#[derive(Serialize, Clone, Debug)]
pub struct ContextMenu {
    /// `device`, `principle`, `wire`, `text`, `shape`, `point`, `many`, `locked`, `empty`
    pub target: &'static str,
    pub title: String,
    pub page: i64,
    /// Auswahl nach dem Rechtsklick (die Oberfläche zeichnet sie nach)
    pub selection: Vec<usize>,
    pub items: Vec<MenuItem>,
}

/// Beschriftung einer Zeile: AKS (bei einem Aggregat ohne Gerät die vorgeschlagene) und Titel.
fn aks_label(r: &devnav::NavRow) -> String {
    let aks = r.target_aks().unwrap_or_default();
    if r.title.is_empty() || r.title == aks {
        aks.to_string()
    } else {
        format!("{aks}   {}", r.title)
    }
}

impl Workspace {
    /// Wählt, was unter dem Zeiger liegt, und liefert die Einträge dazu (siehe Modulkopf). Ohne Schema ein leeres Menü.
    pub fn context_items(&mut self, page: i64, p: P, tol: f64) -> ContextMenu {
        let mut m = ContextMenu { target: "empty", title: String::new(), page, selection: self.selection.clone(), items: vec![] };
        if self.session.as_ref().and_then(|s| s.doc(page)).is_none() {
            return m;
        }
        self.tool.cancel();
        let items = self.page_items(page);
        let found = {
            let ok = self.selectable(page);
            hit(&items, p, tol, &ok)
        };
        match found {
            Some(o) => {
                let group = self.session.as_ref().map(|s| s.expand_groups(page, &[o])).unwrap_or_default();
                // schon gewählt (auch als Teil einer grösseren Auswahl): die Auswahl bleibt
                let already = self.sel_page == page && (self.selection.contains(&o) || group.iter().all(|i| self.selection.contains(i)));
                if !already {
                    self.selection = group;
                    self.sel_page = page;
                }
                self.tool.locked_click = None;
            }
            None => {
                let locked = self.locked_set(page);
                let touched = if locked.is_empty() { None } else { hit(&items, p, tol, |o| locked.contains(&o)) };
                self.tool.locked_click = touched.map(|o| (page, self.gen, o));
                if self.sel_page != page {
                    self.selection.clear();
                    self.sel_page = page;
                }
                if touched.is_some() {
                    m.target = "locked";
                    m.title = "Gesperrt".into();
                    m.items = vec![
                        MenuItem::note("Dieses Objekt ist gesperrt"),
                        MenuItem::item("Entsperren", "mod.unlock", "Strg+Umschalt+L"),
                        MenuItem::item("Alle Sperren des Blatts aufheben", "mod.unlock.page", ""),
                    ];
                    m.selection = self.selection.clone();
                    return m;
                }
            }
        }
        m.selection = self.selection.clone();
        if found.is_none() {
            m.items = self.empty_menu(page, p);
            return m;
        }
        let Some(d) = detail(self) else { return m };
        m.title = d.title.clone();
        match d.kind {
            "device" => {
                let dv = self.device_detail();
                let principle = dv.as_ref().map(|x| x.kind.trim().is_empty() || x.kind.trim() == msformat::session::sublink::SUB_KIND).unwrap_or(false)
                    && self.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false);
                m.target = if principle { "principle" } else { "device" };
                m.items = self.device_menu(page, principle, d.device.as_ref().map(|x| !x.links.is_empty()).unwrap_or(false));
            }
            "wire" => {
                m.target = "wire";
                m.items = self.wire_menu(page, p);
            }
            "text" => {
                m.target = "text";
                m.items = vec![MenuItem::item("Text ändern", "edit.rename", "F2"), MenuItem::sep()].into_iter().chain(common_edit(true)).collect();
            }
            "many" => {
                m.target = "many";
                m.items = many_menu();
            }
            other => {
                m.target = if other == "shape" {
                    "shape"
                } else if other == "point" {
                    "point"
                } else {
                    "many"
                };
                m.items = common_edit(true);
                if other == "shape" {
                    m.items.push(MenuItem::sep());
                    m.items.push(MenuItem::item("Als Symbol speichern …", "ui.symsave", ""));
                }
            }
        }
        m
    }

    fn empty_menu(&mut self, page: i64, p: P) -> Vec<MenuItem> {
        let has_clip = self.clip.is_some();
        // Symbol an dieser Stelle suchen und setzen: die Oberfläche öffnet ein Suchfenster am Zeiger
        let at = format!("{page},{},{}", fmt(p[0]), fmt(p[1]));
        let mut v = vec![
            MenuItem { keys: "Einfg".into(), ..MenuItem::with_arg("Symbol hier einfügen …", "ui.symbol", at) },
            MenuItem::sep(),
            MenuItem::with_arg("Einfügen", "edit.paste", format!("seite={page};x={};y={}", fmt(p[0]), fmt(p[1]))).off_if(!has_clip),
            MenuItem::item("Alles wählen", "edit.selectall", "Strg+A"),
            MenuItem::sep(),
        ];
        let f = self.flags();
        v.push(MenuItem::item("Rückgängig", "edit.undo", "Strg+Z").off_if(!f.can_undo));
        v.push(MenuItem::item("Wiederholen", "edit.redo", "Strg+Y").off_if(!f.can_redo));
        if self.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false) {
            v.push(MenuItem::sep());
            v.push(MenuItem::with_arg("Typical hier einfügen …", "ui.typical", format!("{page},{},{}", fmt(p[0]), fmt(p[1]))));
            v.push(MenuItem::item("Aggregat …", "pr.aggregate", ""));
            v.push(MenuItem::item("Aggregat umbenennen …", "pr.rename", ""));
        }
        v.push(MenuItem::sep());
        v.push(MenuItem::item("Blatt-Eigenschaften …", "sheet.props", "").off_if(self.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true)));
        v
    }

    /// Das Navigatorbild des Projekts mit Gerätenummern (die Zeilen von `nav_rows` kennen sie nicht). Leer ohne Projekt.
    fn nav_full(&mut self) -> Vec<devnav::NavRow> {
        let plant = self.kp.as_ref().map(|k| k.plant.clone()).unwrap_or_default();
        let Some(s) = self.session.as_mut() else { return vec![] };
        if s.project().is_none() {
            return vec![];
        }
        let Ok(pot) = s.potentials() else { return vec![] };
        let chan = s.channel_report_with(&pot, &AksRule::default());
        devnav::build(s, &plant, &chan, &[])
    }

    fn device_menu(&mut self, page: i64, principle: bool, has_links: bool) -> Vec<MenuItem> {
        let project = self.session.as_ref().map(|s| s.project().is_some()).unwrap_or(false);
        let dv = self.device_detail();
        let mut v: Vec<MenuItem> = Vec::new();
        if principle {
            if let Some(d) = &dv {
                v.extend(self.principle_entries(page, d.sym));
                v.push(MenuItem::sep());
            }
            v.push(MenuItem::item("Datenpunkte …", "pr.datapoint", ""));
            v.push(MenuItem::sep());
        } else {
            // SPS: Kanal-Box einem Kanal zuweisen, Karte in eine SPS stecken (alles hier, ohne Reiter)
            if let Some(sel) = crate::plant::plcdraw::selection(self) {
                let plc = self.plc_menu(&sel, dv.as_ref().map(|d| d.sym));
                if !plc.is_empty() {
                    v.extend(plc);
                    v.push(MenuItem::sep());
                }
            }
            v.push(MenuItem::item("Kennzeichen ändern", "edit.rename", "F2"));
            if project {
                v.push(MenuItem::item("Tauschen …", "mod.swap", "W"));
                v.push(MenuItem::item("Artikeltyp …", "dev.type", ""));
                v.push(MenuItem::item("Artikel zuweisen …", "dev.article", ""));
                if dv.as_ref().map(|d| d.aux).unwrap_or(false) {
                    v.push(MenuItem::item("Hilfskontakt zuordnen …", "dev.aux", ""));
                }
            }
            if has_links {
                v.push(MenuItem::item("Verweis folgen", "xlink.follow", "J"));
            }
            // Gegenstück im Prinzipschema, wenn das Gerät eine AKS hat
            if let Some(d) = &dv {
                if project && (self.kp.as_ref().map(|k| !k.plant.aggregates.is_empty()).unwrap_or(false)) {
                    let rows = self.nav_full();
                    let row = rows.iter().find(|r| r.electrical.iter().any(|x| x.page == page && x.sym == d.sym));
                    match row {
                        Some(r) if !r.aks.is_empty() => match r.principle.first() {
                            Some(pr) => v.push(MenuItem::with_arg("Im Prinzipschema zeigen", "xlink.goto", format!("sym={}", pr.sym))),
                            None => v.push(MenuItem::note(format!("{}: noch nicht im Prinzipschema", r.aks))),
                        },
                        Some(_) | None => {
                            // ohne AKS: aus den Aggregaten ohne Stromlaufgerät eine übernehmen
                            let list: Vec<MenuItem> = rows
                                .iter()
                                .filter(|r| r.target_aks().is_some() && !r.has_electrical())
                                .map(|r| MenuItem::with_arg(aks_label(r), "pr.assign", format!("ziel=text1;aks={}", r.target_aks().unwrap_or_default())))
                                .collect();
                            if !list.is_empty() && self.selection_has_kind("sTx1") {
                                v.push(MenuItem::sub("AKS vom Aggregat übernehmen", list));
                            }
                        }
                    }
                }
            }
            v.push(MenuItem::sep());
            v.push(MenuItem::item("Drehen", "mod.rotate", "Strg+R"));
            v.push(MenuItem::item("Spiegeln", "mod.mirror", ""));
            v.push(MenuItem::sep());
        }
        v.extend(common_edit(true));
        v.push(MenuItem::sep());
        // Symbol-Editor: das Symbol des Geräts öffnen, das Gerät als neues Symbol speichern
        if let Some((id, lib)) = crate::symbol_edit::selected_symbol(self) {
            v.push(MenuItem::with_arg(format!("Symbol {id} bearbeiten …"), "ui.symedit", format!("{id}|{}", lib.display())));
        }
        v.push(MenuItem::item("Als Symbol speichern …", "ui.symsave", ""));
        if project {
            v.push(MenuItem::item("Als Makro speichern …", "insert.macro.save", ""));
        }
        v
    }

    /// Einträge für ein SPS-Symbol: Kanal (Box), In SPS stecken / Umstecken / Aus SPS nehmen (Karte).
    fn plc_menu(&self, sel: &crate::plant::plcdraw::PlcSelection, sym: Option<i64>) -> Vec<MenuItem> {
        let mut v = Vec::new();
        match sel.role.as_str() {
            "kanal" => {
                let fit: Vec<&crate::plant::plcdraw::ChannelChoice> = sel.choices.iter().filter(|c| c.fits || c.current).collect();
                let item = |c: &crate::plant::plcdraw::ChannelChoice| {
                    let what = if c.current {
                        "diese Box".to_string()
                    } else if !c.drawn.is_empty() {
                        format!("/{}", c.drawn)
                    } else {
                        c.dp.clone()
                    };
                    let label = format!("{}{}   Kl {}   {what}", if c.current { "✓ " } else { "" }, c.channel, c.terminals);
                    MenuItem::with_arg(label.trim_end(), "plc.link", format!("station={};steckplatz={};kanal={}", c.station, c.slot, c.channel)).off_if(c.current || !c.drawn.is_empty())
                };
                let mut cards: Vec<(String, Vec<MenuItem>)> = Vec::new();
                for c in &fit {
                    let head = format!("{} {}", c.card, c.typ);
                    match cards.iter_mut().find(|(h, _)| *h == head) {
                        Some((_, list)) => list.push(item(c)),
                        None => cards.push((head, vec![item(c)])),
                    }
                }
                match cards.len() {
                    0 => {
                        // gezeichnete Karten, die in keiner SPS stecken: sagen, woran es liegt
                        let open: Vec<String> = crate::plant::plcdraw::loose(self).into_iter().filter(|b| b.card).map(|b| format!("{} {}: {}", b.tag, b.typ, b.why)).collect();
                        if open.is_empty() {
                            v.push(MenuItem::note("Keine passende Karte"));
                        } else {
                            for o in open {
                                v.push(MenuItem::note(o));
                            }
                        }
                    }
                    1 => {
                        let (head, list) = cards.remove(0);
                        v.push(MenuItem::sub(format!("Kanal  {head}"), list));
                    }
                    _ => v.push(MenuItem::sub("Kanal", cards.into_iter().map(|(h, l)| MenuItem::sub(h, l)).collect())),
                }
                if !sel.channel.is_empty() {
                    v.push(MenuItem::with_arg("Kanal lösen", "plc.unlink", ""));
                }
            }
            "karte" => match (sel.station, sel.slot) {
                (Some(st), Some(slot)) => {
                    let stag = self.kp.as_ref().and_then(|k| k.plc.station(st)).map(|s| s.tag.clone()).unwrap_or_default();
                    v.push(MenuItem::note(format!("{} in {stag}, Steckplatz {slot}", sel.tag)));
                    let free = crate::plant::plcdraw::free_slots(self, st, slot);
                    if !free.is_empty() {
                        v.push(MenuItem::sub(
                            "Umstecken",
                            free.into_iter().map(|s| MenuItem::with_arg(format!("Steckplatz {s}"), "plc.module", format!("aktion=umstecken;station={st};steckplatz={slot};nach={s}"))).collect(),
                        ));
                    }
                    // in eine andere passende SPS (die Belegung zieht mit); herausnehmen heisst: Symbol löschen
                    let other: Vec<MenuItem> = sym
                        .map(|s| crate::plant::plcdraw::plug_targets(self, s))
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|t| t.station != st && t.slot.is_some())
                        .map(|t| MenuItem::with_arg(format!("{}   Steckplatz {}", t.label, t.slot.unwrap_or(0)), "plc.plug", format!("station={}", t.station)))
                        .collect();
                    if !other.is_empty() {
                        v.push(MenuItem::sub("In andere SPS", other));
                    }
                }
                _ => {
                    let targets = sym.map(|s| crate::plant::plcdraw::plug_targets(self, s)).unwrap_or_default();
                    if targets.is_empty() {
                        v.push(MenuItem::note("Keine SPS im Schema: zuerst ein SPS-Symbol setzen"));
                    } else {
                        let list = targets
                            .into_iter()
                            .map(|t| match t.slot {
                                Some(s) => MenuItem::with_arg(
                                    format!("{}   Steckplatz {s}{}", t.label, t.holder.map(|h| format!(" (+ {h})")).unwrap_or_default()),
                                    "plc.plug",
                                    format!("station={}", t.station),
                                ),
                                None => MenuItem::with_arg(format!("{}   {}", t.label, t.why), "plc.plug", format!("station={}", t.station)).off(),
                            })
                            .collect();
                        v.push(MenuItem::sub("In SPS stecken", list));
                    }
                }
            },
            _ => {}
        }
        v
    }

    fn selection_has_kind(&self, kind: &str) -> bool {
        self.session.as_ref().and_then(|s| s.doc(self.sel_page)).is_some_and(|d| self.selection.iter().any(|i| d.objects.get(*i).is_some_and(|o| o.raw_kind() == kind)))
    }

    /// Einträge für ein Prinzip-Symbol: Aggregat zuweisen oder ändern.
    fn principle_entries(&mut self, page: i64, sym: i64) -> Vec<MenuItem> {
        let label = self.kp.as_ref().and_then(|k| k.plant.princ_labels.iter().find(|l| l.page == page && l.sym == sym)).cloned();
        let mut v = Vec::new();
        // native Verknüpfung (Teilsymbol des Geräts, auch aus EWF): AKS steht im Feld des Symbols
        let native = self.session.as_ref().and_then(|s| {
            let m = s.master_sym(sym)?;
            let ken = s.project()?.sym(m)?.get_str("ken")?.trim().parse::<i64>().ok()?;
            Some((ken, s.sub_field_text(sym, "sTx3")))
        });
        let linked = native.as_ref().map(|n| n.0).or_else(|| label.as_ref().and_then(|l| l.ken));
        let label = match (&native, label) {
            (Some((_, aks)), _) => Some(msproject::princlabel::PrincipleLabel { aks: aks.clone(), ..msproject::princlabel::native_marker(page, sym, 0) }),
            (None, l) => l,
        };
        match label {
            Some(l) if !l.aks.is_empty() => {
                v.push(MenuItem::note(format!("Aggregat {}", l.aks)));
                v.push(MenuItem::item("AKS ändern …", "pr.assign", "").asks("AKS ändern", "aks", "AKS", &l.aks, "Übernehmen"));
                if !l.native {
                    v.push(MenuItem::with_arg("Beschriftung entfernen", "pr.assign", "aktion=entfernen"));
                }
            }
            other => {
                if other.as_ref().is_some_and(|l| !l.native) {
                    v.push(MenuItem::note("Beschriftung ohne Aggregat"));
                }
                let rows = self.nav_full();
                let mut list: Vec<MenuItem> = Vec::new();
                // Aggregate ohne Prinzip-Symbol zuerst
                for without in [true, false] {
                    for r in rows.iter().filter(|r| r.target_aks().is_some() && r.has_principle() != without) {
                        list.push(MenuItem::with_arg(aks_label(r), "pr.assign", format!("aks={}", r.target_aks().unwrap_or_default())));
                    }
                }
                if list.is_empty() {
                    v.push(MenuItem::note("Noch kein Aggregat mit AKS im Projekt"));
                } else {
                    v.push(MenuItem::sub("Aggregat zuweisen", list));
                }
                v.push(MenuItem::item("Andere AKS …", "pr.assign", "").asks("AKS zuweisen", "aks", "AKS", "", "Zuweisen"));
            }
        }
        // Kette: Klemmen, Kabel und Feldgerät im Stromlaufplan zeichnen, das Symbol wird Teil des Geräts
        if linked.is_none() {
            let devs = msproject::feldabgang::field_devices(&self.book.index()).into_iter().map(|d| (d.name.trim().to_string(), d.kind.trim().to_string())).collect::<Vec<_>>();
            if !devs.is_empty() {
                let (sign, name) = self
                    .session
                    .as_ref()
                    .and_then(|s| s.project()?.sym(sym).map(|r| (r.get_str("sign").unwrap_or_default().trim().to_string(), r.get_str("name").unwrap_or_default().trim().to_string())))
                    .unwrap_or_default();
                let letter = crate::plant::chain::device_letter(&sign, &name);
                let fits = |k: &str| letter.is_some_and(|c| k.ends_with(&format!("_{c}")));
                let mut list: Vec<MenuItem> = Vec::new();
                for first in [true, false] {
                    for (n, _) in devs.iter().filter(|d| fits(&d.1) == first) {
                        list.push(MenuItem::with_arg(n.clone(), "pr.chain", format!("geraet={n}")));
                    }
                    if first && !list.is_empty() && list.len() < devs.len() {
                        list.push(MenuItem::sep());
                    }
                }
                v.push(MenuItem::sep());
                v.push(MenuItem::sub("Im Stromlaufplan zeichnen", list));
            }
        }
        // Verknüpfung mit dem Elektro-Gerät (auch ohne AKS): Verweis „/12.3“ im Prinzip und „/3.4“ am Gerät
        v.push(MenuItem::sep());
        if let Some(k) = linked {
            let shown = self.session.as_ref().and_then(|s| s.project()?.ken(k).map(|r| s.display_tag(r, page).replace('\n', ""))).unwrap_or_default();
            v.push(MenuItem::note(format!("Verknüpft mit {shown}")));
            v.push(MenuItem::with_arg("Verknüpfung lösen", "pr.link", "aktion=entfernen"));
        }
        let candidates = self.link_candidates(page);
        if !candidates.is_empty() {
            let list = candidates.into_iter().map(|(tag, lage)| MenuItem::with_arg(format!("{tag}   /{lage}"), "pr.link", format!("bmk={tag}"))).collect();
            v.push(MenuItem::sub(if linked.is_some() { "Anderes Elektro-Gerät" } else { "Mit Elektro-Gerät verknüpfen" }, list));
        }
        v.push(MenuItem::item("Gerät nach Kennzeichen …", "pr.link", "").asks("Mit Elektro-Gerät verknüpfen", "bmk", "Kennzeichen (z.B. -B7)", "", "Verknüpfen"));
        v
    }

    /// Geräte im Stromlaufplan, die man mit einem Prinzip-Symbol verknüpft: Fühler, Antriebe, Ventile, Motoren (Kennbuchstabe
    /// B, M, Y, R oder Gerät ohne Kontakte), nach Kennzeichen; höchstens 40. Kennzeichen und Lage.
    fn link_candidates(&self, page: i64) -> Vec<(String, String)> {
        let Some(s) = self.session.as_ref() else { return vec![] };
        let Some(p) = s.project() else { return vec![] };
        let mut v: Vec<(String, String)> = Vec::new();
        for r in p.symbols() {
            let kind = r.get_str("kind").unwrap_or_default();
            let kind = kind.trim();
            if !kind.starts_with('M') || kind.contains("Kle") || kind.contains("Kab") || kind.contains("Abb") {
                continue;
            }
            let letter = kind.rsplit('_').next().unwrap_or("");
            if !matches!(letter, "B" | "M" | "Y" | "R" | "T") {
                continue;
            }
            let pg = msproject::princlabel::page_of_sym_pub(s, msformat::project::rec_index(r));
            if pg == 0 || s.is_principle_sheet(pg) {
                continue;
            }
            let Some(k) = r.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).and_then(|k| p.ken(k)) else { continue };
            let tag = s.display_tag(k, page).replace('\n', "");
            let lage = r.get_str("lage").unwrap_or_default().trim().to_string();
            if !tag.is_empty() && !v.iter().any(|x| x.0 == tag) {
                v.push((tag, lage));
            }
        }
        v.sort();
        v.truncate(40);
        v
    }

    fn wire_menu(&mut self, page: i64, p: P) -> Vec<MenuItem> {
        let principle = self.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false);
        let mut v: Vec<MenuItem> = Vec::new();
        // genau ein gewöhnliches Leitungsstück: Medium, Pfeil, Kürzel
        let one = if self.selection.len() == 1 { self.selection.first().copied() } else { None };
        let line = one.and_then(|o| {
            let ob = self.session.as_ref()?.doc(page)?.objects.get(o)?;
            let v = ob.raw_nums("line").filter(|v| v.len() >= 4)?;
            (ob.raw_kind() == "Line").then(|| (o, [v[0], v[1]], [v[2], v[3]], ob.style.clone()))
        });
        if principle {
            let table = MediaTable::load(&crate::base::settings::media_dir());
            let medium = line.as_ref().and_then(|l| table.medium_of(&l.3).cloned());
            if let (Some(m), Some((o, a, b, _))) = (&medium, &line) {
                let (w1, w2) = pipearrow::way_names(*a, *b);
                let at = format!("obj={o};x={};y={}", fmt(p[0]), fmt(p[1]));
                v.push(MenuItem::note(m.name.to_string()));
                v.push(MenuItem::with_arg(format!("Fliesspfeil {w1}"), "pr.arrow", format!("{at};weg=1")));
                v.push(MenuItem::with_arg(format!("Fliesspfeil {w2}"), "pr.arrow", format!("{at};weg=0")));
                v.push(MenuItem::with_arg(format!("Kürzel „{}“ beschriften", m.short), "pr.label", at));
            }
            let mut list = vec![MenuItem::with_arg("Leitung (Elektro)", "pr.medium", "medium=leitung")];
            list.extend(table.media.iter().map(|m| MenuItem::with_arg(format!("{}  ({})", m.name, m.short), "pr.medium", format!("medium={}", m.name))));
            v.push(MenuItem::sub(if medium.is_some() { "Medium ändern" } else { "Als Medium zeichnen" }, list));
            v.push(MenuItem::sep());
        } else {
            v.push(MenuItem::with_arg("Potential zeigen", "ui.potential", format!("{page},{},{}", fmt(p[0]), fmt(p[1]))));
            v.push(MenuItem::item("Leitungen ordnen", "arr.wires", ""));
            v.push(MenuItem::sep());
        }
        v.extend(common_edit(false));
        v
    }
}

impl MenuItem {
    fn off_if(self, off: bool) -> MenuItem {
        if off {
            self.off()
        } else {
            self
        }
    }
}

fn fmt(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}

/// Kopieren, Ausschneiden, Duplizieren, Löschen, Sperren (`front`: auch nach vorne/hinten).
fn common_edit(front: bool) -> Vec<MenuItem> {
    let mut v = vec![
        MenuItem::item("Kopieren", "edit.copy", "Strg+C"),
        MenuItem::item("Ausschneiden", "edit.cut", "Strg+X"),
        MenuItem::item("Duplizieren", "mod.copy", "Strg+D"),
        MenuItem::item("Löschen", "mod.delete", "Entf"),
        MenuItem::sep(),
        MenuItem::item("Sperren", "mod.lock", "Strg+Umschalt+L"),
    ];
    if front {
        v.push(MenuItem::sub("Reihenfolge", vec![MenuItem::item("Nach vorne", "mod.front", ""), MenuItem::item("Nach hinten", "mod.back", "")]));
    }
    v
}

fn many_menu() -> Vec<MenuItem> {
    let mut v = vec![
        MenuItem::sub(
            "Ausrichten",
            vec![
                MenuItem::item("Linke Kanten bündig", "align.left", ""),
                MenuItem::item("Mittig senkrecht", "align.hcenter", ""),
                MenuItem::item("Rechte Kanten bündig", "align.right", ""),
                MenuItem::item("Oberkanten bündig", "align.top", ""),
                MenuItem::item("Mittig waagrecht", "align.vcenter", ""),
                MenuItem::item("Unterkanten bündig", "align.bottom", ""),
                MenuItem::item("Waagrecht verteilen", "align.hdist", ""),
                MenuItem::item("Senkrecht verteilen", "align.vdist", ""),
            ],
        ),
        MenuItem::item("Drehen", "mod.rotate", "Strg+R"),
        MenuItem::item("Spiegeln", "mod.mirror", ""),
        MenuItem::sep(),
    ];
    v.extend(common_edit(true));
    v.push(MenuItem::sep());
    v.push(MenuItem::item("Als Symbol speichern …", "ui.symsave", ""));
    v.push(MenuItem::item("Als Makro speichern …", "insert.macro.save", ""));
    v
}

// ================================================================== Befehle

/// Das einzelne gewählte Gerät: (Blatt, Symbolnummer).
fn selected_symbol(w: &mut Workspace) -> Option<(i64, i64)> {
    w.device_detail().map(|d| (d.page, d.sym))
}

/// `pr.assign`, `pr.medium`, `pr.arrow`, `pr.label` (siehe Modulkopf).
pub fn action(w: &mut Workspace, id: &str, arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    match id {
        "pr.assign" => assign(w, &args),
        "pr.medium" => set_medium(w, &args),
        "pr.arrow" => decor(w, &args, true),
        "pr.link" => link(w, &args),
        _ => decor(w, &args, false),
    }
}

/// Das Kennzeichen-Datum (`Ken`) zu einer Eingabe wie „-B7“, „B7“ oder „=L01-B7“: nur Geräte ausserhalb der Prinzipblätter.
pub(crate) fn ken_for_tag(s: &msformat::session::Session, input: &str) -> Result<i64, String> {
    let (anl, ort, txt) = s.parse_tag_input(input.trim());
    let txt = txt.trim().trim_start_matches('-').to_string();
    if txt.is_empty() {
        return Err("Kein Kennzeichen angegeben (z.B. bmk=-B7).".into());
    }
    let p = s.project().ok_or("Das braucht ein Projekt mit Blättern.")?;
    let mut hits: Vec<i64> = p
        .kens()
        .filter(|r| r.get_str("txt").is_some_and(|t| t.trim().eq_ignore_ascii_case(&txt)))
        .filter(|r| anl.as_deref().is_none_or(|a| r.get_str("anl").is_some_and(|x| x.trim().trim_matches('=').eq_ignore_ascii_case(a.trim().trim_matches('=')))))
        .filter(|r| ort.as_deref().is_none_or(|o| r.get_str("ort").is_some_and(|x| x.trim().trim_matches('+').eq_ignore_ascii_case(o.trim().trim_matches('+')))))
        .map(msformat::project::rec_index)
        .filter(|k| !msproject::xrefs::syms_of_ken(s, *k).iter().all(|d| s.is_principle_sheet(msproject::princlabel::page_of_sym_pub(s, *d))))
        .collect();
    hits.sort();
    match hits.len() {
        0 => Err(format!("Kein Gerät „{}“ im Stromlaufplan gefunden.", input.trim())),
        1 => Ok(hits[0]),
        _ => Err(format!("„{}“ gibt es mehrmals (verschiedene Anlagen oder Orte): bitte mit =Anlage oder +Ort angeben.", input.trim())),
    }
}

/// `pr.link`: Prinzip-Symbol mit einem Elektro-Gerät verknüpfen oder die Verknüpfung lösen (siehe Modulkopf).
fn link(w: &mut Workspace, args: &[(String, String)]) -> CommandOut {
    let Some((page, sym)) = selected_symbol(w) else { return out(w, false, "Kein Prinzip-Symbol gewählt.", vec![]) };
    if !w.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false) {
        return out(w, false, "Das Symbol steht nicht auf einem Prinzip-Blatt.", vec![]);
    }
    let remove = get(args, &["aktion", "action"]).map(|a| a.eq_ignore_ascii_case("entfernen")).unwrap_or(false);
    let ken = if remove {
        None
    } else {
        let tag = get(args, &["bmk", "tag", "geraet"]).unwrap_or("").to_string();
        match w.session.as_ref().map(|s| ken_for_tag(s, &tag)) {
            Some(Ok(k)) => Some(k),
            Some(Err(e)) => return out(w, false, e, vec![]),
            None => return out(w, false, "Kein Schema geöffnet.", vec![]),
        }
    };
    link_at(w, page, sym, ken)
}

/// Prinzip-Symbol (`page`, `sym`) mit dem Gerät `ken` verknüpfen, `None` löst die Verknüpfung. Ein Rückgängig-Schritt.
///
/// Nativ wie EWF: das Symbol wird Teilsymbol des Geräts (`LGer` mit `sym`, `ken`, `tx1`–`tx3`, Felder Kennzeichen,
/// Lage, Typ, AKS). Eine frühere Textgruppe weicht den Feldern; ihre AKS kommt ins Feld. Die Zusatzdatei merkt sich nur,
/// dass am Gerät der Verweis ins Prinzip steht.
pub(crate) fn link_at(w: &mut Workspace, page: i64, sym: i64, ken: Option<i64>) -> CommandOut {
    let tpls = crate::plant::plantcmd::princ_templates();
    plant_edit(w, move |s, m| {
        let old = m.princ_labels.iter().find(|l| l.page == page && l.sym == sym).cloned();
        let native = s.master_sym(sym);
        let Some(ken) = ken else {
            if let Some(dev) = native {
                s.unlink_sub(sym).map_err(dirty)?;
                m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
                drop_elec_ref(s, m, dev);
                return Ok(("Verknüpfung gelöst.".to_string(), Touch::All));
            }
            let l = old.ok_or("Das Symbol ist mit keinem Gerät verknüpft.")?;
            if l.ken.is_none() {
                return Err("Das Symbol ist nur über die AKS verknüpft: dort die AKS ändern.".into());
            }
            princlabel::remove(s, &l);
            m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
            if !l.aks.trim().is_empty() {
                // die Beschriftung über die AKS bleibt
                let chan = {
                    let pot = s.potentials().map_err(|e| dirty(e.to_string()))?;
                    s.channel_report_with(&pot, &AksRule::default())
                };
                let vals = princlabel::values_for(s, m, &chan, &[], &l.aks);
                let tpl = tpls.iter().find(|t| t.name == l.template).cloned().unwrap_or_else(princlabel::starter_template);
                let nl = princlabel::create(s, page, sym, &l.aks, &tpl, &vals).map_err(dirty)?;
                m.princ_labels.push(nl);
            }
            return Ok(("Verknüpfung gelöst.".to_string(), Touch::All));
        };
        // das Hauptsymbol des Geräts im Stromlaufplan
        let master = msproject::xrefs::syms_of_ken(s, ken)
            .into_iter()
            .find(|d| {
                let pg = princlabel::page_of_sym_pub(s, *d);
                pg != 0 && !s.is_principle_sheet(pg)
            })
            .ok_or("Das Gerät hat kein Symbol im Stromlaufplan.")?;
        if native == Some(master) {
            return Ok(("Schon mit diesem Gerät verknüpft.".to_string(), Touch::Nothing));
        }
        let shown = link_native(s, m, page, sym, master).map_err(dirty)?;
        Ok((format!("Mit {shown} verknüpft."), Touch::All))
    })
}

/// Das Prinzip-Symbol (`page`, `sym`) nativ zum Teilsymbol des Hauptsymbols `master` machen (siehe [`link_at`]): eine
/// Textgruppe weicht den Feldern (ihre AKS bleibt), fehlende Felder kommen dazu, die Zusatzdatei bekommt den Datensatz
/// für den Verweis am Gerät. Liefert das Kennzeichen, das das Symbol jetzt zeigt.
pub(crate) fn link_native(s: &mut msformat::session::Session, m: &mut msproject::plant::PlantModel, page: i64, sym: i64, master: i64) -> Result<String, String> {
    let old = m.princ_labels.iter().find(|l| l.page == page && l.sym == sym).cloned();
    let native = s.master_sym(sym);
    let ken = s.project().and_then(|p| p.sym(master)).and_then(|r| r.get_str("ken")).and_then(|k| k.trim().parse::<i64>().ok()).ok_or("Das Gerät hat kein Kennzeichen.")?;
    let aks = old.as_ref().filter(|l| !l.native).map(|l| l.aks.trim().to_string()).filter(|a| !a.is_empty());
    if let Some(l) = old.as_ref().filter(|l| !l.native) {
        princlabel::remove(s, l);
    }
    let missing = s.link_sub(sym, master, aks.as_deref())?;
    let fields: Vec<(&'static str, String)> = missing.iter().map(|k| (*k, s.sub_field_text(sym, k))).collect();
    let at = princlabel::native_layout(s, page, sym, &fields);
    s.add_sub_fields(sym, &at);
    if let Some(dev) = native.filter(|d| *d != master) {
        drop_elec_ref(s, m, dev);
    }
    m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
    m.princ_labels.push(princlabel::native_marker(page, sym, ken));
    Ok(s.sub_field_text(sym, "sKen"))
}

/// Den Verweistext ins Prinzip am Gerät `dev` entfernen (Text und Datensatz). Zeigt noch ein anderes Prinzip-Symbol auf
/// das Gerät, setzt ihn der Nachlauf wieder.
fn drop_elec_ref(s: &mut msformat::session::Session, m: &mut msproject::plant::PlantModel, dev: i64) {
    for r in m.elec_refs.iter().filter(|r| r.sym == dev) {
        princlabel::remove(s, r);
    }
    m.elec_refs.retain(|r| r.sym != dev);
}

/// AKS eines nativ verknüpften Prinzip-Symbols: in `tx3` von Teilsymbol und Gerät (beide tragen dieselben Texte).
fn assign_native(w: &mut Workspace, page: i64, sym: i64, master: i64, aks: String) -> CommandOut {
    plant_edit(w, move |s, _m| {
        let n = s.set_sym_text(sym, "tx3", &aks) + s.set_sym_text(master, "tx3", &aks);
        if s.sub_field_text(sym, "sTx3").is_empty() || n == 0 {
            return Ok((format!("AKS {aks} steht schon da."), Touch::Nothing));
        }
        // ein Symbol ohne Feld für die AKS bekommt eines
        let has = s.doc(page).is_some_and(|d| d.objects.iter().any(|o| o.raw_kind() == "sTx3" && o.raw_int("sym") == Some(sym)));
        if !has {
            let fields = vec![("sTx3", aks.clone())];
            let at = princlabel::native_layout(s, page, sym, &fields);
            s.add_sub_fields(sym, &at);
        }
        Ok((format!("AKS {aks} bei Symbol und Gerät eingetragen."), Touch::All))
    })
}

fn assign(w: &mut Workspace, args: &[(String, String)]) -> CommandOut {
    let aks = get(args, &["aks"]).unwrap_or("").trim().to_string();
    // AKS in das Textfeld 1 eines Geräts schreiben
    if get(args, &["ziel"]).map(|z| z.eq_ignore_ascii_case("text1")).unwrap_or(false) {
        if aks.is_empty() {
            return out(w, false, "Keine AKS angegeben.", vec![]);
        }
        let page = w.sel_page;
        let at = w.session.as_ref().and_then(|s| s.doc(page)).and_then(|d| w.selection.iter().copied().find(|i| d.objects.get(*i).is_some_and(|o| o.raw_kind() == "sTx1")));
        let Some(idx) = at else { return out(w, false, "Dieses Symbol hat kein Textfeld für die AKS (Text 1).", vec![]) };
        w.checkpoint();
        w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").set_object_text(page, idx, &aks);
        w.touch(page);
        return out(w, true, format!("AKS {aks} eingetragen."), vec![page]);
    }
    let Some((page, sym)) = selected_symbol(w) else { return out(w, false, "Kein Prinzip-Symbol gewählt.", vec![]) };
    if !w.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false) {
        return out(w, false, "Das Symbol steht nicht auf einem Prinzip-Blatt.", vec![]);
    }
    let remove = get(args, &["aktion", "action"]).map(|a| a.eq_ignore_ascii_case("entfernen")).unwrap_or(false);
    if !remove {
        if aks.is_empty() {
            return out(w, false, "Keine AKS angegeben (aks=H12.PU001).", vec![]);
        }
        if parse_aks(&aks, &AksRule::default()).is_none() {
            return out(w, false, format!("„{aks}“ lässt sich nicht als AKS lesen (z. B. H12.PU001)."), vec![]);
        }
    }
    if let Some(master) = w.session.as_ref().and_then(|s| s.master_sym(sym)) {
        if remove {
            return out(w, false, "Das Symbol ist mit dem Gerät verknüpft: „Verknüpfung lösen“ entfernt Kennzeichen und AKS.", vec![]);
        }
        return assign_native(w, page, sym, master, aks);
    }
    let tpls = crate::plant::plantcmd::princ_templates();
    plant_edit(w, move |s, m| {
        let old = m.princ_labels.iter().find(|l| l.page == page && l.sym == sym).cloned();
        if remove {
            let l = old.ok_or("Das Symbol hat keine Beschriftung.")?;
            let n = princlabel::remove(s, &l);
            m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
            return Ok((format!("Beschriftung entfernt ({n} Texte)."), Touch::Pages(vec![page])));
        }
        if let Some(l) = &old {
            princlabel::remove(s, l);
        }
        let chan = {
            let pot = s.potentials().map_err(|e| dirty(e.to_string()))?;
            s.channel_report_with(&pot, &AksRule::default())
        };
        // eine Verknüpfung mit dem Elektro-Gerät bleibt bestehen
        let ken = old.as_ref().and_then(|l| l.ken);
        let vals = match ken {
            Some(k) => princlabel::values_for_ken(s, m, &chan, &[], &aks, k),
            None => princlabel::values_for(s, m, &chan, &[], &aks),
        };
        let (sign, name) =
            s.project().and_then(|p| p.sym(sym)).map(|r| (r.get_str("sign").unwrap_or_default().trim().to_string(), r.get_str("name").unwrap_or_default().trim().to_string())).unwrap_or_default();
        let tpl = old
            .as_ref()
            .and_then(|l| tpls.iter().find(|t| t.name == l.template).cloned())
            .or_else(|| princlabel::pick_template(&tpls, &sign, &name).cloned())
            .unwrap_or_else(princlabel::starter_template);
        let tpl = princlabel::clear_of_pipes(s, page, sym, &tpl);
        let label = match ken {
            Some(k) => princlabel::create_linked(s, page, sym, &aks, k, &tpl, &vals).map_err(dirty)?,
            None => princlabel::create(s, page, sym, &aks, &tpl, &vals).map_err(dirty)?,
        };
        m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
        m.princ_labels.push(label);
        Ok((format!("Aggregat {aks} am Symbol beschriftet."), Touch::Pages(vec![page])))
    })
}

fn set_medium(w: &mut Workspace, args: &[(String, String)]) -> CommandOut {
    let key = get(args, &["medium", "name"]).unwrap_or("").to_string();
    let table = MediaTable::load(&crate::base::settings::media_dir());
    let medium = match pick_medium(&table, &key) {
        Ok(m) => m,
        Err(e) => return out(w, false, e, vec![]),
    };
    let style = match &medium {
        Some(m) => media::style(m),
        None => msformat::session::default_line_style(),
    };
    let page = w.sel_page;
    // die gewählten Leitungen samt ihrem Zug (ein Rohr besteht aus mehreren Stücken)
    let lines: Vec<usize> = {
        let Some(s) = w.session.as_ref() else { return out(w, false, "Kein Schema geöffnet.", vec![]) };
        let Some(d) = s.doc(page) else { return out(w, false, "Kein Blatt gewählt.", vec![]) };
        let mut v: Vec<usize> = Vec::new();
        for &i in &w.selection {
            if d.objects.get(i).is_some_and(|o| o.raw_kind() == "Line") {
                for c in s.wire_chain(page, i) {
                    if d.objects.get(c).is_some_and(|o| o.raw_kind() == "Line") && !v.contains(&c) {
                        v.push(c);
                    }
                }
            }
        }
        let locked = w.locked_set(page);
        v.retain(|i| !locked.contains(i));
        v
    };
    if lines.is_empty() {
        return out(w, false, "Keine Leitung gewählt.", vec![]);
    }
    w.checkpoint();
    let s = w.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft");
    for i in &lines {
        s.set_obj_style(page, *i, Attr::Lsize, style.get(Attr::Lsize).unwrap_or("1"));
        s.set_obj_style(page, *i, Attr::Lcolor, style.get(Attr::Lcolor).unwrap_or("0"));
        s.set_obj_style(page, *i, Attr::Lkind, style.get(Attr::Lkind).unwrap_or("0"));
    }
    w.touch(page);
    let what = medium.as_ref().map(|m| m.name.to_string()).unwrap_or_else(|| "Leitung (Elektro)".into());
    out(w, true, format!("{} Leitungsstück{} als {what} gezeichnet.", lines.len(), if lines.len() == 1 { "" } else { "e" }), vec![page])
}

fn decor(w: &mut Workspace, args: &[(String, String)], arrow: bool) -> CommandOut {
    let page = w.sel_page;
    let obj = get(args, &["obj", "objekt"]).and_then(|v| v.trim().parse::<usize>().ok());
    let num = |k: &str| get(args, &[k]).and_then(crate::base::num::parse_f64);
    let (Some(o), Some(x), Some(y)) = (obj, num("x"), num("y")) else { return out(w, false, "Leitung und Stelle angeben (obj=…;x=…;y=…).", vec![]) };
    let along = get(args, &["weg"]).map(|v| v.trim() != "0").unwrap_or(true);
    let table = MediaTable::load(&crate::base::settings::media_dir());
    let found = w.session.as_ref().and_then(|s| s.doc(page)).and_then(|d| d.objects.get(o)).and_then(|ob| {
        let v = ob.raw_nums("line").filter(|v| v.len() >= 4)?;
        Some(([v[0], v[1]], [v[2], v[3]], table.medium_of(&ob.style).cloned()?))
    });
    let Some((a, b, medium)) = found else { return out(w, false, "Diese Leitung hat kein Medium (erst „Als Medium zeichnen“).", vec![]) };
    w.checkpoint();
    let s = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
    let new = if arrow { pipearrow::place_arrow(s, page, &medium, a, b, [x, y], along) } else { pipearrow::place_label(s, page, &medium, a, b, [x, y]) };
    if new.is_none() {
        w.drop_checkpoint();
        return out(w, false, "Hier lässt sich nichts setzen.", vec![]);
    }
    w.touch(page);
    out(w, true, if arrow { "Fliesspfeil gesetzt." } else { "Kürzel gesetzt." }, vec![page])
}
