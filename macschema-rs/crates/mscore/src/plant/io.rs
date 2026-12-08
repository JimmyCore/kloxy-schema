//! SPS-E/A als Befehle: Steuergeräte (E/A-Module) festlegen, Kanäle zuweisen, E/A-Blätter schreiben, E/A-Liste für
//! Excel. Fachlogik aus `msedit` (panels/datapointui.rs, panels/evalui.rs) und `msformat::session::datapoints`.
//! Parameter kommen als Text in `arg`: `schlüssel=wert` getrennt durch `;` (Schlüssel siehe je Funktion).
//!
//! Was „Modul“ und „Kanal zuweisen“ hier heissen: das alte Programm kennt kein Modell der E/A-Module. Ein Steuergerät
//! ist ein Gerät im Schema, dessen Symbolname oder Kennzeichen zu einem Muster der Projektdatei passt
//! (`KProject::controllers`) und dessen Anschlüsse wie `DI3`, `AO2`, `E4` heissen; die E/A-Liste entsteht aus der
//! Verdrahtung. `io_module` pflegt diese Muster (anlegen, ändern, entfernen); `io_assign` zeichnet die Leitung vom
//! freien Kanal zum Gerät. Eigene Modulartikel mit Kanalliste und der Kanalspiegel am Modul brauchen die Referenzdatei
//! R9 (Format `MMod_D`, docs/cad-kern-plan.md) und sind nicht enthalten.
//!
//! Änderungen am Schema sind ein Rückgängig-Schritt (bei Fehler zurückgerollt, bei 0 Änderungen weggenommen). Änderungen
//! nur an der Projektdatei (Sidecar `<Name>.schemagpt.json`) sind kein Schritt, werden aber sofort gespeichert.

use crate::base::args::{bare, get, norm_tag, parse_args};
use crate::commands::CommandOut;
use crate::out::{all_pages, out};
use crate::workspace::Workspace;
use msformat::session::datapoints::{channel_of, default_patterns, Channel, DataPoint};
use msformat::session::nets::page_graph;
use msformat::session::tables::TableSpec;
use msproject::kproject::{sidecar_path, KProject};
use msproject::linemode::LineMode;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------ Projektdatei (Sidecar)

/// Das Anlagenmodell muss da sein, bevor man etwas hineinschreibt: fehlt die Datei, entsteht sie mit den Vorgaben
/// (wie beim Öffnen im alten Programm).
pub(crate) fn ensure_kp(w: &mut Workspace) -> bool {
    if w.kp.is_some() {
        return true;
    }
    let Some(s) = w.session.as_ref() else { return false };
    let first = s.page_list().first().map(|p| p.0).unwrap_or(0);
    w.kp = Some(KProject::defaults(s, first));
    true
}

/// Sidecar sofort speichern. Fehler als Text.
pub(crate) fn save_kp(w: &Workspace) -> Result<(), String> {
    let (Some(kp), Some(path)) = (w.kp.as_ref(), w.path.as_ref()) else { return Ok(()) };
    let target = sidecar_path(path);
    kp.save(&target).map_err(|e| format!("Projektdatei {} konnte nicht gespeichert werden: {e}", target.display()))
}

/// Zwischenspeicher der Listen verwerfen, wenn sich das Anlagenmodell ändert (sie hängen am Stand des Schemas).
pub(crate) fn invalidate(w: &mut Workspace) {
    w.io_cache = None;
    w.nav_cache = None;
    w.problems_cache = None;
    w.gen += 1;
}

/// Muster der Steuergeräte, wie die E/A-Liste sie benutzt: die der Projektdatei, sonst die Vorgabe.
pub fn patterns(w: &Workspace) -> Vec<String> {
    match w.kp.as_ref().map(|k| k.controllers.clone()) {
        Some(c) if !c.is_empty() => c,
        _ => default_patterns(),
    }
}

fn data_points(w: &mut Workspace) -> Result<Vec<DataPoint>, String> {
    let pats = patterns(w);
    let s = w.session.as_mut().ok_or("Kein Schema geöffnet.")?;
    s.data_points(&pats).map_err(|e| format!("Datenpunkte konnten nicht gebildet werden: {e}"))
}

// ------------------------------------------------------------------ Steuergeräte und ihre Kanäle

