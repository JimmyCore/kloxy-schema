//! Firmenbibliothek im Kasten-Stil (Plan F3, Entscheid des Nutzers vom 24.11.2026): Geräte als feine Kästen
//! mit Anschlussmarken (Variante C), Klemmen als Quadrate 20 × 20 pt, die sich in einer Leiste berühren.
//!
//! Abgelöst durch «Firma Elektro» (`elektrosymbols`, Plan S8.4): das Programm legt die Bibliothek nicht mehr an, und
//! eine vorhandene zählt wie jede andere Firmenbibliothek (keine Sonderrolle bei Rollen, Feldgeräten, Rangfolge).
//!
//! Die Symbole entstehen **aus den vorhandenen Grundsymbolen**: Art, Artikelgruppe, Name und
//! Anschlüsse (Name, Lage, Reihenfolge) bleiben genau gleich, nur Grafik und Textfelder werden neu
//! gezeichnet. Dadurch passt [`crate::symstyle`] („Symbol tauschen“): die Leitungen bleiben dran.
//!
//! Textfelder (Quelle: Beschriftungsvorlagen, siehe `labels`):
//! * rechts vom Gerät: `sKen` Kennzeichen (12 pt), `sTx4` Gruppe („Fussbodenheizung Gruppe 1“),
//!   `sBez` Aggregat („Vorlaufpumpe“), `sTx1` AKS („H12.PU001“)
//! * unter dem Gerät (bei Anschlüssen unten darüber): `sTx2` Hersteller, `sTyp` Typ, `sTx3` Leistung
//!   und Strom, `sBem` Bemerkung, `sOrt` Ort
//!
//! Nicht umgesetzt: Geräte mit Anschlüssen an den Seiten oder in mehr als zwei Reihen (z.B. Spezial-
//! motor mit K/L/M, Stern-Dreieck). Sie bleiben im alten Stil und erscheinen im Bericht.

use crate::symstyle::StyleMap;
use msformat::library::{Library, SymbolFile};
use msformat::num::fmt_nums;
use msformat::style::{Attr, Style};
use msformat::symwrite::{spec_from_file, write_library, DrawText, FieldSpec, GroupSpec, PinSpec, SymbolSpec};
use std::path::{Path, PathBuf};

pub const LIB_NAME: &str = "Firma Kasten";
pub const SECTOR: (&str, &str) = ("FK", "Firma Kasten");

/// Höhe eines Gerätekastens mit Anschlüssen in einer Reihe.
const H: f64 = 48.0;
/// Seitlicher Rand von den äussersten Anschlüssen bis zum Kastenrand.
const MARGIN: f64 = 20.0;
/// Kleinste Kastenbreite.
const MIN_W: f64 = 60.0;

/// Vorhandene Symbole, die in den Kasten-Stil übernommen werden (Id, Gruppe der neuen Bibliothek).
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

