//! The canvas of the symbol editor: the drawing of a symbol definition as [`DrawShape`]s and back. Part of
//! `symbol_edit` (saving, changing, deleting, command `sym.edit`), which passes on every public name.

use crate::edit::symbol_edit::*;
use crate::workspace::Workspace;
use kxmodel::draw::Prim;
use kxmodel::library::Library;
use kxmodel::symbol::{Area, Filling, Form, Graphic, Look, Paint, SymbolDefinition};
use kxmodel::Field;
use serde::{Deserialize, Serialize};
use std::path::Path;

// ------------------------------------------------------------------ canvas

/// A shape of the drawing as the canvas shows it and gives it back. Coordinates as in the symbol: unit pt, origin =
/// insertion point, y up.
///
/// * `line`: `nums` = x1 y1 x2 y2; `rect`, `oval`: x y w h (lower left corner); `text`: x y w h of the text box, with
///   `text`, `size`.
/// * `poly`: points `pts`, `closed`; `arc`: x y w h of the ellipse, start and sweep in degrees.
/// * `other` (rounded rectangle, curve, dot, cabinet component; its form in `other`): only shown (`pts`) and moved
///   (`dx`, `dy`).
/// * `src`: number of the shape in the loaded drawing; `None`: new. A shape with `src` keeps what the canvas does not
///   know (colours, line ends …); the drawing is saved in the order of the list.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct DrawShape {
    pub src: Option<usize>,
    pub kind: String,
    /// form of an `other` shape (`round_rect`, `bezier`, `spline`, `dot`, `component`)
    pub other: String,
    pub nums: Vec<f64>,
    pub text: String,
    pub size: f64,
    pub width: f64,
    pub dashed: bool,
    pub filled: bool,
    /// polyline that shows an `other` shape (display only)
    pub pts: Vec<[f64; 2]>,
    pub closed: bool,
    /// how far an `other` shape moved since it was loaded
    pub dx: f64,
    pub dy: f64,
}

/// A text field of the symbol (tag, type …): the canvas shows it as a box, sets and moves it. `src`: number of the field
/// in the loaded symbol (its look stays); `None`: new.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct DrawField {
    pub field: Field,
    pub rect: [f64; 4],
    pub size: f64,
    pub just: i32,
    pub sample: String,
    pub src: Option<usize>,
}

impl Default for DrawField {
    fn default() -> Self {
        DrawField { field: Field::Tag, rect: [0.0, 0.0, 60.0, 12.0], size: 12.0, just: 0, sample: String::new(), src: None }
    }
}

/// The drawing of a symbol for the canvas.
#[derive(Serialize, Clone, Debug)]
pub struct SymbolDraw {
    pub id: String,
    pub name: String,
    pub kind: SymbolKind,
    /// article group (`<K3L-10>`)
    pub typ: String,
    pub frame: [f64; 4],
    pub shapes: Vec<DrawShape>,
    pub pins: Vec<PinInput>,
    pub fields: Vec<DrawField>,
    /// pipe and duct connection points (display only)
    pub ports: Vec<[f64; 2]>,
}

/// Line width of a graphic; 0 is the thinnest line.
fn width_of(g: &Graphic) -> f64 {
    g.look.width.unwrap_or(1.0)
}

fn dashed_of(g: &Graphic) -> bool {
    g.look.dash.as_ref().is_some_and(|d| !d.is_empty())
}

fn filled_of(g: &Graphic) -> bool {
    g.look.fill.as_ref().is_some_and(|f| *f != Filling::Clear)
}

/// Dash pattern of a dashed line.
const DASH: [f64; 2] = [5.0, 3.0];

/// The pen of the canvas: line width, dashed, filled.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pen {
    width: f64,
    dashed: bool,
    filled: bool,
}

impl Pen {
    fn of(g: &Graphic) -> Pen {
        Pen { width: width_of(g), dashed: dashed_of(g), filled: filled_of(g) }
    }

    fn same(self, o: Pen) -> bool {
        (self.width - o.width).abs() < 1e-9 && self.dashed == o.dashed && self.filled == o.filled
    }

    /// The look of a new shape: solid or dashed, round ends and corners, an area filled or not.
    fn look(self, area: bool) -> Look {
        let mut l = Look { dash: Some(if self.dashed { DASH.to_vec() } else { Vec::new() }), cap: Some(1), join: Some(1), width: Some(self.width), stroke: Some(Paint::Auto), ..Default::default() };
        if area {
            l.fill = Some(if self.filled { Filling::Solid } else { Filling::Clear });
            l.fill_color = Some(Paint::Auto);
            l.rotate = Some(0.0);
        }
        l
    }

