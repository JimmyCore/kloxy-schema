//! Everything the EWF import has to estimate because EWF does not store it, in one place.
//!
//! EWF stores geometry, line style, symbol kind codes and device records, but no wire type, no sheet kind, no terminal
//! line and no potential. The model gets these attributes from here, each marked [`Origin::Estimated`]; an own format
//! stores them and needs none of this.

use crate::doc::{Doc, Obj};
use kxmodel::{CableAttrs, ChannelAttrs, IoClass, Known, Origin, Sheet, SheetBands, SheetKind, Signal, TerminalKind};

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
    s.estimated_terminal_line()
}

/// Bands below the terminal line as drawn ([`Sheet::estimated_bands`]).
pub fn bands(s: &Sheet) -> Option<Known<SheetBands>> {
    s.estimated_bands()
}

/// Kind of a terminal from its library name and its number: "Trenn…" and "Sicherung…" in the name make a disconnect or
/// fuse terminal, the number `PE` or `N` a protective earth or neutral terminal, everything else a feed-through terminal.
pub fn terminal_kind(name: &str, number: &str) -> Known<TerminalKind> {
    let name = name.to_lowercase();
    let kind = if name.contains("trenn") {
        TerminalKind::Disconnect
    } else if name.contains("sicherung") {
        TerminalKind::Fuse
    } else {
        match number.trim().to_uppercase().as_str() {
            "PE" => TerminalKind::PE,
            "N" => TerminalKind::N,
            _ => TerminalKind::Through,
        }
    };
    Known::estimated(kind)
}

/// Attributes of a cable from its stored article and the text at the cable: both are kept as stored; cores,
/// cross-section and shield are read from them (article first) and marked estimated. A bare number as text is the
/// cross-section (EWF shows it next to the cable).
pub fn cable_attrs(article: &str, text: &str) -> CableAttrs {
    let stored = |s: &str| Some(s.trim()).filter(|s| !s.is_empty()).map(|s| Known::stored(s.to_string()));
    let (article, text) = (stored(article), stored(text));
    let sources: Vec<&str> = [&article, &text].into_iter().flatten().map(|k| k.value.as_str()).collect();
    let sizes: Vec<(Option<u32>, Option<f64>)> = sources.iter().filter_map(|s| core_size(s)).collect();
    let cores = sizes.iter().find_map(|z| z.0).map(Known::estimated);
    let bare = text.as_ref().and_then(|t| t.value.replace(',', ".").parse::<f64>().ok()).filter(|v| *v > 0.0);
    let cross_section_mm2 = sizes.iter().find_map(|z| z.1).or(bare).map(Known::estimated);
    let shielded = (!sources.is_empty()).then(|| Known::estimated(sources.iter().any(|s| is_shielded(s))));
    CableAttrs { article, text, cores, cross_section_mm2, shielded }
}

/// Attributes of a PLC channel from its stored address and the library name of its symbol. The address is kept as
/// stored; the class is read from its last part (`AS1.Slot11.DI00` → DI, also a bare `DI3`) and the signal from the name
/// (`SPS DP (Pot.frei) NO` → potential-free contact), both estimated. EWF stores no signal.
pub fn channel_attrs(address: &str, name: &str) -> ChannelAttrs {
    let a = address.trim();
    let class = a.rsplit('.').next().and_then(IoClass::of_channel_name).map(Known::estimated);
    let address = (!a.is_empty()).then(|| Known::stored(a.to_string()));
    let signal = Signal::parse_loose(name).map(Known::estimated);
    ChannelAttrs { address, class, signal }
}

/// Cores and cross-section written in a cable designation: `5x2,5` and `3G1.5` (cores × mm²), `2x2x0,8` (pairs ×
/// cores × wire diameter in mm, telecom style), or only `2,5 mm²`.
pub fn core_size(s: &str) -> Option<(Option<u32>, Option<f64>)> {
    let s: String = s.to_lowercase().replace(',', ".").replace('×', "x");
    let c: Vec<char> = s.chars().collect();
    let number = |i: usize| -> Option<(f64, usize)> {
        let j = (i..c.len()).find(|j| !(c[*j].is_ascii_digit() || c[*j] == '.')).unwrap_or(c.len());
        let t: String = c[i..j].iter().collect();
        t.trim_end_matches('.').parse::<f64>().ok().map(|v| (v, j))
    };
    let skip_spaces = |mut i: usize| {
        while i < c.len() && c[i] == ' ' {
            i += 1;
        }
        i
    };
    let mut i = 0;
    let mut alone: Option<f64> = None;
    while i < c.len() {
        let starts = c[i].is_ascii_digit() && (i == 0 || !(c[i - 1].is_ascii_alphanumeric() || c[i - 1] == '.'));
        if !starts {
            i += 1;
            continue;
        }
        let Some((a, j)) = number(i) else {
            i += 1;
            continue;
        };
        let k = skip_spaces(j);
        if k < c.len() && (c[k] == 'x' || c[k] == 'g') && a.fract() == 0.0 && a >= 1.0 {
            let m = skip_spaces(k + 1);
            if let Some((b, n)) = (m < c.len() && c[m].is_ascii_digit()).then(|| number(m)).flatten() {
                let p = skip_spaces(n);
                if p < c.len() && c[p] == 'x' {
                    let q = skip_spaces(p + 1);
                    if let Some((d, _)) = (q < c.len() && c[q].is_ascii_digit()).then(|| number(q)).flatten() {
                        let mm2 = (std::f64::consts::PI * d * d / 4.0 * 100.0).round() / 100.0;
                        return Some((Some((a * b) as u32), Some(mm2)));
                    }
                }
                return Some((Some(a as u32), Some(b)));
            }
        }
        if alone.is_none() && s[s.char_indices().nth(k).map(|x| x.0).unwrap_or(s.len())..].starts_with("mm") {
            alone = Some(a);
        }
        i = j.max(i + 1);
    }
    alone.map(|v| (None, Some(v)))
}

/// Does a cable designation name a shield? `(ST)` (J-Y(ST)Y), `CY` (LiYCY, NYCY, ÖLFLEX … CY), `C11Y`, `CWY` or the
/// words for it.
fn is_shielded(s: &str) -> bool {
    let up = s.to_uppercase();
    ["(ST)", "CY", "C11Y", "CWY", "GESCHIRMT", "SCHIRM", "SHIELD"].iter().any(|m| up.contains(m))
}

/// Sheet kind from the page title: a title with "Prinzip" names a principle diagram.
pub fn sheet_kind_of_title(title: &str) -> Option<Known<SheetKind>> {
    title.to_lowercase().contains("prinzip").then(|| Known::estimated(SheetKind::Principle))
}

/// Potentials of the nets from the names of interruption points on the sheet (`L1`, `N`, `PE`, `+24V`): the name is
/// stored, kind and voltage are estimated from it. A net with several names takes the first in sort order.
pub fn net_potentials(s: &mut Sheet) {
    let found = s.break_potentials();
    for (net, p) in s.nets.iter_mut().zip(found) {
        net.potential = p;
    }
}

/// Fills the attributes EWF does not store into a sheet read from EWF.
pub fn apply(s: &mut Sheet, doc: &Doc) {
    s.kind = sheet_kind(s, doc);
    s.terminal_line = terminal_line(s);
    s.bands = bands(s);
    s.wire_origin = Origin::Estimated;
    net_potentials(s);
}
