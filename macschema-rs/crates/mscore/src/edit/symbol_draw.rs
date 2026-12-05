//! Zeichenfläche des Symbol-Editors: die Formen eines Symbols lesen ([`symbol_draw`]) und als [`DrawShape`] in ein
//! Symbol zurückschreiben. Gehört zu `symbol_edit.rs` (Speichern, Ändern, Löschen, Befehl `sym.edit`); alle
//! öffentlichen Namen gibt `symbol_edit` weiter aus.

use crate::edit::symbol_edit::*;
use crate::workspace::Workspace;
use msformat::draw::{stream_prims, Prim};
use msformat::library::{Library, SymbolFile};
use msformat::raw::Line;
use msformat::style::Attr;
use msformat::symdraw::{parse_shapes, shape_lines, Pen, Shape, ShapeKind};
use msformat::symwrite::{spec_from_file, SymbolSpec};
use serde::{Deserialize, Serialize};
use std::path::Path;

// ------------------------------------------------------------------ Zeichenfläche

/// Eine Form der Zeichnung, wie die Zeichenfläche sie zeigt und zurückgibt. Koordinaten wie im Symbol: Einheit pt,
/// Ursprung = Einfügepunkt, y zeigt nach oben.
///
/// * `line`: `nums` = x1 y1 x2 y2; `rect`, `oval`: x y b h (untere linke Ecke); `text`: x y b h der Textbox, dazu `text`, `size`.
/// * `other` (Bogen, Vieleck, Kurve, abgerundetes Rechteck, Punkt): nur zum Anzeigen (`pts`) und Verschieben (`dx`, `dy`).
/// * `src`: Nummer der Form in der geladenen Zeichnung; `None`: neu. Eine Form mit `src` behält alles, was die Zeichenfläche
///   nicht kennt (Linienart, Farben …); gespeichert wird in der Reihenfolge der Liste.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct DrawShape {
    pub src: Option<usize>,
    pub kind: String,
    /// Befehl einer `other`-Form (`Arc`, `Poly` …)
    pub other: String,
    pub nums: Vec<f64>,
    pub text: String,
    pub size: f64,
    pub width: f64,
    pub dashed: bool,
    pub filled: bool,
    /// Linienzug zum Zeichnen einer `other`-Form (nur Anzeige)
    pub pts: Vec<[f64; 2]>,
    pub closed: bool,
    /// Verschiebung einer `other`-Form seit dem Laden
    pub dx: f64,
    pub dy: f64,
}

/// Ein Textfeld des Symbols (Kennzeichen, Typ …): die Zeichenfläche zeigt es als Kasten, setzt und verschiebt es.
/// `src`: Nummer des Felds im geladenen Symbol (sein Stil bleibt); `None`: neu.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct DrawField {
    pub kind: String,
    pub rect: [f64; 4],
    pub size: f64,
    pub just: i32,
    pub sample: String,
    pub src: Option<usize>,
}

/// Die Zeichnung eines Symbols für die Zeichenfläche.
#[derive(Serialize, Clone, Debug)]
pub struct SymbolDraw {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// Artikelgruppe (`<K3L-10>`)
    pub typ: String,
    pub frame: [f64; 4],
    pub shapes: Vec<DrawShape>,
    pub pins: Vec<PinInput>,
    pub fields: Vec<DrawField>,
    /// Rohr-/Kanalanschlüsse (nur Anzeige)
    pub ports: Vec<[f64; 2]>,
}

fn text_of(s: &Shape) -> String {
    s.lines.get(1).and_then(|l| l.payload.as_ref()).map(|p| msformat::text::payload_to_display(&msformat::text::decode(p))).unwrap_or_default()
}

fn draw_of(k: usize, s: &Shape) -> DrawShape {
    let pen = s.pen();
    let mut d = DrawShape { src: Some(k), width: pen.width, dashed: pen.dashed, filled: pen.filled, ..Default::default() };
    match &s.kind {
        ShapeKind::Line | ShapeKind::Rect | ShapeKind::Oval | ShapeKind::Text => {
            d.kind = match s.kind {
                ShapeKind::Line => "line",
                ShapeKind::Rect => "rect",
                ShapeKind::Oval => "oval",
                _ => "text",
            }
            .into();
            d.nums = s.nums();
            if s.kind == ShapeKind::Text {
                d.text = text_of(s);
                d.size = s.style.num(Attr::Tsize).unwrap_or(12.0);
                d.filled = false;
            }
        }
        ShapeKind::Other(_) if s.is_poly() => {
            d.kind = "poly".into();
            let mut pts = s.points();
            d.closed = pts.len() > 2 && pts.first() == pts.last();
            if d.closed {
                pts.pop();
            }
            d.pts = pts;
            let b = s.bbox();
            d.nums = vec![b[0], b[1], b[2] - b[0], b[3] - b[1]];
        }
        ShapeKind::Other(_) if s.is_arc() && s.nums().len() >= 6 => {
            d.kind = "arc".into();
            d.nums = s.nums()[..6].to_vec();
            d.filled = false;
        }
        ShapeKind::Other(name) => {
            d.kind = "other".into();
            d.other = name.clone();
            let b = s.bbox();
            d.nums = vec![b[0], b[1], b[2] - b[0], b[3] - b[1]];
            let mut lines = vec![Line::new("stream")];
            lines.extend(shape_lines(std::slice::from_ref(s)));
            let mut prims = Vec::new();
            stream_prims(&lines, [0.0, 0.0], &mut prims);
            if let Some(Prim::Path { pts, closed, fill, .. }) = prims.into_iter().find(|p| matches!(p, Prim::Path { .. })) {
                d.pts = pts;
                d.closed = closed;
                d.filled = fill.is_some();
            }
        }
    }
    d
}