    /// Sets the pen on a shape; only areas take the filling.
    fn apply(self, g: &mut Graphic) {
        g.look.width = Some(self.width);
        g.look.dash = Some(if self.dashed { DASH.to_vec() } else { Vec::new() });
        if matches!(g.form, Form::Rect { .. } | Form::Oval { .. } | Form::Poly { .. }) {
            g.look.fill = Some(if self.filled { Filling::Solid } else { Filling::Clear });
            if self.filled && g.look.fill_color.is_none() {
                g.look.fill_color = Some(Paint::Auto);
            }
        }
    }
}

fn shape(form: Form, look: Look) -> Graphic {
    Graphic { form, radius: None, look }
}

/// A new shape drawn with a line of 1 pt, an area filled or not.
pub(crate) fn plain_shape(form: Form, filled: bool) -> Graphic {
    let area = !matches!(form, Form::Line { .. });
    shape(form, Pen { width: 1.0, dashed: false, filled }.look(area))
}

/// A new text with its lower left corner at `at`, in a box as wide as its longest line.
pub(crate) fn new_text(at: [f64; 2], text: &str, size: f64) -> Graphic {
    let (w, h) = kxmodel::new_text_box(text, size);
    let look = Look { font: Some("Helvetica".into()), face: Some(0), size: Some(size), just: Some(0), color: Some(Paint::Auto), rotate: Some(0.0), ..Default::default() };
    shape(Form::Text { area: [at[0], at[1], w, h], text: text.into() }, look)
}

fn text_size(g: &Graphic) -> f64 {
    g.look.size.unwrap_or(12.0)
}

/// A rectangle from two opposite corners in any order.
pub(crate) fn norm_area(a: [f64; 2], b: [f64; 2]) -> Area {
    [a[0].min(b[0]), a[1].min(b[1]), (a[0] - b[0]).abs(), (a[1] - b[1]).abs()]
}

fn bounds_box(b: [f64; 4]) -> Vec<f64> {
    vec![b[0], b[1], b[2] - b[0], b[3] - b[1]]
}

/// Points of a polygon as the definition keeps them: a closed one repeats its first point at the end.
fn poly_points(pts: &[[f64; 2]], closed: bool) -> Vec<[f64; 2]> {
    let mut all = pts.to_vec();
    if closed && pts.len() > 2 && pts.first() != pts.last() {
        all.push(pts[0]);
    }
    all
}

/// The name of a form the canvas only shows.
fn other_name(f: &Form) -> &'static str {
    match f {
        Form::RoundRect { .. } => "round_rect",
        Form::Bezier { .. } => "bezier",
        Form::Spline { .. } => "spline",
        Form::Dot { .. } => "dot",
        Form::Component { .. } => "component",
        _ => "",
    }
}

fn draw_of(k: usize, g: &Graphic) -> DrawShape {
    let mut d = DrawShape { src: Some(k), width: width_of(g), dashed: dashed_of(g), filled: filled_of(g), ..Default::default() };
    match &g.form {
        Form::Line { from, to } => {
            d.kind = "line".into();
            d.nums = vec![from[0], from[1], to[0], to[1]];
        }
        Form::Rect { area } | Form::Oval { area } => {
            d.kind = if matches!(g.form, Form::Rect { .. }) { "rect" } else { "oval" }.into();
            d.nums = area.to_vec();
        }
        Form::Text { area, text } => {
            d.kind = "text".into();
            d.nums = area.to_vec();
            d.text = text.clone();
            d.size = text_size(g);
            d.filled = false;
        }
        Form::Poly { points } => {
            d.kind = "poly".into();
            let mut pts = points.clone();
            d.closed = pts.len() > 2 && pts.first() == pts.last();
            if d.closed {
                pts.pop();
            }
            d.pts = pts;
            d.nums = bounds_box(g.bounds());
        }
        Form::Arc { area, start, sweep } => {
            d.kind = "arc".into();
            d.nums = vec![area[0], area[1], area[2], area[3], *start, *sweep];
            d.filled = false;
        }
        f => {
            d.kind = "other".into();
            d.other = other_name(f).into();
            d.nums = bounds_box(g.bounds());
            // the outline as the format draws it
            let alone = SymbolDefinition { drawing: vec![g.clone()], frame: [0.0, 0.0, 1.0, 1.0], ..Default::default() };
            if let Some(Prim::Path { pts, closed, fill, .. }) = kxadapter::ewf::symbol_prims(&alone, [0.0, 0.0], &[]).into_iter().find(|p| matches!(p, Prim::Path { .. })) {
                d.pts = pts;
                d.closed = closed;
                d.filled = fill.is_some();
            }
        }
    }
    d
}

