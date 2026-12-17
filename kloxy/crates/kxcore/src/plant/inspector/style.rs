//! Command `obj.style`: line, fill and text look of the selection.

use super::args::{num, stale};
use super::data::{code_color, color_code, dash_code, fill_code, COLORS, DASHES};
use super::detail::Single;
use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxmodel::edit::{Appearance, Edit, Fill, Look};
use kxmodel::{Align, ElementId};

/// The look property a value of `obj.style` sets.
#[derive(Clone, Copy, PartialEq)]
enum Prop {
    LineWidth,
    Dash,
    LineColor,
    Fill,
    FillColor,
    TextSize,
    Align,
}

impl Prop {
    /// The value of this property of a look, as the palette writes it.
    fn code(self, a: &Appearance) -> Option<String> {
        let s = a.stroke.as_ref();
        let t = a.text.as_ref();
        Some(match self {
            Prop::LineWidth => (s?.width * 100.0).round().to_string(),
            Prop::Dash => dash_code(&s?.dash),
            Prop::LineColor => color_code(s?.color),
            Prop::Fill => fill_code(&a.fill).to_string(),
            Prop::FillColor => match a.fill {
                Fill::Color(c) => color_code(c),
                _ => return None,
            },
            Prop::TextSize => (t?.size * 100.0).round().to_string(),
            Prop::Align => match t?.align {
                Some(Align::Center) => "1",
                Some(Align::Right) => "2",
                _ => "0",
            }
            .to_string(),
        })
    }
}

/// Dash and gap lengths of a line kind code (`0` is solid).
fn dash_lengths(code: &str) -> Vec<f64> {
    match code.trim() {
        "0" => Vec::new(),
        c => c.split('_').filter_map(num).collect(),
    }
}

/// Objects of the selection that a look property acts on.
fn style_targets(w: &Workspace, prop: Prop) -> Vec<ElementId> {
    let page = w.view.sel_page();
    let Some(m) = w.doc.model(page) else { return vec![] };
    let ok = w.doc.selectable(page);
    w.sel_ids()
        .into_iter()
        .filter(|i| ok(*i) && m.device_of(*i).is_none())
        .filter(|i| {
            let kind = Single::of(&m, *i);
            match prop {
                Prop::LineWidth | Prop::Dash | Prop::LineColor => kind.stroked(),
                Prop::Fill | Prop::FillColor => kind.filled(),
                Prop::TextSize | Prop::Align => kind == Single::Text,
            }
        })
        .collect()
}

/// `obj.style`: `attr=lsize;wert=0.5`.
pub fn obj_style(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    if let Some(r) = stale(w, &a, true) {
        return r;
    }
    let (Some(name), Some(raw)) = (get(&a, &["attr", "eigenschaft"]), get(&a, &["wert", "value"])) else { return out(w, false, "Eigenschaft und Wert fehlen: attr=lsize;wert=0.5.", vec![]) };
    // `look`: the operation that sets the value
    let (prop, value, look): (Prop, String, Look) = match name.trim().to_lowercase().as_str() {
        "lsize" => match num(raw).filter(|v| (0.25..=10.0).contains(v)) {
            Some(v) => (Prop::LineWidth, (v * 100.0).round().to_string(), Look::LineWidth(v)),
            None => return out(w, false, "Linienstärke: 0,25 bis 10 pt.", vec![]),
        },
        "lkind" => {
            if !DASHES.iter().any(|d| d.0 == raw.trim()) {
                return out(w, false, "Linientyp: 0, 13_3, 16_3_1_3 oder 5_3.", vec![]);
            }
            (Prop::Dash, dash_code(&dash_lengths(raw)), Look::Dash(dash_lengths(raw)))
        }
        "lcolor" | "fcolor" => {
            let r = raw.trim();
            if !COLORS.iter().any(|c| c.0 == r) {
                return out(w, false, "Farbe: einer der Farbcodes (0, &00C00000, …).", vec![]);
            }
            let Some(c) = code_color(r) else { return out(w, false, "Farbe: einer der Farbcodes (0, &00C00000, …).", vec![]) };
            if name.trim().eq_ignore_ascii_case("lcolor") {
                (Prop::LineColor, color_code(c), Look::LineColor(c))
            } else {
                (Prop::FillColor, color_code(c), Look::FillColor(c))
            }
        }
        "fkind" => match raw.trim() {
            "0" => (Prop::Fill, "0".to_string(), Look::Fill(Fill::None)),
            "8" => (Prop::Fill, "8".to_string(), Look::Fill(Fill::Paper)),
            "1" => (Prop::Fill, "1".to_string(), Look::FillOwnColor),
            _ => return out(w, false, "Füllung: 0 (keine), 8 (weiss) oder 1 (Farbe).", vec![]),
        },
        "tsize" => match num(raw).filter(|v| (4.0..=72.0).contains(v)) {
            Some(v) => (Prop::TextSize, (v * 100.0).round().to_string(), Look::TextSize(v)),
            None => return out(w, false, "Schriftgrösse: 4 bis 72 pt.", vec![]),
        },
        "tjust" => match raw.trim() {
            "0" => (Prop::Align, "0".to_string(), Look::Align(Align::Left)),
            "1" => (Prop::Align, "1".to_string(), Look::Align(Align::Center)),
            "2" => (Prop::Align, "2".to_string(), Look::Align(Align::Right)),
            _ => return out(w, false, "Ausrichtung: 0 links, 1 mittig, 2 rechts.", vec![]),
        },
        other => return out(w, false, format!("Eigenschaft „{other}“ kennt der Befehl nicht."), vec![]),
    };
    let page = w.view.sel_page();
    let targets = style_targets(w, prop);
    if targets.is_empty() {
        return out(w, false, "Dafür ist nichts Passendes gewählt (oder es ist gesperrt).", vec![]);
    }
    let differs = {
        let looks = w.doc.appearances(page);
        targets.iter().any(|i| looks.get(i).and_then(|a| prop.code(a)).as_deref() != Some(value.as_str()))
    };
    if !differs {
        return out(w, true, "Darstellung unverändert.", vec![]);
    }
    let ids = targets.clone();
    if let Err(e) = w.doc.edit(page, |s| kxsdk::api::ops::apply(s, page, |sheet| Edit::Restyle { sheet, ids, look })) {
        return out(w, false, e.to_string(), vec![]);
    }
    out(w, true, format!("Darstellung geändert ({} Objekte).", targets.len()), vec![page])
}
