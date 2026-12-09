//! Everything the EWF import has to estimate because EWF does not store it, in one place.
//!
//! EWF stores geometry, line style, symbol kind codes and device records, but no wire type, no sheet kind, no terminal
//! line and no potential. The model gets these attributes from here, each marked [`Origin::Estimated`]; an own format
//! stores them and needs none of this.

use crate::doc::{Doc, Obj};
use kxmodel::{Class, Known, Origin, Potential, Sheet, SheetKind};

/// Wires are lines of at least 1 pt (solid, dashed or dash-dotted like PE); short-dashed lines (`5_3`, mechanical
/// links) and thin drawing lines are not. Checked on the sample: every line that touches a connection is ≥ 1 pt and not
/// `5_3`.
pub fn is_wire(o: &Obj) -> bool {
    o.raw_kind() == "Line" && o.style.lsize() >= 0.99 && o.style.lkind().trim() != "5_3"
}

/// Does the content show a principle schematic? At least two symbols without kind and more of them than devices (a
/// single symbol without kind, a logo or a stamp, does not make one).
pub fn looks_principle(doc: &Doc) -> bool {
    let (mut princ, mut dev) = (0, 0);
    for o in doc.objects.iter().filter(|o| o.raw_kind() == "Symb") {
        if o.raw_get("kind").map(|k| k.trim().is_empty()).unwrap_or(true) {
            princ += 1;
        } else {
            dev += 1;
        }
    }
    princ >= 2 && princ > dev
}

/// Sheet kind from the content: a list or work field makes a list sheet (stored objects, so by rule); else symbols
/// without kind make a principle diagram (estimated); else a wiring diagram (estimated). The person's choice and the
/// page title are applied by the session on top.
pub fn sheet_kind(s: &Sheet, doc: &Doc) -> Known<SheetKind> {
    if !s.tables.is_empty() {
        Known::rule(SheetKind::List)
    } else if looks_principle(doc) {
        Known::estimated(SheetKind::Principle)
    } else {
        Known::estimated(SheetKind::Electrical)
    }
}

/// Terminal line: the row with the most terminals (at least two), the lowest one on a tie.
pub fn terminal_line(s: &Sheet) -> Option<Known<f64>> {
    let rows = s.terminal_rows();
    rows.iter().filter(|r| r.1.len() >= 2).max_by(|a, b| a.1.len().cmp(&b.1.len()).then(b.0.total_cmp(&a.0))).map(|r| Known::estimated(r.0))
}

/// Potentials of the nets from the names of interruption points on the sheet (`L1`, `N`, `PE`, `+24V`): the name is
/// stored, kind and voltage are estimated from it. A net with several names takes the first in sort order.
pub fn net_potentials(s: &mut Sheet) {
    let mut names: Vec<Vec<String>> = vec![Vec::new(); s.nets.len()];
    for d in s.devices.iter().filter(|d| d.class == Class::Break) {
        for p in d.pins.iter().filter(|p| !p.name.trim().is_empty()) {
            if let Some(n) = s.net_of(p.id).and_then(|n| names.get_mut(n)) {
                n.push(p.name.trim().to_string());
            }
        }
    }
    for (net, mut ns) in s.nets.iter_mut().zip(names) {
        ns.sort();
        net.potential = ns.first().and_then(|n| Potential::from_stored_name(n));
    }
}

/// Fills the attributes EWF does not store into a sheet read from EWF.
pub fn apply(s: &mut Sheet, doc: &Doc) {
    s.kind = sheet_kind(s, doc);
    s.terminal_line = terminal_line(s);
    s.wire_origin = Origin::Estimated;
    net_potentials(s);
}
