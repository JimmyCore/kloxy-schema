//! Eigene Blattformulare (Plan `docs/eigenstaendig-durchgaengig-plan.md`, Etappe 4, C1): vom Programm gezeichnet, nichts
//! übernommen. Das Ergebnis ist ein gewöhnliches Formular (`.ewp`) aus gesperrten Objekten (`Line_lck`, `Rect_lck`,
//! `Text_lck`, `Feld_lck`, `Logo_lck`), damit auch das andere Programm die Felder selbst füllt.
//!
//! * **Rahmen** nach ISO 5457: Blattrand und Zeichenfläche, dazwischen die Feldeinteilung. Oben je Pfad das Feld
//!   „Blatt.Pfad“ (`Pge_path`, z.B. `101.3`): genau so, wie ein Verweis `/101.3` den Ort nennt. Unten die Pfadnummer,
//!   links und rechts die Zeilen A–F.
//! * **Schriftfeld** nach ISO 7200 in drei Varianten ([`TitleStyle`]): Projekt, Blatttitel, `=Anlage`, `+Ort`, Datum,
//!   Index, Blatt mit vorigem und nächstem, Firmenlogo, Änderungstabelle (die Revisionen schreiben hinein).
//! * Papier, Rahmen und Nullpunkt wie bei den gewohnten A3-Formularen (1680 × 1188): beim Tausch bleibt der Inhalt an
//!   seinem Platz. Pfade wahlweise 1–8 (Breite 200) oder 0–9 (Breite 160).
//! * Schrift Helvetica (auf jedem System und im PDF vorhanden), Grössen nach ISO 3098 (1 mm = 4 Einheiten).

use msformat::doc::{Doc, Obj};
use msformat::style::{Attr, Style};
use msformat::text::Encoding;

/// Wie das Schriftfeld aussieht.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TitleStyle {
    /// Volle Breite unten, zwei Zeilen hoch: vertraut, viel Platz für Texte.
    Band,
    /// Kompakter Block unten rechts (ISO 7200), Änderungstabelle darüber: die Zeichenfläche reicht links bis unten.
    Block,
    /// Schmale Fusszeile über die ganze Breite: grösste Zeichenfläche; die Änderungen stehen im Änderungsblatt.
    Leiste,
}

impl TitleStyle {
    pub const ALL: [TitleStyle; 3] = [TitleStyle::Band, TitleStyle::Block, TitleStyle::Leiste];

    pub fn name(self) -> &'static str {
        match self {
            TitleStyle::Band => "Band",
            TitleStyle::Block => "Block",
            TitleStyle::Leiste => "Leiste",
        }
    }
}

/// Pfadeinteilung eines A3-Blatts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Division {
    /// Pfade 1–8, je 200 breit (wie die meisten bestehenden Blätter).
    Eight,
    /// Pfade 0–9, je 160 breit (neue Projekte).
    Ten,
}

impl Division {
    /// (x des Pfads 0, Breite, erster Pfad, Anzahl)
    fn grid(self) -> (f64, f64, i64, i64) {
        match self {
            Division::Eight => (-160.0, 200.0, 1, 8),
            Division::Ten => (40.0, 160.0, 0, 10),
        }
    }
}

/// Ein Formular: Variante des Schriftfelds und Pfadeinteilung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FormSpec {
    pub title: TitleStyle,
    pub division: Division,
}

impl FormSpec {
    /// Dateiname, z.B. „kloxy.ai A3 Band 0-9.ewp“.
    pub fn file_name(&self) -> String {
        let d = match self.division {
            Division::Eight => "1-8",
            Division::Ten => "0-9",
        };
        format!("kloxy.ai A3 {} {d}.ewp", self.title.name())
    }
}

