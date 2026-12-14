//! PLC inputs and outputs on the session: controllers (devices with channel pins such as `DI3`, `AO2`), their
//! channels and use, the controller patterns of the project file, and the checked plan of a channel assignment.
//!
//! The old program has no model of I/O modules. A controller is a device of the schema whose symbol name or tag
//! matches a pattern of the project file (`KProject::controllers`) and whose pins are named like `DI3`, `AO2`, `E4`;
//! the I/O list comes from the wiring.

use kxewf::session::datapoints::{channel_of, default_patterns, Channel, DataPoint};
use kxewf::session::tables::TableSpec;
use kxewf::session::Session;
use kxmodel::{norm_tag, PlacementId, Potentials};
use kxsdk::project::sidecar::KProject;
use serde::Serialize;
use std::collections::HashMap;

/// A channel pin of a controller.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ChannelInfo {
    /// pin name, e.g. `DI3`
    pub pin: String,
    /// "DI", "DO", "AI", "AO"
    pub kind: &'static str,
    /// something hangs on it (a line to another device, a terminal)
    pub used: bool,
    /// tags of the connected devices, empty when free or only at a terminal
    pub device: String,
}

/// Use per kind of channel.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct KindCount {
    pub kind: &'static str,
    pub used: usize,
    pub total: usize,
}

/// A device with channel pins (DI, DO, AI, AO …): a possible or chosen I/O module.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ControllerInfo {
    pub tag: String,
    /// symbol name (e.g. „DDC Regler“)
    pub name: String,
    pub page: i64,
    /// matches a controller pattern (project file or default): gives data points
    pub matched: bool,
    pub counts: Vec<KindCount>,
    pub channels: Vec<ChannelInfo>,
}

impl ControllerInfo {
    /// Use per kind as text, e.g. „DI 2/8, AO 0/4“.
    pub fn counts_text(&self) -> String {
        self.counts.iter().map(|k| format!("{} {}/{}", k.kind, k.used, k.total)).collect::<Vec<_>>().join(", ")
    }
}

/// Controller patterns as the I/O list uses them: those of the project file, otherwise the defaults.
pub fn patterns(kp: Option<&KProject>) -> Vec<String> {
    kxsdk::project::sidecar::io_patterns(kp)
}

/// The patterns for the controllers `own` of a project: those, otherwise the defaults.
pub fn patterns_of(own: &[String]) -> Vec<String> {
    if own.is_empty() {
        default_patterns()
    } else {
        own.to_vec()
    }
}

/// The tag a placement shows on a page.
pub type TagOf<'a> = &'a dyn Fn(PlacementId, i64) -> String;

/// What the wiring of a project says: its potentials, its devices and the tag a placement shows.
pub struct Wiring<'a> {
    pub pot: &'a Potentials,
    pub devs: &'a kxmodel::Devices,
    pub tag_of: TagOf<'a>,
}

/// Data points of the project for the patterns.
pub fn data_points(s: &mut Session, pats: &[String]) -> Result<Vec<DataPoint>, String> {
    s.data_points(pats).map_err(|e| format!("Datenpunkte konnten nicht gebildet werden: {e}"))
}

fn natural(s: &str) -> (String, u32) {
    let t = s.trim();
    let letters: String = t.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let n = t[letters.len()..].trim().parse().unwrap_or(0);
    (letters, n)
}

/// A device matches a pattern by a part of its symbol name or by its tag.
pub fn pattern_matches(name: &str, tag: &str, pats: &[String]) -> bool {
    let (n, t) = (name.to_lowercase(), tag.to_lowercase());
    pats.iter().any(|p| {
        let p = p.to_lowercase();
        !p.is_empty() && (n.contains(&p) || t == p || t.trim_start_matches('-') == p.trim_start_matches('-'))
    })
}