/// Spezifikation eines Symbols: aus der genannten Bibliothek, sonst aus allen.
fn load_spec(w: &mut Workspace, id: &str, library: Option<&str>) -> Result<SymbolSpec, String> {
    if let Some(root) = library.map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(path) = Library::open(Path::new(root)).find(id) {
            return SymbolFile::load(&path).map(|s| spec_from_file(&s)).map_err(|e| format!("Symbol {id} nicht lesbar: {e}"));
        }
    }
    spec_of_source(w, id)
}

/// Zeichnung, Anschlüsse und Felder eines Symbols für die Zeichenfläche.
pub fn symbol_draw(w: &mut Workspace, id: &str, library: Option<&str>) -> Result<SymbolDraw, String> {
    guard_library(w, library.unwrap_or(""))?;
    let id = id.trim();
    let spec = load_spec(w, id, library)?;
    Ok(draw_of_spec(id, &spec))
}

/// Vorlage einer Art für die Zeichenfläche (Menü «Neu»): Zeichnung, Anschlüsse und Felder, ohne Kennung.
pub fn template_draw(key: &str, letter: &str) -> Result<SymbolDraw, String> {
    let spec = msproject::symkinds::template(key, letter).ok_or_else(|| format!("Unbekannte Vorlage „{key}“."))?;
    Ok(draw_of_spec("", &spec))
}

fn draw_of_spec(id: &str, spec: &SymbolSpec) -> SymbolDraw {
    let shapes = spec.shapes.clone().unwrap_or_else(|| parse_shapes(&spec.raw_stream));
    SymbolDraw {
        id: if spec.id.is_empty() { id.to_string() } else { spec.id.clone() },
        name: spec.name.clone(),
        kind: spec.kind.clone(),
        typ: spec.typ.clone(),
        frame: spec.frame,
        shapes: shapes.iter().enumerate().map(|(k, s)| draw_of(k, s)).collect(),
        pins: spec.pins.iter().enumerate().map(|(k, p)| PinInput { name: p.name.clone(), x: p.pt[0], y: p.pt[1], src: Some(k) }).collect(),
        fields: spec.fields.iter().enumerate().map(|(k, f)| DrawField { kind: f.kind.clone(), rect: f.rect, size: f.size, just: f.just, sample: f.sample.clone(), src: Some(k) }).collect(),
        ports: spec.ports.clone(),
    }
}

fn same_pen(a: Pen, b: Pen) -> bool {
    (a.width - b.width).abs() < 1e-9 && a.dashed == b.dashed && a.filled == b.filled
}

