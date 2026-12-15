//! Own page forms: drawn by the program, nothing
//! taken over. The result is an ordinary form (`.ewp`) of locked objects (`Line_lck`, `Rect_lck`,
//! `Text_lck`, `Feld_lck`, `Logo_lck`), so the other program fills the fields itself too.
//!
//! * **Frame** after ISO 5457: page edge and drawing area, the field division between them. At the top per path the field
//!   "page.path" (`Pge_path`, e.g. `101.3`): exactly as a reference `/101.3` names the place. At the bottom the path number,
//!   left and right the rows A–F.
//! * **Title block** after ISO 7200 in three variants ([`TitleStyle`]): project, page title, `=plant`, `+location`, date,
//!   index, page with previous and next, company logo, change table (the revisions write into it).
//! * Paper, frame and origin as in the usual A3 forms (1680 × 1188): when swapping, the content stays in
//!   its place. Paths either 1–8 (width 200) or 0–9 (width 160).
//! * Font Helvetica (present on every system and in the PDF), sizes after ISO 3098 (1 mm = 4 units).

use kxewf::doc::{Doc, Obj};
use kxewf::style::{Attr, Style};
use kxewf::text::Encoding;

/// What the title block looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TitleStyle {
    /// Full width at the bottom, two rows high: familiar, much room for texts.
    Band,
    /// Compact block at the bottom right (ISO 7200), change table above: the drawing area reaches down on the left.
    Block,
    /// Narrow footer over the whole width: largest drawing area; the changes stand on the change page.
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
    /// Paths 1–8, 200 wide each (like most existing pages).
    Eight,
    /// Pfade 0–9, je 160 breit (neue Projekte).
    Ten,
}

impl Division {
    /// (x of path 0, width, first path, count)
    fn grid(self) -> (f64, f64, i64, i64) {
        match self {
            Division::Eight => (-160.0, 200.0, 1, 8),
            Division::Ten => (40.0, 160.0, 0, 10),
        }
    }
}

/// A form: variant of the title block and path division.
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

/// The paper of a form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    A3Landscape,
    A4Portrait,
}

impl Paper {
    pub const ALL: [Paper; 2] = [Paper::A3Landscape, Paper::A4Portrait];

    pub fn name(self) -> &'static str {
        match self {
            Paper::A3Landscape => "A3 quer",
            Paper::A4Portrait => "A4 hoch",
        }
    }

    /// Width and height in the units of a sheet (4 per mm).
    fn size(self) -> (f64, f64) {
        match self {
            Paper::A3Landscape => (1680.0, 1188.0),
            Paper::A4Portrait => (840.0, 1188.0),
        }
    }

    fn format(self) -> &'static str {
        match self {
            Paper::A3Landscape => "A3_quer",
            Paper::A4Portrait => "A4_hoch",
        }
    }
}

/// A form to start from: paper, title block and paths (numbered from `first`, 0 or 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Preset {
    pub paper: Paper,
    pub title: TitleStyle,
    pub first: i64,
    pub count: i64,
}

impl From<FormSpec> for Preset {
    fn from(f: FormSpec) -> Preset {
        let (_, _, first, count) = f.division.grid();
        Preset { paper: Paper::A3Landscape, title: f.title, first, count }
    }
}

/// Paper edge, frame (outside) and drawing frame (inside) of a form, the field division between them, and the zero
/// point of the path grid.
struct Geo {
    paper: [f64; 4],
    out: [f64; 4],
    inn: [f64; 4],
    zero: [f64; 2],
}

impl Geo {
    fn of(paper: Paper) -> Geo {
        let (w, h) = paper.size();
        Geo { paper: [0.0, 0.0, w, h], out: [40.0, 40.0, w - 40.0, h - 40.0], inn: [60.0, 60.0, w - 60.0, h - 60.0], zero: [40.0, 94.0] }
    }

