//! Context menu on the page (right click in the select tool). The core says what is under the pointer and which
//! entries go with it; the UI only shows them and calls the command of an entry (`cmd`, with `arg` with its
//! argument). An entry with `cmd` `ui.…` is a UI action (open a window, show a potential).
//!
//! The right click selects the object under the pointer if it is not selected yet (a device with all parts), like a
//! left click. On the empty area the selection stays. A locked object (not selectable) offers "Entsperren".

use crate::base::geometry::hit;
use crate::plant::inspector::detail;
use crate::workspace::{Document, Workspace};
use kxsdk::principle::media::MediaTable;
use kxsdk::{plant::navigator, principle::arrows};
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
        if self.doc.session.as_ref().and_then(|s| s.doc(page)).is_none() {
            return m;
        }
        self.tool.cancel();
        let items = self.doc.page_items(page);
        let found = {
            let ok = self.doc.selectable(page);
            hit(&items, p, tol, &ok)
        };
        match found {
            Some(o) => {
                let group = self.doc.session.as_ref().map(|s| s.expand_groups(page, &[o])).unwrap_or_default();
                // already selected (also as part of a larger selection): the selection stays
                let sel = self.sel_ids();
                let already = self.view.sel_page() == page && (sel.contains(&o) || group.iter().all(|i| sel.contains(i)));
                if !already {
                    self.select_ids(page, group);
                }
                self.tool.set_locked_click(None);
            }
            None => {
                let locked = self.doc.locked_set(page);
                let touched = if locked.is_empty() { None } else { hit(&items, p, tol, |o| locked.contains(&o)) };
                self.tool.set_locked_click(touched.map(|o| (page, self.doc.gen, o)));
                if self.view.sel_page() != page {
                    self.view.clear_selection();
                    self.view.set_sel_page(page);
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
                    && self.doc.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false);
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
        let has_clip = self.view.clip().is_some();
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
        if self.doc.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false) {
            v.push(MenuItem::sep());
            v.push(MenuItem::with_arg("Typical hier einfügen …", "ui.typical", format!("{page},{},{}", fmt(p[0]), fmt(p[1]))));
            v.push(MenuItem::item("Aggregat …", "pr.aggregate", ""));
            v.push(MenuItem::item("Aggregat umbenennen …", "pr.rename", ""));
        }
        v.push(MenuItem::sep());
        v.push(MenuItem::item("Blatt-Eigenschaften …", "sheet.props", "").off_if(self.doc.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true)));
        v
    }

    /// A symbol as a view of a device: link it (the likeliest devices first, any by tag) or show a further terminal of
    /// its device on another place.
    fn view_entries(&self, page: i64) -> Vec<MenuItem> {
        let Some(s) = self.doc.session.as_ref() else { return vec![] };
        let Some(m) = s.model(page) else { return vec![] };
        let Some(place) = self.sel_ids().into_iter().find_map(|i| m.device_of(i).and_then(|d| d.placement)) else { return vec![] };
        let devs = s.devices();
        let Some(info) = devs.placement(place) else { return vec![] };
        let mut v = Vec::new();
        if info.role != kxmodel::Role::Main {
            let tag = |d: kxmodel::DeviceId| devs.device(d).map(|x| format!("-{}", x.tag.trim().trim_start_matches('-'))).unwrap_or_default();
            let cands = kxsdk::devices::link_candidates(&devs, place);
            if let Some(first) = cands.first() {
                v.push(MenuItem::with_arg(format!("Verknüpfen mit {}", tag(*first)), "dev.link", tag(*first)));
            }
            if cands.len() > 1 {
                v.push(MenuItem::sub("Verknüpfen mit", cands.iter().skip(1).take(12).map(|d| MenuItem::with_arg(tag(*d), "dev.link", tag(*d))).collect()));
            }
            v.push(MenuItem::item("Mit Gerät verknüpfen …", "dev.link", "").asks("Mit Gerät verknüpfen", "geraet", "Kennzeichen (z.B. -K1)", "", "Verknüpfen"));
        }
        if devs.device_of(place).is_some() {
            v.push(MenuItem::item("Gerät umrahmen", "dev.frame", ""));
            v.push(MenuItem::item("Anschluss zeigen …", "dev.view", "").asks("Anschluss des Geräts an anderer Stelle zeigen", "anschluss", "Anschlüsse (z.B. 11 14)", "", "Setzen"));
        }
        v
    }

    fn device_menu(&mut self, page: i64, principle: bool, has_links: bool) -> Vec<MenuItem> {
        let project = self.doc.session.as_ref().map(|s| s.project().is_some()).unwrap_or(false);
        let dv = self.device_detail();
        let mut v: Vec<MenuItem> = Vec::new();
        if principle {
            if let Some(d) = &dv {
                v.extend(self.doc.principle_entries(page, d.sym));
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
                if let Some((dev, _)) = crate::commands::selected_register_device(self) {
                    let on = self.doc.kp.as_ref().is_some_and(|k| k.is_foreign(dev));
                    v.push(MenuItem::item(if on { "Eigene Lieferung" } else { "Fremdlieferung" }, "dev.foreign", ""));
                }
                v.extend(self.view_entries(page));
                if dv.as_ref().map(|d| d.aux).unwrap_or(false) {
                    v.push(MenuItem::item("Hilfskontakt zuordnen …", "dev.aux", ""));
                }
            }
            if has_links {
                v.push(MenuItem::item("Verweis folgen", "xlink.follow", "J"));
            }
            // counterpart in the principle diagram if the device has an AKS
            if let Some(d) = &dv {
                if project && (self.doc.kp.as_ref().map(|k| !k.plant.aggregates.is_empty()).unwrap_or(false)) {
                    let rows = self.doc.nav_full();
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
    fn plc_menu(&self, sel: &kxplant::plc::view::PlcSelection, sym: Option<kxmodel::PlacementId>) -> Vec<MenuItem> {
        let mut v = Vec::new();
        match sel.role.as_str() {
            "kanal" => {
                let fit: Vec<&kxplant::plc::view::ChannelChoice> = sel.choices.iter().filter(|c| c.fits || c.current).collect();
                let item = |c: &kxplant::plc::view::ChannelChoice| {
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
                    let stag = self.doc.kp.as_ref().and_then(|k| k.plc.station(st)).map(|s| s.tag.clone()).unwrap_or_default();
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
        self.doc.session.as_ref().and_then(|s| s.model(self.view.sel_page())).is_some_and(|m| self.view.selection().iter().any(|i| m.field_of(*i) == Some(field)))
    }

    fn wire_menu(&mut self, page: i64, p: P) -> Vec<MenuItem> {
        let principle = self.doc.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false);
        let mut v: Vec<MenuItem> = Vec::new();
        // exactly one ordinary wire piece: medium, arrow, code
        let one = if self.view.selection().len() == 1 { self.sel_ids().first().copied() } else { None };
        let line = one.and_then(|o| {
            let s = self.doc.session.as_ref()?;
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

impl Document {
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
                let letter = kxplant::chain::device_letter(&sign, &name);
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
