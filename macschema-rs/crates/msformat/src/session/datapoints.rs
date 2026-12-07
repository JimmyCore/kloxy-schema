//! Data point list ("Datenpunktliste", building automation): every field
//! device wired to a channel of a controller (DDC / PLC) is one data point.
//!
//! * Controller: a device whose symbol name or tag matches the given
//!   patterns (default: DDC, SPS, PLC, Regler, Automat …).
//! * Channel type from the controller pin name: DI, DO, AI, AO (also
//!   UI/UO, E/A with a digit: E1 = DI, A1 = DO). Other pins are skipped.
//! * Partner: devices on the same potential (through terminals and cable
//!   cores); the terminals passed are listed.
//! * Function (AKS, VDI 3814 letters): DI of a protective contact or
//!   sensor = A alarm, of a contactor/relay = R feedback, else B status;
//!   DO = S switch command; AI = X measurement; AO = Y control value.
//! * Aggregate: the column title of the partner's column on its sheet
//!   (e.g. "PU001 Pumpe"), else the sheet title.
//!
//! Numbers run per aggregate: `A01`, `A02`, `R01` …

use super::nets::Potentials;
use super::Session;
use std::collections::{BTreeMap, HashMap};

/// Channel types.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Channel {
    Di,
    Do,
    Ai,
    Ao,
}

impl Channel {
    pub fn code(self) -> &'static str {
        match self {
            Channel::Di => "DI",
            Channel::Do => "DO",
            Channel::Ai => "AI",
            Channel::Ao => "AO",
        }
    }
}

/// Channel type of a controller pin name ("DI3", "AI 1", "UI2", "E4", "A1" …).
pub fn channel_of(pin: &str) -> Option<Channel> {
    let p: String = pin.trim().to_ascii_uppercase().split_whitespace().collect();
    let digits = p.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    if digits.is_empty() || !digits.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        return None;
    }
    let letters = &p[..p.len() - digits.len()];
    match letters {
        "DI" | "DE" | "BI" => Some(Channel::Di),
        "DO" | "DA" | "BO" | "RO" => Some(Channel::Do),
        "AI" | "UI" | "AE" => Some(Channel::Ai),
        "AO" | "UO" | "AA" => Some(Channel::Ao),
        "E" | "I" => Some(Channel::Di),
        "A" | "Q" => Some(Channel::Do),
        _ => None,
    }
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

fn function_of(ch: Channel, partner_kind: &str) -> (&'static str, &'static str) {
    let letter = partner_kind.rsplit('_').next().unwrap_or("");
    let group = partner_kind.get(1..4).unwrap_or("");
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

impl Session {
    /// Builds the data point list. `patterns`: names or tags of controllers.
    pub fn data_points(&mut self, patterns: &[String]) -> std::io::Result<Vec<DataPoint>> {
        let pot = self.potentials()?;
        Ok(self.data_points_with(&pot, patterns))
    }

    pub fn data_points_with(&self, pot: &Potentials, patterns: &[String]) -> Vec<DataPoint> {
        // sym -> page (from the Sym record) and tag text
        let page_of = |sym: i64| -> i64 {
            self.project()
                .and_then(|p| {
                    let r = p.sym(sym)?;
                    Some(p.page_by_index(r.get_str("pge")?.trim().parse().ok()?)?.num)
                })
                .unwrap_or(0)
        };
        // connections by potential
        let mut by_pot: HashMap<usize, Vec<(i64, String)>> = HashMap::new();
        for (sym, pins) in &pot.sym_pins {
            for (pg, net, name) in pins {
                if let Some(p) = pot.of_net.get(&(*pg, *net)) {
                    by_pot.entry(*p).or_default().push((*sym, name.clone()));
                }
            }
        }
        let mut controllers: Vec<i64> = pot
            .sym_pins
            .keys()
            .copied()
            .filter(|s| {
                // erst die Kanäle (billig), Name und Kennzeichen nur für die wenigen mit Kanal-Anschlüssen
                if !pot.sym_pins[s].iter().any(|p| channel_of(&p.2).is_some()) {
                    return false;
                }
                let name = pot.sym_names.get(s).map(|n| n.as_str()).unwrap_or("");
                is_controller(name, &self.tag_of_sym(*s, page_of(*s)), patterns)
            })
            .collect();
        controllers.sort();
        let mut rows: Vec<DataPoint> = Vec::new();
        for c in controllers.clone() {
            let cpage = page_of(c);
            let ctag = self.tag_of_sym(c, cpage);
            let mut pins = pot.sym_pins[&c].clone();
            pins.sort_by(|a, b| natural(&a.2).cmp(&natural(&b.2)));
            for (pg, net, pin) in pins {
                let Some(ch) = channel_of(&pin) else { continue };
                let Some(&p) = pot.of_net.get(&(pg, net)) else { continue };
                let mut terminals = Vec::new();
                let mut partners: Vec<i64> = Vec::new();
                for (sym, name) in by_pot.get(&p).into_iter().flatten() {
                    if *sym == c {
                        continue;
                    }
                    let kind = pot.kinds.get(sym).map(|k| k.as_str()).unwrap_or("");
                    if kind.contains("Kle") {
                        terminals.push(format!("{}:{}", self.tag_of_sym(*sym, page_of(*sym)), name));
                    } else if kind.contains("Kab") || kind.to_ascii_lowercase().contains("abb") || (pot.sym_pins[sym].iter().any(|q| channel_of(&q.2).is_some()) && controllers.contains(sym)) {
                        // übersprungen: Kabel, Abbildungen und weitere Steuerungen (weder Klemme noch Partner)
                    } else {
                        // a sensor / actuator: use its main symbol
                        let root = super::sim::root_of(pot, *sym);
                        if !partners.contains(&root) {
                            partners.push(root);
                        }
                    }
                }
                terminals.sort();
                terminals.dedup();
                for d in partners {
                    let dpage = page_of(d);
                    let kind = pot.kinds.get(&d).map(|k| k.as_str()).unwrap_or("");
                    let (code, function) = function_of(ch, kind);
                    let ps = self.page_settings(dpage).unwrap_or_default();
                    let column = self.project().and_then(|pr| pr.sym(d)).and_then(|r| r.get_str("lage")).and_then(|l| l.trim().rsplit('.').next().and_then(|c| c.parse::<i64>().ok())).unwrap_or(0);
                    let fns = self.page_functions(dpage);
                    let aggregate = fns
                        .iter()
                        .find(|f| f.column == column)
                        .or_else(|| fns.iter().rfind(|f| f.column <= column))
                        .map(|f| f.title.clone())
                        .unwrap_or_else(|| self.page_list().into_iter().find(|p| p.0 == dpage).map(|p| p.1).unwrap_or_default());
                    rows.push(DataPoint {
                        anl: ps.anl.trim().trim_matches('-').to_string(),
                        ort: ps.ort.trim().trim_matches('-').to_string(),
                        aggregate,
                        code: code.to_string(),
                        function,
                        device: self.tag_of_sym(d, dpage),
                        device_name: pot.sym_names.get(&d).cloned().unwrap_or_default(),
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
        assert_eq!(function_of(Channel::Di, "MKon_F").0, "A");
        assert_eq!(function_of(Channel::Do, "MKon_K").0, "S");
    }
}