/// Ein Kanal-Anschluss eines Steuergeräts.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ChannelInfo {
    /// Anschlussname, z. B. `DI3`
    pub pin: String,
    /// "DI", "DO", "AI", "AO"
    pub kind: &'static str,
    /// hängt etwas daran (Leitung zu einem anderen Gerät, einer Klemme)
    pub used: bool,
    /// Kennzeichen der angeschlossenen Geräte, leer wenn frei oder nur an einer Klemme
    pub device: String,
}

/// Belegung je Kanalart.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct KindCount {
    pub kind: &'static str,
    pub used: usize,
    pub total: usize,
}

/// Ein Gerät mit Kanal-Anschlüssen (DI, DO, AI, AO …): ein möglicher oder festgelegter E/A-Baustein.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ControllerInfo {
    pub tag: String,
    /// Symbolname (z. B. „DDC Regler“)
    pub name: String,
    pub page: i64,
    /// passt zu einem Muster der Steuergeräte (Projektdatei oder Vorgabe): liefert Datenpunkte
    pub matched: bool,
    pub counts: Vec<KindCount>,
    pub channels: Vec<ChannelInfo>,
}

fn natural(s: &str) -> (String, u32) {
    let t = s.trim();
    let letters: String = t.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let n = t[letters.len()..].trim().parse().unwrap_or(0);
    (letters, n)
}

fn pattern_matches(name: &str, tag: &str, pats: &[String]) -> bool {
    let (n, t) = (name.to_lowercase(), tag.to_lowercase());
    pats.iter().any(|p| {
        let p = p.to_lowercase();
        !p.is_empty() && (n.contains(&p) || t == p || t.trim_start_matches('-') == p.trim_start_matches('-'))
    })
}