// Masse: Blattrand (aussen), Zeichenfläche (innen), Feldeinteilung dazwischen
const PAPER: [f64; 4] = [0.0, 0.0, 1680.0, 1188.0];
const OUT: [f64; 4] = [40.0, 40.0, 1640.0, 1148.0];
const IN: [f64; 4] = [60.0, 60.0, 1620.0, 1128.0];
const ZERO: [f64; 2] = [40.0, 94.0];
const ROWS: [&str; 6] = ["A", "B", "C", "D", "E", "F"];
// Linienbreiten und Schriftgrössen (ISO 3098: 2,5 / 3,5 / 5 / 7 mm)
const THICK: f64 = 1.4;
const THIN: f64 = 0.5;
const LABEL: f64 = 9.0;
const SMALL: f64 = 12.0;
const VALUE: f64 = 14.0;
const BIG: f64 = 20.0;
const HUGE: f64 = 28.0;
const GREY: &str = "&00707070";

/// Sammelt die Objekte des Formulars.
struct Pen {
    objs: Vec<Obj>,
}

// Zeichenhelfer mit Lage, Grösse und Schrift als einzelne Werte: lesbarer als ein Hilfs-Struct je Aufruf
#[allow(clippy::too_many_arguments)]
impl Pen {
    fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, w: f64) {
        let mut st = Style::initial();
        st.set(Attr::Lsize, &fmt(w));
        let mut o = Obj::new("Line_lck", st);
        o.raw_set_nums("line", &[x1, y1, x2, y2]);
        self.objs.push(o);
    }

    fn rect(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, w: f64) {
        let mut st = Style::initial();
        st.set(Attr::Lsize, &fmt(w));
        let mut o = Obj::new("Rect_lck", st);
        o.raw_set_nums("rect", &[x1, y1, x2 - x1, y2 - y1]);
        self.objs.push(o);
    }

    fn style(size: f64, just: u8, bold: bool, grey: bool) -> Style {
        let mut st = Style::initial();
        st.set(Attr::Tfont, "Helvetica");
        st.set(Attr::Tsize, &fmt(size));
        st.set(Attr::Tjust, &just.to_string());
        st.set(Attr::Tface, if bold { "1" } else { "0" });
        st.set(Attr::Tline, "1");
        if grey {
            st.set(Attr::Tcolor, GREY);
        }
        st
    }

    /// Fester Text: `x`/`y` linke untere Ecke des Rahmens, `w` Breite, `just` 0 links, 1 Mitte, 2 rechts.
    fn text(&mut self, x: f64, y: f64, w: f64, text: &str, size: f64, just: u8, bold: bool, grey: bool) {
        let mut o = Obj::new("Text_lck", Self::style(size, just, bold, grey));
        o.raw_set_nums("rect", &[x, y, w, size.ceil()]);
        o.set_text(text, Encoding::Utf8);
        self.objs.push(o);
    }

    /// Kleine graue Beschriftung oben links in einer Zelle.
    fn label(&mut self, x: f64, top: f64, w: f64, text: &str) {
        self.text(x + 4.0, top - LABEL - 3.0, w - 8.0, text, LABEL, 0, false, true);
    }

    /// Feld, das das Programm füllt (`kind` z.B. `Pge_num`, `0` = frei).
    fn field(&mut self, kind: &str, x: f64, y: f64, w: f64, size: f64, just: u8, bold: bool) {
        let mut o = Obj::new("Feld_lck", Self::style(size, just, bold, false));
        o.rec.set("kind", kind);
        o.raw_set_nums("rect", &[x, y, w, size.ceil()]);
        self.objs.push(o);
    }

    fn logo(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let mut o = Obj::new("Logo_lck", Style::initial());
        o.raw_set_nums("rect", &[x, y, w, h]);
        o.rec.set("sign", "0");
        o.rec.set("align", "85");
        o.rec.set("logo", "1");
        self.objs.push(o);
    }

    /// Änderungstabelle: Kopfzeile „Index / Änderung / Datum / Visum“ unten bei `y`, darüber `rows` Zeilen zu 20, von
    /// `x0` bis `x1`. So aufgebaut, dass die Revisionen ihre Zeilen finden (`msformat::session::titleblock`).
    fn changes(&mut self, x0: f64, x1: f64, y: f64, rows: usize) {
        let (xi, xt, xd, xv) = (x0, x0 + 24.0, x1 - 120.0, x1 - 52.0);
        let top = y + 18.0 + rows as f64 * 20.0;
        self.line(x0, y + 18.0, x1, y + 18.0, THIN);
        for k in 1..rows {
            let yy = y + 18.0 + k as f64 * 20.0;
            self.line(x0, yy, x1, yy, 0.25);
        }
        for x in [xt, xd, xv] {
            self.line(x, y, x, top, 0.25);
        }
        self.text(xi + 2.0, y + 4.0, 20.0, "Idx", LABEL, 0, false, true);
        self.text(xt + 4.0, y + 4.0, 80.0, "Änderung", LABEL, 0, false, true);
        self.text(xd + 4.0, y + 4.0, 60.0, "Datum", LABEL, 0, false, true);
        self.text(xv + 4.0, y + 4.0, 44.0, "Visum", LABEL, 0, false, true);
        for k in 0..rows {
            let yy = y + 22.0 + k as f64 * 20.0;
            self.field("0", xi + 2.0, yy, 20.0, SMALL, 1, false);
            self.field("0", xt + 4.0, yy, xd - xt - 8.0, SMALL, 0, false);
            self.field("0", xd + 4.0, yy, xv - xd - 8.0, SMALL, 0, false);
            self.field("0", xv + 4.0, yy, x1 - xv - 8.0, SMALL, 0, false);
        }
    }
}

