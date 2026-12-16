//! Company library in box style: devices as thin boxes
//! with pin marks, terminals as squares 20 × 20 pt that touch each other in a strip.
//!
//! Replaced by «Firma Elektro» (`elektrosymbols`): the program no longer creates the library, and
//! an existing one counts like any other company library (no special part in roles, field devices, ranking).
//!
//! The symbols are made **from the existing base symbols**: kind, article group, name and
//! pins (name, position, order) stay exactly the same, only graphics and text fields are drawn
//! anew. So [`crate::symbols::style`] ("Symbol tauschen") fits: the wires stay attached.
//!
//! Text fields (source: label templates, see `labels`):
//! * right of the device: tag (12 pt), text 4 group ("Fussbodenheizung Gruppe 1"),
//!   description aggregate ("Vorlaufpumpe"), text 1 AKS ("H12.PU001")
//! * below the device (above it with pins at the bottom): text 2 maker, type, text 3 power
//!   and current, note, location
//!
//! Not done: devices with pins on the sides or in more than two rows (e.g. special
//! motor with K/L/M, star-delta). They keep the old style and appear in the report.

use super::sketch::{self, Sketch, Type, HELVETICA, HELVETICA_ITALIC, WHITE};
use crate::symbols::style::StyleMap;
use kxmodel::library::{GroupContent, Library, LibraryContent, ReadSymbol, WriteLibrary};
use kxmodel::symbol::{Filling, SymbolDefinition, SymbolPin, TextField};
use kxmodel::{Field, Role};
use std::path::{Path, PathBuf};

pub const LIB_NAME: &str = "Firma Kasten";
pub const SECTOR: (&str, &str) = ("FK", "Firma Kasten");

/// Height of a device box with pins in one row.
const H: f64 = 48.0;
/// Side margin from the outermost pins to the box edge.
const MARGIN: f64 = 20.0;
/// Kleinste Kastenbreite.
const MIN_W: f64 = 60.0;

/// Existing symbols taken into the box style (id, group of the new library).
const DERIVED: &[(&str, &str)] = &[
    ("ETM001", "M"),
    ("ETM002", "M"),
    ("ETM003", "M"),
    ("ETM004", "M"),
    ("ETM005", "M"),
    ("ETM006", "M"),
    ("ETM017", "M"),
    ("ETM018", "M"),
    ("ETM019", "M"),
    ("ETN002", "B"),
    ("ETN003", "B"),
    ("ETR016", "B"),
    ("ETR018", "B"),
    ("ETB017", "B"),
    ("ETB018", "B"),
    ("ETB021", "B"),
    ("ETY005", "Y"),
    ("ETX001", "X"),
    ("ETX002", "X"),
    ("ETX003", "X"),
    ("ETX004", "X"),
    ("ETX009", "X"),
    ("ETX010", "X"),
    ("ETX011", "X"),
    ("ETX012", "X"),
    ("ETX064", "X"),
    ("ETX065", "X"),
    ("ETX066", "X"),
    ("ETX067", "X"),
    ("ETW001", "W"),
    ("ETW002", "W"),
    ("ETW003", "W"),
    ("ETW004", "W"),
    ("ETW005", "W"),
    ("ETW006", "W"),
    ("ETW007", "W"),
];

const GROUPS: &[(&str, &str)] = &[("M", "Motoren, Pumpen, Ventilatoren"), ("B", "Fühler und Thermostate"), ("Y", "Antriebe"), ("X", "Klemmen"), ("W", "Kabel und Leiter")];