/// Alle Geräte des Projekts mit Kanal-Anschlüssen, nach Blatt und Kennzeichen. Für die Liste „Steuergeräte“ links im
/// Arbeitsbereich SPS-E/A und für den Dialog des Moduls (`matched` zeigt, was die Muster erfassen).
pub fn controllers(w: &mut Workspace) -> Vec<ControllerInfo> {
    let pats = patterns(w);
    let Some(s) = w.session.as_mut() else { return vec![] };
    let Ok(pot) = s.potentials() else { return vec![] };
    let s = &*s;
    // Anschlüsse je Potential
    let mut by_pot: HashMap<usize, Vec<(kxmodel::PlacementId, String)>> = HashMap::new();
    for (sym, pins) in &pot.sym_pins {
        for (pg, net, name) in pins {
            if let Some(p) = pot.of_net.get(&(*pg, *net)) {
                by_pot.entry(*p).or_default().push((*sym, name.clone()));
            }
        }
    }
    let mut syms: Vec<kxmodel::PlacementId> = pot.sym_pins.keys().copied().filter(|sym| pot.sym_pins[sym].iter().any(|p| channel_of(&p.2).is_some())).collect();
    syms.sort();
    let mut res = Vec::new();
    for sym in syms {
        let pins = &pot.sym_pins[&sym];
        let page = pins.first().map(|p| p.0).unwrap_or(0);
        let tag = s.tag_of(sym, page);
        let name = pot.sym_names.get(&sym).cloned().unwrap_or_default();
        let mut sorted: Vec<&(i64, usize, String)> = pins.iter().filter(|p| channel_of(&p.2).is_some()).collect();
        sorted.sort_by(|a, b| natural(&a.2).cmp(&natural(&b.2)));
        let mut channels = Vec::new();
        for (pg, net, pin) in sorted {
            let ch = channel_of(pin).expect("Kanal vorhanden: weiter oben mit channel_of(..).is_some() gefiltert");
            let mut devices: Vec<String> = Vec::new();
            let mut used = false;
            if let Some(p) = pot.of_net.get(&(*pg, *net)) {
                for (other, _) in by_pot.get(p).into_iter().flatten() {
                    if *other == sym {
                        continue;
                    }
                    used = true;
                    let kind = pot.kinds.get(other).map(|k| k.as_str()).unwrap_or("");
                    if kind.contains("Kle") || kind.contains("Kab") || kind.to_ascii_lowercase().contains("abb") {
                        continue;
                    }
                    let root = msformat::session::sim::root_of(&pot, *other);
                    let t = s.tag_of(root, *pg);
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
        let matched = pattern_matches(&name, &tag, &pats);
        res.push(ControllerInfo { tag, name, page, matched, counts, channels });
    }
    res.sort_by(|a, b| (a.page, natural(&a.tag)).cmp(&(b.page, natural(&b.tag))));
    res
}

fn counts_text(c: &ControllerInfo) -> String {
    c.counts.iter().map(|k| format!("{} {}/{}", k.kind, k.used, k.total)).collect::<Vec<_>>().join(", ")
}

// ------------------------------------------------------------------ Modul (Steuergerät) festlegen

/// `io.module` (E/A-Modul anlegen/ändern): die Steuergeräte der E/A-Liste festlegen. Ein Muster ist der Name im Symbol
/// oder das Kennzeichen (`-A1`, `DDC`); es wird in der Projektdatei gespeichert (kein Rückgängig-Schritt). Ohne eigene Muster
/// gelten die Vorgaben (SPS, DDC, PLC, Regler …); mit dem ersten eigenen Muster gelten nur noch die eigenen.
///
/// `arg`: `aktion=anlegen|aendern|entfernen|liste` (Vorgabe `anlegen`; ohne Muster `liste`), `name=-A1` (das Muster,
/// Kurzform: `-A1`), bei `aendern` dazu `neu=-A2`. Der Dialog zeigt `controllers(w)` (Geräte mit Kanälen, Belegung) und
/// `patterns(w)` (die geltenden Muster).
pub fn io_module(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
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
    let eq = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
    match act.as_str() {
        "liste" => {
            let list = controllers(w);
            let own = w.kp.as_ref().map(|k| k.controllers.clone()).unwrap_or_default();
            let head = if own.is_empty() {
                format!("Keine eigenen Steuergeräte festgelegt, es gelten die Vorgaben ({}).", default_patterns().join(", "))
            } else {
                format!("Steuergeräte: {}.", own.join(", "))
            };
            let found: Vec<String> = list.iter().filter(|c| c.matched).map(|c| format!("{} (Blatt {}: {})", c.tag, c.page, counts_text(c))).collect();
            let tail = if found.is_empty() { " Kein Gerät mit Kanälen passt dazu.".to_string() } else { format!(" Gefunden: {}.", found.join("; ")) };
            out(w, true, format!("{head}{tail}"), vec![])
        }
        "anlegen" => {
            if name.is_empty() {
                return out(w, false, "Kein Steuergerät angegeben (Name im Symbol oder Kennzeichen, z. B. -A1).", vec![]);
            }
            if !ensure_kp(w) {
                return out(w, false, "Das braucht ein geöffnetes Schema.", vec![]);
            }
            let first_own = w.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").controllers.is_empty();
            if w.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").controllers.iter().any(|c| eq(c, &name)) {
                return out(w, true, format!("„{name}“ ist schon als Steuergerät festgelegt."), vec![]);
            }
            let old = w.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").controllers.clone();
            w.kp.as_mut().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").controllers.push(name.clone());
            if let Err(e) = save_kp(w) {
                w.kp.as_mut().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").controllers = old;
                return out(w, false, e, vec![]);
            }
            invalidate(w);
            let hit: Vec<String> =
                controllers(w).into_iter().filter(|c| pattern_matches(&c.name, &c.tag, std::slice::from_ref(&name))).map(|c| format!("{} auf Blatt {} ({})", c.tag, c.page, counts_text(&c))).collect();
            let note = if first_own { " Ab jetzt gelten nur noch die eigenen Muster." } else { "" };
            let msg = if hit.is_empty() {
                format!("„{name}“ als Steuergerät festgelegt, aber noch kein Gerät mit Kanal-Anschlüssen (DI1, AO2 …) passt dazu.{note}")
            } else {
                format!("Steuergerät „{name}“ festgelegt: {}.{note}", hit.join("; "))
            };
            out(w, true, msg, vec![])
        }
        "aendern" | "ändern" => {
            let new = get(&args, &["neu", "new", "nach"]).unwrap_or("").trim().to_string();
            if name.is_empty() || new.is_empty() {
                return out(w, false, "Zum Ändern gehören das bisherige Muster (name=…) und das neue (neu=…).", vec![]);
            }
            let Some(i) = w.kp.as_ref().and_then(|k| k.controllers.iter().position(|c| eq(c, &name))) else {
                return out(
                    w,
                    false,
                    format!("„{name}“ ist kein festgelegtes Steuergerät. Festgelegt: {}.", w.kp.as_ref().map(|k| k.controllers.join(", ")).filter(|s| !s.is_empty()).unwrap_or_else(|| "keine".into())),
                    vec![],
                );
            };
            if w.kp.as_ref().expect("Anlagenmodell vorhanden: kp.position weiter oben hat ein Gerät gefunden").controllers.iter().enumerate().any(|(j, c)| j != i && eq(c, &new)) {
                return out(w, false, format!("„{new}“ ist schon festgelegt."), vec![]);
            }
            let old = w.kp.as_ref().expect("Anlagenmodell vorhanden: kp.position weiter oben hat ein Gerät gefunden").controllers.clone();
            w.kp.as_mut().expect("Anlagenmodell vorhanden: kp.position weiter oben hat ein Gerät gefunden").controllers[i] = new.clone();
            if let Err(e) = save_kp(w) {
                w.kp.as_mut().expect("Anlagenmodell vorhanden: kp.position weiter oben hat ein Gerät gefunden").controllers = old;
                return out(w, false, e, vec![]);
            }
            invalidate(w);
            out(w, true, format!("Steuergerät „{name}“ in „{new}“ geändert."), vec![])
        }
        "entfernen" => {
            let Some(i) = w.kp.as_ref().and_then(|k| k.controllers.iter().position(|c| eq(c, &name))) else {
                return out(w, false, format!("„{name}“ ist kein festgelegtes Steuergerät."), vec![]);
            };
            let old = w.kp.as_ref().expect("Anlagenmodell vorhanden: kp.position weiter oben hat ein Gerät gefunden").controllers.clone();
            w.kp.as_mut().expect("Anlagenmodell vorhanden: kp.position weiter oben hat ein Gerät gefunden").controllers.remove(i);
            if let Err(e) = save_kp(w) {
                w.kp.as_mut().expect("Anlagenmodell vorhanden: kp.position weiter oben hat ein Gerät gefunden").controllers = old;
                return out(w, false, e, vec![]);
            }
            invalidate(w);
            let rest = w.kp.as_ref().expect("Anlagenmodell vorhanden: kp.position weiter oben hat ein Gerät gefunden").controllers.is_empty();
            out(w, true, format!("Steuergerät „{name}“ entfernt.{}", if rest { " Es gelten wieder die Vorgaben." } else { "" }), vec![])
        }
        other => out(w, false, format!("Unbekannte Aktion „{other}“ (anlegen, aendern, entfernen, liste)."), vec![]),
    }
}

// ------------------------------------------------------------------ Kanal zuweisen

/// Alle Symbole mit diesem Kennzeichen (ein Gerät hat Spule und Kontakte, oft auf mehreren Blättern): Symbolnummer, Blatt.
fn find_syms(w: &mut Workspace, tag: &str, need_channel_pin: bool) -> Vec<(kxmodel::PlacementId, i64)> {
    let want = norm_tag(tag);
    let Some(s) = w.session.as_mut() else { return vec![] };
    let Ok(pot) = s.potentials() else { return vec![] };
    let s = &*s;
    let mut syms: Vec<kxmodel::PlacementId> = pot.sym_pins.keys().copied().collect();
    syms.sort();
    let mut v = Vec::new();
    for sym in syms {
        let pins = &pot.sym_pins[&sym];
        if need_channel_pin && !pins.iter().any(|p| channel_of(&p.2).is_some()) {
            continue;
        }
        let page = pins.first().map(|p| p.0).unwrap_or(0);
        if norm_tag(&s.tag_of(sym, page)) == want {
            v.push((sym, page));
        }
    }
    v
}

/// `io.assign` (Kanal zuweisen): zieht die Leitung vom freien Kanal-Anschluss eines Steuergeräts zu einem Anschluss eines
/// Geräts auf demselben Blatt. Das Gerät steht danach in der E/A-Liste (sie entsteht aus der Verdrahtung).
///
/// `arg`: `kanal=-A1:DI3` (Steuergerät und Anschluss; auch `steuergeraet=-A1;kanal=DI3`), `geraet=-B1` (Kennzeichen),
/// `anschluss=2` (Anschluss des Geräts; ohne Angabe der einzige freie). Ein belegter Kanal wird abgelehnt, mit Hinweis auf
/// das Gerät. Steht das Gerät auf einem anderen Blatt, wird nichts gezeichnet (dafür braucht es Abbruchstellen). Ein
/// Rückgängig-Schritt. Die Liste der Kanäle für den Dialog liefert `controllers(w)` (`used`, `device`).
pub fn io_assign(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if w.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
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
    if ctrl.is_empty() || chan.is_empty() {
        return out(w, false, "Kanal angeben: kanal=-A1:DI3 (Steuergerät und Anschluss).", vec![]);
    }
    if dev.is_empty() {
        return out(w, false, "Gerät angeben: geraet=-B1 (Kennzeichen).", vec![]);
    }
    if channel_of(&chan).is_none() {
        return out(w, false, format!("„{chan}“ ist kein Kanal-Anschluss (erwartet: DI3, DO1, AI2, AO1, E4, A1 …)."), vec![]);
    }
    let Some((csym, cpage)) = find_syms(w, &ctrl, true).into_iter().next() else {
        let have = controllers(w).iter().map(|c| c.tag.clone()).collect::<Vec<_>>().join(", ");
        return out(w, false, format!("Ein Steuergerät „{ctrl}“ mit Kanal-Anschlüssen gibt es nicht. Vorhanden: {have}."), vec![]);
    };
    // der Kanal muss da und frei sein
    let info = controllers(w).into_iter().find(|c| norm_tag(&c.tag) == norm_tag(&ctrl) && c.page == cpage);
    match info.as_ref().and_then(|c| c.channels.iter().find(|k| k.pin.eq_ignore_ascii_case(&chan))) {
        None => {
            let free: Vec<String> = info.iter().flat_map(|c| c.channels.iter().filter(|k| !k.used).map(|k| k.pin.clone())).collect();
            return out(w, false, format!("{ctrl} hat keinen Kanal „{chan}“. Frei: {}.", if free.is_empty() { "keiner".into() } else { free.join(", ") }), vec![]);
        }
        Some(k) if k.used => {
            let by = if k.device.is_empty() { "eine Leitung".to_string() } else { k.device.clone() };
            return out(w, false, format!("Kanal {} von {ctrl} ist schon belegt: {by}.", k.pin), vec![]);
        }
        Some(_) => {}
    }
    if norm_tag(&dev) == norm_tag(&ctrl) {
        return out(w, false, "Das Steuergerät lässt sich nicht mit sich selbst verbinden.", vec![]);
    }
    let cands = find_syms(w, &dev, false);
    if cands.is_empty() {
        return out(w, false, format!("Ein Gerät „{dev}“ gibt es nicht."), vec![]);
    }
    // ein Gerät hat oft mehrere Symbole (Spule, Kontakte): das auf dem Blatt des Steuergeräts zählt
    let Some(&(dsym, _)) = cands.iter().find(|(sym, pg)| *pg == cpage && *sym != csym) else {
        if cands.iter().any(|(sym, _)| *sym == csym) {
            return out(w, false, "Das Steuergerät lässt sich nicht mit sich selbst verbinden.", vec![]);
        }
        let other: Vec<String> = cands.iter().map(|c| c.1.to_string()).collect();
        return out(
            w,
            false,
            format!("{dev} steht auf Blatt {}, das Steuergerät {ctrl} auf Blatt {cpage}. Die Leitung braucht Abbruchstellen (Verweise) oder beide Geräte auf einem Blatt.", other.join(", ")),
            vec![],
        );
    };
    // Anschlusspunkte auf dem Blatt
    let (a, b, df) = {
        let Some(doc) = w.session.as_ref().and_then(|s| s.doc(cpage)) else { return out(w, false, "Das Blatt ist nicht geladen.", vec![]) };
        let g = page_graph(doc);
        let mut cpt = None;
        let mut dev_pins: Vec<(String, [f64; 2], bool)> = Vec::new();
        for net in &g.nets {
            let connected = !net.wires.is_empty() || net.pins.len() > 1;
            for p in &net.pins {
                if p.sym == csym && p.name.trim().eq_ignore_ascii_case(&chan) {
                    cpt = Some(p.pt);
                }
                if p.sym == dsym {
                    dev_pins.push((p.name.trim().to_string(), p.pt, !connected));
                }
            }
        }
        let Some(a) = cpt else { return out(w, false, format!("Der Anschluss {chan} von {ctrl} steht nicht auf Blatt {cpage}."), vec![]) };
        let pick = if dpin.is_empty() {
            let free: Vec<&(String, [f64; 2], bool)> = dev_pins.iter().filter(|p| p.2).collect();
            match free.len() {
                1 => Some(free[0].clone()),
                0 => return out(w, false, format!("{dev} hat keinen freien Anschluss."), vec![]),
                _ => return out(w, false, format!("{dev} hat mehrere freie Anschlüsse ({}): bitte anschluss=… angeben.", free.iter().map(|p| p.0.clone()).collect::<Vec<_>>().join(", ")), vec![]),
            }
        } else {
            dev_pins.iter().find(|p| p.0.eq_ignore_ascii_case(&dpin)).cloned()
        };
        let Some((name, b, free)) = pick else {
            return out(w, false, format!("{dev} hat keinen Anschluss „{dpin}“. Vorhanden: {}.", dev_pins.iter().map(|p| p.0.clone()).collect::<Vec<_>>().join(", ")), vec![]);
        };
        if !free {
            return out(w, false, format!("Anschluss {name} von {dev} ist schon belegt."), vec![]);
        }
        (a, b, name)
    };
    if (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01 {
        return out(w, false, "Die beiden Anschlüsse liegen übereinander.", vec![]);
    }
    let mode = match w.line_mode() {
        LineMode::Free => LineMode::Ortho,
        m => m,
    };
    let (grid, _) = w.grid_of(cpage);
    let obstacles = if mode == LineMode::Auto {
        let items = w.page_items(cpage);
        w.session.as_ref().and_then(|s| s.model(cpage)).map(|m| msproject::geom::device_frames(&m, &items)).unwrap_or_default()
    } else {
        Vec::new()
    };
    let path = msproject::linemode::route(mode, false, a, b, &obstacles, grid);
    w.checkpoint();
    let st = msformat::session::default_line_style();
    let s = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
    let mut new = Vec::new();
    for seg in path.windows(2) {
        if seg[0] != seg[1] {
            new.extend(s.add_line(cpage, seg[0], seg[1], &st));
        }
    }
    if new.is_empty() {
        w.drop_checkpoint();
        return out(w, false, "Es konnte keine Leitung gezogen werden.", vec![]);
    }
    let dots = s.auto_junctions(cpage, &new);
    w.touch(cpage);
    w.io_cache = None;
    w.problems_cache = None;
    out(w, true, format!("Kanal {chan} von {ctrl} mit {dev} (Anschluss {df}) verbunden{}.", if dots > 0 { format!(", {dots} Verbindungspunkt(e)") } else { String::new() }), vec![cpage])
}

// ------------------------------------------------------------------ Listenblätter und Excel

/// Formular für neue Listenblätter: das angegebene, sonst das erste im Formularordner, sonst ein Elektro-Blatt des Projekts
/// (nur Format und Rahmen zählen, der Inhalt wird ersetzt).
fn list_form(w: &Workspace, wanted: Option<&str>) -> Result<PathBuf, String> {
    if let Some(f) = wanted.map(str::trim).filter(|f| !f.is_empty()) {
        let p = PathBuf::from(f);
        return if p.is_file() { Ok(p) } else { Err(format!("Formular „{f}“ gibt es nicht.")) };
    }
    if let Some(f) = w.forms().first() {
        return Ok(PathBuf::from(&f.path));
    }
    let s = w.session.as_ref().ok_or("Kein Schema geöffnet.")?;
    let p = s.project().ok_or("Kein Projekt geöffnet.")?;
    let num = w.info().pages.iter().find(|x| x.kind == "elektro").map(|x| x.num).ok_or("Kein Formular gefunden (Ordner „Formulare“) und kein Elektro-Blatt als Vorlage.")?;
    let f = p.page_path(num);
    if f.is_file() {
        Ok(f)
    } else {
        Err("Kein Formular gefunden (Ordner „Formulare“).".into())
    }
}

/// `io.sheets` (E/A-Blätter): die E/A-Liste als Listenblätter am Ende des Projekts (Anlage, Aggregat, Datenpunkt,
/// Funktion, Gerät mit Kennzeichnung, Kanal, Blatt). Erneut ausführen ersetzt die Blätter; die Blattnummern stehen in der
/// Projektdatei (`table_pages["io"]`). Ein Rückgängig-Schritt. Ohne Datenpunkte wird nichts geschrieben.
///
/// `arg`: optional `form=<Pfad>` (Formular `.ewp`/`.ewd`), `erstes=<Nr>` (erste neue Blattnummer, sonst höchste + 1).
pub fn io_sheets(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if w.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
        return out(w, false, "Das braucht ein Projekt mit Blättern (Projektschema).", vec![]);
    }
    let args = parse_args(arg);
    let first = match get(&args, &["erstes", "first", "blatt"]).map(str::trim).filter(|s| !s.is_empty()) {
        None => w.next_page_num(),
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
    let pts = match data_points(w) {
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
    if !ensure_kp(w) {
        return out(w, false, "Das braucht ein geöffnetes Schema.", vec![]);
    }
    let kp = w.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben");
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
    let spec = TableSpec {
        title: "E/A-Liste".into(),
        headers: ["Anlage", "Aggregat", "Datenpunkt", "Funktion", "Gerät", "Kanal", "Blatt"].iter().map(|s| s.to_string()).collect(),
        widths: vec![1.5, 3.0, 1.5, 2.0, 3.0, 3.0, 1.0],
        rows,
    };
    let existing = kp.table_pages.get("io").cloned().unwrap_or_default();
    w.checkpoint();
    w.mark_side();
    let r = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").write_table_pages(first, &existing, &spec, &form);
    match r {
        Ok(list) => {
            w.touch_all();
            w.kp.as_mut().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").table_pages.insert("io".into(), list.clone());
            if let Err(e) = save_kp(w) {
                // Ganzer Schritt zurück: Blätter UND Blattnummern. Blieben die neuen Blätter im Schema, ohne dass ihre
                // Nummern in der Projektdatei stehen, legte der nächste Lauf Doppelblätter an.
                w.rollback();
                w.io_cache = None;
                return out(w, false, format!("E/A-Blätter nicht geschrieben, nichts geändert: {e}"), all_pages(w));
            }
            w.io_cache = None;
            let nums = list.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
            out(w, true, format!("E/A-Liste auf Blatt {nums} geschrieben ({} Zeilen). Erneut ausführen ersetzt das Blatt.", spec.rows.len()), all_pages(w))
        }
        Err(e) => {
            w.rollback();
            out(w, false, format!("Blatt konnte nicht geschrieben werden: {e}"), vec![])
        }
    }
}

/// `io.excel` (E/A-Liste als Excel): schreibt die E/A-Liste als CSV mit Semikolon und BOM, das Excel direkt öffnet
/// (`Workspace::io_export`; eine `.xlsx`-Datei kann der Kern nicht schreiben, die Endung wird `.csv`). Ändert nichts am
/// Schema. `arg`: Zielpfad (`pfad=…` oder ohne Schlüssel; ein Ordner nimmt `<Projekt>_E-A-Liste.csv`); ohne Angabe liegt die
/// Datei neben dem Schema.
pub fn io_excel(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let given = get(&args, &["pfad", "datei", "path", "ziel"]).or_else(|| bare(&args)).unwrap_or("").trim().to_string();
    // Aufrufe der KI: nur in den erlaubten Ordnern (ohne Angabe liegt die Datei neben dem Schema)
    if !given.is_empty() {
        if let Err(e) = crate::docs::projdata::path_guard(w, &given) {
            return out(w, false, e, vec![]);
        }
    }
    let stem = w.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().trim_end_matches(".ewf").to_string()).unwrap_or_else(|| "Projekt".into());
    let dir = w.path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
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
    if w.io_rows().is_empty() {
        return out(w, false, "Keine Datenpunkte gefunden: nichts zu exportieren. Steuergeräte festlegen (E/A-Modul).", vec![]);
    }
    match w.io_export(&target) {
        Ok(n) => out(w, true, format!("E/A-Liste exportiert: {n} Zeilen → {}{}", target.display(), if converted { " (Excel-CSV statt .xlsx)" } else { "" }), vec![]),
        Err(e) => out(w, false, format!("Export fehlgeschlagen: {e}"), vec![]),
    }
}

/// Kanalart eines Anschlussnamens als Text, für Oberflächen (`""` wenn kein Kanal).
pub fn channel_kind(pin: &str) -> &'static str {
    match channel_of(pin) {
        Some(Channel::Di) => "DI",
        Some(Channel::Do) => "DO",
        Some(Channel::Ai) => "AI",
        Some(Channel::Ao) => "AO",
        None => "",
    }
}