    /// x of a column of the A3 title block on this width: the columns keep their share of the width.
    fn col(&self, x: f64) -> f64 {
        let k = (self.inn[2] - self.inn[0]) / 1560.0;
        (self.inn[0] + (x - 60.0) * k).round()
    }
}
const ROWS: [&str; 6] = ["A", "B", "C", "D", "E", "F"];
// Linienbreiten und Schriftgrössen (ISO 3098: 2,5 / 3,5 / 5 / 7 mm)
const THICK: f64 = 1.4;
const THIN: f64 = 0.5;
const LABEL: f64 = 9.0;
const SMALL: f64 = 12.0;
const VALUE: f64 = 14.0;
const BIG: f64 = 20.0;
const HUGE: f64 = 28.0;
/// The document kind class (DCC) of the sheet's document.
const DCC: &str = "kx:document.dcc";
/// A field the person fills in, such as the approval.
const FREE: &str = "0";
const GREY: &str = "&00707070";

/// Collects the objects of the form.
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
        o.set_line([x1, y1], [x2, y2]);
        self.objs.push(o);
    }

    fn rect(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, w: f64) {
        let mut st = Style::initial();
        st.set(Attr::Lsize, &fmt(w));
        let mut o = Obj::new("Rect_lck", st);
        o.set_rect([x1, y1], x2 - x1, y2 - y1);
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

    /// Fixed text: `x`/`y` lower left corner of the frame, `w` width, `just` 0 left, 1 centre, 2 right.
    fn text(&mut self, x: f64, y: f64, w: f64, text: &str, size: f64, just: u8, bold: bool, grey: bool) {
        let mut o = Obj::new("Text_lck", Self::style(size, just, bold, grey));
        o.set_rect([x, y], w, size.ceil());
        o.set_text(text, Encoding::Utf8);
        self.objs.push(o);
    }

    /// Small grey caption at the top left of a cell.
    fn label(&mut self, x: f64, top: f64, w: f64, text: &str) {
        self.text(x + 4.0, top - LABEL - 3.0, w - 8.0, text, LABEL, 0, false, true);
    }

    /// Field the program fills (`kind` e.g. `Pge_num`, `0` = free).
    fn field(&mut self, kind: &str, x: f64, y: f64, w: f64, size: f64, just: u8, bold: bool) {
        let mut o = Obj::new("Feld_lck", Self::style(size, just, bold, false));
        o.rec.set("kind", kind);
        o.set_rect([x, y], w, size.ceil());
        self.objs.push(o);
    }

    fn logo(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let mut o = Obj::new("Logo_lck", Style::initial());
        o.set_rect([x, y], w, h);
        o.rec.set("sign", "0");
        o.rec.set("align", "85");
        o.rec.set("logo", "1");
        self.objs.push(o);
    }

    /// Change table: header row "Index / Änderung / Datum / Visum" at the bottom at `y`, above it `rows` rows of 20, from
    /// `x0` to `x1`. Built so that the revisions find their rows (`kxewf::session::titleblock`).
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
    kxmodel::num::fmt_num(v)
}

/// The file header (256 bytes): id like every page of this format, origin kloxy.ai.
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

/// The form as a document.
pub fn build(spec: FormSpec) -> Doc {
    build_preset(&spec.into())
}

