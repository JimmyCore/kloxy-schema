//! Cable list (cores with colour and cross section), connection list and
//! wire numbers ("Leiternummern").
//!
//! * Cable cores are the `…Kab…` symbols; the cable is their master. Cross
//!   section = `txt` of the master (as EWF shows it next to the
//!   cable), type = its article type.
//! * Ends of a core: the nearest device connection above and below it on
//!   the wire (terminals count, other cable cores and interruption points
//!   do not).
//! * Core colour: by potential (L1 braun, L2 schwarz, L3 grau, N blau,
//!   PE grün-gelb, 24 V rot, 0 V blau), else numbered cores (schwarz); a
//!   hand entry per core wins.
//! * Wire numbers are plain text objects in blue, size 7, one per net and
//!   page, so EWF shows them like any other text. They are found
//!   again by colour and size, never mixed up with user texts of other
//!   colours.

use super::nets::{PageGraph, PinRef, Potentials};
use super::sim::source_side;
use super::Session;
use crate::style::Attr;
use std::collections::HashMap;

/// Colour of the wire number texts (`tcolor`).
pub const WIRE_NO_COLOR: &str = "&000050B4";
/// Text size of wire numbers.
pub const WIRE_NO_SIZE: f64 = 7.0;

/// Standard core colours.
pub const CORE_COLORS: [&str; 13] = ["braun", "schwarz", "grau", "blau", "grün-gelb", "rot", "weiss", "orange", "violett", "gelb", "grün", "rosa", "türkis"];

/// Colour by potential name (IEC 60445 / EN 60204-1).
pub fn color_for_potential(name: &str) -> Option<&'static str> {
    let n = name.trim().to_ascii_uppercase().replace(' ', "");
    match n.as_str() {
        "L1" => Some("braun"),
        "L2" => Some("schwarz"),
        "L3" => Some("grau"),
        "N" => Some("blau"),
        "PE" | "PEN" => Some("grün-gelb"),
        "L+" | "+" | "24V" | "+24V" | "24VDC" | "24VAC" | "230V" => Some("rot"),
        "M" | "0V" | "L-" | "-" => Some("blau"),
        _ => None,
    }
}

/// One core of a cable.
#[derive(Clone, Debug, PartialEq)]
pub struct CableCore {
    pub cable: String,
    pub typ: String,
    pub section: String,
    pub core: String,
    pub color: String,
    pub color_auto: bool,
    pub from: String,
    pub to: String,
    pub potential: String,
    pub page: i64,
    pub sym: kxmodel::PlacementId,
}

impl CableCore {
    /// Key for hand entries (colour overrides): "-W5:3".
    pub fn key(&self) -> String {
        format!("{}:{}", self.cable, self.core)
    }
}

/// One connection between two device connections.
#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    pub page: i64,
    pub number: String,
    pub potential: String,
    pub from: String,
    pub to: String,
    /// cable cores on the net, e.g. "-W5:2"
    pub cores: String,
}

/// How wire numbers are assigned.
#[derive(Clone, Debug, PartialEq)]
pub struct Numbering {
    pub prefix: String,
    pub start: i64,
    /// nets named by an interruption point (L1, N, PE …) keep that name
    pub keep_names: bool,
}

impl Default for Numbering {
    fn default() -> Self {
        Numbering { prefix: String::new(), start: 1, keep_names: true }
    }
}

fn natural(s: &str) -> (String, u64, String) {
    let t = s.trim().trim_start_matches(['-', '=', '+']);
    let letters: String = t.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let digits: String = t[letters.len()..].chars().take_while(|c| c.is_ascii_digit()).collect();
    (letters, digits.parse().unwrap_or(0), t.to_string())
}

fn is_core(kind: &str) -> bool {
    kind.contains("Kab")
}

fn is_break(kind: &str) -> bool {
    kind.to_ascii_lowercase().contains("abb")
}

/// Name of a potential from interruption points (L1 …), if any.
fn main_name(pot: &Potentials, id: usize) -> Option<String> {
    pot.names.get(&id).and_then(|n| n.iter().find(|x| source_side(x).is_some() || x.trim().to_ascii_uppercase().starts_with("PE")).or_else(|| n.iter().next()).cloned())
}