/// Form aus der Eingabe der Zeichenfläche; `old` ist die geladene Zeichnung (für `src`).
fn build_shape(d: &DrawShape, old: &[Shape]) -> Result<Shape, String> {
    let base = match d.src {
        Some(i) => Some(old.get(i).ok_or_else(|| format!("Form {i} gibt es in der Zeichnung nicht (das Symbol hat sich geändert: neu öffnen)."))?),
        None => None,
    };
    let n = &d.nums;
    if n.iter().any(|v| !v.is_finite()) || !d.size.is_finite() || !d.width.is_finite() || !d.dx.is_finite() || !d.dy.is_finite() {
        return Err("Eine Zahl der Zeichnung ist ungültig.".into());
    }
    let need = |k: usize| if n.len() >= k { Ok(()) } else { Err(format!("Die Form „{}“ braucht {k} Zahlen.", d.kind)) };
    // Breite 0 (Haarlinie) ist gültig: eine vorhandene Form behält ihre Breite, wenn keine positive genannt ist
    let width = if d.width > 0.0 { d.width } else { base.map(|b| b.pen().width).unwrap_or(1.0) };
    let pen = Pen { width, dashed: d.dashed, filled: d.filled };
    let want = match d.kind.as_str() {
        "line" => Some(ShapeKind::Line),
        "rect" => Some(ShapeKind::Rect),
        "oval" => Some(ShapeKind::Oval),
        _ => None,
    };
    if let Some(kind) = want {
        need(4)?;
        if let Some(b) = base.filter(|b| b.kind == kind) {
            let mut s = b.clone();
            s.set_nums(&n[..4]);
            if !same_pen(pen, b.pen()) {
                s.set_pen(pen);
            }
            return Ok(s);
        }
        return Ok(match kind {
            ShapeKind::Line => Shape::line([n[0], n[1]], [n[2], n[3]], pen),
            ShapeKind::Rect => Shape::rect([n[0], n[1]], [n[0] + n[2], n[1] + n[3]], pen),
            _ => Shape::oval([n[0], n[1]], [n[0] + n[2], n[1] + n[3]], pen),
        });
    }
    match d.kind.as_str() {
        "text" => {
            need(4)?;
            if d.text.trim().is_empty() {
                return Err("Ein Text in der Zeichnung darf nicht leer sein.".into());
            }
            let size = if d.size > 0.0 { d.size } else { 12.0 };
            match base.filter(|b| b.kind == ShapeKind::Text) {
                Some(b) if text_of(b) == d.text && (b.style.num(Attr::Tsize).unwrap_or(12.0) - size).abs() < 1e-9 => {
                    let mut s = b.clone();
                    s.set_nums(&n[..4]);
                    Ok(s)
                }
                Some(b) => {
                    let mut s = Shape::text([n[0], n[1]], &d.text, size);
                    s.style = b.style.clone();
                    s.style.set(Attr::Tsize, &msformat::num::fmt_num(size));
                    Ok(s)
                }
                None => Ok(Shape::text([n[0], n[1]], &d.text, size)),
            }
        }
        "poly" => {
            if d.pts.len() < 2 || d.pts.iter().flatten().any(|v| !v.is_finite()) {
                return Err("Ein Vieleck braucht mindestens zwei gültige Punkte.".into());
            }
            match base.filter(|b| b.is_poly()) {
                Some(b) => {
                    let mut s = b.clone();
                    s.set_points(&d.pts, d.closed);
                    if !same_pen(pen, b.pen()) {
                        s.set_pen(pen);
                    }
                    Ok(s)
                }
                None => Ok(Shape::poly(&d.pts, d.closed, pen)),
            }
        }
        "arc" => {
            need(6)?;
            if n[2] <= 0.0 || n[3] <= 0.0 {
                return Err("Ein Bogen braucht Breite und Höhe.".into());
            }
            let p = Pen { filled: false, ..pen };
            match base.filter(|b| b.is_arc()) {
                Some(b) => {
                    let mut s = b.clone();
                    s.set_nums(&n[..6]);
                    if !same_pen(p, b.pen()) {
                        s.set_pen(p);
                    }
                    Ok(s)
                }
                None => Ok(Shape::arc([n[0], n[1], n[2], n[3]], n[4], n[5], p)),
            }
        }
        "other" => {
            let b = base.ok_or_else(|| "Kurven und abgerundete Rechtecke lassen sich in der Zeichenfläche nicht neu anlegen.".to_string())?;
            let mut s = b.clone();
            if d.dx != 0.0 || d.dy != 0.0 {
                s.translate(d.dx, d.dy);
            }
            Ok(s)
        }
        k => Err(format!("Unbekannte Form „{k}“ (line, rect, oval, text, poly, arc, other).")),
    }
}

/// Setzt die Zeichnung des Symbols aus der Zeichenfläche; der Rahmen umschliesst Formen, Felder und Anschlüsse.
pub(crate) fn apply_draw(spec: &mut SymbolSpec, draw: &[DrawShape]) -> Result<(), String> {
    let old = spec.shapes.clone().unwrap_or_else(|| parse_shapes(&spec.raw_stream));
    let shapes: Vec<Shape> = draw.iter().map(|d| build_shape(d, &old)).collect::<Result<_, _>>()?;
    let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut add = |b: [f64; 4]| bb = [bb[0].min(b[0]), bb[1].min(b[1]), bb[2].max(b[2]), bb[3].max(b[3])];
    for s in &shapes {
        let b = s.bbox();
        if b != [0.0; 4] {
            add(b);
        }
    }
    for f in &spec.fields {
        add([f.rect[0], f.rect[1], f.rect[0] + f.rect[2], f.rect[1] + f.rect[3]]);
    }
    let drawing = if bb[0] > bb[2] { [-10.0, -10.0, 20.0, 20.0] } else { [bb[0], bb[1], bb[2] - bb[0], bb[3] - bb[1]] };
    spec.raw_stream.clear();
    spec.shapes = Some(shapes);
    spec.frame = drawing;
    spec.fit_frame(drawing);
    Ok(())
}