/// The definition of a symbol: from the named library, else from all.
pub(crate) fn load_definition(w: &mut Workspace, id: &str, library: Option<&str>) -> Result<SymbolDefinition, String> {
    if let Some(root) = library.map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(path) = Library::open(Path::new(root)).find(id) {
            return kxadapter::ewf::read_library_symbol(&path).map_err(|e| format!("Symbol {id} nicht lesbar: {e}"));
        }
    }
    definition_of_source(w, id)
}

/// Drawing, pins and fields of a symbol for the canvas.
pub fn symbol_draw(w: &mut Workspace, id: &str, library: Option<&str>) -> Result<SymbolDraw, String> {
    guard_library(w, library.unwrap_or(""))?;
    let id = id.trim();
    let def = load_definition(w, id, library)?;
    Ok(draw_of_definition(id, &def))
}

/// The template of a kind for the canvas (menu «Neu»): drawing, pins and fields, without an id.
pub fn template_draw(key: &str, letter: &str) -> Result<SymbolDraw, String> {
    let def = kxsdk::api::symbols::kinds::template(key, letter).ok_or_else(|| format!("Unbekannte Vorlage „{key}“."))?;
    Ok(draw_of_definition("", &def))
}

fn draw_of_definition(id: &str, def: &SymbolDefinition) -> SymbolDraw {
    SymbolDraw {
        id: if def.id.is_empty() { id.to_string() } else { def.id.clone() },
        name: def.name.clone(),
        kind: SymbolKind::of(def),
        typ: def.article_group.clone(),
        frame: def.frame,
        shapes: def.drawing.iter().enumerate().map(|(k, g)| draw_of(k, g)).collect(),
        pins: pin_inputs(def),
        fields: def
            .fields
            .iter()
            .enumerate()
            .map(|(k, f)| DrawField {
                field: f.field.clone(),
                rect: f.lettering.area,
                size: f.lettering.look.size.unwrap_or(12.0),
                just: f.lettering.look.just.map(i32::from).unwrap_or(0),
                sample: f.sample.clone(),
                src: Some(k),
            })
            .collect(),
        ports: def.ports.iter().map(|p| p.at).collect(),
    }
}

/// Moves the numbers `n` of an area, a line or an arc into the shape.
fn set_nums(g: &mut Graphic, n: &[f64]) {
    match &mut g.form {
        Form::Line { from, to } => {
            *from = [n[0], n[1]];
            *to = [n[2], n[3]];
        }
        Form::Rect { area } | Form::Oval { area } | Form::Text { area, .. } => *area = [n[0], n[1], n[2], n[3]],
        Form::Arc { area, start, sweep } if n.len() >= 6 => {
            *area = [n[0], n[1], n[2], n[3]];
            *start = n[4];
            *sweep = n[5];
        }
        _ => {}
    }
}

