//! Field feeder: terminals, cable and field device stacked in one path, in fixed bands.
//!
//! Layout ("terminals with the field devices below", as in the sample schematic):
//!
//! ```text
//!   cabinet on top (contactor, relay, PLC channel)
//!   ── terminal line y = K ───────────  terminals, one per core, 20 pt apart, squares touch
//!   ── cable         y = K − 40 ──────  cable with cores at the same x as the terminals
//!   ── field device  y = K − 60 ──────  device pins (top row), box below
//! ```
//!
//! In the sample schematic (sheet 11) the terminals lie at 454, the cable at 414 and the motor at 394: the same
//! distances. The terminal line is free per sheet, the distances below it are the standard
//! ([`Bands`], adjustable in the company standard).

use crate::geom::P;
use kxewf::doc::Doc;
use kxewf::library::SymbolFile;
use kxewf::session::Session;
use kxmodel::Role;
use serde::{Deserialize, Serialize};

/// Distance terminal line → cable.
pub const CABLE_DY: f64 = 40.0;
/// Distance terminal line → pins of the field device.
pub const DEVICE_DY: f64 = 60.0;
/// Wire stub above the terminals (so one can connect from above).
pub const STUB: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bands {
    pub cable: f64,
    pub device: f64,
}

impl Default for Bands {
    fn default() -> Self {
        Bands { cable: CABLE_DY, device: DEVICE_DY }
    }
}

/// What a field feeder draws (without library symbols).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// terminal line
    pub k: f64,
    /// x of the cores, ascending
    pub xs: Vec<f64>,
    /// terminals, left to right
    pub terms: Vec<P>,
    /// cable cores: the first carries the cable, the others are part symbols
    pub cores: Vec<P>,
    /// insertion point of the field device
    pub device: P,
    /// vertical wires from above the terminals down to the device pins
    pub wires: Vec<(P, P)>,
}

/// Plan for a field device with pins `pins` (relative to the insertion point), first pin
/// at x = `at_x`, terminal line at `k`. Only devices with all pins in one row on top.
pub fn plan(pins: &[(String, P)], at_x: f64, k: f64, b: &Bands) -> Result<Plan, String> {
    if pins.len() < 2 {
        return Err("Das Gerät hat weniger als zwei Anschlüsse.".into());
    }
    let y0 = pins[0].1[1];
    if pins.iter().any(|p| (p.1[1] - y0).abs() > 0.01) {
        return Err("Die Anschlüsse des Geräts liegen nicht in einer Reihe (z.B. Anschlüsse oben und unten).".into());
    }
    let mut xs: Vec<f64> = pins.iter().map(|p| at_x + p.1[0]).collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    let device = [at_x, k - b.device - y0];
    let ytop = k + STUB;
    Ok(Plan { k, terms: xs.iter().map(|x| [*x, k]).collect(), cores: xs.iter().map(|x| [*x, k - b.cable]).collect(), wires: xs.iter().map(|x| ([*x, ytop], [*x, k - b.device])).collect(), device, xs })
}

// ------------------------------------------------------------------------------ Symbols and placing

/// Own company libraries («Firma …», e.g. Firma Elektro): their terminals, cables and devices of the same name win.
fn is_company(p: &std::path::Path) -> bool {
    crate::symbols::libs::key_of(p).starts_with("firma")
}