/// All devices of the project with channel pins, by sheet and tag; `matched` shows what the patterns catch.
pub fn controllers(wiring: &Wiring, pats: &[String]) -> Vec<ControllerInfo> {
    let Wiring { pot, devs, tag_of } = wiring;
    // pins per potential
    let mut by_pot: HashMap<usize, Vec<(PlacementId, String)>> = HashMap::new();
    for (sym, pins) in &pot.sym_pins {
        for (pg, net, name) in pins {
            if let Some(p) = pot.of_net.get(&(*pg, *net)) {
                by_pot.entry(*p).or_default().push((*sym, name.clone()));
            }
        }
    }
    let mut syms: Vec<PlacementId> = pot.sym_pins.keys().copied().filter(|sym| pot.sym_pins[sym].iter().any(|p| channel_of(&p.2).is_some())).collect();
    syms.sort();
    let mut res = Vec::new();
    for sym in syms {
        let pins = &pot.sym_pins[&sym];
        let page = pins.first().map(|p| p.0).unwrap_or(0);
        let tag = tag_of(sym, page);
        // the name of the symbol as the register keeps it (a kloxy sheet names the symbol by its library id)
        let name = devs.placement(sym).map(|p| p.name.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| pot.name_of(sym).to_string());
        let mut sorted: Vec<&(i64, usize, String)> = pins.iter().filter(|p| channel_of(&p.2).is_some()).collect();
        sorted.sort_by(|a, b| natural(&a.2).cmp(&natural(&b.2)));
        let mut channels = Vec::new();
        for (pg, net, pin) in sorted {
            let ch = channel_of(pin).expect("a channel: filtered with channel_of above");
            let mut devices: Vec<String> = Vec::new();
            let mut used = false;
            if let Some(p) = pot.of_net.get(&(*pg, *net)) {
                for (other, _) in by_pot.get(p).into_iter().flatten() {
                    if *other == sym {
                        continue;
                    }
                    used = true;
                    if pot.fact(*other).is_some_and(|f| f.is_terminal() || f.is_core() || f.class.is_reference()) {
                        continue;
                    }
                    let root = pot.root_of(*other);
                    let t = tag_of(root, *pg);
                    if !devices.contains(&t) {
                        devices.push(t);
                    }
                }
            }
            channels.push(ChannelInfo { pin: pin.trim().to_string(), kind: ch.code(), used, device: devices.join(", ") });
        }
        let counts = ["DI", "DO", "AI", "AO"]
            .iter()
            .map(|k| KindCount { kind: k, used: channels.iter().filter(|c| c.kind == *k && c.used).count(), total: channels.iter().filter(|c| c.kind == *k).count() })
            .filter(|c| c.total > 0)
            .collect();
        let matched = pattern_matches(&name, &tag, pats);
        res.push(ControllerInfo { tag, name, page, matched, counts, channels });
    }
    res.sort_by(|a, b| (a.page, natural(&a.tag)).cmp(&(b.page, natural(&b.tag))));
    res
}

