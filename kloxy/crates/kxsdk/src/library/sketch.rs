//! Drawing the symbols of the company libraries: a pen that keeps its look from one shape to the next, text boxes for
//! fields, pins and contact slots, and the finished definition with its parts in order.

use kxmodel::symbol::{Area, Filling, Form, Graphic, Lettering, Look, Member, Paint, Slot, SlotPart, SlotText, SymbolDefinition, SymbolPin, SymbolPort, TextField};
use kxmodel::{Family, Field, Role, P};

/// White fill: the wire behind a body disappears.
pub(crate) const WHITE: Filling = Filling::Pattern(8);

/// Font and face of a text (face 0 plain, 2 italic).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Type {
    pub font: &'static str,
    pub face: u32,
}

pub(crate) const NARROW: Type = Type { font: "ArialNarrow", face: 0 };
pub(crate) const HELVETICA: Type = Type { font: "Helvetica", face: 0 };
pub(crate) const HELVETICA_ITALIC: Type = Type { font: "Helvetica", face: 2 };

/// A drawing being made: every shape takes the look the pen has at that moment.
#[derive(Clone, Debug)]
pub(crate) struct Sketch {
    pen: Look,
    pub drawing: Vec<Graphic>,
}

impl Default for Sketch {
    fn default() -> Self {
        Sketch::new()
    }
}

impl Sketch {
    /// An empty drawing: solid black lines of 1 pt with round ends and corners, areas not filled.
    pub fn new() -> Sketch {
        let pen = Look {
            dash: Some(Vec::new()),
            cap: Some(1),
            join: Some(1),
            width: Some(1.0),
            stroke: Some(Paint::Auto),
            fill_color: Some(Paint::Auto),
            rotate: Some(0.0),
            face: Some(0),
            just: Some(0),
            color: Some(Paint::Auto),
            ..Default::default()
        };
        Sketch { pen, drawing: Vec::new() }
    }

    pub fn width(&mut self, w: f64) -> &mut Self {
        self.pen.width = Some(w);
        self
    }

    /// End of lines: 0 flat, 1 round, 2 square.
    pub fn cap(&mut self, c: u8) -> &mut Self {
        self.pen.cap = Some(c);
        self
    }

    /// Dash and gap lengths in pt, alternating.
    pub fn dashed(&mut self, pattern: &[f64]) -> &mut Self {
        self.pen.dash = Some(pattern.to_vec());
        self
    }

    pub fn solid(&mut self) -> &mut Self {
        self.pen.dash = Some(Vec::new());
        self
    }

    pub fn fill(&mut self, f: Filling) -> &mut Self {
        self.pen.fill = Some(f);
        self
    }

    fn stroke(&self) -> Look {
        let p = &self.pen;
        Look { dash: p.dash.clone(), cap: p.cap, join: p.join, width: p.width, stroke: p.stroke, ..Default::default() }
    }

    fn area(&self) -> Look {
        Look { fill: self.pen.fill.clone(), fill_color: self.pen.fill_color, rotate: self.pen.rotate, ..self.stroke() }
    }

    fn push(&mut self, form: Form, look: Look) -> &mut Self {
        self.drawing.push(Graphic { form, radius: None, look });
        self
    }

    pub fn line(&mut self, from: P, to: P) -> &mut Self {
        let look = self.stroke();
        self.push(Form::Line { from, to }, look)
    }

    /// Lines from point to point.
    pub fn path(&mut self, pts: &[P]) -> &mut Self {
        for w in pts.windows(2) {
            self.line(w[0], w[1]);
        }
        self
    }

    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) -> &mut Self {
        let look = self.area();
        self.push(Form::Rect { area: [x, y, w, h] }, look)
    }

    pub fn oval(&mut self, x: f64, y: f64, w: f64, h: f64) -> &mut Self {
        let look = self.area();
        self.push(Form::Oval { area: [x, y, w, h] }, look)
    }

    /// A closed polygon: the first point is repeated at the end.
    pub fn polygon(&mut self, pts: &[P]) -> &mut Self {
        let look = self.area();
        let points = pts.iter().chain(pts.first()).copied().collect();
        self.push(Form::Poly { points }, look)
    }

    /// A text in Helvetica in `area`.
    pub fn text(&mut self, area: Area, size: f64, text: &str) -> &mut Self {
        let p = &self.pen;
        let look = Look { rotate: p.rotate, font: Some("Helvetica".into()), face: p.face, size: Some(size), just: p.just, spacing: p.spacing, color: p.color, ..Default::default() };
        self.push(Form::Text { area, text: text.into() }, look)
    }

    /// A text set like a field: `ty`, `size`, alignment `just` (0 left, 1 centre, 2 right).
    pub fn label(&mut self, area: Area, size: f64, just: u8, ty: Type, text: &str) -> &mut Self {
        let look = lettering(area, size, just, ty).look;
        self.push(Form::Text { area, text: text.into() }, look)
    }
}