/// A form from a preset as a document.
pub fn build_preset(p: &Preset) -> Doc {
    let g = Geo::of(p.paper);
    let count = p.count.clamp(1, 40);
    let dx = (g.out[2] - g.out[0]) / count as f64;
    let p0 = g.out[0] - p.first as f64 * dx;
    let mut head = file_header();
    head.extend_from_slice(
        format!(
            "HEADER\nrelease 1\nnumber 1\nformat {}\ncreate 2026-01-01\nmodify 2026-01-01\nunit pt\nscale 1\nres 101.6\npaper {}\nframe {}\npaths {} {} {} {}\nzero {}\ndate dd.MM.yyyy\ngrid 10pt\nhide\noption grid lines trace break color frame memos\nconnum path\nnorm DIN 40719-2\nbmk man\ncoding UTF8\nEND\nLAYERS 1\nLayer 1\nused 0\nstate std show plot\nname Alle Layer\nEnd\nEND\nOBJECTS 0\nEND\nEOF\n",
            p.paper.format(),
            fmt_list(&g.paper),
            fmt_list(&[g.out[0], g.out[1], g.out[2] - g.out[0], g.out[3] - g.out[1]]),
            fmt(p0),
            fmt(g.zero[1]),
            fmt(dx),
            fmt(dx),
            fmt_list(&g.zero)
        )
        .as_bytes(),
    );
    let mut doc = Doc::parse(&head).expect("eigenes Formular ist gültig");
    let mut pen = Pen { objs: Vec::new() };
    frame(&mut pen, &g, p.first, count, dx);
    match p.title {
        TitleStyle::Band => band(&mut pen, &g),
        TitleStyle::Block => block(&mut pen, &g),
        TitleStyle::Leiste => leiste(&mut pen, &g),
    }
    doc.objects = pen.objs;
    doc.touch();
    doc
}

/// The file name of a preset form: «kloxy.ai A4 hoch Block 0-3.ewp».
pub fn preset_file_name(p: &Preset) -> String {
    format!("kloxy.ai {} {} {}-{}.ewp", p.paper.name(), p.title.name(), p.first, p.first + p.count - 1)
}

/// The form as a file (`.ewp`).
pub fn bytes(spec: FormSpec) -> Vec<u8> {
    build(spec).to_bytes()
}

/// A list area of a form and the lists it is for (by the id of their definition); for none, it is for every list.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AreaFor {
    pub area: kxmodel::form::layout::ListArea,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lists: Vec<String>,
}

/// What a form file cannot hold, kept next to it (`<form>.kxform.json`): its list areas.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FormExtras {
    #[serde(default)]
    pub list_areas: Vec<AreaFor>,
}

impl FormExtras {
    /// The file next to the form `form`.
    pub fn path(form: &std::path::Path) -> std::path::PathBuf {
        form.with_extension("kxform.json")
    }

    /// What is kept next to the form `form`; nothing when there is no file.
    pub fn load(form: &std::path::Path) -> Result<FormExtras, String> {
        let p = Self::path(form);
        match std::fs::read_to_string(&p) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| format!("{}: {e}", p.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(FormExtras::default()),
            Err(e) => Err(format!("{}: {e}", p.display())),
        }
    }

    /// Writes it next to the form `form`; without list areas the file goes.
    pub fn save(&self, form: &std::path::Path) -> Result<(), String> {
        let p = Self::path(form);
        if self.list_areas.is_empty() {
            return match std::fs::remove_file(&p) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", p.display())),
                _ => Ok(()),
            };
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))
    }

    /// The area list `list` is laid out in: the first one for it, else the first one for every list.
    pub fn area_for(&self, list: &str) -> Option<kxmodel::form::layout::ListArea> {
        let bound = self.list_areas.iter().find(|a| a.lists.iter().any(|l| l == list));
        bound.or_else(|| self.list_areas.iter().find(|a| a.lists.is_empty())).map(|a| a.area)
    }
}

/// The own standard form (band, paths 1–8) in the folder `dir`: written if it is not there. Fallback
/// when the company has chosen no form and there is no form folder.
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