/// Message for the list of controllers: own patterns or the defaults, and what they catch.
pub fn controllers_message(own: &[String], list: &[ControllerInfo]) -> String {
    let head =
        if own.is_empty() { format!("Keine eigenen Steuergeräte festgelegt, es gelten die Vorgaben ({}).", default_patterns().join(", ")) } else { format!("Steuergeräte: {}.", own.join(", ")) };
    let found: Vec<String> = list.iter().filter(|c| c.matched).map(|c| format!("{} (Blatt {}: {})", c.tag, c.page, c.counts_text())).collect();
    let tail = if found.is_empty() { " Kein Gerät mit Kanälen passt dazu.".to_string() } else { format!(" Gefunden: {}.", found.join("; ")) };
    format!("{head}{tail}")
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// Adds a controller pattern. `Ok(false)`: it was there already.
pub fn add_pattern(own: &mut Vec<String>, name: &str) -> Result<bool, String> {
    if name.trim().is_empty() {
        return Err("Kein Steuergerät angegeben (Name im Symbol oder Kennzeichen, z. B. -A1).".into());
    }
    if own.iter().any(|c| same(c, name)) {
        return Ok(false);
    }
    own.push(name.to_string());
    Ok(true)
}

/// Renames a controller pattern.
pub fn rename_pattern(own: &mut [String], name: &str, new: &str) -> Result<(), String> {
    if name.is_empty() || new.is_empty() {
        return Err("Zum Ändern gehören das bisherige Muster (name=…) und das neue (neu=…).".into());
    }
    let Some(i) = own.iter().position(|c| same(c, name)) else {
        let have = if own.is_empty() { "keine".to_string() } else { own.join(", ") };
        return Err(format!("„{name}“ ist kein festgelegtes Steuergerät. Festgelegt: {have}."));
    };
    if own.iter().enumerate().any(|(j, c)| j != i && same(c, new)) {
        return Err(format!("„{new}“ ist schon festgelegt."));
    }
    own[i] = new.to_string();
    Ok(())
}

/// Removes a controller pattern.
pub fn remove_pattern(own: &mut Vec<String>, name: &str) -> Result<(), String> {
    let Some(i) = own.iter().position(|c| same(c, name)) else { return Err(format!("„{name}“ ist kein festgelegtes Steuergerät.")) };
    own.remove(i);
    Ok(())
}

/// All symbols with this tag (a device has coil and contacts, often on several sheets): symbol and sheet.
pub fn find_syms(wiring: &Wiring, tag: &str, need_channel_pin: bool) -> Vec<(PlacementId, i64)> {
    let Wiring { pot, tag_of, .. } = wiring;
    let want = norm_tag(tag);
    let mut syms: Vec<PlacementId> = pot.sym_pins.keys().copied().collect();
    syms.sort();
    let mut v = Vec::new();
    for sym in syms {
        let pins = &pot.sym_pins[&sym];
        if need_channel_pin && !pins.iter().any(|p| channel_of(&p.2).is_some()) {
            continue;
        }
        let page = pins.first().map(|p| p.0).unwrap_or(0);
        if norm_tag(&tag_of(sym, page)) == want {
            v.push((sym, page));
        }
    }
    v
}

/// What a channel assignment would draw: from the channel pin `from` to the device pin `to` on sheet `page`.
#[derive(Clone, Debug, PartialEq)]
pub struct AssignPlan {
    pub page: i64,
    pub from: [f64; 2],
    pub to: [f64; 2],
    /// pin of the device
    pub device_pin: String,
}

/// Checks a channel assignment: the controller `ctrl` has the free channel `chan`, the device `dev` stands on the same
/// sheet and has the free pin `dpin` (empty: the only free one). Returns where the line goes.
pub fn plan_assign(wiring: &Wiring, pats: &[String], ctrl: &str, chan: &str, dev: &str, dpin: &str) -> Result<AssignPlan, String> {
    if ctrl.is_empty() || chan.is_empty() {
        return Err("Kanal angeben: kanal=-A1:DI3 (Steuergerät und Anschluss).".into());
    }
    if dev.is_empty() {
        return Err("Gerät angeben: geraet=-B1 (Kennzeichen).".into());
    }
    if channel_of(chan).is_none() {
        return Err(format!("„{chan}“ ist kein Kanal-Anschluss (erwartet: DI3, DO1, AI2, AO1, E4, A1 …)."));
    }
    let Some((csym, cpage)) = find_syms(wiring, ctrl, true).into_iter().next() else {
        let have = controllers(wiring, pats).iter().map(|c| c.tag.clone()).collect::<Vec<_>>().join(", ");
        return Err(format!("Ein Steuergerät „{ctrl}“ mit Kanal-Anschlüssen gibt es nicht. Vorhanden: {have}."));
    };
    // the channel must be there and free
    let info = controllers(wiring, pats).into_iter().find(|c| norm_tag(&c.tag) == norm_tag(ctrl) && c.page == cpage);
    match info.as_ref().and_then(|c| c.channels.iter().find(|k| k.pin.eq_ignore_ascii_case(chan))) {
        None => {
            let free: Vec<String> = info.iter().flat_map(|c| c.channels.iter().filter(|k| !k.used).map(|k| k.pin.clone())).collect();
            return Err(format!("{ctrl} hat keinen Kanal „{chan}“. Frei: {}.", if free.is_empty() { "keiner".into() } else { free.join(", ") }));
        }
        Some(k) if k.used => {
            let by = if k.device.is_empty() { "eine Leitung".to_string() } else { k.device.clone() };
            return Err(format!("Kanal {} von {ctrl} ist schon belegt: {by}.", k.pin));
        }
        Some(_) => {}
    }
    if norm_tag(dev) == norm_tag(ctrl) {
        return Err("Das Steuergerät lässt sich nicht mit sich selbst verbinden.".into());
    }
    let cands = find_syms(wiring, dev, false);
    if cands.is_empty() {
        return Err(format!("Ein Gerät „{dev}“ gibt es nicht."));
    }
    // a device often has several symbols (coil, contacts): the one on the controller's sheet counts
    let Some(&(dsym, _)) = cands.iter().find(|(sym, pg)| *pg == cpage && *sym != csym) else {
        if cands.iter().any(|(sym, _)| *sym == csym) {
            return Err("Das Steuergerät lässt sich nicht mit sich selbst verbinden.".into());
        }
        let other: Vec<String> = cands.iter().map(|c| c.1.to_string()).collect();
        return Err(format!("{dev} steht auf Blatt {}, das Steuergerät {ctrl} auf Blatt {cpage}. Die Leitung braucht Abbruchstellen (Verweise) oder beide Geräte auf einem Blatt.", other.join(", ")));
    };
    let g = wiring.pot.graphs.get(&cpage).ok_or("Das Blatt ist nicht geladen.")?;
    let mut cpt = None;
    let mut dev_pins: Vec<(String, [f64; 2], bool)> = Vec::new();
    for net in &g.nets {
        let connected = !net.wires.is_empty() || net.pins.len() > 1;
        for p in &net.pins {
            if p.sym == csym && p.name.trim().eq_ignore_ascii_case(chan) {
                cpt = Some(p.pt);
            }
            if p.sym == dsym {
                dev_pins.push((p.name.trim().to_string(), p.pt, !connected));
            }
        }
    }
    let Some(from) = cpt else { return Err(format!("Der Anschluss {chan} von {ctrl} steht nicht auf Blatt {cpage}.")) };
    let pick = if dpin.is_empty() {
        let free: Vec<&(String, [f64; 2], bool)> = dev_pins.iter().filter(|p| p.2).collect();
        match free.len() {
            1 => Some(free[0].clone()),
            0 => return Err(format!("{dev} hat keinen freien Anschluss.")),
            _ => return Err(format!("{dev} hat mehrere freie Anschlüsse ({}): bitte anschluss=… angeben.", free.iter().map(|p| p.0.clone()).collect::<Vec<_>>().join(", "))),
        }
    } else {
        dev_pins.iter().find(|p| p.0.eq_ignore_ascii_case(dpin)).cloned()
    };
    let Some((name, to, free)) = pick else {
        return Err(format!("{dev} hat keinen Anschluss „{dpin}“. Vorhanden: {}.", dev_pins.iter().map(|p| p.0.clone()).collect::<Vec<_>>().join(", ")));
    };
    if !free {
        return Err(format!("Anschluss {name} von {dev} ist schon belegt."));
    }
    if (from[0] - to[0]).abs() < 0.01 && (from[1] - to[1]).abs() < 0.01 {
        return Err("Die beiden Anschlüsse liegen übereinander.".into());
    }
    Ok(AssignPlan { page: cpage, from, to, device_pin: name })
}

/// The I/O list as a table for list sheets: plant, aggregate, data point, function, device with designation, channel, sheet.
pub fn io_table(pts: &[DataPoint], kp: &KProject) -> TableSpec {
    let rows: Vec<Vec<String>> = pts
        .iter()
        .map(|p| {
            vec![
                p.anl.clone(),
                p.aggregate.clone(),
                p.code.clone(),
                p.function.to_string(),
                kp.full_designation(&p.anl, &p.ort, &p.device),
                format!("{} {}", p.channel.code(), p.controller),
                p.page.to_string(),
            ]
        })
        .collect();
    TableSpec {
        title: "E/A-Liste".into(),
        headers: ["Anlage", "Aggregat", "Datenpunkt", "Funktion", "Gerät", "Kanal", "Blatt"].iter().map(|s| s.to_string()).collect(),
        widths: vec![1.5, 3.0, 1.5, 2.0, 3.0, 3.0, 1.0],
        rows,
    }
}

/// Kind of channel of a pin name as text, for UIs (`""` when it is no channel).
pub fn channel_kind(pin: &str) -> &'static str {
    match channel_of(pin) {
        Some(Channel::Di) => "DI",
        Some(Channel::Do) => "DO",
        Some(Channel::Ai) => "AI",
        Some(Channel::Ao) => "AO",
        None => "",
    }
}