impl Session {
    fn pin_label(&self, pot: &Potentials, sym: kxmodel::PlacementId, name: &str, page: i64) -> String {
        let root = super::sim::root_of(pot, sym);
        let mut tag = self.tag_of(root, page);
        if tag.starts_with("Sym ") {
            tag = self.tag_of(sym, page);
        }
        if name.trim().is_empty() {
            tag
        } else {
            format!("{tag}:{}", name.trim())
        }
    }

    /// Device connections of net `k` that are not cores or interruption points.
    fn net_endpoints<'a>(&self, pot: &'a Potentials, g: &'a PageGraph, k: usize) -> Vec<&'a PinRef> {
        g.nets[k]
            .pins
            .iter()
            .filter(|p| {
                let kind = pot.kinds.get(&p.sym).map(|x| x.as_str()).unwrap_or("");
                !is_core(kind) && !is_break(kind)
            })
            .collect()
    }

    /// All cable cores with ends, potential and colour. `overrides`: hand-set colours by "cable:core".
    pub fn cable_cores(&mut self, overrides: &HashMap<String, String>) -> std::io::Result<Vec<CableCore>> {
        let pot = self.potentials()?;
        Ok(self.cable_cores_with(&pot, overrides))
    }

    pub fn cable_cores_with(&self, pot: &Potentials, overrides: &HashMap<String, String>) -> Vec<CableCore> {
        let Some(proj) = self.project() else { return vec![] };
        let mut out: Vec<CableCore> = Vec::new();
        let mut ids: Vec<kxmodel::PlacementId> = pot.sym_pins.keys().copied().filter(|s| pot.kinds.get(s).map(|k| is_core(k)).unwrap_or(false)).collect();
        ids.sort();
        for id in ids {
            let pins = &pot.sym_pins[&id];
            let Some((page, net, name)) = pins.first().cloned() else { continue };
            let master = super::sim::root_of(pot, id);
            let mrec = proj.sym(master.as_i64());
            let section = mrec.and_then(|r| r.get_str("txt")).unwrap_or_default().trim().to_string();
            let typ = mrec.and_then(|r| r.get_str("typ")).unwrap_or_default().trim().to_string();
            let cable = self.tag_of(master, page);
            let Some(g) = pot.graphs.get(&page) else { continue };
            let Some(pin) = g.nets[net].pins.iter().find(|p| p.sym == id).map(|p| p.pt) else { continue };
            let mut above: Option<(f64, String)> = None;
            let mut below: Option<(f64, String)> = None;
            for p in self.net_endpoints(pot, g, net) {
                // branches on a shared rail: the pin straight above / below wins
                let d = (p.pt[1] - pin[1]).abs() + (p.pt[0] - pin[0]).abs() * 8.0;
                let label = self.pin_label(pot, p.sym, &p.name, page);
                let slot = if p.pt[1] > pin[1] + 0.5 {
                    &mut above
                } else if p.pt[1] < pin[1] - 0.5 {
                    &mut below
                } else {
                    continue;
                };
                if slot.as_ref().map(|s| d < s.0).unwrap_or(true) {
                    *slot = Some((d, label));
                }
            }
            let pid = pot.of_net.get(&(page, net)).copied();
            let potential = pid.and_then(|p| main_name(pot, p)).unwrap_or_default();
            let key = format!("{cable}:{}", name.trim());
            let (color, auto) = match overrides.get(&key) {
                Some(c) if !c.trim().is_empty() => (c.trim().to_string(), false),
                _ => match color_for_potential(&potential).or_else(|| color_for_potential(name.trim())) {
                    Some(c) => (c.to_string(), true),
                    None => ("schwarz, nummeriert".to_string(), true),
                },
            };
            out.push(CableCore {
                cable,
                typ,
                section,
                core: name.trim().to_string(),
                color,
                color_auto: auto,
                from: above.map(|a| a.1).unwrap_or_default(),
                to: below.map(|b| b.1).unwrap_or_default(),
                potential,
                page,
                sym: id,
            });
        }
        out.sort_by(|a, b| natural(&a.cable).cmp(&natural(&b.cable)).then(natural(&a.core).cmp(&natural(&b.core))));
        out
    }