fn fmt(v: f64) -> String {
    msformat::num::fmt_num(v)
}

/// Der Dateikopf (256 Byte): Kennung wie jedes Blatt dieses Formats, Herkunft kloxy.ai.
fn file_header() -> Vec<u8> {
    let mut h = vec![0u8; 256];
    h[2] = 1;
    let mut text = b"xDocv100STRP\n".to_vec();
    for l in ["01.01.2026 00:00:00", "0000-P01", "kloxy.ai", "kloxy.ai Formular", "kloxy.ai", "-", "kloxy.ai"] {
        text.extend_from_slice(l.as_bytes());
        text.push(b'\n');
    }
    h[4..4 + text.len()].copy_from_slice(&text);
    h[255] = b'\n';
    h
}

/// Das Formular als Dokument.
pub fn build(spec: FormSpec) -> Doc {
    let (p0, dx, first, n) = spec.division.grid();
    let mut head = file_header();
    head.extend_from_slice(
        format!(
            "HEADER\nrelease 1\nnumber 1\nformat A3_quer\ncreate 2026-01-01\nmodify 2026-01-01\nunit pt\nscale 1\nres 101.6\npaper {}\nframe {}\npaths {} {} {} {}\nzero {}\ndate dd.MM.yyyy\ngrid 10pt\nhide\noption grid lines trace break color frame memos\nconnum path\nnorm DIN 40719-2\nbmk man\ncoding UTF8\nEND\nLAYERS 1\nLayer 1\nused 0\nstate std show plot\nname Alle Layer\nEnd\nEND\nOBJECTS 0\nEND\nEOF\n",
            fmt_list(&PAPER),
            fmt_list(&[OUT[0], OUT[1], OUT[2] - OUT[0], OUT[3] - OUT[1]]),
            fmt(p0),
            fmt(ZERO[1]),
            fmt(dx),
            fmt(dx),
            fmt_list(&ZERO)
        )
        .as_bytes(),
    );
    let mut doc = Doc::parse(&head).expect("eigenes Formular ist gültig");
    let mut pen = Pen { objs: Vec::new() };
    frame(&mut pen, p0, dx, first, n);
    match spec.title {
        TitleStyle::Band => band(&mut pen),
        TitleStyle::Block => block(&mut pen),
        TitleStyle::Leiste => leiste(&mut pen),
    }
    doc.objects = pen.objs;
    doc.touch();
    doc
}

/// Das Formular als Datei (`.ewp`).
pub fn bytes(spec: FormSpec) -> Vec<u8> {
    build(spec).to_bytes()
}

/// Das eigene Standardformular (Band, Pfade 1–8) im Ordner `dir`: liegt es nicht da, wird es geschrieben. Rückfall,
/// wenn weder die Firma ein Formular gewählt hat noch ein Formularordner da ist.
pub fn ensure_default(dir: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
    let spec = FormSpec { title: TitleStyle::Band, division: Division::Eight };
    let path = dir.join(spec.file_name());
    if !path.is_file() {
        std::fs::create_dir_all(dir)?;
        std::fs::write(&path, bytes(spec))?;
    }
    Ok(path)
}