/// Frame, field division, path numbers, rows A–F.
fn frame(pen: &mut Pen, g: &Geo, first: i64, n: i64, dx: f64) {
    pen.rect(g.out[0], g.out[1], g.out[2], g.out[3], THICK);
    pen.rect(g.inn[0], g.inn[1], g.inn[2], g.inn[3], THIN);
    for k in 0..n {
        let col = first + k;
        let x0 = g.out[0] + k as f64 * dx;
        let x1 = x0 + dx;
        if k > 0 {
            pen.line(x0, g.inn[3], x0, g.out[3], THIN);
            pen.line(x0, g.out[1], x0, g.inn[1], THIN);
        }
        // oben „Blatt.Pfad“ (füllt das Programm), unten die Pfadnummer
        pen.field("Pge_path", x0 + 4.0, g.inn[3] + 4.0, x1 - x0 - 8.0, SMALL, 1, false);
        pen.text(x0 + 4.0, g.out[1] + 4.0, x1 - x0 - 8.0, &col.to_string(), SMALL, 1, false, false);
    }
    let h = (g.inn[3] - g.inn[1]) / ROWS.len() as f64;
    for (k, r) in ROWS.iter().enumerate() {
        let top = g.inn[3] - k as f64 * h;
        if k > 0 {
            pen.line(g.out[0], top, g.inn[0], top, THIN);
            pen.line(g.inn[2], top, g.out[2], top, THIN);
        }
        let y = top - h / 2.0 - SMALL / 2.0;
        pen.text(g.out[0], y, g.inn[0] - g.out[0], r, SMALL, 1, false, false);
        pen.text(g.inn[2], y, g.out[2] - g.inn[2], r, SMALL, 1, false, false);
    }
    // klein unter dem Rahmen, rechts
    pen.text(g.out[2] - 200.0, g.out[1] - 14.0, 200.0, "kloxy.ai", 8.0, 2, false, true);
}

/// Page number with previous and next page in the cell `x0..x1`, `y0..y1`.
fn sheet_cell(pen: &mut Pen, x0: f64, x1: f64, y0: f64, y1: f64) {
    pen.label(x0, y1, x1 - x0, "Blatt");
    let w = x1 - x0;
    pen.field("Pge_num", x0 + 4.0, (y0 + y1) / 2.0 - HUGE / 2.0 + 2.0, w - 8.0, HUGE, 1, true);
    pen.field("Pge_prv", x0 + 4.0, y0 + 4.0, w / 2.0 - 8.0, LABEL, 0, false);
    pen.field("Pge_nxt", x0 + w / 2.0 + 4.0, y0 + 4.0, w / 2.0 - 8.0, LABEL, 2, false);
}

/// Variant band: full width at the bottom, 88 high.
fn band(pen: &mut Pen, g: &Geo) {
    let (y0, y1) = (g.inn[1], g.inn[1] + 88.0);
    let ym = (y0 + y1) / 2.0;
    pen.line(g.inn[0], y1, g.inn[2], y1, THICK);
    // columns: changes | logo | project | content | plant/location | document kind/approval | date/index | sheet
    let xs = [g.inn[0], g.col(440.0), g.col(580.0), g.col(860.0), g.col(1150.0), g.col(1270.0), g.col(1390.0), g.col(1510.0), g.inn[2]];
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
    pen.line(xs[4], ym, xs[7], ym, THIN);
    pen.label(xs[4], y1, xs[5] - xs[4], "Anlage");
    pen.field("Pge_anl", xs[4] + 4.0, ym + 6.0, xs[5] - xs[4] - 8.0, VALUE, 0, true);
    pen.label(xs[4], ym, xs[5] - xs[4], "Ort");
    pen.field("Pge_ort", xs[4] + 4.0, y0 + 6.0, xs[5] - xs[4] - 8.0, VALUE, 0, true);
    pen.label(xs[5], y1, xs[6] - xs[5], "Dokumentart");
    pen.field(DCC, xs[5] + 4.0, ym + 6.0, xs[6] - xs[5] - 8.0, VALUE, 0, true);
    pen.label(xs[5], ym, xs[6] - xs[5], "Freigabe");
    pen.field(FREE, xs[5] + 4.0, y0 + 6.0, xs[6] - xs[5] - 8.0, SMALL, 0, false);
    pen.label(xs[6], y1, xs[7] - xs[6], "Erstellt");
    pen.field("Pge_cre_dd.MM.yyyy", xs[6] + 4.0, ym + 6.0, xs[7] - xs[6] - 8.0, SMALL, 0, false);
    pen.label(xs[6], ym, xs[7] - xs[6], "Index");
    pen.field("Pge_idx", xs[6] + 4.0, y0 + 6.0, xs[7] - xs[6] - 8.0, VALUE, 0, true);
    sheet_cell(pen, xs[7], xs[8], y0, y1);
}

