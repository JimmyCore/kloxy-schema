//! Reading the layout from the sheets of a project.

use super::aufbau::{r10, Aufbau};
use super::band::Band;
use kxewf::doc::Doc;
use kxewf::model;
use kxmodel::edit::Schematic;
use kxmodel::{PageHeader, Sheet};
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
pub(super) fn sample(m: &Sheet, h: &PageHeader) -> Vec<(Band, f64)> {
    let mut out = Vec::new();
    let base = h.frame[1];
    for d in &m.devices {
        let Some(band) = Band::of(d.class, d.role) else { continue };
        let p = d.at;
        // only what lies in the drawing frame (legends and things set aside next to it do not count)
        if p[1] < base - 0.5 || p[1] > base + h.frame[3] + 0.5 {
            continue;
        }
        out.push((band, p[1] - base));
    }
    let wide = h.frame[2] * 0.4;
    let top = crate::wiring::kits::rails_of(m).into_iter().filter(|r| r.x1 - r.x0 >= wide && matches!(r.name.as_str(), "L1" | "L2" | "L3" | "L" | "N" | "PE")).map(|r| r.y).fold(f64::MIN, f64::max);
    if top > f64::MIN {
        out.push((Band::Rails, top - base));
    }
    out
}

/// Reads the layout from sheets: per band each sheet votes with its most frequent height, the height with the most
/// sheets wins (from two sheets). Only sheets with the frame height `frame_height` (`None`: that of the first circuit
/// sheet) and at most `max_sheets` circuit sheets in the given order. What cannot be read stays default.
pub fn learn_docs(docs: &[&Doc], frame_height: Option<f64>, max_sheets: usize) -> Aufbau {
    let models: Vec<Sheet> = docs.iter().map(|d| model::sheet(d)).collect();
    learn_sheets(&models.iter().collect::<Vec<_>>(), frame_height, max_sheets)
}

/// [`learn_docs`] over the models of the sheets.
pub fn learn_sheets(models: &[&Sheet], frame_height: Option<f64>, max_sheets: usize) -> Aufbau {
    let mut fh = frame_height.filter(|h| *h > 200.0);
    let mut votes: BTreeMap<Band, Vec<f64>> = BTreeMap::new();
    let mut sheets = 0;
    for m in models {
        if sheets >= max_sheets {
            break;
        }
        let h = &m.header;
        if h.frame[3] <= 200.0 || fh.is_some_and(|f| (f - h.frame[3]).abs() > 1.0) {
            continue;
        }
        let found = sample(m, h);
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
pub fn learn<S: Schematic + ?Sized>(s: &mut S, near: i64) -> Aufbau {
    let fh = s.open_sheet(near).and_then(|id| s.sheet(id)).map(|m| m.header.frame[3]).filter(|h| *h > 200.0);
    let mut nums: Vec<i64> = s.sheets().into_iter().map(|p| p.number).collect();
    nums.sort_by_key(|n| ((*n - near).abs(), *n > near));
    let mut have: Vec<std::sync::Arc<Sheet>> = Vec::new();
    let mut circuits = 0;
    for n in nums.into_iter().take(90) {
        let Some(m) = s.open_sheet(n).and_then(|id| s.sheet(id)) else { continue };
        let circuit = sample(&m, &m.header).iter().any(|x| matches!(x.0, Band::Terminals | Band::Protect | Band::Field));
        have.push(m);
        if circuit {
            circuits += 1;
            if circuits >= 24 {
                break;
            }
        }
    }
    learn_sheets(&have.iter().map(|m| &**m).collect::<Vec<_>>(), fh, 24)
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