/// Textgrösse im Blatt je Feld (Standard: Kennzeichen 12 pt, alles andere 9 pt).
fn text_size(kind: &str) -> f64 {
    if kind == "sKen" {
        12.0
    } else {
        9.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Rows {
    /// Anschlüsse oben, Kasten darunter
    Below,
    /// Anschlüsse unten, Kasten darüber
    Above,
    /// Anschlüsse oben und unten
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

/// Kasten um die Anschlüsse. `old_frame`: Rahmen des alten Symbols, sagt bei einer Reihe, auf welcher
/// Seite die Zeichnung lag; ohne Angabe liegt der Kasten unter den Anschlüssen.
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

fn base_style(italic: bool) -> Style {
    let mut s = Style::initial();
    s.set(Attr::Tfont, "Helvetica");
    s.set(Attr::Tface, if italic { "2" } else { "0" });
    s
}

fn field(kind: &str, size: f64, just: i32, rect: [f64; 4], italic: bool) -> FieldSpec {
    FieldSpec { kind: kind.into(), rect, size, just, sample: String::new(), style: Some(base_style(italic)) }
}

/// Zeilen rechts vom Gerät und darunter bzw. darüber.
fn fields(g: &Geo) -> Vec<FieldSpec> {
    let rx = g.xr + 8.0;
    let right = [("sKen", 12.0), ("sTx4", 9.0), ("sBez", 9.0), ("sTx1", 9.0)];
    let below = [("sTx2", false), ("sTyp", true), ("sTx3", false), ("sBem", false), ("sOrt", false)];
    let mut out = Vec::new();
    let mut y = g.yt - 14.0;
    for (kind, size) in right.iter() {
        let h = if *size > 10.0 { 13.0 } else { 10.0 };
        out.push(field(kind, *size, 0, [rx, y, 110.0, h], false));
        y -= 11.0;
    }
    match g.rows {
        Rows::Both => {
            for (kind, italic) in below {
                out.push(field(kind, 9.0, 0, [rx, y, 110.0, 10.0], italic));
                y -= 11.0;
            }
        }
        Rows::Below => {
            for (i, (kind, italic)) in below.iter().enumerate() {
                out.push(field(kind, 9.0, 0, [g.xl, g.yb - 13.0 - i as f64 * 11.0, 110.0, 10.0], *italic));
            }
        }
        Rows::Above => {
            for (i, (kind, italic)) in below.iter().enumerate() {
                out.push(field(kind, 9.0, 0, [g.xl, g.yt + 3.0 + (below.len() - 1 - i) as f64 * 11.0, 110.0, 10.0], *italic));
            }
        }
    }
    out
}

fn text_w(s: &str, size: f64) -> f64 {
    s.chars().count() as f64 * size * 0.6
}

/// Funktionszeichen (`M`, `P` mit `1~` …) klein in der Ecke, bei zwei Anschlussreihen mittig.
fn glyph(g: &Geo, main: &str, sub: &str) -> Vec<DrawText> {
    let (s1, s2) = if g.rows == Rows::Both { (15.0, 9.0) } else { (11.0, 8.0) };
    let (w1, w2) = (text_w(main, s1), text_w(sub, s2));
    let total = w1 + if sub.is_empty() { 0.0 } else { 2.0 + w2 };
    let (gx, gy) = match g.rows {
        Rows::Below => (g.xr - 6.0 - total, g.yb + 4.0),
        Rows::Above => (g.xr - 6.0 - total, g.yt - 4.0 - s1),
        Rows::Both => ((g.xl + g.xr) / 2.0 - total / 2.0, (g.yt + g.yb) / 2.0 - s1 / 2.0),
    };
    let mut v = vec![DrawText { rect: [gx, gy, w1, s1 + 1.0], size: s1, text: main.into() }];
    if !sub.is_empty() {
        v.push(DrawText { rect: [gx + w1 + 2.0, gy, w2, s2 + 1.0], size: s2, text: sub.into() });
    }
    v
}

/// Zeichnung des Kastens: Rahmen 0,75 pt, kleine gefüllte Marke auf jedem Anschluss.
fn stream(g: &Geo, pins: &[PinSpec]) -> Vec<String> {
    let mut s = vec!["lsize 0.75".to_string(), format!("Rect {}", fmt_nums(&[g.xl, g.yb, g.xr - g.xl, g.yt - g.yb])), "fkind  1".into()];
    for p in pins {
        s.push(format!("Rect {}", fmt_nums(&[p.pt[0] - 2.0, p.pt[1] - 2.0, 4.0, 4.0])));
    }
    s.push("fkind  0".into());
    s
}

/// Anschlussbezeichnungen innen am Kastenrand, 9 pt, zentriert über dem Anschluss.
fn pin_specs(g: &Geo, pins: &[(String, [f64; 2])]) -> Vec<PinSpec> {
    pins.iter()
        .map(|(name, pt)| {
            let at_top = (pt[1] - g.yt).abs() < 0.01;
            let y = if at_top { pt[1] - 12.0 } else { pt[1] + 2.0 };
            PinSpec { name: name.clone(), pt: *pt, rect: [pt[0] - 10.0, y, 20.0, 10.0], size: 9.0, just: 1, style: Some(base_style(false)) }
        })
        .collect()
}

/// Das Gerät im Kasten-Stil aus den Daten eines alten Symbols (Anschlüsse und Art bleiben).
pub fn boxed_from(old: &SymbolFile, glyph_main: &str, glyph_sub: &str) -> Result<SymbolSpec, String> {
    let mut s = spec_from_file(old);
    let pins = s.pins();
    let g = geometry(&pins, Some(old.frame()))?;
    s.pins = pin_specs(&g, &pins);
    s.fields = fields(&g);
    s.frame = [g.xl - 2.0, g.yb - 2.0, g.xr - g.xl + 4.0, g.yt - g.yb + 4.0];
    s.stream = stream(&g, &s.pins);
    s.texts = glyph(&g, glyph_main, glyph_sub);
    s.raw_stream.clear();
    s.shapes = None;
    s.ports.clear();
    Ok(s)
}

/// Ein neues Gerät ohne altes Vorbild: Anschlüsse in einer Reihe bei x = 0, 20, 40 …, Kasten darunter.
fn fresh(name: &str, kind: &str, typ: &str, pins: &[&str], x0: f64, glyph_main: &str, glyph_sub: &str) -> SymbolSpec {
    let pts: Vec<(String, [f64; 2])> = pins.iter().enumerate().map(|(i, n)| (n.to_string(), [x0 + 20.0 * i as f64, 0.0])).collect();
    let g = geometry(&pts, None).expect("eine Reihe");
    let ps = pin_specs(&g, &pts);
    SymbolSpec {
        name: name.into(),
        kind: kind.into(),
        typ: typ.into(),
        frame: [g.xl - 2.0, g.yb - 2.0, g.xr - g.xl + 4.0, g.yt - g.yb + 4.0],
        stream: stream(&g, &ps),
        texts: glyph(&g, glyph_main, glyph_sub),
        fields: fields(&g),
        pins: ps,
        ..Default::default()
    }
}

/// Klemme als Quadrat 20 × 20 pt um den Anschluss; Kennzeichen und Typ links daneben, Nummer in der Mitte.
pub fn terminal_from(old: &SymbolFile) -> Result<SymbolSpec, String> {
    let mut s = spec_from_file(old);
    if s.pins.len() != 1 || s.pins[0].pt != [0.0, 0.0] {
        return Err("Klemme mit anderem Anschluss als 0/0".into());
    }
    s.frame = [-10.0, -10.0, 20.0, 20.0];
    s.stream = vec!["lsize 0.75".into(), "fkind  8".into(), format!("Rect {}", fmt_nums(&[-10.0, -10.0, 20.0, 20.0])), "fkind  0".into()];
    s.texts.clear();
    s.raw_stream.clear();
    s.shapes = None;
    s.pins[0].rect = [-10.0, -5.0, 20.0, 10.0];
    s.pins[0].size = 9.0;
    s.pins[0].just = 1;
    s.pins[0].style = Some(base_style(false));
    for f in s.fields.iter_mut() {
        match f.kind.as_str() {
            "sKen" => (f.rect, f.size, f.just, f.style) = ([-72.0, -7.0, 60.0, 13.0], 12.0, 2, Some(base_style(false))),
            "sTyp" => (f.rect, f.size, f.just, f.style) = ([-72.0, -21.0, 60.0, 10.0], 9.0, 2, Some(base_style(true))),
            _ => {}
        }
    }
    Ok(s)
}

/// Kabelader wie heute (gleiche Zeichnung, gleiche Anschlüsse), aber mit den Textgrössen des Standards:
/// Kennzeichen 12 pt, Aderbezeichnung und übrige Texte 9 pt, alles in Helvetica. Die Lage der Texte bleibt, die
/// Felder werden nur auf die neue Höhe gebracht (Mitte bleibt).
pub fn cable_from(old: &SymbolFile) -> SymbolSpec {
    let mut s = spec_from_file(old);
    for p in s.pins.iter_mut() {
        let h = 10.0;
        p.rect = [p.rect[0], p.rect[1] + (p.rect[3] - h) / 2.0, p.rect[2], h];
        p.size = text_size("sAns");
        p.style = Some(base_style(false));
    }
    for f in s.fields.iter_mut() {
        let size = text_size(&f.kind);
        let h = size + 1.0;
        f.rect = [f.rect[0], f.rect[1] + (f.rect[3] - h) / 2.0, f.rect[2], h];
        f.size = size;
        f.style = Some(base_style(f.kind == "sTyp"));
    }
    s
}

/// Neue Geräte der Bibliothek: (Gruppe, Symbol). Pumpen und Ventilatoren haben die Anschlüsse der Motoren. Der stetige
/// Stellantrieb heisst an den Anschlüssen wie seine Adern (Belimo 1 = ⊥, 2 = 24 V, 3 = Y): G0, G, Y, damit die Kette
/// Speisung und Signal erkennt (G an +24 V, G0 an Masse, Y an die SPS-Box).
fn new_devices(old: &Library) -> Vec<(&'static str, SymbolSpec)> {
    let typ_of = |id: &str| old.find(id).and_then(|p| SymbolFile::load(&p).ok()).map(|f| spec_from_file(&f).typ).unwrap_or_default();
    let (t1, t3) = (typ_of("ETM003"), typ_of("ETM005"));
    vec![
        ("M", fresh("Pumpe 1~", "MGer_M", &t1, &["L", "N", "PE"], 0.0, "P", "1~")),
        ("M", fresh("Pumpe 3~", "MGer_M", &t3, &["U1", "V1", "W1", "PE"], -20.0, "P", "3~")),
        ("M", fresh("Ventilator 1~", "MGer_M", &t1, &["L", "N", "PE"], 0.0, "V", "1~")),
        ("M", fresh("Ventilator 3~", "MGer_M", &t3, &["U1", "V1", "W1", "PE"], -20.0, "V", "3~")),
        ("B", fresh("Fühler 2-Leiter passiv", "MGer_B", "", &["1", "2"], 0.0, "ϑ", "")),
        ("B", fresh("Fühler 3-Leiter aktiv", "MGer_B", "", &["G", "G0", "U"], 0.0, "ϑ", "")),
        ("Y", fresh("Stellantrieb 0–10 V", "MGer_Y", "", &["G0", "G", "Y"], 0.0, "M", "")),
        ("Y", fresh("Stellantrieb 3-Punkt", "MGer_Y", "", &["1", "2", "3"], 0.0, "M", "3P")),
    ]
}

/// Funktionszeichen eines alten Symbols nach seinem Namen.
fn glyph_for(name: &str, kind: &str) -> (&'static str, &'static str) {
    let n = name.to_lowercase();
    let sub = if n.contains("3~") {
        "3~"
    } else if n.contains("1~") || n.contains("1ph") {
        "1~"
    } else {
        ""
    };
    if kind.contains("_M") {
        ("M", sub)
    } else if kind.contains("_Y") {
        ("M", "")
    } else {
        // Thermostate, Wächter und alles Übrige: Temperaturzeichen
        ("ϑ", "")
    }
}

#[derive(Debug, Default)]
pub struct BuildReport {
    pub root: PathBuf,
    /// alt → neu, bereit für den Firmenstandard
    pub pairs: Vec<StyleMap>,
    /// Zahl neuer Geräte ohne altes Vorbild
    pub new_devices: usize,
    /// Zahl der Klemmen im Quadratstil (für neue Leisten, nicht im automatischen Tausch)
    pub terminals: usize,
    /// Zahl der Kabeladern mit Standard-Textgrössen (für neue Kabel, nicht im automatischen Tausch)
    pub cables: usize,
    /// nicht übernommen: (alte Id, Grund)
    pub skipped: Vec<(String, String)>,
}

/// Schreibt `<dir>/Firma Kasten.ewl`. `old` ist die Bibliothek mit den Grundsymbolen.
pub fn build(dir: &Path, old: &Library) -> std::io::Result<BuildReport> {
    let mut rep = BuildReport::default();
    let mut groups: Vec<GroupSpec> = GROUPS.iter().map(|(c, n)| GroupSpec { code: c.to_string(), name: n.to_string(), symbols: Vec::new() }).collect();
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
        let Ok(sym) = SymbolFile::load(&path) else {
            rep.skipped.push((id.to_string(), "Datei nicht lesbar".into()));
            continue;
        };
        let built = if *grp == "X" {
            terminal_from(&sym)
        } else if *grp == "W" {
            Ok(cable_from(&sym))
        } else {
            let (m, s) = glyph_for(&sym.name(), &sym.kind());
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
    for (grp, mut spec) in new_devices(old) {
        let item = next(grp, &mut taken, None);
        spec.id = format!("{}{grp}{item}", SECTOR.0);
        groups.iter_mut().find(|g| g.code == grp).expect("group").symbols.push((item, spec));
        rep.new_devices += 1;
    }
    groups.retain(|g| !g.symbols.is_empty());
    rep.root = write_library(dir, LIB_NAME, SECTOR, &groups)?;
    Ok(rep)
}

/// Ordner der Firmenbibliothek im Firmenordner.
pub fn library_dir(company: &Path) -> PathBuf {
    company.join("Symbole")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symstyle::{apply_page, scan_page};
    use crate::testutil;
    use msformat::session::Session;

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

    #[test]
    fn library_keeps_every_pin_of_the_old_symbols() {
        let (Some(lib), Some(tmp)) = (testutil::library(), Some(std::env::temp_dir().join(format!("sg-kasten-{}", std::process::id())))) else { return };
        let _ = std::fs::remove_dir_all(&tmp);
        let rep = build(&tmp, &lib).unwrap();
        assert!(rep.pairs.len() >= 10, "{:?}", rep.pairs.len());
        assert_eq!((rep.new_devices, rep.terminals, rep.cables), (8, 12, 7));
        assert!(rep.pairs.iter().all(|p| !p.from.starts_with("ETX") && !p.from.starts_with("ETW")), "Klemmen und Kabel nicht im automatischen Tausch");
        // Spezialmotor, Stern-Dreieck und Widerstand zu Motor (Anschlüsse an den Seiten) bleiben im alten Stil
        for id in ["ETM006", "ETM017", "ETM018"] {
            assert!(rep.skipped.iter().any(|s| s.0 == id), "{id} sollte übersprungen werden: {:?}", rep.skipped);
        }
        let new = Library::open(&rep.root);
        for m in &rep.pairs {
            let old = SymbolFile::load(&lib.find(&m.from).unwrap()).unwrap();
            let neu = SymbolFile::load(&new.find(&m.to).unwrap_or_else(|| panic!("{} fehlt", m.to))).unwrap();
            assert_eq!(old.pins(), neu.pins(), "Anschlüsse {} → {}", m.from, m.to);
            assert_eq!(old.kind().trim(), neu.kind().trim(), "Art {} → {}", m.from, m.to);
            assert_eq!(old.name(), neu.name());
        }
        // Textfelder des Drehstrommotors: Gruppe, Aggregat, AKS rechts, Hersteller, Typ, Leistung darunter
        let m = SymbolFile::load(&new.find("FKM005").expect("ETM005 behält seine Nummer")).unwrap();
        let kinds: Vec<String> = m.objects.iter().map(|r| r.head_value()).collect();
        for k in ["sKen", "sTx4", "sBez", "sTx1", "sTx2", "sTyp", "sTx3", "sBem", "sOrt"] {
            assert!(kinds.iter().any(|x| x == k), "Feld {k} fehlt: {kinds:?}");
        }
        // Klemme: Quadrat 20 × 20 um den Anschluss
        let k = SymbolFile::load(&new.find("FKX001").unwrap()).unwrap();
        assert_eq!(k.frame(), [-10.0, -10.0, 20.0, 20.0]);
        // Kabelader: Zeichnung und Anschluss wie das Original, Texte in den Standardgrössen
        for (old_id, new_id) in [("ETW001", "FKW001"), ("ETW002", "FKW002"), ("ETW005", "FKW005")] {
            let o = SymbolFile::load(&lib.find(old_id).unwrap()).unwrap();
            let n = SymbolFile::load(&new.find(new_id).unwrap_or_else(|| panic!("{new_id} fehlt"))).unwrap();
            assert_eq!(o.pins(), n.pins());
            assert_eq!(o.kind().trim(), n.kind().trim());
            assert_eq!(o.frame(), n.frame());
            let spec = msformat::symwrite::spec_from_file(&n);
            assert!(spec.pins.iter().all(|p| p.size == 9.0), "{new_id}: Aderbezeichnung 9 pt");
            for f in &spec.fields {
                assert_eq!(f.size, if f.kind == "sKen" { 12.0 } else { 9.0 }, "{new_id} {}", f.kind);
            }
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_device_of_the_sample_becomes_a_box_and_keeps_its_wires() {
        let (Some((_b, dir)), Some(lib)) = (testutil::setup("kasten-swap"), testutil::library()) else { return };
        let tmp = std::env::temp_dir().join(format!("sg-kasten-swap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let rep = build(&tmp, &lib).unwrap();
        let new = Library::open(&rep.root);
        let find = |id: &str| new.find(id).or_else(|| lib.find(id)).and_then(|p| SymbolFile::load(&p).ok());
        let mut s = Session::open(&dir).unwrap();
        let mut swapped = 0;
        for (n, _) in s.page_list() {
            s.ensure_loaded(n).unwrap();
        }
        let before = s.check_connections().unwrap().len();
        for (n, _) in s.page_list() {
            let hits: Vec<_> = scan_page(s.doc(n).unwrap(), n, &rep.pairs, &find).into_iter().filter(|h| h.skip.is_none()).collect();
            if hits.is_empty() {
                continue;
            }
            let (k, err) = apply_page(&mut s, n, &rep.pairs, &find);
            assert!(err.is_empty(), "{err:?}");
            swapped += k;
        }
        eprintln!("getauscht: {swapped}");
        assert_eq!(s.check_connections().unwrap().len(), before, "keine neuen offenen Leitungen nach dem Tausch");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