/// A shape from the canvas; `old` is the loaded drawing (for `src`).
fn build_shape(d: &DrawShape, old: &[Graphic]) -> Result<Graphic, String> {
    let base = match d.src {
        Some(i) => Some(old.get(i).ok_or_else(|| format!("Form {i} gibt es in der Zeichnung nicht (das Symbol hat sich geändert: neu öffnen)."))?),
        None => None,
    };
    let n = &d.nums;
    if n.iter().any(|v| !v.is_finite()) || !d.size.is_finite() || !d.width.is_finite() || !d.dx.is_finite() || !d.dy.is_finite() {
        return Err("Eine Zahl der Zeichnung ist ungültig.".into());
    }
    let need = |k: usize| if n.len() >= k { Ok(()) } else { Err(format!("Die Form „{}“ braucht {k} Zahlen.", d.kind)) };
    // width 0 (hairline) is valid: a loaded shape keeps its width unless a positive one is given
    let width = if d.width > 0.0 { d.width } else { base.map(width_of).unwrap_or(1.0) };
    let pen = Pen { width, dashed: d.dashed, filled: d.filled };
    // a loaded shape of the same form keeps its look and changes only what the canvas gives
    let keep = |same: fn(&Form) -> bool, pen: Pen, n: &[f64]| {
        base.filter(|b| same(&b.form)).map(|b| {
            let mut g = b.clone();
            set_nums(&mut g, n);
            if !pen.same(Pen::of(b)) {
                pen.apply(&mut g);
            }
            g
        })
    };
    match d.kind.as_str() {
        "line" => {
            need(4)?;
            Ok(keep(|f| matches!(f, Form::Line { .. }), pen, n).unwrap_or_else(|| shape(Form::Line { from: [n[0], n[1]], to: [n[2], n[3]] }, pen.look(false))))
        }
        "rect" => {
            need(4)?;
            Ok(keep(|f| matches!(f, Form::Rect { .. }), pen, n).unwrap_or_else(|| shape(Form::Rect { area: norm_area([n[0], n[1]], [n[0] + n[2], n[1] + n[3]]) }, pen.look(true))))
        }
        "oval" => {
            need(4)?;
            Ok(keep(|f| matches!(f, Form::Oval { .. }), pen, n).unwrap_or_else(|| shape(Form::Oval { area: norm_area([n[0], n[1]], [n[0] + n[2], n[1] + n[3]]) }, pen.look(true))))
        }
        "text" => {
            need(4)?;
            if d.text.trim().is_empty() {
                return Err("Ein Text in der Zeichnung darf nicht leer sein.".into());
            }
            let size = if d.size > 0.0 { d.size } else { 12.0 };
            match base.filter(|b| matches!(b.form, Form::Text { .. })) {
                Some(b) if matches!(&b.form, Form::Text { text, .. } if *text == d.text) && (text_size(b) - size).abs() < 1e-9 => {
                    let mut g = b.clone();
                    set_nums(&mut g, &n[..4]);
                    Ok(g)
                }
                Some(b) => {
                    let mut g = new_text([n[0], n[1]], &d.text, size);
                    g.look = Look { size: Some(size), ..b.look.clone() };
                    Ok(g)
                }
                None => Ok(new_text([n[0], n[1]], &d.text, size)),
            }
        }
        "poly" => {
            if d.pts.len() < 2 || d.pts.iter().flatten().any(|v| !v.is_finite()) {
                return Err("Ein Vieleck braucht mindestens zwei gültige Punkte.".into());
            }
            let points = poly_points(&d.pts, d.closed);
            match base.filter(|b| matches!(b.form, Form::Poly { .. })) {
                Some(b) => {
                    let mut g = b.clone();
                    g.form = Form::Poly { points };
                    if !pen.same(Pen::of(b)) {
                        pen.apply(&mut g);
                    }
                    Ok(g)
                }
                None => Ok(shape(Form::Poly { points }, pen.look(true))),
            }
        }
        "arc" => {
            need(6)?;
            if n[2] <= 0.0 || n[3] <= 0.0 {
                return Err("Ein Bogen braucht Breite und Höhe.".into());
            }
            let p = Pen { filled: false, ..pen };
            Ok(keep(|f| matches!(f, Form::Arc { .. }), p, &n[..6]).unwrap_or_else(|| shape(Form::Arc { area: [n[0], n[1], n[2], n[3]], start: n[4], sweep: n[5] }, p.look(true))))
        }
        "other" => {
            let b = base.ok_or_else(|| "Kurven und abgerundete Rechtecke lassen sich in der Zeichenfläche nicht neu anlegen.".to_string())?;
            let mut g = b.clone();
            if d.dx != 0.0 || d.dy != 0.0 {
                g.translate(d.dx, d.dy);
            }
            Ok(g)
        }
        k => Err(format!("Unbekannte Form „{k}“ (line, rect, oval, text, poly, arc, other).")),
    }
}

/// Sets the drawing of the symbol from the canvas; the frame encloses shapes, fields and pins. An unchanged drawing keeps
/// the frame as it was read.
pub(crate) fn apply_draw(def: &mut SymbolDefinition, draw: &[DrawShape]) -> Result<(), String> {
    let shapes: Vec<Graphic> = draw.iter().map(|d| build_shape(d, &def.drawing)).collect::<Result<_, _>>()?;
    if shapes == def.drawing {
        return Ok(());
    }
    let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut add = |b: [f64; 4]| bb = [bb[0].min(b[0]), bb[1].min(b[1]), bb[2].max(b[2]), bb[3].max(b[3])];
    for g in &shapes {
        let b = g.bounds();
        if b != [0.0; 4] {
            add(b);
        }
    }
    for f in &def.fields {
        let r = f.lettering.area;
        add([r[0], r[1], r[0] + r[2], r[1] + r[3]]);
    }
    let drawing = if bb[0] > bb[2] { [-10.0, -10.0, 20.0, 20.0] } else { [bb[0], bb[1], bb[2] - bb[0], bb[3] - bb[1]] };
    def.drawing = shapes;
    fit_frame(def, drawing);
    Ok(())
}