/// Field devices of the libraries: device (kind `MGer_M/B/Y`), at least two pins, all in one row.
/// Sorted by name; a name in several libraries takes the one of the company library.
pub fn field_devices(index: &[crate::tools::SymInfo]) -> Vec<&crate::tools::SymInfo> {
    let ok = |s: &&crate::tools::SymInfo| {
        let k = s.kind.trim();
        // M motors, B sensors and switches, Y valves and actuators; of R only the resistance thermometers (PT100, NTC), no resistors
        let rtd = k.starts_with("MGer_R") && s.name.to_lowercase().contains("fühler");
        s.device && (k.starts_with("MGer_M") || k.starts_with("MGer_B") || k.starts_with("MGer_Y") || rtd) && s.pins.len() >= 2 && s.pins.iter().all(|p| (p.1[1] - s.pins[0].1[1]).abs() < 0.01)
    };
    let mut v: Vec<&crate::tools::SymInfo> = index.iter().filter(ok).collect();
    // by name, own first on the same name (dedup keeps the first)
    v.sort_by(|a, b| a.name.cmp(&b.name).then(is_company(&b.path).cmp(&is_company(&a.path))));
    v.dedup_by(|a, b| a.name == b.name);
    v
}

/// The roles a word for a field device can mean, as the kind letter (`MGer_Y`: valves and actuators,
/// `MGer_M`: motors, `MGer_R`/`MGer_B`: sensors, `MGer_B`: switches and monitors). Valve before motor, because
/// "Stellantrieb" means a valve.
const ROLE_WORDS: [(&[&str], &[char]); 4] = [
    (&["ventil", "klappe", "antrieb", "stellglied", "schieber", "magnet"], &['Y']),
    (&["pumpe", "motor", "ventilator", "lüfter", "luefter", "gebläse", "geblaese", "verdichter"], &['M']),
    (&["fühler", "fuehler", "sensor", "temperatur", "feuchte", "pt100", "ni1000", "ntc"], &['R', 'B']),
    (&["thermostat", "pressostat", "wächter", "waechter", "schalter", "melder", "schwimmer"], &['B']),
];

/// Field device for a wish whose name does not match: by the role the word means ("Stellventil" → the valve of
/// the library, "Umwälzpumpe" → a motor). Among the devices of the role the one with the most shared words, else
/// the first. `devs`: name and kind (`MGer_Y` …).
pub fn by_role<'a>(devs: &[(&'a str, &str)], want: &str) -> Option<&'a str> {
    let w = want.to_lowercase();
    let letters = ROLE_WORDS.iter().find(|(words, _)| words.iter().any(|x| w.contains(x))).map(|(_, l)| *l)?;
    let letter = |kind: &str| kind.trim().strip_prefix("MGer_").and_then(|r| r.chars().next());
    let words: Vec<&str> = w.split(|c: char| !c.is_alphanumeric()).filter(|x| x.chars().count() >= 3).collect();
    let shared = |name: &str| {
        let n = name.to_lowercase();
        words.iter().filter(|x| n.contains(**x)).count() + n.split(|c: char| !c.is_alphanumeric()).filter(|x| x.chars().count() >= 3 && w.contains(x)).count()
    };
    // the order of the roles counts (PT100 before a general sensor), then the shared words, then the name
    letters.iter().find_map(|l| {
        let mut of: Vec<&(&'a str, &str)> = devs.iter().filter(|(_, k)| letter(k) == Some(*l)).collect();
        of.sort_by_key(|(n, _)| std::cmp::Reverse(shared(n)));
        of.first().map(|(n, _)| *n)
    })
}

/// Symbol files of a field feeder.
#[derive(Clone, Debug)]
pub struct FieldPaths {
    pub device: std::path::PathBuf,
    /// name of the device in the library
    pub name: String,
    /// pins of the device relative to the insertion point
    pub pins: Vec<(String, P)>,
    pub term_first: std::path::PathBuf,
    pub term_next: std::path::PathBuf,
    pub term_pe: Option<std::path::PathBuf>,
    pub term_n: Option<std::path::PathBuf>,
    pub cab_first: std::path::PathBuf,
    pub cab_next: std::path::PathBuf,
}

