//! Data point list (building automation): every field device wired to a channel of a controller (DDC / PLC) is one data
//! point. Read from the potentials of a project and what its sheets say, the same for every format.
//!
//! * Controller: a device whose symbol name or tag matches the given patterns (default: DDC, SPS, PLC, Regler, Automat …).
//! * Channel type from the controller pin name: DI, DO, AI, AO (also UI/UO, E/A with a digit: E1 = DI, A1 = DO). Other
//!   pins are skipped.
//! * Partner: devices on the same potential (through terminals and cable cores); the terminals passed are listed.
//! * Function (AKS, VDI 3814 letters): DI of a protective contact or sensor = A alarm, of a contactor/relay = R feedback,
//!   else B status; DO = S switch command; AI = X measurement; AO = Y control value.
//! * Aggregate: the column title of the partner's column on its sheet (e.g. "PU001 Pumpe"), else the sheet title.
//!
//! Numbers run per aggregate: `A01`, `A02`, `R01` …

use crate::{Devices, Family, IoClass as Channel, PageHeader, PlacementId, Potentials, Sheet, What};
use std::collections::{BTreeMap, HashMap};

/// Channel type of a controller pin name ("DI3", "AI 1", "UI2", "E4", "A1" …).
pub fn channel_of(pin: &str) -> Option<Channel> {
    Channel::of_channel_name(pin)
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct DataPoint {
    pub anl: String,
    pub ort: String,
    pub aggregate: String,
    /// AKS function letter + running number, e.g. "A01"
    pub code: String,
    pub function: &'static str,
    pub device: String,
    pub device_name: String,
    pub page: i64,
    pub channel: Channel,
    /// "-A1:DI3"
    pub controller: String,
    pub terminals: Vec<String>,
}

fn function_of(ch: Channel, partner: &Family) -> (&'static str, &'static str) {
    let (group, letter) = (partner.group(), partner.letter());
    match ch {
        Channel::Di => match (group, letter) {
            ("Kon", "F") | ("Kon", "Q") | ("Ger", "F") | ("Ger", "Q") | ("Ger", "B") | ("Kon", "B") => ("A", "Alarm / Störung"),
            ("Kon", "K") | ("Ger", "K") => ("R", "Rückmeldung"),
            _ => ("B", "Betriebsmeldung"),
        },
        Channel::Do => ("S", "Schaltbefehl"),
        Channel::Ai => ("X", "Messwert"),
        Channel::Ao => ("Y", "Stellbefehl"),
    }
}

fn is_controller(name: &str, tag: &str, patterns: &[String]) -> bool {
    let n = name.to_lowercase();
    let t = tag.to_lowercase();
    patterns.iter().any(|p| {
        let p = p.to_lowercase();
        !p.is_empty() && (n.contains(&p) || t == p || t.trim_start_matches('-') == p.trim_start_matches('-'))
    })
}

/// Default controller patterns.
pub fn default_patterns() -> Vec<String> {
    ["ddc", "sps", "plc", "regler", "automat", "controller", "steuergerät"].iter().map(|s| s.to_string()).collect()
}

/// What the list reads of one sheet.
#[derive(Clone, Debug, Default)]
pub struct PageData {
    /// plant and place of the sheet
    pub plant: String,
    pub place: String,
    pub title: String,
    /// the titles of the columns (functions, aggregates), left to right: (column, title)
    pub columns: Vec<(i64, String)>,
}

/// What the list reads of a project.
pub struct DataSources<'a> {
    pub pot: &'a Potentials,
    pub devices: &'a Devices,
    /// the tag a placement shows on a page ("-K1")
    pub tag_of: &'a dyn Fn(PlacementId, i64) -> String,
    pub page: &'a dyn Fn(i64) -> PageData,
}

