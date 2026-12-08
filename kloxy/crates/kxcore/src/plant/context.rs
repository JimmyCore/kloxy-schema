//! Context menu on the page (right click in the select tool). The core says what is under the pointer and which
//! entries go with it; the UI only shows them and calls the command of an entry (`cmd`, with `arg` with its
//! argument). An entry with `cmd` `ui.…` is a UI action (open a window, show a potential).
//!
//! The right click selects the object under the pointer if it is not selected yet (a device with all parts), like a
//! left click. On the empty area the selection stays. A locked object (not selectable) offers "Entsperren".
//!
//! Own commands of this module (principle pages), each one undo step:
//! * `pr.assign`: `aks=H12.PU001` labels the selected principle symbol with the unit (the old label is replaced);
//!   `aktion=entfernen` takes the label away; `ziel=text1;aks=…` writes the AKS into text field 1 of the selected device.
//! * `pr.medium`: `medium=<name|code|number|leitung>`: the selected wires (with their run) get colour, width and
//!   line style of the medium.
//! * `pr.arrow`: `obj=N;x=..;y=..;weg=1|0`: flow arrow on the wire (with or against its direction).
//! * `pr.label`: `obj=N;x=..;y=..`: code of the medium next to the wire.
//! * `pr.link`: `bmk=-B7` links the selected principle symbol with the electrical device (also without AKS); the principle then shows
//!   "-B7" and "/12.3", the device "/3.4" (`kxsdk::principle::xrefs`). `aktion=entfernen` removes the link.

use crate::base::args::{get, parse_args};
use crate::base::geometry::hit;
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::inspector::detail;
use crate::plant::principle::{pick_medium, plant_edit};
use crate::workspace::Workspace;
use kxewf::session::chantext::{parse_aks, AksRule};
use kxewf::style::Attr;
use kxplant::principle::{dirty, Touch};
use kxsdk::principle::media::{self, MediaTable};
use kxsdk::{plant::navigator, principle::arrows, principle::label};
use serde::Serialize;

type P = [f64; 2];

/// Input an entry asks of the person (the UI shows a small window with a text field).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Prompt {
    pub title: String,
    /// key in the argument: `key=input`
    pub key: String,
    pub label: String,
    pub value: String,
    pub action: String,
}

/// An entry of the menu.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct MenuItem {
    /// `item`, `sep`, `note` (text only), `sub` (submenu)
    pub kind: &'static str,
    pub label: String,
    /// command id (registry of UI and core), `ui.…` = UI action
    pub cmd: String,
    /// argument of the command
    pub arg: Option<String>,
    /// shortcut to show
    pub keys: String,
    pub enabled: bool,
    pub items: Vec<MenuItem>,
    /// input before the command runs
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

/// The menu for a spot on the page.
#[derive(Serialize, Clone, Debug)]
pub struct ContextMenu {
    /// `device`, `principle`, `wire`, `text`, `shape`, `point`, `many`, `locked`, `empty`
    pub target: &'static str,
    pub title: String,
    pub page: i64,
    /// selection after the right click (the UI redraws it)
    pub selection: Vec<kxmodel::ElementId>,
    pub items: Vec<MenuItem>,
}

/// Label of a row: AKS (for a unit without a device the proposed one) and title.
fn aks_label(r: &navigator::NavRow) -> String {
    let aks = r.target_aks().unwrap_or_default();
    if r.title.is_empty() || r.title == aks {
        aks.to_string()
    } else {
        format!("{aks}   {}", r.title)
    }
}

