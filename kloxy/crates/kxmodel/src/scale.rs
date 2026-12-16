//! A symbol drawn larger or smaller: the definition scaled about the insertion point. Drawing, frame, pins, ports and the
//! places of texts scale; line widths and the size of letters stay, so a larger symbol is not a coarser one.
//!
//! A symbol offers only the steps for which every pin stays on the grid, so wires still end on grid points. The name of a
//! scaled definition is the name of the symbol with the percent behind it (`ETR016@150`); 100 % has no suffix.

use crate::symbol::{Area, Form, Graphic, Lettering, Slot, SlotPart, SymbolDefinition, SymbolPin, SymbolPort, TextField};
use crate::P;

/// The grid the pins of a scaled symbol stay on, in pt from the insertion point.
pub const GRID: f64 = 10.0;

/// The steps a symbol may be drawn in, in percent. Only those that keep every pin on the grid are offered.
pub const STEPS: [u32; 4] = [50, 100, 150, 200];

/// The factor of a step.
pub fn factor(percent: u32) -> f64 {
    f64::from(percent) / 100.0
}

/// The name of the definition of `name` drawn at `percent`.
pub fn scaled_name(name: &str, percent: u32) -> String {
    if percent == 100 {
        name.to_string()
    } else {
        format!("{name}@{percent}")
    }
}

/// The symbol and the percent a definition name stands for: `ETR016@150` is `("ETR016", 150)`, a name without a suffix is 100.
pub fn split_name(name: &str) -> (&str, u32) {
    match name.rsplit_once('@').and_then(|(base, p)| p.parse::<u32>().ok().filter(|p| STEPS.contains(p)).map(|p| (base, p))) {
        Some(found) => found,
        None => (name, 100),
    }
}

fn point(f: f64, p: P) -> P {
    [p[0] * f, p[1] * f]
}

/// A box scaled with the drawing.
fn area(f: f64, a: Area) -> Area {
    [a[0] * f, a[1] * f, a[2] * f, a[3] * f]
}

/// A box of the same size around the scaled middle: a text keeps its size, so its box does too.
fn centre(f: f64, a: Area) -> Area {
    let c = [(a[0] + a[2] / 2.0) * f, (a[1] + a[3] / 2.0) * f];
    [c[0] - a[2] / 2.0, c[1] - a[3] / 2.0, a[2], a[3]]
}

fn lettering(f: f64, l: &Lettering) -> Lettering {
    Lettering { area: centre(f, l.area), look: l.look.clone() }
}

fn form(f: f64, form: &Form) -> Form {
    let pts = |v: &[P]| v.iter().map(|p| point(f, *p)).collect();
    match form {
        Form::Line { from, to } => Form::Line { from: point(f, *from), to: point(f, *to) },
        Form::Rect { area: a } => Form::Rect { area: area(f, *a) },
        Form::RoundRect { area: a } => Form::RoundRect { area: area(f, *a) },
        Form::Oval { area: a } => Form::Oval { area: area(f, *a) },
        Form::Arc { area: a, start, sweep } => Form::Arc { area: area(f, *a), start: *start, sweep: *sweep },
        Form::Poly { points } => Form::Poly { points: pts(points) },
        Form::Bezier { points } => Form::Bezier { points: pts(points) },
        Form::Spline { points } => Form::Spline { points: pts(points) },
        Form::Dot { at } => Form::Dot { at: point(f, *at) },
        Form::Text { area: a, text } => Form::Text { area: centre(f, *a), text: text.clone() },
        Form::Component { component, area: a } => Form::Component { component: *component, area: area(f, *a) },
    }
}

fn slot(f: f64, s: &Slot) -> Slot {
    let part = |p: &SlotPart| match p {
        SlotPart::Pin(t) => SlotPart::Pin(crate::symbol::SlotText { lettering: lettering(f, &t.lettering), ..t.clone() }),
        SlotPart::Label(t) => SlotPart::Label(crate::symbol::SlotText { lettering: lettering(f, &t.lettering), ..t.clone() }),
    };
    Slot { contact: s.contact.clone(), lettering: lettering(f, &s.lettering), parts: s.parts.iter().map(part).collect() }
}