/// A text box: `size` in pt, alignment `just` (0 left, 1 centre, 2 right), single line spacing.
pub(crate) fn lettering(area: Area, size: f64, just: u8, ty: Type) -> Lettering {
    let look = Look { font: Some(ty.font.into()), face: Some(ty.face), size: Some(size), just: Some(just), spacing: Some(1.0), color: Some(Paint::Auto), rotate: Some(0.0), ..Default::default() };
    Lettering { area, look }
}

/// A text field of the device.
pub(crate) fn field(f: Field, area: Area, size: f64, just: u8, ty: Type) -> TextField {
    TextField { field: f, lettering: lettering(area, size, just, ty), sample: String::new() }
}

/// A text field with the text shown until it is filled.
pub(crate) fn sample(mut f: TextField, text: &str) -> TextField {
    f.sample = text.into();
    f
}

/// A pin with its name in `label`.
pub(crate) fn pin(name: &str, at: P, label: Area, size: f64, just: u8, ty: Type) -> SymbolPin {
    SymbolPin { name: name.into(), at, lettering: lettering(label, size, just, ty) }
}

/// A contact slot of kind `contact` with its reference text in `area`, and the contact numbers beside it.
pub(crate) fn slot(contact: &str, area: Area, size: f64, numbers: Vec<(Area, f64, &str)>) -> Slot {
    let parts = numbers.into_iter().enumerate().map(|(k, (a, s, t))| SlotPart::Pin(SlotText { index: k as u32, lettering: lettering(a, s, 0, NARROW), text: t.into() })).collect();
    Slot { contact: contact.into(), lettering: lettering(area, size, 0, NARROW), parts }
}

/// A port of pipes and ducts.
pub(crate) fn port(at: P) -> SymbolPort {
    SymbolPort { at, look: None }
}

/// A symbol that makes a device when placed: role and family say what it is (`Main`, `Kle_X` is the first terminal
/// of a strip), `article` the article group (`<XL>`), empty: none.
pub(crate) fn device(id: &str, name: &str, role: Role, family: &str, article: &str) -> SymbolDefinition {
    SymbolDefinition { id: id.into(), name: name.into(), role, family: Family::new(family), device: true, article_group: article.into(), ..Default::default() }
}

/// The frame around `drawing` and the pins and ports, 2 pt beyond each point.
pub(crate) fn fit_frame(def: &mut SymbolDefinition, drawing: Area) {
    let mut bb = [drawing[0], drawing[1], drawing[0] + drawing[2], drawing[1] + drawing[3]];
    for p in def.pins.iter().map(|p| p.at).chain(def.ports.iter().map(|p| p.at)) {
        bb = [bb[0].min(p[0] - 2.0), bb[1].min(p[1] - 2.0), bb[2].max(p[0] + 2.0), bb[3].max(p[1] + 2.0)];
    }
    def.frame = [bb[0], bb[1], bb[2] - bb[0], bb[3] - bb[1]];
}

/// The definition with its parts in order: ports, the tag and place fields, the pins, the other fields, the slots.
/// Pin names and slot texts take the line spacing of the text before them: single after a field, none before any.
pub(crate) fn finish(mut def: SymbolDefinition) -> SymbolDefinition {
    let head = |f: &TextField| matches!(f.field, Field::Tag | Field::Place);
    def.fields.sort_by_key(|f| !head(f));
    for f in &mut def.fields {
        f.lettering.look.spacing.get_or_insert(1.0);
    }
    let heads = def.fields.iter().filter(|f| head(f)).count();
    let after = |field_before: bool| field_before.then_some(1.0);
    for p in &mut def.pins {
        p.lettering.look.spacing = after(heads > 0);
    }
    let spacing = after(!def.fields.is_empty());
    for s in &mut def.slots {
        s.lettering.look.spacing = spacing;
        for part in &mut s.parts {
            let (SlotPart::Pin(t) | SlotPart::Label(t)) = part;
            t.lettering.look.spacing = spacing;
        }
    }
    let n = |len: usize| 0..len as u32;
    def.order = n(def.ports.len())
        .map(Member::Port)
        .chain(n(heads).map(Member::Field))
        .chain(n(def.pins.len()).map(Member::Pin))
        .chain((heads as u32..def.fields.len() as u32).map(Member::Field))
        .chain(n(def.slots.len()).map(Member::Slot))
        .collect();
    def.stamp = 0;
    round_numbers(&mut def);
    def
}

