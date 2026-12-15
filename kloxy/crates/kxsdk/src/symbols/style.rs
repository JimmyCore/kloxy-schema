//! Symbol style: swap the old symbols of a schematic for the company's symbols, e.g. the motor as a circle for a device
//! box.
//!
//! The new symbol is placed at the insertion point of the old one and gets its tag, article, pin names and contacts
//! back. If the pins of the new symbol lie **exactly where the placed old one has them**, all wires stay attached.
//!
//! So a swap happens only when number and position of the pins are equal (in the order of the pins, since that is how
//! the swap gives the pin texts back). Otherwise the device is not touched and appears as a finding.

use crate::standard::drawing::StdFix;
use kxewf::doc::Doc;
use kxewf::library::SymbolFile;
use kxewf::session::swap::compatible;
use kxmodel::edit::{Edit, Schematic};
use kxmodel::{Placement, Sheet};
use serde::{Deserialize, Serialize};

/// An assignment old → new (symbol ids like `ETM017` → `FAM101`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StyleMap {
    pub from: String,
    pub to: String,
}

/// Why a device cannot be swapped.
#[derive(Clone, Debug, PartialEq)]
pub enum Skip {
    /// the new symbol is in no library
    Missing,
    /// another symbol group (e.g. device for contact)
    Incompatible { old: String, new: String },
    /// pins differ: number or position
    Pins(String),
    /// part symbol of a group (terminal of a strip, auxiliary contact): hangs on its main symbol through `ref`
    Part,
}

impl Skip {
    pub fn text(&self) -> String {
        match self {
            Skip::Missing => "neues Symbol in keiner Bibliothek".into(),
            Skip::Incompatible { old, new } => format!("andere Symbolgruppe ({old} → {new})"),
            Skip::Pins(t) => format!("Anschlüsse verschieden: {t}"),
            Skip::Part => "Teilsymbol (hängt an einem Hauptsymbol), Einzeltausch würde den Bezug lösen".into(),
        }
    }
}

/// A device in the old style on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub page: i64,
    /// Symb object (to select and as the target of the swap)
    pub obj: kxmodel::ElementId,
    pub at: [f64; 2],
    pub tag: String,
    pub from: String,
    pub to: String,
    /// `None` = tauschbar
    pub skip: Option<Skip>,
}