/// Finds device, terminals and cable in the libraries. The device by name (company library first); terminals and
/// cable cores by the roles of the company standard (`chosen`, [`crate::symbols::roles`]), so the same as the
/// terminal tool, power rails and templates.
pub fn resolve(index: &[crate::tools::SymInfo], chosen: &std::collections::BTreeMap<String, String>, device: &str) -> Result<FieldPaths, String> {
    let mut devs = field_devices(index);
    // own devices first (same name in several libraries)
    devs.sort_by_key(|s| !is_company(&s.path));
    let want = device.trim().to_lowercase();
    let d = devs
        .iter()
        .find(|s| s.name.trim().to_lowercase() == want)
        .or_else(|| devs.iter().find(|s| s.name.to_lowercase().contains(&want)))
        .or_else(|| {
            let pairs: Vec<(&str, &str)> = devs.iter().map(|s| (s.name.as_str(), s.kind.as_str())).collect();
            by_role(&pairs, &want).and_then(|n| devs.iter().find(|s| s.name == n))
        })
        .ok_or_else(|| format!("Feldgerät '{device}' gibt es nicht. Verfügbar: {}", devs.iter().map(|s| s.name.trim()).collect::<Vec<_>>().join(", ")))?;
    let role = |key: &str| crate::symbols::roles::resolve(index, chosen, key);
    let tf = role("klemme.erste").ok_or("Kein Klemmensymbol (MKle_X) in der Bibliothek.")?;
    let tn = role("klemme.folgende").unwrap_or(tf);
    let cf = role("leiter.erste").ok_or("Kein Kabelsymbol (MKab_W) in der Bibliothek.")?;
    let cn = role("leiter.folgende").ok_or("Kein Kabelsymbol (mKab_W) in der Bibliothek.")?;
    Ok(FieldPaths {
        device: d.path.clone(),
        name: d.name.trim().to_string(),
        pins: d.pins.clone(),
        term_first: tf.path.clone(),
        term_next: tn.path.clone(),
        term_pe: role("klemme.pe").map(|s| s.path.clone()),
        term_n: role("klemme.n").map(|s| s.path.clone()),
        cab_first: cf.path.clone(),
        cab_next: cn.path.clone(),
    })
}

/// The loaded symbols of a field feeder.
pub struct FieldSyms<'a> {
    pub device: &'a SymbolFile,
    pub term_first: &'a SymbolFile,
    pub term_next: &'a SymbolFile,
    pub term_pe: Option<&'a SymbolFile>,
    pub term_n: Option<&'a SymbolFile>,
    pub cab_first: &'a SymbolFile,
    pub cab_next: &'a SymbolFile,
}

/// What was placed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placed {
    /// objects of the feeder on the sheet, in drawing order
    pub objects: Vec<kxmodel::ElementId>,
    pub device_tag: String,
    pub cable_tag: String,
    /// terminal strip and terminal numbers, left to right
    pub strip_tag: String,
    pub terminals: Vec<String>,
}

/// The device just placed (objects `r`) from the sheet model.
fn placed(doc: &Doc, r: &[kxmodel::ElementId]) -> Option<kxmodel::Placement> {
    let m = kxewf::model::sheet(doc);
    m.devices.iter().find(|d| r.first() == Some(&d.id)).cloned()
}

fn tag_in(doc: &Doc, r: &[kxmodel::ElementId]) -> String {
    placed(doc, r).map(|d| d.tag()).unwrap_or_default()
}

fn pin_in(doc: &Doc, r: &[kxmodel::ElementId]) -> String {
    placed(doc, r).and_then(|d| d.pins.first().map(|p| p.name.clone())).unwrap_or_default()
}

/// Places a cable with one core per point in `cores` (the first, `first`, carries the cable, the others are part
/// symbols `next`) and numbers the cores 1…n. Returns the objects of the first core. For field feeders and kits.
pub fn place_cable(s: &mut Session, page: i64, cores: &[P], first: &SymbolFile, next: &SymbolFile) -> Option<Vec<kxmodel::ElementId>> {
    let mut master = None;
    for (n, at) in cores.iter().enumerate() {
        let r = s.place_symbol(page, if n == 0 { first } else { next }, *at, None);
        if n == 0 {
            master = r;
        }
    }
    let ken = master.clone().and_then(|r| {
        let d = s.doc(page)?;
        let sym_id = placed(d, &r)?.placement?;
        s.devices().placement(sym_id)?.device
    });
    if let Some(k) = ken {
        let _ = s.number_terminals("Kab_W", Some(k), 1, false, "");
    }
    master
}