/// A number to a ten-thousandth, as written in text.
fn round(v: &mut f64) {
    *v = kxmodel::num::fmt_num(*v).parse().unwrap_or(0.0);
}

/// Every coordinate and size to a ten-thousandth of a point, so the definition stays the same through any file that
/// writes four decimals.
fn round_numbers(def: &mut SymbolDefinition) {
    fn all(v: &mut [f64]) {
        v.iter_mut().for_each(round);
    }
    fn letters(l: &mut Lettering) {
        all(&mut l.area);
        l.look.size.iter_mut().for_each(round);
    }
    all(&mut def.frame);
    for g in &mut def.drawing {
        match &mut g.form {
            Form::Line { from, to } => {
                all(from);
                all(to);
            }
            Form::Rect { area } | Form::RoundRect { area } | Form::Oval { area } | Form::Text { area, .. } | Form::Component { area, .. } => all(area),
            Form::Arc { area, start, sweep } => {
                all(area);
                round(start);
                round(sweep);
            }
            Form::Poly { points } | Form::Bezier { points } | Form::Spline { points } => points.iter_mut().for_each(|p| all(p)),
            Form::Dot { at } => all(at),
        }
        g.look.width.iter_mut().for_each(round);
        g.look.size.iter_mut().for_each(round);
    }
    def.fields.iter_mut().for_each(|f| letters(&mut f.lettering));
    for p in &mut def.pins {
        all(&mut p.at);
        letters(&mut p.lettering);
    }
    def.ports.iter_mut().for_each(|p| all(&mut p.at));
    for s in &mut def.slots {
        letters(&mut s.lettering);
        for part in &mut s.parts {
            let (SlotPart::Pin(t) | SlotPart::Label(t)) = part;
            letters(&mut t.lettering);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_take_the_look_of_the_pen() {
        let mut s = Sketch::new();
        s.line([0.0, 0.0], [10.0, 0.0]).width(2.0).dashed(&[5.0, 3.0]).fill(WHITE).rect(0.0, 0.0, 4.0, 4.0).solid().polygon(&[[0.0, 0.0], [1.0, 1.0], [1.0, 0.0]]);
        let d = &s.drawing;
        assert_eq!(d[0].look.width, Some(1.0));
        assert_eq!(d[0].look.fill, None, "a line has no fill");
        assert_eq!((d[1].look.width, d[1].look.dash.clone(), d[1].look.fill.clone()), (Some(2.0), Some(vec![5.0, 3.0]), Some(WHITE)));
        assert_eq!(d[2].look.dash, Some(vec![]));
        assert_eq!(d[2].form, Form::Poly { points: vec![[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]] }, "closed");
    }

    #[test]
    fn a_finished_symbol_has_the_tag_first_then_the_pins() {
        let mut def = device("FEX001", "Klemme", Role::Main, "Kle_X", "<XL>");
        def.fields = vec![field(Field::Type, [0.0; 4], 12.0, 2, NARROW), field(Field::Tag, [0.0; 4], 18.0, 2, NARROW)];
        def.pins = vec![pin("1", [0.0, 0.0], [0.0; 4], 12.0, 0, NARROW)];
        def.ports = vec![port([5.0, 5.0])];
        fit_frame(&mut def, [-4.0, -4.0, 8.0, 8.0]);
        let def = finish(def);
        assert_eq!(def.fields[0].field, Field::Tag);
        assert_eq!(def.members(), [Member::Port(0), Member::Field(0), Member::Pin(0), Member::Field(1)]);
        assert_eq!(def.pins[0].lettering.look.spacing, Some(1.0));
        assert_eq!(def.frame, [-4.0, -4.0, 11.0, 11.0]);
    }
}