/// The frame around the drawing's box `drawing` and the pins and ports of the symbol.
pub(crate) fn fit_frame(def: &mut SymbolDefinition, drawing: [f64; 4]) {
    let mut bb = [drawing[0], drawing[1], drawing[0] + drawing[2], drawing[1] + drawing[3]];
    for p in def.pins.iter().map(|p| p.at).chain(def.ports.iter().map(|p| p.at)) {
        bb = [bb[0].min(p[0] - 2.0), bb[1].min(p[1] - 2.0), bb[2].max(p[0] + 2.0), bb[3].max(p[1] + 2.0)];
    }
    def.frame = [bb[0], bb[1], bb[2] - bb[0], bb[3] - bb[1]];
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(width: f64) -> Graphic {
        shape(Form::Line { from: [0.0, 0.0], to: [10.0, 0.0] }, Pen { width, dashed: false, filled: false }.look(false))
    }

    #[test]
    fn a_loaded_shape_keeps_its_look_unless_the_pen_changes() {
        let mut old = line(0.0);
        old.look.stroke = Some(Paint::Rgb(255, 0, 0));
        let mut d = draw_of(0, &old);
        assert_eq!((d.kind.as_str(), d.width), ("line", 0.0));
        d.nums = vec![0.0, 0.0, 20.0, 5.0];
        let g = build_shape(&d, std::slice::from_ref(&old)).unwrap();
        assert_eq!((g.look.clone(), g.form.clone()), (old.look.clone(), Form::Line { from: [0.0, 0.0], to: [20.0, 5.0] }), "a hairline stays a hairline, the colour stays");
        d.dashed = true;
        let g = build_shape(&d, std::slice::from_ref(&old)).unwrap();
        assert!(dashed_of(&g) && g.look.stroke == Some(Paint::Rgb(255, 0, 0)));
    }

    #[test]
    fn new_shapes_take_the_pen_and_a_text_its_box() {
        let rect = DrawShape { kind: "rect".into(), nums: vec![10.0, 10.0, -10.0, -20.0], width: 0.5, filled: true, ..Default::default() };
        let g = build_shape(&rect, &[]).unwrap();
        assert_eq!(g.form, Form::Rect { area: [0.0, -10.0, 10.0, 20.0] });
        assert!(filled_of(&g) && width_of(&g) == 0.5 && !dashed_of(&g));
        let text = DrawShape { kind: "text".into(), nums: vec![1.0, 2.0, 0.0, 0.0], text: "M".into(), size: 10.0, ..Default::default() };
        let g = build_shape(&text, &[]).unwrap();
        assert!(matches!(&g.form, Form::Text { area, text } if area[0] == 1.0 && area[2] > 0.0 && area[3] == 10.0 && text == "M"), "{g:?}");
        let poly = DrawShape { kind: "poly".into(), pts: vec![[0.0, 0.0], [10.0, 0.0], [5.0, 5.0]], closed: true, ..Default::default() };
        let g = build_shape(&poly, &[]).unwrap();
        assert_eq!(g.form, Form::Poly { points: vec![[0.0, 0.0], [10.0, 0.0], [5.0, 5.0], [0.0, 0.0]] });
        let back = draw_of(0, &g);
        assert!(back.closed && back.pts.len() == 3);
        assert!(build_shape(&DrawShape { kind: "other".into(), ..Default::default() }, &[]).is_err(), "curves are not made on the canvas");
    }

    #[test]
    fn a_curve_is_shown_as_a_path_and_moves() {
        let curve = shape(Form::Bezier { points: vec![[0.0, 0.0], [5.0, 10.0], [10.0, 10.0], [15.0, 0.0]] }, Pen { width: 1.0, dashed: false, filled: false }.look(true));
        let d = draw_of(0, &curve);
        assert_eq!((d.kind.as_str(), d.other.as_str()), ("other", "bezier"));
        assert!(d.pts.len() >= 2, "{d:?}");
        let moved = build_shape(&DrawShape { dx: 1.0, dy: -1.0, ..d }, std::slice::from_ref(&curve)).unwrap();
        assert_eq!(moved.bounds(), [1.0, -1.0, 16.0, 9.0]);
    }
}
