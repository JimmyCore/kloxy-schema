//! Reading the layout from the sheets of a project.

use super::aufbau::{r10, Aufbau};
use super::band::Band;
use kxewf::doc::{Doc, PageHeader};
use kxewf::model;
use kxewf::session::Session;
use std::collections::BTreeMap;

/// Most frequent value (to 0.5 pt) and how often it occurs; the larger one on a tie.
pub(super) fn mode(vals: impl Iterator<Item = f64>) -> Option<(f64, usize)> {
    let mut m: BTreeMap<i64, usize> = BTreeMap::new();
    for v in vals {
        *m.entry((v * 2.0).round() as i64).or_default() += 1;
    }
    m.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0))).map(|(k, n)| (k as f64 / 2.0, n))
}

/// What lies in which band on a sheet: (band, height above the lower frame edge). The rails count once (the topmost,
/// only rails over at least 40 % of the frame width).
pub(super) fn sample(doc: &Doc, h: &PageHeader) -> Vec<(Band, f64)> {
    let mut out = Vec::new();
    let base = h.frame[1];
    for d in &model::sheet(doc).devices {
        let Some(band) = Band::of(d.class, d.role) else { continue };
        let p = d.at;
        // only what lies in the drawing frame (legends and things set aside next to it do not count)
        if p[1] < base - 0.5 || p[1] > base + h.frame[3] + 0.5 {
            continue;
        }
        out.push((band, p[1] - base));
    }
    let wide = h.frame[2] * 0.4;
    let top = crate::wiring::kits::rails_of(&model::sheet(doc))
        .into_iter()
        .filter(|r| r.x1 - r.x0 >= wide && matches!(r.name.as_str(), "L1" | "L2" | "L3" | "L" | "N" | "PE"))
        .map(|r| r.y)
        .fold(f64::MIN, f64::max);
    if top > f64::MIN {
        out.push((Band::Rails, top - base));
    }
    out
}

/// Reads the layout from sheets: per band each sheet votes with its most frequent height, the height with the most
/// sheets wins (from two sheets). Only sheets with the frame height `frame_height` (`None`: that of the first circuit
/// sheet) and at most `max_sheets` circuit sheets in the given order. What cannot be read stays default.
pub fn learn_docs(docs: &[&Doc], frame_height: Option<f64>, max_sheets: usize) -> Aufbau {
    let mut fh = frame_height.filter(|h| *h > 200.0);
    let mut votes: BTreeMap<Band, Vec<f64>> = BTreeMap::new();
    let mut sheets = 0;
    for doc in docs {
        if sheets >= max_sheets {
            break;
        }
        let h = doc.header();
        if h.frame[3] <= 200.0 || fh.is_some_and(|f| (f - h.frame[3]).abs() > 1.0) {
            continue;
        }
        let found = sample(doc, &h);
        // a circuit sheet has terminals, protection or field devices
        if !found.iter().any(|s| matches!(s.0, Band::Terminals | Band::Protect | Band::Field)) {
            continue;
        }
        fh.get_or_insert(h.frame[3]);
        sheets += 1;
        for b in Band::ALL {
            if let Some((v, _)) = mode(found.iter().filter(|s| s.0 == b).map(|s| s.1)) {
                votes.entry(b).or_default().push(v);
            }
        }
    }
    let mut out = Aufbau::default_for(fh.unwrap_or(1108.0));
    out.sheets = sheets;
    for b in Band::ALL {
        let Some((v, n)) = votes.get(&b).and_then(|v| mode(v.iter().copied())) else { continue };
        if n >= 2 || sheets == 1 {
            out.set(b, v);
            out.learned.push(b.key().to_string());
        }
    }
    // put defaults that do not fit between their read neighbours into the middle
    let between = |v: f64, lo: f64, hi: f64| v > lo && v < hi;
    if !out.is_learned(Band::Cable) && !between(out.cable, out.field, out.terminals) {
        out.cable = if out.is_learned(Band::Field) && out.field < out.terminals { r10((out.terminals + out.field) / 2.0) } else { out.terminals - crate::wiring::feeder::CABLE_DY };
    }
    if !out.is_learned(Band::Field) && out.field >= out.cable {
        out.field = out.cable - (crate::wiring::feeder::DEVICE_DY - crate::wiring::feeder::CABLE_DY);
    }
    if !out.is_learned(Band::Switch) && !between(out.switch, out.terminals, out.protect) {
        out.switch = r10(out.terminals + (out.protect - out.terminals) / 3.0);
    }
    if !out.is_learned(Band::Plc) && !between(out.plc, out.switch, out.protect) {
        out.plc = r10((out.switch + out.protect) / 2.0);
    }
    out
}

/// Reads the layout from the project: the circuit sheets around sheet `near` (nearest first, at most 24, with the same
/// form as `near`). Loads at most 90 sheets for it.
pub fn learn(s: &mut Session, near: i64) -> Aufbau {
    let fh = s.ensure_loaded(near).ok().and_then(|_| s.doc(near)).map(|d| d.header().frame[3]).filter(|h| *h > 200.0);
    let mut nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    nums.sort_by_key(|n| ((*n - near).abs(), *n > near));
    let mut have = Vec::new();
    let mut circuits = 0;
    for n in nums.into_iter().take(90) {
        if s.ensure_loaded(n).is_err() {
            continue;
        }
        let Some(doc) = s.doc(n) else { continue };
        have.push(n);
        let h = doc.header();
        if sample(doc, &h).iter().any(|x| matches!(x.0, Band::Terminals | Band::Protect | Band::Field)) {
            circuits += 1;
            if circuits >= 24 {
                break;
            }
        }
    }
    let docs: Vec<&Doc> = have.iter().filter_map(|n| s.doc(*n)).collect();
    learn_docs(&docs, fh, 24)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_takes_the_most_frequent_height() {
        assert_eq!(mode([390.0, 390.0, 910.0, 390.2].into_iter()), Some((390.0, 3)));
        assert_eq!(mode(std::iter::empty()), None);
    }
}