/// Draws the feeder after `pl`: wires, device, cable (cores numbered 1…n), finally the terminals on
/// the wires (they continue the sheet's strip, the first starts a section with the
/// sheet's strip tag). `names`: pin name per core, PE and N get their own terminals. `new_strip`: the feeder
/// starts its own strip with terminal 1 (tags by path: one strip per path like `-260X1` in the reference project).
pub fn place(s: &mut Session, page: i64, pl: &Plan, names: &[String], y: &FieldSyms, auto_dots: bool, new_strip: bool) -> Placed {
    let from = s.next_id(page);
    let mut new = Vec::new();
    for (a, b) in &pl.wires {
        new.extend(s.add_line(page, *a, *b, &kxewf::session::default_line_style()));
    }
    if auto_dots {
        s.auto_junctions(page, &new);
    }
    let dev_range = s.place_symbol(page, y.device, pl.device, None);
    let master = place_cable(s, page, &pl.cores, y.cab_first, y.cab_next);
    let mut out = Placed::default();
    for (n, at) in pl.terms.iter().enumerate() {
        let (left, strip_tag) = if new_strip { (false, None) } else { s.doc(page).map(|d| crate::wiring::kits::strip_context(d, *at)).unwrap_or((false, None)) };
        let follow = left || n > 0;
        let cond = names.get(n).map(|x| x.as_str()).unwrap_or("");
        let (sym, bmk) = if follow {
            let special = match cond {
                "PE" => y.term_pe,
                "N" => y.term_n,
                _ => None,
            };
            (special.unwrap_or(y.term_next), None)
        } else {
            (y.term_first, strip_tag)
        };
        if let Some(r) = s.place_symbol(page, sym, *at, bmk.as_deref()) {
            if let Some(d) = s.doc(page) {
                if out.strip_tag.is_empty() {
                    out.strip_tag = tag_in(d, &r);
                }
                out.terminals.push(pin_in(d, &r));
            }
        }
    }
    out.objects = s.added_since(page, from);
    if let Some(d) = s.doc(page) {
        if let Some(r) = &dev_range {
            out.device_tag = tag_in(d, r);
        }
        if let Some(r) = &master {
            out.cable_tag = tag_in(d, r);
        }
    }
    out
}

/// Terminal rows of a sheet: height and x of the terminals (symbol kind `…Kle_X`), top to bottom.
pub fn terminal_rows(doc: &Doc) -> Vec<(f64, Vec<f64>)> {
    kxewf::model::sheet(doc).terminal_rows()
}

/// The terminal line among the rows: the row with the most terminals, the lowest one on a tie.
fn main_row(rows: &[(f64, Vec<f64>)]) -> Option<&(f64, Vec<f64>)> {
    rows.iter().max_by(|a, b| a.1.len().cmp(&b.1.len()).then(b.0.total_cmp(&a.0)))
}