/// The definition drawn `factor` times as large about its insertion point. The name, role and family stay (the symbol is
/// the same one); `percent` is not stored in it.
pub fn scaled(def: &SymbolDefinition, factor: f64) -> SymbolDefinition {
    SymbolDefinition {
        frame: area(factor, def.frame),
        drawing: def.drawing.iter().map(|g| Graphic { form: form(factor, &g.form), radius: g.radius.map(|r| r * factor), look: g.look.clone() }).collect(),
        fields: def.fields.iter().map(|t| TextField { field: t.field.clone(), lettering: lettering(factor, &t.lettering), sample: t.sample.clone() }).collect(),
        pins: def.pins.iter().map(|p| SymbolPin { name: p.name.clone(), at: point(factor, p.at), lettering: lettering(factor, &p.lettering) }).collect(),
        ports: def.ports.iter().map(|p| SymbolPort { at: point(factor, p.at), look: p.look.clone() }).collect(),
        slots: def.slots.iter().map(|s| slot(factor, s)).collect(),
        ..def.clone()
    }
}

/// Is every point of `pts` scaled by `factor` on the grid? Points that lie within a hundredth of a point count as on it.
fn on_grid(pts: &[P], factor: f64, grid: f64) -> bool {
    let on = |v: f64| {
        let n = (v * factor / grid).round();
        (v * factor - n * grid).abs() < 0.01
    };
    pts.iter().all(|p| on(p[0]) && on(p[1]))
}

/// How far the farthest pin or port is from the insertion point, as the larger of its two distances; this is what tells how
/// large a symbol is drawn, whatever way it is turned.
fn spread(ends: &[P]) -> f64 {
    ends.iter().flat_map(|p| [p[0].abs(), p[1].abs()]).fold(0.0_f64, f64::max)
}

/// The steps in percent a symbol with these pins and ports (relative to the insertion point) offers on `grid`: 100 always,
/// the others only when every pin and port of the scaled symbol lies on the grid. A symbol whose pins all lie on its
/// insertion point has no size to tell, so it offers only 100.
pub fn steps(ends: &[P], grid: f64) -> Vec<u32> {
    STEPS.iter().copied().filter(|p| *p == 100 || (spread(ends) > 0.01 && on_grid(ends, factor(*p), grid))).collect()
}

/// The steps a placed symbol offers: its pins and ports stand at `ends` (relative to the insertion point, as it is drawn
/// now) at `current` percent.
pub fn steps_placed(ends: &[P], current: u32, grid: f64) -> Vec<u32> {
    let plain: Vec<P> = ends.iter().map(|p| [p[0] / factor(current), p[1] / factor(current)]).collect();
    steps(&plain, grid)
}

/// The step after `current` among `offered`, the smallest again after the largest.
pub fn next_step(offered: &[u32], current: u32) -> Option<u32> {
    offered.iter().copied().find(|p| *p > current).or_else(|| offered.first().copied())
}

/// The steps a definition offers on `grid`.
pub fn steps_of(def: &SymbolDefinition, grid: f64) -> Vec<u32> {
    let ends: Vec<P> = def.pins.iter().map(|p| p.at).chain(def.ports.iter().map(|p| p.at)).collect();
    steps(&ends, grid)
}