/// Variant block: 600 × 142 at the bottom right, change table above.
fn block(pen: &mut Pen, g: &Geo) {
    let (x0, x1) = (g.inn[2] - 600.0, g.inn[2]);
    let y0 = g.inn[1];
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
    // bottom: plant | location | document kind | approval | created | index
    let xs = [x0, x0 + 90.0, x0 + 180.0, x0 + 240.0, x0 + 320.0, x0 + 390.0, xl];
    for x in &xs[1..6] {
        pen.line(*x, r[0], *x, r[1], THIN);
    }
    let cells = [("Anlage", "Pge_anl", VALUE), ("Ort", "Pge_ort", VALUE), ("DCC", DCC, VALUE), ("Freigabe", FREE, SMALL), ("Erstellt", "Pge_cre_dd.MM.yyyy", SMALL), ("Index", "Pge_idx", VALUE)];
    for (k, (lab, kind, size)) in cells.into_iter().enumerate() {
        pen.label(xs[k], r[1], xs[k + 1] - xs[k], lab);
        pen.field(kind, xs[k] + 4.0, r[0] + 6.0, xs[k + 1] - xs[k] - 8.0, size, 0, size == VALUE);
    }
}

/// Variant strip: one row, 48 high, over the whole width.
fn leiste(pen: &mut Pen, g: &Geo) {
    let (y0, y1) = (g.inn[1], g.inn[1] + 48.0);
    pen.line(g.inn[0], y1, g.inn[2], y1, THICK);
    let k = (g.inn[2] - g.inn[0]) / 1560.0;
    let cells: [(&str, &str, f64, f64); 9] = [
        ("Projekt", "Pro_0", 280.0 * k, VALUE),
        ("Inhalt", "Pge_tit_0", 300.0 * k, VALUE),
        ("DCC", DCC, 70.0 * k, VALUE),
        ("Freigabe", FREE, 90.0 * k, SMALL),
        ("Anlage", "Pge_anl", 150.0 * k, VALUE),
        ("Ort", "Pge_ort", 130.0 * k, VALUE),
        ("Erstellt", "Pge_cre_dd.MM.yyyy", 110.0 * k, SMALL),
        ("Index", "Pge_idx", 60.0 * k, VALUE),
        ("", "", 180.0 * k, 0.0),
    ];
    let mut x = g.inn[0];
    for (lab, kind, w, size) in cells {
        if kind.is_empty() {
            pen.logo(x + 6.0, y0 + 4.0, w - 12.0, y1 - y0 - 8.0);
        } else {
            pen.label(x, y1, w, lab);
            pen.field(kind, x + 4.0, y0 + 6.0, w - 8.0, size, 0, size == VALUE);
        }
        x += w;
        pen.line(x, y0, x, y1, THIN);
    }
    // Blatt bis zum Rand
    pen.label(x, y1, g.inn[2] - x, "Blatt");
    pen.field("Pge_num", x + 4.0, y0 + 6.0, (g.inn[2] - x) / 2.0 - 8.0, BIG, 0, true);
    pen.field("Pge_prv", x + (g.inn[2] - x) / 2.0, y0 + 20.0, (g.inn[2] - x) / 2.0 - 6.0, LABEL, 2, false);
    pen.field("Pge_nxt", x + (g.inn[2] - x) / 2.0, y0 + 6.0, (g.inn[2] - x) / 2.0 - 6.0, LABEL, 2, false);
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
                assert_eq!(h.paper, [0.0, 0.0, 1680.0, 1188.0]);
                assert_eq!(h.first_path(), division.grid().2, "{spec:?}");
                let kinds: Vec<String> = d.objects.iter().filter(|o| o.raw_kind() == "Feld_lck").filter_map(|o| o.raw_get("kind")).map(|k| k.trim().to_string()).collect();
                for k in ["Pro_0", "Pge_tit_0", "Pge_anl", "Pge_ort", "Pge_num", "Pge_idx", "Pge_path"] {
                    assert!(kinds.iter().any(|x| x == k), "{spec:?} ohne {k}");
                }
                assert_eq!(kinds.iter().filter(|k| *k == "Pge_path").count() as i64, division.grid().3);
                assert!(d.objects.iter().all(|o| o.raw_kind().ends_with("_lck")));
                let form = kxmodel::form::layout::Form::of("", &kxewf::model::sheet(&d));
                assert_eq!(kxmodel::form::required::missing(&form), vec![], "{spec:?}: the title block has every field ISO 7200 asks for");
                // nichts aus fremden Formularen: kein Herstellername im Kopf oder Inhalt
                let s = String::from_utf8_lossy(&b).to_lowercase();
                assert!(!s.contains("straumann") && !s.contains("macschema"), "{spec:?}");
                // die Änderungstabelle wird gefunden (ausser in der schmalen Leiste)
                let rows = kxewf::session::titleblock::change_row_cells(&d).len();
                assert_eq!(rows, if title == TitleStyle::Leiste { 0 } else { 3 }, "{spec:?}");
            }
        }
    }

    #[test]
    fn a_list_takes_the_area_bound_to_it_else_the_one_for_every_list() {
        use kxmodel::form::layout::ListArea;
        let area = |x: f64| ListArea { rect: [x, 100.0, x + 500.0, 1000.0], header_size: 10.0, size: 9.0, header_gap: 20.0, row_height: 12.5 };
        let extras = FormExtras { list_areas: vec![AreaFor { area: area(60.0), lists: vec![] }, AreaFor { area: area(800.0), lists: vec!["klemmen".into()] }] };
        assert_eq!(extras.area_for("klemmen"), Some(area(800.0)));
        assert_eq!(extras.area_for("kabel"), Some(area(60.0)));
        assert_eq!(FormExtras::default().area_for("kabel"), None);
        let dir = std::env::temp_dir().join(format!("kx-extras-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let form = dir.join("F.ewp");
        extras.save(&form).unwrap();
        assert_eq!(FormExtras::path(&form), dir.join("F.kxform.json"));
        assert_eq!(FormExtras::load(&form).unwrap(), extras);
        FormExtras::default().save(&form).unwrap();
        assert!(!FormExtras::path(&form).exists(), "without areas the file goes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_a4_portrait_preset_has_its_paths_and_a_full_title_block() {
        let p = Preset { paper: Paper::A4Portrait, title: TitleStyle::Block, first: 1, count: 4 };
        let d = build_preset(&p);
        let h = d.header();
        assert_eq!(h.paper, [0.0, 0.0, 840.0, 1188.0]);
        assert_eq!((h.first_path(), h.path_width()), (1, 190.0));
        let m = kxewf::model::sheet(&d);
        let form = kxmodel::form::layout::Form::of("A4", &m);
        assert_eq!(form.zones.count, 4);
        assert!(!form.title_block.fields.is_empty() && form.title_block.fields.iter().all(|f| f.rect[0] >= 60.0 && f.rect[2] <= 780.0), "the title block lies on the sheet");
        assert!(
            kxmodel::form::required::missing(&form).iter().all(|f| matches!(
                f,
                kxmodel::form::required::TitleField::DocumentType
                    | kxmodel::form::required::TitleField::Approver
                    | kxmodel::form::required::TitleField::Creator
                    | kxmodel::form::required::TitleField::Identifier
            )),
            "{:?}",
            kxmodel::form::required::missing(&form)
        );
        assert_eq!(preset_file_name(&p), "kloxy.ai A4 hoch Block 1-4.ewp");
        let band = build_preset(&Preset { title: TitleStyle::Band, ..p });
        assert!(band.objects.iter().all(|o| o.bbox().is_none_or(|b| b[0] >= 0.0 && b[2] <= 840.0 + 0.5)), "the band fits the narrow sheet");
    }
}