impl Workspace {
    /// Selects what is under the pointer and returns the entries for it (see the module head). Without a schematic an empty menu.
    pub fn context_items(&mut self, page: i64, p: P, tol: f64) -> ContextMenu {
        let mut m = ContextMenu { target: "empty", title: String::new(), page, selection: self.sel_ids(), items: vec![] };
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
                // already selected (also as part of a larger selection): the selection stays
                let sel = self.sel_ids();
                let already = self.sel_page == page && (sel.contains(&o) || group.iter().all(|i| sel.contains(i)));
                if !already {
                    self.select_ids(page, group);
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
                    m.selection = self.sel_ids();
                    return m;
                }
            }
        }
        m.selection = self.sel_ids();
        if found.is_none() {
            m.items = self.empty_menu(page, p);
            return m;
        }
        let Some(d) = detail(self) else { return m };
        m.title = d.title.clone();
        match d.kind {
            "device" => {
                let dv = self.device_detail();
                let principle = dv.as_ref().map(|x| x.kind.trim().is_empty() || x.kind.trim() == kxewf::session::sublink::SUB_KIND).unwrap_or(false)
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
        // search and place a symbol at this spot: the UI opens a search window at the pointer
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

    /// The navigator picture of the project with device numbers (the rows of `nav_rows` do not know them). Empty without a project.
    fn nav_full(&mut self) -> Vec<navigator::NavRow> {
        let plant = self.kp.as_ref().map(|k| k.plant.clone()).unwrap_or_default();
        let Some(s) = self.session.as_mut() else { return vec![] };
        if s.project().is_none() {
            return vec![];
        }
        let Ok(chan) = s.channel_report() else { return vec![] };
        navigator::build(s, &plant, &chan, &[])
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
            // PLC: assign a channel box to a channel, plug a card into a PLC (all here, without a tab)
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
            // counterpart in the principle diagram if the device has an AKS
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
                            // without AKS: take one of the units without a circuit device
                            let list: Vec<MenuItem> = rows
                                .iter()
                                .filter(|r| r.target_aks().is_some() && !r.has_electrical())
                                .map(|r| MenuItem::with_arg(aks_label(r), "pr.assign", format!("ziel=text1;aks={}", r.target_aks().unwrap_or_default())))
                                .collect();
                            if !list.is_empty() && self.selection_has_field(&kxmodel::Field::Text(1)) {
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
        // symbol editor: open the device's symbol, save the device as a new symbol
        if let Some((id, lib)) = crate::symbol_edit::selected_symbol(self) {
            v.push(MenuItem::with_arg(format!("Symbol {id} bearbeiten …"), "ui.symedit", format!("{id}|{}", lib.display())));
        }
        v.push(MenuItem::item("Als Symbol speichern …", "ui.symsave", ""));
        if project {
            v.push(MenuItem::item("Als Makro speichern …", "insert.macro.save", ""));
        }
        v
    }

    /// Entries for a PLC symbol: channel (box), plug into PLC / move / take out of PLC (card).
    fn plc_menu(&self, sel: &crate::plant::plcdraw::PlcSelection, sym: Option<kxmodel::PlacementId>) -> Vec<MenuItem> {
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
                        // drawn cards not plugged into any PLC: say why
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
                    // into another fitting PLC (the assignment moves along); taking out means: delete the symbol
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

    fn selection_has_field(&self, field: &kxmodel::Field) -> bool {
        self.session.as_ref().and_then(|s| s.model(self.sel_page)).is_some_and(|m| self.selection.iter().any(|i| m.field_of(*i) == Some(field)))
    }

    /// Entries for a principle symbol: assign or change the unit.
    fn principle_entries(&mut self, page: i64, sym: kxmodel::PlacementId) -> Vec<MenuItem> {
        let label = self.kp.as_ref().and_then(|k| k.plant.princ_labels.iter().find(|l| l.page == page && l.sym == sym)).cloned();
        let mut v = Vec::new();
        // native link (part symbol of the device, also from EWF): the AKS is in the symbol's field
        let native = self.session.as_ref().and_then(|s| {
            let devs = s.devices();
            let ken = devs.placement(devs.placement(sym)?.master?)?.device?;
            Some((ken, s.sub_field_text(sym, "sTx3")))
        });
        let linked = native.as_ref().map(|n| n.0).or_else(|| label.as_ref().and_then(|l| l.ken));
        let label = match (&native, label) {
            (Some((ken, aks)), _) => Some(kxsdk::principle::label::PrincipleLabel { aks: aks.clone(), ..kxsdk::principle::label::native_marker(page, sym, *ken) }),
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
                // units without a principle symbol first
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
        // chain: draw terminals, cable and field device in the circuit diagram, the symbol becomes part of the device
        if linked.is_none() {
            let devs = kxsdk::wiring::feeder::field_devices(&self.book.index()).into_iter().map(|d| (d.name.trim().to_string(), d.kind.trim().to_string())).collect::<Vec<_>>();
            if !devs.is_empty() {
                let (sign, name) = self.session.as_ref().and_then(|s| s.devices().placement(sym).map(|p| (p.symbol.clone(), p.name.clone()))).unwrap_or_default();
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
        // link with the electrical device (also without AKS): reference "/12.3" in the principle and "/3.4" at the device
        v.push(MenuItem::sep());
        if let Some(k) = linked {
            let shown = self.session.as_ref().map(|s| s.device_tag(k, page)).unwrap_or_default();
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

    /// Devices in the circuit diagram one links with a principle symbol: sensors, actuators, valves, motors (letter
    /// B, M, Y, R or a device without contacts), by tag; at most 40. Tag and location.
    fn link_candidates(&self, page: i64) -> Vec<(String, String)> {
        let Some(s) = self.session.as_ref() else { return vec![] };
        let devs = s.devices();
        let mut v: Vec<(String, String)> = Vec::new();
        for p in devs.placements() {
            use kxmodel::Class;
            if p.role != kxmodel::Role::Main || matches!(p.class, Class::Terminal | Class::Cable | Class::Break | Class::PlcChannel) {
                continue;
            }
            if !matches!(p.letter.as_str(), "B" | "M" | "Y" | "R" | "T") {
                continue;
            }
            if p.page == 0 || s.is_principle_sheet(p.page) {
                continue;
            }
            let Some(k) = p.device else { continue };
            let tag = s.device_tag(k, page);
            let lage = p.location.clone();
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
        // exactly one ordinary wire piece: medium, arrow, code
        let one = if self.selection.len() == 1 { self.sel_ids().first().copied() } else { None };
        let line = one.and_then(|o| {
            let s = self.session.as_ref()?;
            let ob = s.doc(page)?.obj(o)?;
            let (a, b) = s.model(page)?.line_ends(o)?;
            Some((o, a, b, ob.style.clone()))
        });
        if principle {
            let table = MediaTable::load(&crate::base::settings::media_dir());
            let medium = line.as_ref().and_then(|l| table.medium_of(&l.3).cloned());
            if let (Some(m), Some((o, a, b, _))) = (&medium, &line) {
                let (w1, w2) = arrows::way_names(*a, *b);
                let at = format!("obj={};x={};y={}", kxewf::model::handle(*o), fmt(p[0]), fmt(p[1]));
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

/// Copy, cut, duplicate, delete, lock (`front`: also to front/back).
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

// ================================================================== Commands

/// The single selected device: (page, symbol number).
fn selected_symbol(w: &mut Workspace) -> Option<(i64, kxmodel::PlacementId)> {
    w.device_detail().map(|d| (d.page, d.sym))
}

/// `pr.assign`, `pr.medium`, `pr.arrow`, `pr.label` (see the module head).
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

/// The tag record (`Ken`) for an input like "-B7", "B7" or "=L01-B7": only devices outside the principle pages.
pub(crate) fn ken_for_tag(s: &kxewf::session::Session, input: &str) -> Result<kxmodel::DeviceId, String> {
    let (anl, ort, txt) = s.parse_tag_input(input.trim());
    let txt = txt.trim().trim_start_matches('-').to_string();
    if txt.is_empty() {
        return Err("Kein Kennzeichen angegeben (z.B. bmk=-B7).".into());
    }
    s.project().ok_or("Das braucht ein Projekt mit Blättern.")?;
    let devs = s.devices();
    let mut hits: Vec<kxmodel::DeviceId> = devs
        .devices()
        .iter()
        .filter(|d| d.tag.eq_ignore_ascii_case(&txt))
        .filter(|d| anl.as_deref().is_none_or(|a| d.plant.trim_matches('=').eq_ignore_ascii_case(a.trim().trim_matches('='))))
        .filter(|d| ort.as_deref().is_none_or(|o| d.place.trim_matches('+').eq_ignore_ascii_case(o.trim().trim_matches('+'))))
        .map(|d| d.id)
        .filter(|k| !kxsdk::principle::xrefs::syms_of_ken(s, *k).iter().all(|d| s.is_principle_sheet(kxsdk::principle::label::page_of_sym_pub(s, *d))))
        .collect();
    hits.sort();
    match hits.len() {
        0 => Err(format!("Kein Gerät „{}“ im Stromlaufplan gefunden.", input.trim())),
        1 => Ok(hits[0]),
        _ => Err(format!("„{}“ gibt es mehrmals (verschiedene Anlagen oder Orte): bitte mit =Anlage oder +Ort angeben.", input.trim())),
    }
}

/// `pr.link`: link a principle symbol with an electrical device or remove the link (see the module head).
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

/// Links the principle symbol (`page`, `sym`) with the device `ken`, `None` removes the link. One undo step.
///
/// Native like EWF: the symbol becomes a part symbol of the device (`LGer` with `sym`, `ken`, `tx1`–`tx3`, fields tag,
/// location, type, AKS). An earlier text group gives way to the fields; its AKS goes into the field. The side file only notes
/// that the device shows the reference into the principle.
pub(crate) fn link_at(w: &mut Workspace, page: i64, sym: kxmodel::PlacementId, ken: Option<kxmodel::DeviceId>) -> CommandOut {
    let tpls = crate::plant::plantcmd::princ_templates();
    plant_edit(w, move |s, m| {
        let old = m.princ_labels.iter().find(|l| l.page == page && l.sym == sym).cloned();
        let native = s.devices().placement(sym).and_then(|p| p.master);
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
            label::remove(s, &l);
            m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
            if !l.aks.trim().is_empty() {
                // the label through the AKS stays
                let chan = s.channel_report().map_err(|e| dirty(e.to_string()))?;
                let vals = label::values_for(s, m, &chan, &[], &l.aks);
                let tpl = tpls.iter().find(|t| t.name == l.template).cloned().unwrap_or_else(label::starter_template);
                let nl = label::create(s, page, sym, &l.aks, &tpl, &vals).map_err(dirty)?;
                m.princ_labels.push(nl);
            }
            return Ok(("Verknüpfung gelöst.".to_string(), Touch::All));
        };
        // the main symbol of the device in the circuit diagram
        let master = kxsdk::principle::xrefs::syms_of_ken(s, ken)
            .into_iter()
            .find(|d| {
                let pg = label::page_of_sym_pub(s, *d);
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

/// Makes the principle symbol (`page`, `sym`) natively a part symbol of the main symbol `master` (see [`link_at`]): a
/// text group gives way to the fields (its AKS stays), missing fields are added, the side file gets the record
/// for the reference at the device. Returns the tag the symbol now shows.
pub(crate) fn link_native(s: &mut kxewf::session::Session, m: &mut kxsdk::plant::aggregates::PlantModel, page: i64, sym: kxmodel::PlacementId, master: kxmodel::PlacementId) -> Result<String, String> {
    let old = m.princ_labels.iter().find(|l| l.page == page && l.sym == sym).cloned();
    let native = s.devices().placement(sym).and_then(|p| p.master);
    let ken = s.devices().placement(master).and_then(|p| p.device).ok_or("Das Gerät hat kein Kennzeichen.")?;
    let aks = old.as_ref().filter(|l| !l.native).map(|l| l.aks.trim().to_string()).filter(|a| !a.is_empty());
    if let Some(l) = old.as_ref().filter(|l| !l.native) {
        label::remove(s, l);
    }
    let missing = s.link_sub(sym, master, aks.as_deref())?;
    let fields: Vec<(&'static str, String)> = missing.iter().map(|k| (*k, s.sub_field_text(sym, k))).collect();
    let at = label::native_layout(s, page, sym, &fields);
    s.add_sub_fields(sym, &at);
    if let Some(dev) = native.filter(|d| *d != master) {
        drop_elec_ref(s, m, dev);
    }
    m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
    m.princ_labels.push(label::native_marker(page, sym, ken));
    Ok(s.sub_field_text(sym, "sKen"))
}

/// Removes the reference text into the principle at device `dev` (text and record). If another principle symbol still points to
/// the device, the follow-up sets it again.
fn drop_elec_ref(s: &mut kxewf::session::Session, m: &mut kxsdk::plant::aggregates::PlantModel, dev: kxmodel::PlacementId) {
    for r in m.elec_refs.iter().filter(|r| r.sym == dev) {
        label::remove(s, r);
    }
    m.elec_refs.retain(|r| r.sym != dev);
}

/// AKS of a natively linked principle symbol: in `tx3` of part symbol and device (both carry the same texts).
fn assign_native(w: &mut Workspace, page: i64, sym: kxmodel::PlacementId, master: kxmodel::PlacementId, aks: String) -> CommandOut {
    plant_edit(w, move |s, _m| {
        let n = s.set_sym_text(sym, "tx3", &aks) + s.set_sym_text(master, "tx3", &aks);
        if s.sub_field_text(sym, "sTx3").is_empty() || n == 0 {
            return Ok((format!("AKS {aks} steht schon da."), Touch::Nothing));
        }
        // a symbol without a field for the AKS gets one
        let has = s.model(page).is_some_and(|m| m.texts_of(sym).any(|t| t.field == kxmodel::Field::Text(3)));
        if !has {
            let fields = vec![("sTx3", aks.clone())];
            let at = label::native_layout(s, page, sym, &fields);
            s.add_sub_fields(sym, &at);
        }
        Ok((format!("AKS {aks} bei Symbol und Gerät eingetragen."), Touch::All))
    })
}

fn assign(w: &mut Workspace, args: &[(String, String)]) -> CommandOut {
    let aks = get(args, &["aks"]).unwrap_or("").trim().to_string();
    // write the AKS into text field 1 of a device
    if get(args, &["ziel"]).map(|z| z.eq_ignore_ascii_case("text1")).unwrap_or(false) {
        if aks.is_empty() {
            return out(w, false, "Keine AKS angegeben.", vec![]);
        }
        let page = w.sel_page;
        let at = w.session.as_ref().and_then(|s| s.model(page)).and_then(|m| w.sel_ids().into_iter().find(|i| m.field_of(*i) == Some(&kxmodel::Field::Text(1))));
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
    if let Some(master) = w.session.as_ref().and_then(|s| s.devices().placement(sym)?.master) {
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
            let n = label::remove(s, &l);
            m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
            return Ok((format!("Beschriftung entfernt ({n} Texte)."), Touch::Pages(vec![page])));
        }
        if let Some(l) = &old {
            label::remove(s, l);
        }
        let chan = s.channel_report().map_err(|e| dirty(e.to_string()))?;
        // a link with the electrical device stays
        let ken = old.as_ref().and_then(|l| l.ken);
        let vals = match ken {
            Some(k) => label::values_for_ken(s, m, &chan, &[], &aks, k),
            None => label::values_for(s, m, &chan, &[], &aks),
        };
        let (sign, name) = s.devices().placement(sym).map(|p| (p.symbol.clone(), p.name.clone())).unwrap_or_default();
        let tpl = old.as_ref().and_then(|l| tpls.iter().find(|t| t.name == l.template).cloned()).or_else(|| label::pick_template(&tpls, &sign, &name).cloned()).unwrap_or_else(label::starter_template);
        let tpl = label::clear_of_pipes(s, page, sym, &tpl);
        let label = match ken {
            Some(k) => label::create_linked(s, page, sym, &aks, k, &tpl, &vals).map_err(dirty)?,
            None => label::create(s, page, sym, &aks, &tpl, &vals).map_err(dirty)?,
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
        None => kxewf::session::default_line_style(),
    };
    let page = w.sel_page;
    // the selected wires with their run (a pipe consists of several pieces)
    let lines: Vec<kxmodel::ElementId> = {
        let Some(s) = w.session.as_ref() else { return out(w, false, "Kein Schema geöffnet.", vec![]) };
        let Some(d) = s.model(page) else { return out(w, false, "Kein Blatt gewählt.", vec![]) };
        let mut v: Vec<kxmodel::ElementId> = Vec::new();
        for i in w.sel_ids() {
            if d.is_line(i) {
                for c in s.wire_chain(page, i) {
                    if d.is_line(c) && !v.contains(&c) {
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
    let obj = get(args, &["obj", "objekt"]).and_then(super::inspector::obj_of);
    let num = |k: &str| get(args, &[k]).and_then(crate::base::num::parse_f64);
    let (Some(o), Some(x), Some(y)) = (obj, num("x"), num("y")) else { return out(w, false, "Leitung und Stelle angeben (obj=…;x=…;y=…).", vec![]) };
    let along = get(args, &["weg"]).map(|v| v.trim() != "0").unwrap_or(true);
    let table = MediaTable::load(&crate::base::settings::media_dir());
    let found = w.session.as_ref().and_then(|s| Some((s.doc(page)?.obj(o)?, s.model(page)?))).and_then(|(ob, m)| {
        let (a, b) = m.line_ends(o)?;
        Some((a, b, table.medium_of(&ob.style).cloned()?))
    });
    let Some((a, b, medium)) = found else { return out(w, false, "Diese Leitung hat kein Medium (erst „Als Medium zeichnen“).", vec![]) };
    w.checkpoint();
    let s = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
    let new = if arrow { arrows::place_arrow(s, page, &medium, a, b, [x, y], along) } else { arrows::place_label(s, page, &medium, a, b, [x, y]) };
    if new.is_none() {
        w.drop_checkpoint();
        return out(w, false, "Hier lässt sich nichts setzen.", vec![]);
    }
    w.touch(page);
    out(w, true, if arrow { "Fliesspfeil gesetzt." } else { "Kürzel gesetzt." }, vec![page])
}
