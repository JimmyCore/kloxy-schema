//! Terminal line and bands of a sheet: reading them from the model, choosing them for a new feeder and checking
//! that cables hang in their band.

use super::Bands;
use crate::geom::P;
use kxewf::doc::Doc;
use kxewf::session::Session;
use kxmodel::Role;

/// Terminal rows of a sheet: height and x of the terminals (symbol kind `…Kle_X`), top to bottom.
pub fn terminal_rows(doc: &Doc) -> Vec<(f64, Vec<f64>)> {
    kxewf::model::sheet(doc).terminal_rows()
}

/// Terminal line and bands of a sheet as the model knows them (`Sheet::terminal_line`, `Sheet::bands`). `None`: no
/// terminal line.
pub fn layout_of(m: &kxmodel::Sheet) -> Option<(f64, Option<Bands>)> {
    let k = m.terminal_line?.value;
    Some((k, m.bands.map(|b| Bands { cable: b.value.cable, device: b.value.device })))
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
        let Some((k, b)) = s.model(n).as_deref().and_then(layout_of) else { continue };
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
        s.router = Some(std::sync::Arc::new(crate::wiring::follow::Straight));
        crate::standard::drawing::apply_fixes(&mut s, &[fixes], false).unwrap();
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
            family: Default::default(),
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
}