/// Text size on the page per field (default: tag 12 pt, everything else 9 pt).
fn text_size(field: &Field) -> f64 {
    if *field == Field::Tag {
        12.0
    } else {
        9.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Rows {
    /// pins at the top, box below
    Below,
    /// pins at the bottom, box above
    Above,
    /// pins at the top and bottom
    Both,
}

#[derive(Clone, Copy, Debug)]
struct Geo {
    xl: f64,
    xr: f64,
    yt: f64,
    yb: f64,
    rows: Rows,
}

/// Box around the pins. `old_frame`: frame of the old symbol; with one row it says on which
/// side the drawing was; without it the box lies below the pins.
fn geometry(pins: &[(String, [f64; 2])], old_frame: Option<[f64; 4]>) -> Result<Geo, String> {
    if pins.is_empty() {
        return Err("keine Anschlüsse".into());
    }
    let mut ys: Vec<f64> = Vec::new();
    for (_, p) in pins {
        if !ys.iter().any(|y| (y - p[1]).abs() < 0.01) {
            ys.push(p[1]);
        }
    }
    ys.sort_by(|a, b| b.total_cmp(a));
    let (mut xl, mut xr) = (pins.iter().map(|p| p.1[0]).fold(f64::MAX, f64::min) - MARGIN, pins.iter().map(|p| p.1[0]).fold(f64::MIN, f64::max) + MARGIN);
    if xr - xl < MIN_W {
        let c = (xl + xr) / 2.0;
        (xl, xr) = (c - MIN_W / 2.0, c + MIN_W / 2.0);
    }
    match ys.len() {
        1 => {
            let y0 = ys[0];
            let above = old_frame.map(|f| f[1] + f[3] / 2.0 > y0 + 0.01).unwrap_or(false);
            Ok(if above { Geo { xl, xr, yt: y0 + H, yb: y0, rows: Rows::Above } } else { Geo { xl, xr, yt: y0, yb: y0 - H, rows: Rows::Below } })
        }
        2 if ys[0] - ys[1] >= 30.0 => Ok(Geo { xl, xr, yt: ys[0], yb: ys[1], rows: Rows::Both }),
        2 => Err("Anschlussreihen näher als 30 pt".into()),
        n => Err(format!("Anschlüsse in {n} Reihen (nur eine oder zwei Reihen oben und unten)")),
    }
}

/// Helvetica, the type in italics.
fn type_of(italic: bool) -> Type {
    if italic {
        HELVETICA_ITALIC
    } else {
        HELVETICA
    }
}

fn field(f: Field, size: f64, just: u8, rect: [f64; 4], italic: bool) -> TextField {
    sketch::field(f, rect, size, just, type_of(italic))
}

/// Lines right of the device and below or above it.
fn fields(g: &Geo) -> Vec<TextField> {
    let rx = g.xr + 8.0;
    let right = [(Field::Tag, 12.0), (Field::Text(4), 9.0), (Field::Desc, 9.0), (Field::Text(1), 9.0)];
    let below = [(Field::Text(2), false), (Field::Type, true), (Field::Text(3), false), (Field::Note, false), (Field::Place, false)];
    let mut out = Vec::new();
    let mut y = g.yt - 14.0;
    for (f, size) in right {
        let h = if size > 10.0 { 13.0 } else { 10.0 };
        out.push(field(f, size, 0, [rx, y, 110.0, h], false));
        y -= 11.0;
    }
    let n = below.len();
    for (i, (f, italic)) in below.into_iter().enumerate() {
        let rect = match g.rows {
            Rows::Both => {
                y -= 11.0;
                [rx, y + 11.0, 110.0, 10.0]
            }
            Rows::Below => [g.xl, g.yb - 13.0 - i as f64 * 11.0, 110.0, 10.0],
            Rows::Above => [g.xl, g.yt + 3.0 + (n - 1 - i) as f64 * 11.0, 110.0, 10.0],
        };
        out.push(field(f, 9.0, 0, rect, italic));
    }
    out
}

fn text_w(s: &str, size: f64) -> f64 {
    s.chars().count() as f64 * size * 0.6
}

/// Function sign (`M`, `P` with `1~` …) small in the corner, centred with two rows of pins.
fn glyph(s: &mut Sketch, g: &Geo, main: &str, sub: &str) {
    let (s1, s2) = if g.rows == Rows::Both { (15.0, 9.0) } else { (11.0, 8.0) };
    let (w1, w2) = (text_w(main, s1), text_w(sub, s2));
    let total = w1 + if sub.is_empty() { 0.0 } else { 2.0 + w2 };
    let (gx, gy) = match g.rows {
        Rows::Below => (g.xr - 6.0 - total, g.yb + 4.0),
        Rows::Above => (g.xr - 6.0 - total, g.yt - 4.0 - s1),
        Rows::Both => ((g.xl + g.xr) / 2.0 - total / 2.0, (g.yt + g.yb) / 2.0 - s1 / 2.0),
    };
    s.text([gx, gy, w1, s1 + 1.0], s1, main);
    if !sub.is_empty() {
        s.text([gx + w1 + 2.0, gy, w2, s2 + 1.0], s2, sub);
    }
}

/// Drawing of the box: frame 0.75 pt, a small filled mark on each pin; then the function sign.
fn drawing(g: &Geo, pins: &[SymbolPin], main: &str, sub: &str) -> Sketch {
    let mut s = Sketch::new();
    s.width(0.75).rect(g.xl, g.yb, g.xr - g.xl, g.yt - g.yb).fill(Filling::Solid);
    for p in pins {
        s.rect(p.at[0] - 2.0, p.at[1] - 2.0, 4.0, 4.0);
    }
    s.fill(Filling::Clear);
    glyph(&mut s, g, main, sub);
    s
}

/// Pin names inside at the box edge, 9 pt, centred over the pin.
fn box_pins(g: &Geo, pins: &[(String, [f64; 2])]) -> Vec<SymbolPin> {
    pins.iter()
        .map(|(name, pt)| {
            let at_top = (pt[1] - g.yt).abs() < 0.01;
            let y = if at_top { pt[1] - 12.0 } else { pt[1] + 2.0 };
            sketch::pin(name, *pt, [pt[0] - 10.0, y, 20.0, 10.0], 9.0, 1, HELVETICA)
        })
        .collect()
}

fn frame_of(g: &Geo) -> [f64; 4] {
    [g.xl - 2.0, g.yb - 2.0, g.xr - g.xl + 4.0, g.yt - g.yb + 4.0]
}

/// The device in box style from an old symbol: what it is, its article group, the pins (name, position, order) and
/// its slots stay, drawing and text fields are new.
pub fn boxed_from(old: &SymbolDefinition, glyph_main: &str, glyph_sub: &str) -> Result<SymbolDefinition, String> {
    let pins = old.pin_list();
    let g = geometry(&pins, Some(old.frame))?;
    let mut d = old.clone();
    d.pins = box_pins(&g, &pins);
    d.fields = fields(&g);
    d.frame = frame_of(&g);
    d.drawing = drawing(&g, &d.pins, glyph_main, glyph_sub).drawing;
    d.ports.clear();
    Ok(sketch::finish(d))
}

/// A new device without an old model (`Role::Main` of `family`): pins in a row at x = 0, 20, 40 …, box below.
fn fresh(name: &str, family: &str, typ: &str, pins: &[&str], x0: f64, glyph_main: &str, glyph_sub: &str) -> SymbolDefinition {
    let pts: Vec<(String, [f64; 2])> = pins.iter().enumerate().map(|(i, n)| (n.to_string(), [x0 + 20.0 * i as f64, 0.0])).collect();
    let g = geometry(&pts, None).expect("eine Reihe");
    let mut d = sketch::device("", name, Role::Main, family, typ);
    d.pins = box_pins(&g, &pts);
    d.drawing = drawing(&g, &d.pins, glyph_main, glyph_sub).drawing;
    d.fields = fields(&g);
    d.frame = frame_of(&g);
    sketch::finish(d)
}

/// Terminal as a square 20 × 20 pt around the pin; tag and type to the left, number in the middle.
pub fn terminal_from(old: &SymbolDefinition) -> Result<SymbolDefinition, String> {
    if old.pins.len() != 1 || old.pins[0].at != [0.0, 0.0] {
        return Err("Klemme mit anderem Anschluss als 0/0".into());
    }
    let mut d = old.clone();
    d.frame = [-10.0, -10.0, 20.0, 20.0];
    let mut s = Sketch::new();
    s.width(0.75).fill(WHITE).rect(-10.0, -10.0, 20.0, 20.0).fill(Filling::Clear);
    d.drawing = s.drawing;
    d.pins[0].lettering = sketch::lettering([-10.0, -5.0, 20.0, 10.0], 9.0, 1, HELVETICA);
    for f in d.fields.iter_mut() {
        match f.field {
            Field::Tag => f.lettering = sketch::lettering([-72.0, -7.0, 60.0, 13.0], 12.0, 2, HELVETICA),
            Field::Type => f.lettering = sketch::lettering([-72.0, -21.0, 60.0, 10.0], 9.0, 2, HELVETICA_ITALIC),
            _ => {}
        }
    }
    Ok(sketch::finish(d))
}

/// Cable core as today (same drawing, same pins), but with the text sizes of the standard:
/// tag 12 pt, core name and other texts 9 pt, all in Helvetica. The position of the texts stays, the
/// fields are only brought to the new height (the middle stays).
pub fn cable_from(old: &SymbolDefinition) -> SymbolDefinition {
    let mut d = old.clone();
    let resized = |area: [f64; 4], h: f64| [area[0], area[1] + (area[3] - h) / 2.0, area[2], h];
    for p in d.pins.iter_mut() {
        let l = &p.lettering;
        p.lettering = sketch::lettering(resized(l.area, 10.0), 9.0, l.look.just.unwrap_or(0), HELVETICA);
    }
    for f in d.fields.iter_mut() {
        let size = text_size(&f.field);
        let l = &f.lettering;
        f.lettering = sketch::lettering(resized(l.area, size + 1.0), size, l.look.just.unwrap_or(0), type_of(f.field == Field::Type));
    }
    sketch::finish(d)
}

/// New devices of the library: (group, symbol). Pumps and fans have the pins of the motors. The modulating
/// actuator names its pins like its cores (Belimo 1 = ⊥, 2 = 24 V, 3 = Y): G0, G, Y, so the chain
/// recognises supply and signal (G at +24 V, G0 at ground, Y at the PLC box).
fn new_devices(old: &Library, read: ReadSymbol) -> Vec<(&'static str, SymbolDefinition)> {
    let typ_of = |id: &str| old.find(id).and_then(|p| read(&p).ok()).map(|d| d.article_group).unwrap_or_default();
    let (t1, t3) = (typ_of("ETM003"), typ_of("ETM005"));
    vec![
        ("M", fresh("Pumpe 1~", "Ger_M", &t1, &["L", "N", "PE"], 0.0, "P", "1~")),
        ("M", fresh("Pumpe 3~", "Ger_M", &t3, &["U1", "V1", "W1", "PE"], -20.0, "P", "3~")),
        ("M", fresh("Ventilator 1~", "Ger_M", &t1, &["L", "N", "PE"], 0.0, "V", "1~")),
        ("M", fresh("Ventilator 3~", "Ger_M", &t3, &["U1", "V1", "W1", "PE"], -20.0, "V", "3~")),
        ("B", fresh("Fühler 2-Leiter passiv", "Ger_B", "", &["1", "2"], 0.0, "ϑ", "")),
        ("B", fresh("Fühler 3-Leiter aktiv", "Ger_B", "", &["G", "G0", "U"], 0.0, "ϑ", "")),
        ("Y", fresh("Stellantrieb 0–10 V", "Ger_Y", "", &["G0", "G", "Y"], 0.0, "M", "")),
        ("Y", fresh("Stellantrieb 3-Punkt", "Ger_Y", "", &["1", "2", "3"], 0.0, "M", "3P")),
    ]
}

/// Function sign of an old symbol by its name and the letter of its family (`M` motor, `Y` actuator).
fn glyph_for(name: &str, letter: &str) -> (&'static str, &'static str) {
    let n = name.to_lowercase();
    let sub = if n.contains("3~") {
        "3~"
    } else if n.contains("1~") || n.contains("1ph") {
        "1~"
    } else {
        ""
    };
    if letter.starts_with('M') {
        ("M", sub)
    } else if letter.starts_with('Y') {
        ("M", "")
    } else {
        // Thermostate, Wächter und alles Übrige: Temperaturzeichen
        ("ϑ", "")
    }
}

#[derive(Debug, Default)]
pub struct BuildReport {
    pub root: PathBuf,
    /// old → new, ready for the company standard
    pub pairs: Vec<StyleMap>,
    /// number of new devices without an old model
    pub new_devices: usize,
    /// number of terminals in square style (for new strips, not in the automatic swap)
    pub terminals: usize,
    /// number of cable cores with standard text sizes (for new cables, not in the automatic swap)
    pub cables: usize,
    /// not taken over: (old id, reason)
    pub skipped: Vec<(String, String)>,
}

/// Writes `<dir>/Firma Kasten.ewl` with `write`. `old` is the library with the base symbols, read with `read`.
pub fn build(dir: &Path, old: &Library, read: ReadSymbol, write: WriteLibrary) -> std::io::Result<BuildReport> {
    let mut rep = BuildReport::default();
    let mut groups: Vec<GroupContent> = GROUPS.iter().map(|(c, n)| GroupContent::new(c, n, Vec::new())).collect();
    let mut taken: Vec<(String, String)> = Vec::new();
    let next = |g: &str, taken: &mut Vec<(String, String)>, want: Option<&str>| -> String {
        let free = |i: &str, taken: &Vec<(String, String)>| !taken.iter().any(|t| t.0 == g && t.1 == i);
        let item = match want.filter(|w| free(w, taken)) {
            Some(w) => w.to_string(),
            None => (101..).map(|n| format!("{n:03}")).find(|i| free(i, taken)).unwrap(),
        };
        taken.push((g.to_string(), item.clone()));
        item
    };
    for (id, grp) in DERIVED {
        let Some(path) = old.find(id) else {
            rep.skipped.push((id.to_string(), "nicht in der Bibliothek".into()));
            continue;
        };
        let sym = match read(&path) {
            Ok(sym) => sym,
            Err(e) => {
                rep.skipped.push((id.to_string(), format!("Datei nicht lesbar: {e}")));
                continue;
            }
        };
        let built = if *grp == "X" {
            terminal_from(&sym)
        } else if *grp == "W" {
            Ok(cable_from(&sym))
        } else {
            let (m, s) = glyph_for(&sym.name, sym.family.letter());
            boxed_from(&sym, m, s)
        };
        match built {
            Ok(mut spec) => {
                let item = next(grp, &mut taken, id.get(3..));
                spec.id = format!("{}{grp}{item}", SECTOR.0);
                // Klemmen gehören zu Leisten aus Haupt- und Teilklemmen: Einzeltausch würde den Bezug
                // zur Hauptklemme lösen, deshalb kein Eintrag für den automatischen Tausch
                if *grp == "X" {
                    rep.terminals += 1;
                } else if *grp == "W" {
                    // Kabeladern hängen wie Klemmen über `ref` an ihrem Kabel: kein Einzeltausch
                    rep.cables += 1;
                } else {
                    rep.pairs.push(StyleMap { from: id.to_string(), to: spec.id.clone() });
                }
                groups.iter_mut().find(|g| g.code == *grp).expect("group").symbols.push((item, spec));
            }
            Err(e) => rep.skipped.push((id.to_string(), e)),
        }
    }
    for (grp, mut spec) in new_devices(old, read) {
        let item = next(grp, &mut taken, None);
        spec.id = format!("{}{grp}{item}", SECTOR.0);
        groups.iter_mut().find(|g| g.code == grp).expect("group").symbols.push((item, spec));
        rep.new_devices += 1;
    }
    groups.retain(|g| !g.symbols.is_empty());
    rep.root = write(dir, &LibraryContent::new(LIB_NAME, SECTOR, groups))?;
    Ok(rep)
}

/// Folder of the company library in the company folder.
pub fn library_dir(company: &Path) -> PathBuf {
    company.join("Symbole")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_rows() {
        let p = |v: &[(&str, f64, f64)]| -> Vec<(String, [f64; 2])> { v.iter().map(|(n, x, y)| (n.to_string(), [*x, *y])).collect() };
        // Drehstrommotor: eine Reihe oben, Zeichnung darunter
        let g = geometry(&p(&[("U1", -20.0, 0.0), ("V1", 0.0, 0.0), ("W1", 20.0, 0.0), ("PE", 40.0, 0.0)]), Some([-27.0, -72.0, 69.0, 74.0])).unwrap();
        assert_eq!((g.xl, g.xr, g.yt, g.yb, g.rows), (-40.0, 60.0, 0.0, -48.0, Rows::Below));
        // Fühler: Zeichnung lag oberhalb der Anschlüsse
        let g = geometry(&p(&[("B", 0.0, 0.0), ("M", 40.0, 0.0)]), Some([-12.0, -2.0, 64.0, 44.0])).unwrap();
        assert_eq!((g.yt, g.yb, g.rows), (48.0, 0.0, Rows::Above));
        // Klappenantrieb: oben und unten
        let g = geometry(&p(&[("Y1", 0.0, 0.0), ("Y2", 80.0, 0.0), ("N", 40.0, -40.0)]), None).unwrap();
        assert_eq!((g.yt, g.yb, g.rows), (0.0, -40.0, Rows::Both));
        // Seitenanschlüsse (Spezialmotor) werden nicht umgesetzt
        assert!(geometry(&p(&[("U1", -20.0, 0.0), ("K", 80.0, -40.0), ("L", 80.0, -60.0)]), None).unwrap_err().contains("3 Reihen"));
        // schmale Geräte werden auf 60 pt verbreitert
        let g = geometry(&p(&[("L1", 0.0, 0.0), ("N", 0.0, -50.0)]), None).unwrap();
        assert_eq!(g.xr - g.xl, 60.0);
    }
}