fn fmt_list(v: &[f64]) -> String {
    v.iter().map(|x| fmt(*x)).collect::<Vec<_>>().join(" ")
}

/// Rahmen, Feldeinteilung, Pfadnummern, Zeilen A–F.
fn frame(pen: &mut Pen, p0: f64, dx: f64, first: i64, n: i64) {
    pen.rect(OUT[0], OUT[1], OUT[2], OUT[3], THICK);
    pen.rect(IN[0], IN[1], IN[2], IN[3], THIN);
    for k in 0..n {
        let col = first + k;
        let x0 = p0 + col as f64 * dx;
        let x1 = x0 + dx;
        if k > 0 {
            pen.line(x0, IN[3], x0, OUT[3], THIN);
            pen.line(x0, OUT[1], x0, IN[1], THIN);
        }
        // oben „Blatt.Pfad“ (füllt das Programm), unten die Pfadnummer
        pen.field("Pge_path", x0 + 4.0, IN[3] + 4.0, x1 - x0 - 8.0, SMALL, 1, false);
        pen.text(x0 + 4.0, OUT[1] + 4.0, x1 - x0 - 8.0, &col.to_string(), SMALL, 1, false, false);
    }
    let h = (IN[3] - IN[1]) / ROWS.len() as f64;
    for (k, r) in ROWS.iter().enumerate() {
        let top = IN[3] - k as f64 * h;
        if k > 0 {
            pen.line(OUT[0], top, IN[0], top, THIN);
            pen.line(IN[2], top, OUT[2], top, THIN);
        }
        let y = top - h / 2.0 - SMALL / 2.0;
        pen.text(OUT[0], y, IN[0] - OUT[0], r, SMALL, 1, false, false);
        pen.text(IN[2], y, OUT[2] - IN[2], r, SMALL, 1, false, false);
    }
    // klein unter dem Rahmen, rechts
    pen.text(OUT[2] - 200.0, OUT[1] - 14.0, 200.0, "kloxy.ai", 8.0, 2, false, true);
}

/// Blattnummer mit vorigem und nächstem Blatt in der Zelle `x0..x1`, `y0..y1`.
fn sheet_cell(pen: &mut Pen, x0: f64, x1: f64, y0: f64, y1: f64) {
    pen.label(x0, y1, x1 - x0, "Blatt");
    let w = x1 - x0;
    pen.field("Pge_num", x0 + 4.0, (y0 + y1) / 2.0 - HUGE / 2.0 + 2.0, w - 8.0, HUGE, 1, true);
    pen.field("Pge_prv", x0 + 4.0, y0 + 4.0, w / 2.0 - 8.0, LABEL, 0, false);
    pen.field("Pge_nxt", x0 + w / 2.0 + 4.0, y0 + 4.0, w / 2.0 - 8.0, LABEL, 2, false);
}