/// Builds the data point list. `patterns`: names or tags of controllers.
pub fn data_points(src: &DataSources, patterns: &[String]) -> Vec<DataPoint> {
    let (pot, devs) = (src.pot, src.devices);
    let page_of = |sym: PlacementId| -> i64 { devs.placement(sym).map(|p| p.page).unwrap_or(0) };
    // the name of the symbol as the register keeps it (a kloxy sheet names the symbol by its library id)
    let name_of = |sym: PlacementId| -> String { devs.placement(sym).map(|p| p.name.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| pot.name_of(sym).to_string()) };
    // connections by potential
    let mut by_pot: HashMap<usize, Vec<(PlacementId, String)>> = HashMap::new();
    for (sym, pins) in &pot.sym_pins {
        for (pg, net, name) in pins {
            if let Some(p) = pot.of_net.get(&(*pg, *net)) {
                by_pot.entry(*p).or_default().push((*sym, name.clone()));
            }
        }
    }
    let mut controllers: Vec<PlacementId> = pot
        .sym_pins
        .keys()
        .copied()
        .filter(|s| {
            // channels first (cheap); name and tag only for the few with channel pins
            if !pot.sym_pins[s].iter().any(|p| channel_of(&p.2).is_some()) {
                return false;
            }
            is_controller(&name_of(*s), &(src.tag_of)(*s, page_of(*s)), patterns)
        })
        .collect();
    controllers.sort();
    let mut rows: Vec<DataPoint> = Vec::new();
    for c in controllers.clone() {
        let cpage = page_of(c);
        let ctag = (src.tag_of)(c, cpage);
        let mut pins = pot.sym_pins[&c].clone();
        pins.sort_by(|a, b| natural(&a.2).cmp(&natural(&b.2)));
        for (pg, net, pin) in pins {
            let Some(ch) = channel_of(&pin) else { continue };
            let Some(&p) = pot.of_net.get(&(pg, net)) else { continue };
            let mut terminals = Vec::new();
            let mut partners: Vec<PlacementId> = Vec::new();
            for (sym, name) in by_pot.get(&p).into_iter().flatten() {
                if *sym == c {
                    continue;
                }
                let fact = pot.fact(*sym).cloned().unwrap_or_default();
                if fact.is_terminal() {
                    terminals.push(format!("{}:{}", (src.tag_of)(*sym, page_of(*sym)), name));
                } else if fact.is_core() || fact.class.is_reference() || (pot.sym_pins[sym].iter().any(|q| channel_of(&q.2).is_some()) && controllers.contains(sym)) {
                    // skipped: cables, representations and other controllers (neither terminal nor partner)
                } else {
                    // a sensor / actuator: use its main symbol
                    let root = pot.root_of(*sym);
                    if !partners.contains(&root) {
                        partners.push(root);
                    }
                }
            }
            terminals.sort();
            terminals.dedup();
            for d in partners {
                let dpage = page_of(d);
                let (code, function) = function_of(ch, &pot.fact(d).map(|f| f.family.clone()).unwrap_or_default());
                let page = (src.page)(dpage);
                let column = devs.placement(d).and_then(|p| p.location.rsplit('.').next().and_then(|c| c.parse::<i64>().ok())).unwrap_or(0);
                let aggregate = page.columns.iter().find(|f| f.0 == column).or_else(|| page.columns.iter().rfind(|f| f.0 <= column)).map(|f| f.1.clone()).unwrap_or_else(|| page.title.clone());
                rows.push(DataPoint {
                    anl: page.plant.trim().trim_matches('-').to_string(),
                    ort: page.place.trim().trim_matches('-').to_string(),
                    aggregate,
                    code: code.to_string(),
                    function,
                    device: (src.tag_of)(d, dpage),
                    device_name: name_of(d),
                    page: dpage,
                    channel: ch,
                    controller: format!("{ctag}:{pin}"),
                    terminals: terminals.clone(),
                });
            }
        }
    }
    // running numbers per (plant, aggregate, letter)
    let mut count: BTreeMap<(String, String, String), u32> = BTreeMap::new();
    for r in rows.iter_mut() {
        let n = count.entry((r.anl.clone(), r.aggregate.clone(), r.code.clone())).or_default();
        *n += 1;
        r.code = format!("{}{:02}", r.code, n);
    }
    rows.sort_by(|a, b| (a.anl.as_str(), a.aggregate.as_str(), a.code.as_str()).cmp(&(b.anl.as_str(), b.aggregate.as_str(), b.code.as_str())));
    rows
}

/// How far below the top of the frame the column titles of a sheet may stand (pt).
const TITLE_BAND: f64 = 90.0;

/// The titles of the columns of a sheet (free texts in the band under the top of the frame), left to right: (column, title).
/// A text's frame is fitted to its text, as a new text field gets it.
pub fn column_titles(sheet: &Sheet, header: &PageHeader) -> Vec<(i64, String)> {
    let top = header.frame[1] + header.frame[3];
    let mut v: Vec<(f64, i64, String)> = sheet
        .texts
        .iter()
        .filter(|t| matches!(sheet.what(t.id), What::Text(_)))
        .filter_map(|t| {
            let (w, h) = crate::new_text_box(&t.text, t.size);
            if t.at[1] + h < top - TITLE_BAND || t.at[1] > top {
                return None;
            }
            let title = t.text.replace('\n', " ").trim().to_string();
            if title.is_empty() {
                return None;
            }
            let cx = t.at[0] + w / 2.0;
            Some((cx, header.path_at(cx), title))
        })
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().map(|(_, column, title)| (column, title)).collect()
}

/// Sort key: letters, then the number as a number.
fn natural(s: &str) -> (String, u32) {
    let t = s.trim();
    let letters: String = t.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let n = t[letters.len()..].trim().parse().unwrap_or(0);
    (letters, n)
}

/// CSV rows (header first).
pub fn rows_for_csv(points: &[DataPoint]) -> Vec<Vec<String>> {
    let mut rows =
        vec![["Anlage", "Ort", "Aggregat", "Datenpunkt", "Funktion", "Gerät", "Benennung", "Blatt", "Kanal", "Steuergerät:Anschluss", "Klemmen"].iter().map(|s| s.to_string()).collect::<Vec<_>>()];
    for p in points {
        rows.push(vec![
            p.anl.clone(),
            p.ort.clone(),
            p.aggregate.clone(),
            p.code.clone(),
            p.function.to_string(),
            p.device.clone(),
            p.device_name.clone(),
            p.page.to_string(),
            p.channel.code().to_string(),
            p.controller.clone(),
            p.terminals.join(", "),
        ]);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels() {
        assert_eq!(channel_of("DI3"), Some(Channel::Di));
        assert_eq!(channel_of("AI 1"), Some(Channel::Ai));
        assert_eq!(channel_of("UI12"), Some(Channel::Ai));
        assert_eq!(channel_of("do4"), Some(Channel::Do));
        assert_eq!(channel_of("E4"), Some(Channel::Di));
        assert_eq!(channel_of("A1"), Some(Channel::Do));
        assert_eq!(channel_of("A2"), Some(Channel::Do));
        assert_eq!(channel_of("L"), None);
        assert_eq!(channel_of("24V"), None);
        assert_eq!(function_of(Channel::Di, &Family::new("Kon_F")).0, "A");
        assert_eq!(function_of(Channel::Do, &Family::new("Kon_K")).0, "S");
    }
}