/// Symbol id of a placed device (from the embedded graphics `Ext n`, `Placement::ext`).
pub fn placed_id(doc: &Doc, ext: Option<i64>) -> Option<String> {
    let n = ext.filter(|n| *n > 0)? as usize;
    doc.exts.get(n - 1)?.get_str("symbol").map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Pins of a placed device relative to the insertion point, in object order.
fn placed_pins(d: &Placement) -> Vec<(String, [f64; 2])> {
    d.pins.iter().map(|p| (p.name.clone(), [p.at[0] - d.at[0], p.at[1] - d.at[1]])).collect()
}

/// Compares the position of the pins (order counts). `None` = equal.
pub fn pin_difference(old: &[(String, [f64; 2])], new: &[(String, [f64; 2])]) -> Option<String> {
    if old.len() != new.len() {
        return Some(format!("{} statt {} Anschlüsse", new.len(), old.len()));
    }
    for (o, n) in old.iter().zip(new) {
        if (o.1[0] - n.1[0]).abs() > 0.01 || (o.1[1] - n.1[1]).abs() > 0.01 {
            let name = if o.0.is_empty() { n.0.clone() } else { o.0.clone() };
            return Some(format!("{name} liegt bei {}/{} statt {}/{}", fmt(n.1[0]), fmt(n.1[1]), fmt(o.1[0]), fmt(o.1[1])));
        }
    }
    None
}

fn fmt(v: f64) -> String {
    kxmodel::num::fmt_num(v)
}

/// Devices of a sheet that are to be swapped by the assignment. `symbols` gives the library symbol a placement shows
/// (the register of the project knows it), `find` the new symbol by its id.
pub fn scan_sheet(sheet: &Sheet, symbols: &dyn Fn(&Placement) -> Option<String>, page: i64, map: &[StyleMap], find: &dyn Fn(&str) -> Option<SymbolFile>) -> Vec<Hit> {
    let mut out = Vec::new();
    if map.is_empty() {
        return out;
    }
    for d in &sheet.devices {
        let Some(id) = symbols(d).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else { continue };
        let Some(m) = map.iter().find(|m| m.from.trim().eq_ignore_ascii_case(&id) && !m.to.trim().is_empty()) else { continue };
        let skip = match find(m.to.trim()) {
            _ if d.master.is_some() => Some(Skip::Part),
            None => Some(Skip::Missing),
            Some(new) => {
                let old_kind = kxewf::session::swap::kind_of(d.role, &d.family);
                if !compatible(&old_kind, &new.kind()) {
                    Some(Skip::Incompatible { old: old_kind, new: new.kind().trim().to_string() })
                } else {
                    pin_difference(&placed_pins(d), &new.pins()).map(Skip::Pins)
                }
            }
        };
        out.push(Hit { page, obj: d.symbol, at: d.at, tag: d.tag(), from: id, to: m.to.trim().to_string(), skip });
    }
    out
}

/// The new symbols of the assignment, loaded once by their id.
pub fn new_symbols(map: &[StyleMap], find: &dyn Fn(&str) -> Option<SymbolFile>) -> std::collections::HashMap<String, SymbolFile> {
    map.iter().filter_map(|m| find(m.to.trim()).map(|s| (m.to.trim().to_string(), s))).collect()
}

/// The library symbol each placement shows, read from the register of the project.
pub fn shown_in(devices: &kxmodel::Devices) -> impl Fn(&Placement) -> Option<String> + '_ {
    move |p| p.placement.and_then(|id| devices.placement(id)).map(|i| i.symbol.clone())
}

/// Swaps the devices of the assignments `fixes` (`StdFix::SymbolStyle`) on any store, each in the place of the old one
/// with tag, article, pin names and wires kept. Gives the number of swapped devices and why the others stay.
pub fn apply_swaps<S: Schematic + ?Sized>(s: &mut S, fixes: &[StdFix], symbols: &dyn Fn(&Placement) -> Option<String>, find: &dyn Fn(&str) -> Option<SymbolFile>) -> (usize, Vec<String>) {
    let (mut done, mut left) = (0, Vec::new());
    for f in fixes {
        let StdFix::SymbolStyle { page, map } = f else { continue };
        let Some(model) = s.open_sheet(*page).and_then(|id| s.sheet(id)) else { continue };
        for hit in scan_sheet(&model, symbols, *page, map, find) {
            let who = if hit.tag.is_empty() { hit.from.clone() } else { hit.tag.clone() };
            if let Some(skip) = &hit.skip {
                left.push(format!("{who}: {}", skip.text()));
                continue;
            }
            let Some(new) = find(&hit.to) else { continue };
            match crate::ops::apply(s, *page, |sheet| Edit::Swap { sheet, device: hit.obj, symbol: crate::ops::symbol(&new) }) {
                Ok(_) => done += 1,
                Err(e) => left.push(format!("{who}: {e}")),
            }
        }
    }
    (done, left)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pin_difference_texts() {
        let a = vec![("U1".to_string(), [-20.0, 0.0]), ("V1".to_string(), [0.0, 0.0])];
        assert_eq!(pin_difference(&a, &a), None);
        assert_eq!(pin_difference(&a, &a[..1]).unwrap(), "1 statt 2 Anschlüsse");
        let b = vec![("U1".to_string(), [-20.0, 0.0]), ("V1".to_string(), [0.0, 5.0])];
        assert_eq!(pin_difference(&a, &b).unwrap(), "V1 liegt bei 0/5 statt 0/0");
    }
}