/// Variante Band: volle Breite unten, 88 hoch.
fn band(pen: &mut Pen) {
    let (y0, y1) = (IN[1], IN[1] + 88.0);
    let ym = (y0 + y1) / 2.0;
    pen.line(IN[0], y1, IN[2], y1, THICK);
    // Spalten: Änderungen | Logo | Projekt | Inhalt | Anlage/Ort | Datum/Index | Blatt
    let xs = [IN[0], 440.0, 580.0, 900.0, 1240.0, 1390.0, 1510.0, IN[2]];
    for x in &xs[1..xs.len() - 1] {
        pen.line(*x, y0, *x, y1, THIN);
    }
    pen.changes(xs[0], xs[1], y0, 3);
    pen.logo(xs[1] + 6.0, y0 + 6.0, xs[2] - xs[1] - 12.0, y1 - y0 - 12.0);
    pen.label(xs[2], y1, xs[3] - xs[2], "Projekt");
    pen.field("Pro_0", xs[2] + 4.0, y0 + 46.0, xs[3] - xs[2] - 8.0, BIG, 0, true);
    pen.field("Pro_1", xs[2] + 4.0, y0 + 26.0, xs[3] - xs[2] - 8.0, SMALL, 0, false);
    pen.field("Pro_2", xs[2] + 4.0, y0 + 8.0, xs[3] - xs[2] - 8.0, SMALL, 0, false);
    pen.label(xs[3], y1, xs[4] - xs[3], "Inhalt");
    pen.field("Pge_tit_0", xs[3] + 4.0, y0 + 46.0, xs[4] - xs[3] - 8.0, BIG, 0, true);
    pen.field("Pge_tit_1", xs[3] + 4.0, y0 + 24.0, xs[4] - xs[3] - 8.0, VALUE, 0, false);
    pen.line(xs[4], ym, xs[6], ym, THIN);
    pen.label(xs[4], y1, xs[5] - xs[4], "Anlage");
    pen.field("Pge_anl", xs[4] + 4.0, ym + 6.0, xs[5] - xs[4] - 8.0, VALUE, 0, true);
    pen.label(xs[4], ym, xs[5] - xs[4], "Ort");
    pen.field("Pge_ort", xs[4] + 4.0, y0 + 6.0, xs[5] - xs[4] - 8.0, VALUE, 0, true);
    pen.label(xs[5], y1, xs[6] - xs[5], "Erstellt");
    pen.field("Pge_cre_dd.MM.yyyy", xs[5] + 4.0, ym + 6.0, xs[6] - xs[5] - 8.0, SMALL, 0, false);
    pen.label(xs[5], ym, xs[6] - xs[5], "Index");
    pen.field("Pge_idx", xs[5] + 4.0, y0 + 6.0, xs[6] - xs[5] - 8.0, VALUE, 0, true);
    sheet_cell(pen, xs[6], xs[7], y0, y1);
}

/// Variante Block: 600 × 142 unten rechts, Änderungstabelle darüber.
fn block(pen: &mut Pen) {
    let (x0, x1) = (IN[2] - 600.0, IN[2]);
    let y0 = IN[1];
    // die oberste Zeile höher: Projektname und eine Zusatzzeile unter der Beschriftung
    let r = [y0, y0 + 44.0, y0 + 88.0, y0 + 142.0];
    let top = r[3] + 18.0 + 3.0 * 20.0;
    pen.line(x0, y0, x0, top, THICK);
    pen.line(x0, top, x1, top, THICK);
    pen.line(x0, r[3], x1, r[3], THICK);
    pen.changes(x0, x1, r[3], 3);
    let xl = x1 - 160.0;
    pen.line(x0, r[1], xl, r[1], THIN);
    pen.line(x0, r[2], x1, r[2], THIN);
    pen.line(xl, r[0], xl, r[3], THIN);
    // oben: Projekt | Logo
    pen.label(x0, r[3], xl - x0, "Projekt");
    // Projektname gross, darunter die erste Zusatzzeile über die ganze Breite (für eine zweite ist hier kein Platz)
    pen.field("Pro_0", x0 + 4.0, r[2] + 17.0, xl - x0 - 8.0, BIG, 0, true);
    pen.field("Pro_1", x0 + 4.0, r[2] + 3.0, xl - x0 - 8.0, SMALL, 0, false);
    pen.logo(xl + 6.0, r[2] + 4.0, x1 - xl - 12.0, r[3] - r[2] - 8.0);
    // Mitte: Inhalt | Blatt
    pen.label(x0, r[2], xl - x0, "Inhalt");
    pen.field("Pge_tit_0", x0 + 4.0, r[1] + 10.0, 250.0, BIG, 0, true);
    pen.field("Pge_tit_1", x0 + 262.0, r[1] + 10.0, xl - x0 - 266.0, VALUE, 0, false);
    sheet_cell(pen, xl, x1, r[0], r[2]);
    // unten: Anlage | Ort | Erstellt | Index
    let xs = [x0, x0 + 130.0, x0 + 260.0, x0 + 360.0, xl];
    for x in &xs[1..4] {
        pen.line(*x, r[0], *x, r[1], THIN);
    }
    for (k, (lab, kind, size)) in [("Anlage", "Pge_anl", VALUE), ("Ort", "Pge_ort", VALUE), ("Erstellt", "Pge_cre_dd.MM.yyyy", SMALL), ("Index", "Pge_idx", VALUE)].into_iter().enumerate() {
        pen.label(xs[k], r[1], xs[k + 1] - xs[k], lab);
        pen.field(kind, xs[k] + 4.0, r[0] + 6.0, xs[k + 1] - xs[k] - 8.0, size, 0, kind != "Pge_cre_dd.MM.yyyy");
    }
}