/// Terminal line and bands of a sheet as drawn: the terminal row with the most terminals; below it, per
/// terminal, the cable (core at the same x) and the field device (pin at the same x). `None`: no terminals.
pub fn layout_of(doc: &Doc) -> Option<(f64, Option<Bands>)> {
    let rows = terminal_rows(doc);
    let (k, xs) = main_row(&rows)?.clone();
    // insertion points of the devices
    let m = kxewf::model::sheet(doc);
    let mut cab: Vec<f64> = Vec::new();
    let mut dev: Vec<f64> = Vec::new();
    for x in &xs {
        let below = |want: &dyn Fn(&kxmodel::Placement) -> bool| {
            m.devices.iter().filter(|d| want(d) && (d.at[0] - x).abs() < 0.5 && d.at[1] < k - 0.5 && d.at[1] > k - 400.0).map(|d| k - d.at[1]).fold(f64::MAX, f64::min)
        };
        let c = below(&|d| d.class == kxmodel::Class::Cable);
        // field device: a device (except protection) or a switching device as main symbol, or a box as representation
        let d = below(&|d| {
            use kxmodel::Class;
            (d.role == Role::Main && matches!(d.class, Class::Field(_) | Class::Equipment | Class::Coil | Class::Switch)) || (d.role == Role::Linked && d.class == Class::Equipment)
        });
        if c < f64::MAX {
            cab.push(c);
        }
        if d < f64::MAX && (c == f64::MAX || d > c) {
            dev.push(d);
        }
    }
    let most = |v: &mut Vec<f64>| -> Option<f64> {
        if v.is_empty() {
            return None;
        }
        v.sort_by(f64::total_cmp);
        let mut best = (v[0], 0);
        for x in v.iter() {
            let n = v.iter().filter(|y| (*y - x).abs() < 0.5).count();
            if n > best.1 {
                best = (*x, n);
            }
        }
        Some(best.0)
    };
    let bands = match (most(&mut cab), most(&mut dev)) {
        (Some(c), Some(d)) if d > c => Some(Bands { cable: c, device: d }),
        _ => None,
    };
    Some((k, bands))
}

/// A field device drawn above the terminal line of its sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct AboveLine {
    pub symbol: kxmodel::ElementId,
    pub at: P,
    pub tag: String,
    /// height of the terminal line
    pub line: f64,
}

/// Field devices above the terminal line of the sheet (`Sheet::terminal_line`): a pin stands in the column of a
/// terminal of the line, the device lies above it, and no other terminal stands above the device in its columns (then it
/// hangs below that one). In the field diagram, field devices belong below the terminals. Only a warning.
pub fn above_terminal_line(m: &kxmodel::Sheet) -> Vec<AboveLine> {
    let Some(k) = m.terminal_line.map(|k| k.value) else { return vec![] };
    let xs = m.terminal_line_xs();
    let rows = m.terminal_rows();
    let in_column = |x: f64, cols: &[f64]| cols.iter().any(|c| (c - x).abs() < 0.5);
    m.devices
        .iter()
        .filter(|d| d.role == Role::Main && d.class.is_field() && !d.pins.is_empty())
        .filter(|d| {
            let low = d.pins.iter().map(|p| p.at[1]).fold(d.at[1], f64::min);
            let xs_of_pins: Vec<f64> = d.pins.iter().map(|p| p.at[0]).collect();
            let hangs_below_other = rows.iter().any(|r| r.0 > low + 0.5 && (r.0 - k).abs() >= 0.5 && r.1.iter().any(|x| in_column(*x, &xs_of_pins)));
            low > k + 0.5 && xs_of_pins.iter().any(|x| in_column(*x, &xs)) && !hangs_below_other
        })
        .map(|d| AboveLine { symbol: d.symbol, at: d.at, tag: d.tag(), line: k })
        .collect()
}

/// Terminal line and bands for new feeders on sheet `page`: as on the sheet itself, else as on the nearest
/// sheets (up to 8 away, the bands of the first that shows some). `None`: no terminals anywhere.
pub fn page_layout(s: &mut Session, page: i64) -> Option<(f64, Option<Bands>)> {
    let mut nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    nums.sort_by_key(|n| ((*n - page).abs(), *n > page));
    let mut line: Option<f64> = None;
    for n in nums.into_iter().take(9) {
        if s.ensure_loaded(n).is_err() {
            continue;
        }
        let Some((k, b)) = s.doc(n).and_then(layout_of) else { continue };
        let k = *line.get_or_insert(k);
        if b.is_some() {
            return Some((k, b));
        }
    }
    line.map(|k| (k, None))
}