    /// Wire number of every potential that has wires (by potential id).
    pub fn wire_numbers_with(&self, pot: &Potentials, num: &Numbering) -> HashMap<usize, String> {
        // order: first sheet, top to bottom, left to right
        let mut order: Vec<(i64, i64, i64, usize)> = Vec::new();
        let mut seen: HashMap<usize, bool> = HashMap::new();
        let mut pages: Vec<i64> = pot.graphs.keys().copied().collect();
        pages.sort();
        for pg in pages {
            let g = &pot.graphs[&pg];
            for (k, net) in g.nets.iter().enumerate() {
                let Some(&id) = pot.of_net.get(&(pg, k)) else { continue };
                if net.wires.is_empty() || seen.contains_key(&id) {
                    continue;
                }
                let total: usize = pot.of_net.iter().filter(|(_, p)| **p == id).map(|((p2, k2), _)| pot.graphs[p2].nets[*k2].pins.len()).sum();
                if total < 2 {
                    continue;
                }
                seen.insert(id, true);
                let segs = g.net_segments(k);
                let top = segs.iter().map(|s| s[1].max(s[3])).fold(f64::MIN, f64::max);
                let left = segs.iter().map(|s| s[0].min(s[2])).fold(f64::MAX, f64::min);
                order.push((pg, -(top * 10.0) as i64, (left * 10.0) as i64, id));
            }
        }
        order.sort();
        let mut out = HashMap::new();
        let mut n = num.start;
        for (_, _, _, id) in order {
            match main_name(pot, id).filter(|_| num.keep_names) {
                Some(name) => {
                    out.insert(id, name);
                }
                None => {
                    out.insert(id, format!("{}{}", num.prefix, n));
                    n += 1;
                }
            }
        }
        out
    }

    /// Connection list: devices wired together, in the order of the wire.
    pub fn connections(&mut self, num: &Numbering) -> std::io::Result<Vec<Connection>> {
        let pot = self.potentials()?;
        Ok(self.connections_with(&pot, num))
    }

    pub fn connections_with(&self, pot: &Potentials, num: &Numbering) -> Vec<Connection> {
        let numbers = self.wire_numbers_with(pot, num);
        let mut out = Vec::new();
        let mut pages: Vec<i64> = pot.graphs.keys().copied().collect();
        pages.sort();
        for pg in pages {
            let g = &pot.graphs[&pg];
            for (k, net) in g.nets.iter().enumerate() {
                if net.wires.is_empty() {
                    continue;
                }
                let mut eps = self.net_endpoints(pot, g, k);
                eps.sort_by(|a, b| b.pt[1].total_cmp(&a.pt[1]).then(a.pt[0].total_cmp(&b.pt[0])));
                eps.dedup_by(|a, b| a.sym == b.sym && a.name == b.name);
                if eps.len() < 2 {
                    continue;
                }
                // tree by nearest neighbour from the top-left connection: n-1 pairs, no mirrored duplicates
                let dist = |a: &PinRef, b: &PinRef| (a.pt[0] - b.pt[0]).abs() + (a.pt[1] - b.pt[1]).abs();
                let mut joined: Vec<&PinRef> = vec![eps[0]];
                let mut pairs: Vec<(&PinRef, &PinRef)> = Vec::new();
                let mut rest: Vec<&PinRef> = eps[1..].to_vec();
                while !rest.is_empty() {
                    let mut best: Option<(f64, usize, usize)> = None;
                    for (ri, r) in rest.iter().enumerate() {
                        for (ji, j) in joined.iter().enumerate() {
                            let d = dist(r, j);
                            if best.map(|b| d < b.0).unwrap_or(true) {
                                best = Some((d, ri, ji));
                            }
                        }
                    }
                    let Some((_, ri, ji)) = best else { break };
                    let r = rest.remove(ri);
                    pairs.push((joined[ji], r));
                    joined.push(r);
                }
                let id = pot.of_net.get(&(pg, k)).copied();
                let number = id.and_then(|i| numbers.get(&i).cloned()).unwrap_or_default();
                let potential = id.and_then(|i| main_name(pot, i)).unwrap_or_default();
                let cores: Vec<String> = net
                    .pins
                    .iter()
                    .filter(|p| pot.kinds.get(&p.sym).map(|x| is_core(x)).unwrap_or(false))
                    .map(|p| format!("{}:{}", self.tag_of(super::sim::root_of(pot, p.sym), pg), p.name.trim()))
                    .collect();
                for (p0, p1) in pairs {
                    let (a, b) = (self.pin_label(pot, p0.sym, &p0.name, pg), self.pin_label(pot, p1.sym, &p1.name, pg));
                    if a == b {
                        continue;
                    }
                    out.push(Connection { page: pg, number: number.clone(), potential: potential.clone(), from: a, to: b, cores: cores.join(", ") });
                }
            }
        }
        out
    }