/// Variante Leiste: eine Zeile, 48 hoch, über die ganze Breite.
fn leiste(pen: &mut Pen) {
    let (y0, y1) = (IN[1], IN[1] + 48.0);
    pen.line(IN[0], y1, IN[2], y1, THICK);
    let cells: [(&str, &str, f64, f64); 7] = [
        ("Projekt", "Pro_0", 340.0, VALUE),
        ("Inhalt", "Pge_tit_0", 400.0, VALUE),
        ("Anlage", "Pge_anl", 150.0, VALUE),
        ("Ort", "Pge_ort", 130.0, VALUE),
        ("Erstellt", "Pge_cre_dd.MM.yyyy", 110.0, SMALL),
        ("Index", "Pge_idx", 60.0, VALUE),
        ("", "", 180.0, 0.0),
    ];
    let mut x = IN[0];
    for (lab, kind, w, size) in cells {
        if kind.is_empty() {
            pen.logo(x + 6.0, y0 + 4.0, w - 12.0, y1 - y0 - 8.0);
        } else {
            pen.label(x, y1, w, lab);
            pen.field(kind, x + 4.0, y0 + 6.0, w - 8.0, size, 0, kind != "Pge_cre_dd.MM.yyyy");
        }
        x += w;
        pen.line(x, y0, x, y1, THIN);
    }
    // Blatt bis zum Rand
    pen.label(x, y1, IN[2] - x, "Blatt");
    pen.field("Pge_num", x + 4.0, y0 + 6.0, (IN[2] - x) / 2.0 - 8.0, BIG, 0, true);
    pen.field("Pge_prv", x + (IN[2] - x) / 2.0, y0 + 20.0, (IN[2] - x) / 2.0 - 6.0, LABEL, 2, false);
    pen.field("Pge_nxt", x + (IN[2] - x) / 2.0, y0 + 6.0, (IN[2] - x) / 2.0 - 6.0, LABEL, 2, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_form_reads_back_and_has_its_fields() {
        for title in TitleStyle::ALL {
            for division in [Division::Eight, Division::Ten] {
                let spec = FormSpec { title, division };
                let b = bytes(spec);
                let d = Doc::parse(&b).unwrap();
                let h = d.header();
                assert_eq!(h.paper, PAPER);
                assert_eq!(h.first_path(), division.grid().2, "{spec:?}");
                let kinds: Vec<String> = d.objects.iter().filter(|o| o.raw_kind() == "Feld_lck").filter_map(|o| o.raw_get("kind")).map(|k| k.trim().to_string()).collect();
                for k in ["Pro_0", "Pge_tit_0", "Pge_anl", "Pge_ort", "Pge_num", "Pge_idx", "Pge_path"] {
                    assert!(kinds.iter().any(|x| x == k), "{spec:?} ohne {k}");
                }
                assert_eq!(kinds.iter().filter(|k| *k == "Pge_path").count() as i64, division.grid().3);
                assert!(d.objects.iter().all(|o| o.raw_kind().ends_with("_lck")));
                // nichts aus fremden Formularen: kein Herstellername im Kopf oder Inhalt
                let s = String::from_utf8_lossy(&b).to_lowercase();
                assert!(!s.contains("straumann") && !s.contains("macschema"), "{spec:?}");
                // die Änderungstabelle wird gefunden (ausser in der schmalen Leiste)
                let rows = msformat::session::titleblock::change_row_cells(&d).len();
                assert_eq!(rows, if title == TitleStyle::Leiste { 0 } else { 3 }, "{spec:?}");
            }
        }
    }
}