/// The percent a symbol is drawn at against its definition, from how far its pins stand from the insertion point (relative
/// to it); `None` when that is no step.
pub fn percent_of(def_ends: &[P], placed_ends: &[P]) -> Option<u32> {
    let base = spread(def_ends);
    if base < 0.01 {
        return Some(100);
    }
    let r = spread(placed_ends) / base;
    STEPS.iter().copied().find(|p| (factor(*p) - r).abs() < 0.005)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbol::{Look, SymbolDefinition};

    fn lettering() -> Lettering {
        Lettering { area: [10.0, 10.0, 8.0, 4.0], look: Look::default() }
    }

    /// A contactor-like symbol: a body, two pins on the grid, a text field beside it.
    fn contactor() -> SymbolDefinition {
        SymbolDefinition {
            id: "ETK001".into(),
            name: "Schliesser".into(),
            frame: [-10.0, -20.0, 20.0, 40.0],
            drawing: vec![
                Graphic { form: Form::Line { from: [0.0, 10.0], to: [0.0, 20.0] }, radius: None, look: Look { width: Some(1.0), ..Default::default() } },
                Graphic { form: Form::RoundRect { area: [-5.0, -5.0, 10.0, 10.0] }, radius: Some(2.0), look: Look::default() },
            ],
            fields: vec![TextField { field: crate::Field::Tag, lettering: lettering(), sample: "-K1".into() }],
            pins: vec![SymbolPin { name: "13".into(), at: [0.0, 20.0], lettering: lettering() }, SymbolPin { name: "14".into(), at: [0.0, -20.0], lettering: lettering() }],
            ..Default::default()
        }
    }

    #[test]
    fn the_name_of_a_scaled_definition_reads_back() {
        assert_eq!(scaled_name("ETR016", 150), "ETR016@150");
        assert_eq!(scaled_name("ETR016", 100), "ETR016");
        assert_eq!(split_name("ETR016@150"), ("ETR016", 150));
        assert_eq!(split_name("ETR016"), ("ETR016", 100));
        // a name with an @ that is no step is a name
        assert_eq!(split_name("Mail@Home"), ("Mail@Home", 100));
        assert_eq!(split_name("A@B@200"), ("A@B", 200));
    }

    #[test]
    fn a_scaled_definition_moves_drawing_frame_and_pins_but_keeps_widths_and_letter_boxes() {
        let s = scaled(&contactor(), 1.5);
        assert_eq!(s.frame, [-15.0, -30.0, 30.0, 60.0]);
        assert_eq!(s.pins[0].at, [0.0, 30.0]);
        assert_eq!(s.pins[1].at, [0.0, -30.0]);
        assert_eq!(s.drawing[0].form, Form::Line { from: [0.0, 15.0], to: [0.0, 30.0] });
        assert_eq!(s.drawing[0].look.width, Some(1.0));
        assert_eq!(s.drawing[1].form, Form::RoundRect { area: [-7.5, -7.5, 15.0, 15.0] });
        assert_eq!(s.drawing[1].radius, Some(3.0));
        // the text box keeps its size around the scaled middle (14, 12) -> (21, 18)
        assert_eq!(s.fields[0].lettering.area, [17.0, 16.0, 8.0, 4.0]);
        assert_eq!((s.name.as_str(), s.id.as_str()), ("Schliesser", "ETK001"));
    }

    #[test]
    fn scaling_by_one_changes_nothing_and_scaling_back_restores_the_symbol() {
        let def = contactor();
        assert_eq!(scaled(&def, 1.0), def);
        let back = scaled(&scaled(&def, 2.0), 0.5);
        assert_eq!(back.pins, def.pins);
        assert_eq!(back.frame, def.frame);
        assert_eq!(back.drawing, def.drawing);
        assert_eq!(back.fields, def.fields);
    }

    #[test]
    fn a_symbol_offers_only_the_steps_that_keep_its_pins_on_the_grid() {
        // pins at multiples of 10: 50 % puts 20 on 10, a pin at 10 would be at 5
        assert_eq!(steps_of(&contactor(), 10.0), vec![50, 100, 150, 200]);
        let mut odd = contactor();
        odd.pins[0].at = [0.0, 10.0];
        assert_eq!(steps_of(&odd, 10.0), vec![100, 200]);
        // a pin off the grid offers only the plain size
        let mut off = contactor();
        off.pins[0].at = [3.0, 20.0];
        assert_eq!(steps_of(&off, 10.0), vec![100]);
        // ports count like pins
        let mut port = contactor();
        port.ports = vec![SymbolPort { at: [5.0, 0.0], look: None }];
        assert_eq!(steps_of(&port, 10.0), vec![100, 200]);
    }

    #[test]
    fn the_percent_of_a_placed_symbol_comes_from_how_far_its_pins_stand_out() {
        let def = contactor();
        let ends: Vec<P> = def.pins.iter().map(|p| p.at).collect();
        let big = scaled(&def, 1.5);
        let big_ends: Vec<P> = big.pins.iter().map(|p| p.at).collect();
        assert_eq!(percent_of(&ends, &big_ends), Some(150));
        assert_eq!(percent_of(&ends, &ends), Some(100));
        assert_eq!(percent_of(&ends, &[[0.0, 25.0], [0.0, -25.0]]), None);
        // turned a quarter, it stands as far out
        assert_eq!(percent_of(&ends, &[[-30.0, 0.0], [30.0, 0.0]]), Some(150));
    }

    #[test]
    fn a_placed_symbol_offers_the_steps_of_its_plain_size_and_the_next_one_cycles() {
        // the contactor drawn at 150 %: pins at 30
        assert_eq!(steps_placed(&[[0.0, 30.0], [0.0, -30.0]], 150, 10.0), vec![50, 100, 150, 200]);
        assert_eq!(steps_placed(&[[0.0, 10.0]], 100, 10.0), vec![100, 200]);
        assert_eq!(next_step(&[100, 150, 200], 100), Some(150));
        assert_eq!(next_step(&[100, 150, 200], 200), Some(100));
        assert_eq!(next_step(&[100, 200], 150), Some(200));
        assert_eq!(next_step(&[], 100), None);
    }

    #[test]
    fn a_symbol_whose_pins_all_lie_on_its_insertion_point_has_no_size_to_tell() {
        assert_eq!(steps(&[[0.0, 0.0]], 10.0), vec![100]);
        assert_eq!(steps(&[], 10.0), vec![100]);
    }
}