    /// Removes all wire number texts (blue, size 7). Returns how many.
    pub fn remove_wire_numbers(&mut self) -> std::io::Result<usize> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut n = 0;
        for pg in nums {
            self.ensure_loaded(pg)?;
            let doc = self.doc(pg).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
            let ids: Vec<usize> = doc
                .objects
                .iter()
                .enumerate()
                .filter(|(i, o)| o.raw_kind() == "Text" && o.style.get(Attr::Tcolor) == Some(WIRE_NO_COLOR) && (o.style.tsize() - WIRE_NO_SIZE).abs() < 0.01 && doc.group_of(*i).is_none())
                .map(|(i, _)| i)
                .collect();
            if !ids.is_empty() {
                n += ids.len();
                let old = self.auto_break;
                self.auto_break = false;
                self.delete_objects_slots(pg, &ids);
                self.auto_break = old;
            }
        }
        Ok(n)
    }

    /// (Re)writes the wire numbers as texts next to the wires. Returns the count.
    pub fn place_wire_numbers(&mut self, num: &Numbering) -> std::io::Result<usize> {
        self.remove_wire_numbers()?;
        let pot = self.potentials()?;
        let numbers = self.wire_numbers_with(&pot, num);
        let mut placed = 0;
        let mut pages: Vec<i64> = pot.graphs.keys().copied().collect();
        pages.sort();
        for pg in pages {
            let g = &pot.graphs[&pg];
            let mut todo: Vec<([f64; 2], String)> = Vec::new();
            for k in 0..g.nets.len() {
                let Some(label) = pot.of_net.get(&(pg, k)).and_then(|id| numbers.get(id)) else { continue };
                let best = g.net_segments(k).into_iter().map(|s| (((s[2] - s[0]).powi(2) + (s[3] - s[1]).powi(2)).sqrt(), s)).filter(|(l, _)| *l >= 24.0).max_by(|a, b| a.0.total_cmp(&b.0));
                let Some((_, s)) = best else { continue };
                let (mx, my) = ((s[0] + s[2]) / 2.0, (s[1] + s[3]) / 2.0);
                let at = if (s[0] - s[2]).abs() < 0.01 { [mx + 3.0, my - 3.5] } else { [mx - 6.0, my + 2.0] };
                todo.push((at, label.clone()));
            }
            for (at, label) in todo {
                if let Some(i) = self.add_text(pg, at, &label, WIRE_NO_SIZE) {
                    self.set_obj_style(pg, i, Attr::Tsize, &crate::num::fmt_num(WIRE_NO_SIZE));
                    self.set_obj_style(pg, i, Attr::Tcolor, WIRE_NO_COLOR);
                    placed += 1;
                }
            }
        }
        Ok(placed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_and_order() {
        assert_eq!(color_for_potential("L1"), Some("braun"));
        assert_eq!(color_for_potential("PE"), Some("grün-gelb"));
        assert_eq!(color_for_potential("N"), Some("blau"));
        assert_eq!(color_for_potential("X1"), None);
        assert_eq!(natural("-W10").cmp(&natural("-W9")), std::cmp::Ordering::Greater);
    }
}