/// Terminal line for a sheet without a model: a third above the bottom edge of the drawing frame, room below for cables
/// and field devices (as usual in a wiring diagram: cabinet on top, field below).
pub fn default_line(doc: &Doc) -> f64 {
    let h = doc.header();
    let (f, z) = (h.frame, h.zero);
    let k = f[1] + (f[3] * 0.37).max(200.0);
    z[1] + ((k - z[1]) / 10.0).round() * 10.0
}

/// Terminal line a new feeder at `near` aligns with: the nearest row on the sheet
/// (at most 60 pt away), else the height of `near`.
pub fn snap_line(doc: &Doc, near: P) -> f64 {
    terminal_rows(doc).into_iter().map(|r| r.0).filter(|y| (y - near[1]).abs() <= 60.0).min_by(|a, b| (a - near[1]).abs().total_cmp(&(b - near[1]).abs())).unwrap_or(near[1])
}

/// A cable band that is off.
#[derive(Clone, Debug, PartialEq)]
pub struct BandFinding {
    /// Symb objects of the cable parts (for selecting)
    pub objs: Vec<kxmodel::ElementId>,
    pub at: P,
    pub text: String,
    /// moves: (device, offset)
    pub moves: Vec<(kxmodel::ElementId, P)>,
}

/// Multi-core cables below the terminals: cable parts (`…Kab_W`) at one height standing at most
/// 20 pt apart (at least three, cable and cores) belong to one feeder. If such a cable lies
/// right below terminals (same x, up to 120 pt below), it should lie `b.cable` below the
/// terminal line. Single-core cables in the control circuit (terminal, cable, terminal in a row) stay free.
pub fn check_bands(doc: &Doc, b: &Bands) -> Vec<BandFinding> {
    let rows = terminal_rows(doc);
    // cable parts by height, then by x into groups of adjacent parts
    let m = kxewf::model::sheet(doc);
    let mut parts: Vec<(f64, f64, kxmodel::ElementId, kxmodel::ElementId)> = m.devices.iter().filter(|d| d.class == kxmodel::Class::Cable).map(|d| (d.at[1], d.at[0], d.id, d.symbol)).collect();
    parts.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    let mut clusters: Vec<Vec<(f64, f64, kxmodel::ElementId, kxmodel::ElementId)>> = Vec::new();
    for p in parts {
        match clusters.last_mut() {
            Some(c) if (c[0].0 - p.0).abs() < 0.5 && p.1 - c.last().unwrap().1 <= 20.5 => c.push(p),
            _ => clusters.push(vec![p]),
        }
    }
    type RowCables = (f64, Vec<(kxmodel::ElementId, kxmodel::ElementId, f64)>);
    let mut by_row: Vec<RowCables> = Vec::new();
    for c in clusters.into_iter().filter(|c| c.len() >= 3) {
        let cy = c[0].0;
        // the nearest terminal row above that has terminals at the x of the cable
        let row = rows.iter().filter(|r| r.0 > cy && r.0 - cy <= 120.0 && c.iter().all(|p| r.1.iter().any(|x| (x - p.1).abs() < 0.5))).min_by(|x, y| (x.0 - cy).total_cmp(&(y.0 - cy)));
        let Some(row) = row else { continue };
        if (cy - (row.0 - b.cable)).abs() > 0.5 {
            for p in c {
                match by_row.iter_mut().find(|r| r.0 == row.0) {
                    Some(r) => r.1.push((p.2, p.3, p.0)),
                    None => by_row.push((row.0, vec![(p.2, p.3, p.0)])),
                }
            }
        }
    }
    by_row
        .into_iter()
        .map(|(k, parts)| {
            let want = k - b.cable;
            let have: Vec<String> = {
                let mut v: Vec<String> = parts.iter().map(|p| kxewf::num::fmt_num(k - p.2)).collect();
                v.dedup();
                v
            };
            let first = parts[0].1;
            let at = m.devices.iter().find(|d| d.symbol == first).map(|d| d.at).unwrap_or([0.0, want]);
            BandFinding {
                objs: parts.iter().map(|p| p.1).collect(),
                at,
                text: format!("Kabel unter der Klemmenlinie: {} pt statt {} pt ({} Teile)", have.join("/"), kxewf::num::fmt_num(b.cable), parts.len()),
                moves: parts.iter().map(|p| (p.0, [0.0, want - p.2])).collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil;
    use kxewf::session::Session;

    fn pins(v: &[(&str, f64, f64)]) -> Vec<(String, P)> {
        v.iter().map(|(n, x, y)| (n.to_string(), [*x, *y])).collect()
    }

    #[test]
    fn a_motor_feeder_hangs_in_the_bands() {
        // three-phase motor: U1 V1 W1 PE at -20 0 20 40, first pin to lie at x = 320 → device at x = 340
        let p = pins(&[("U1", -20.0, 0.0), ("V1", 0.0, 0.0), ("W1", 20.0, 0.0), ("PE", 40.0, 0.0)]);
        let pl = plan(&p, 340.0, 454.0, &Bands::default()).unwrap();
        assert_eq!(pl.xs, vec![320.0, 340.0, 360.0, 380.0]);
        assert_eq!(pl.terms[0], [320.0, 454.0]);
        assert_eq!(pl.cores[0], [320.0, 414.0]);
        assert_eq!(pl.device, [340.0, 394.0]);
        assert_eq!(pl.wires[3], ([380.0, 474.0], [380.0, 394.0]));
        // two rows are refused
        let two = pins(&[("Y1", 0.0, 0.0), ("Y2", 80.0, 0.0), ("N", 40.0, -40.0)]);
        assert!(plan(&two, 100.0, 400.0, &Bands::default()).unwrap_err().contains("nicht in einer Reihe"));
        assert!(plan(&p[..1], 0.0, 0.0, &Bands::default()).is_err());
    }

    #[test]
    fn the_sample_sheet_already_follows_the_bands() {
        let (_b, dir) = testutil::setup_a3("feldabgang");
        let mut s = Session::open(&dir).unwrap();
        for (n, _) in s.page_list() {
            s.ensure_loaded(n).unwrap();
        }
        let rows = terminal_rows(s.doc(11).unwrap());
        assert_eq!(rows[0].0, 454.0, "Klemmen von Blatt 11");
        for (n, _) in s.page_list() {
            let f = check_bands(s.doc(n).unwrap(), &Bands::default());
            assert!(f.is_empty(), "Blatt {n}: {f:#?}");
        }
        // the row at 454 has two groups of 4 terminals: a new terminal line at 440 snaps there
        assert_eq!(snap_line(s.doc(11).unwrap(), [500.0, 440.0]), 454.0);
        assert_eq!(snap_line(s.doc(11).unwrap(), [500.0, 540.0]), 540.0, "weiter als 60 pt: keine Reihe in der Nähe");
    }

    #[test]
    fn a_cable_off_its_band_is_found_and_moved_back() {
        let (_b, dir) = testutil::setup_a3("feldabgang-fix");
        let mut s = Session::open(&dir).unwrap();
        s.ensure_loaded(11).unwrap();
        // move the cable -W2 (parts at x 320 … 380, y 414) 10 pt down
        let m = kxewf::model::sheet(s.doc(11).unwrap());
        let devs: Vec<_> = m.of_class(kxmodel::Class::Cable).filter(|d| d.at[0] < 400.0).collect();
        assert_eq!(devs.len(), 4, "Kabel und drei Adern");
        for d in devs {
            s.move_with_wires(11, &d.members, [0.0, -10.0], &|p, q, _| vec![p, q], false);
        }
        let f = check_bands(s.doc(11).unwrap(), &Bands::default());
        assert_eq!(f.len(), 1, "{f:#?}");
        assert!(f[0].text.contains("50 pt statt 40 pt"), "{}", f[0].text);
        let fixes = crate::standard::drawing::StdFix::Moves { page: 11, moves: f[0].moves.clone() };
        crate::standard::drawing::apply_fixes(&mut s, &[fixes], &|p, q, _| vec![p, q], false).unwrap();
        assert!(check_bands(s.doc(11).unwrap(), &Bands::default()).is_empty());
    }

    fn device(n: u32, class: kxmodel::Class, at: P, pins: &[P]) -> kxmodel::Placement {
        let e = kxmodel::ElementId::from_u32;
        kxmodel::Placement {
            id: e(n),
            members: vec![e(n), e(n + 1)],
            symbol: e(n + 1),
            symbol_name: String::new(),
            article: String::new(),
            class,
            role: Role::Main,
            at,
            bbox: None,
            frame: None,
            placement: None,
            master: None,
            pins: pins.iter().enumerate().map(|(i, p)| kxmodel::Pin { id: e(n + 2 + i as u32), name: (i + 1).to_string(), at: *p }).collect(),
            texts: vec![],
        }
    }

    #[test]
    fn a_field_device_above_the_terminal_line_is_found() {
        use kxmodel::{Class, FieldKind};
        let term = |n: u32, x: f64, y: f64| device(n, Class::Terminal, [x, y], &[[x, y]]);
        let motor = |n: u32, x: f64, y: f64| device(n, Class::Field(FieldKind::Motor), [x + 20.0, y], &[[x, y], [x + 20.0, y], [x + 40.0, y]]);
        let mut m = kxmodel::Sheet { devices: vec![term(10, 100.0, 400.0), term(20, 120.0, 400.0), term(30, 140.0, 400.0), motor(40, 100.0, 340.0)], ..Default::default() };
        m.devices.push(motor(50, 100.0, 480.0));
        assert!(above_terminal_line(&m).is_empty(), "without a terminal line nothing is reported");
        m.devices.pop();
        m.terminal_line = Some(kxmodel::Known::estimated(400.0));
        assert!(above_terminal_line(&m).is_empty(), "below the line is right");
        m.devices.push(motor(50, 100.0, 480.0));
        let f = above_terminal_line(&m);
        assert_eq!(f.len(), 1, "{f:#?}");
        assert_eq!((f[0].symbol, f[0].line), (kxmodel::ElementId::from_u32(51), 400.0));
        // in another column, or hanging below a terminal of another row: no warning
        m.devices.pop();
        m.devices.push(motor(60, 300.0, 480.0));
        m.devices.push(term(90, 100.0, 700.0));
        m.devices.push(motor(100, 100.0, 640.0));
        assert!(above_terminal_line(&m).is_empty(), "{:#?}", above_terminal_line(&m));
    }

    #[test]
    fn a_device_is_found_by_its_role() {
        let devs = [("Drehstrommotor", "MGer_M"), ("Fühler", "MGer_B"), ("Fühler PT100", "MGer_R"), ("Magnetventil ext.", "MGer_Y"), ("Thermostat extern", "MGer_B")];
        assert_eq!(by_role(&devs, "Stellventil"), Some("Magnetventil ext."));
        assert_eq!(by_role(&devs, "Stellantrieb 0-10 V"), Some("Magnetventil ext."), "Antrieb ist ein Ventil, kein Motor");
        assert_eq!(by_role(&devs, "Umwälzpumpe"), Some("Drehstrommotor"));
        assert_eq!(by_role(&devs, "Vorlauftemperatur PT100"), Some("Fühler PT100"), "Messwiderstand vor allgemeinem Fühler");
        assert_eq!(by_role(&devs, "Frostschutzthermostat"), Some("Thermostat extern"));
        assert_eq!(by_role(&devs, "Kaffeemaschine"), None);
        assert_eq!(by_role(&[("Drehstrommotor", "MGer_M")], "Stellventil"), None, "ohne Ventil in der Bibliothek kein Ersatz");
    }
}
