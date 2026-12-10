//! Command `obj.style`: line, fill and text look of the selection.

use super::args::{num, stale};
use super::data::{COLORS, DASHES};
use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxewf::style::{base_kind, Attr};
use kxmodel::edit::{Edit, Fill, Look, Rgb};
use kxmodel::{Align, ElementId};

/// Dash and gap lengths of a line kind code (`0` is solid).
fn dash_lengths(code: &str) -> Vec<f64> {
    match code.trim() {
        "0" => Vec::new(),
        c => c.split('_').filter_map(num).collect(),
    }
}

/// Objects of the selection that a look property acts on.
fn style_targets(w: &Workspace, attr: Attr) -> Vec<ElementId> {
    let page = w.view.sel_page();
    let Some(m) = w.doc.session.as_ref().and_then(|s| s.model(page)) else { return vec![] };
    let ok = w.doc.selectable(page);
    w.sel_ids()
        .into_iter()
        .filter(|i| ok(*i) && m.device_of(*i).is_none())
        .filter(|i| {
            let k = kxewf::model::kind_name(&m, *i);
            let base = base_kind(&k);
            match attr {
                Attr::Lsize | Attr::Lkind | Attr::Lcolor => matches!(base, "Line" | "Rect" | "RRect" | "Oval" | "Arc" | "Poly"),
                Attr::Fkind | Attr::Fcolor => matches!(base, "Rect" | "RRect" | "Oval" | "Poly"),
                Attr::Tsize | Attr::Tjust => base == "Text",
                _ => false,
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
    // `look`: the operation that sets the value; none where it needs the current fill colour of each object
    let (attr, value, look): (Attr, String, Option<Look>) = match name.trim().to_lowercase().as_str() {
        "lsize" => match num(raw).filter(|v| (0.25..=10.0).contains(v)) {
            Some(v) => (Attr::Lsize, kxewf::num::fmt_num(v), Some(Look::LineWidth(v))),
            None => return out(w, false, "Linienstärke: 0,25 bis 10 pt.", vec![]),
        },
        "lkind" => {
            if !DASHES.iter().any(|d| d.0 == raw.trim()) {
                return out(w, false, "Linientyp: 0, 13_3, 16_3_1_3 oder 5_3.", vec![]);
            }
            (Attr::Lkind, raw.trim().to_string(), Some(Look::Dash(dash_lengths(raw))))
        }
        "lcolor" | "fcolor" => {
            let r = raw.trim();
            if !COLORS.iter().any(|c| c.0 == r) {
                return out(w, false, "Farbe: einer der Farbcodes (0, &00C00000, …).", vec![]);
            }
            if name.trim().eq_ignore_ascii_case("lcolor") {
                let c = kxewf::draw::Color::parse(r);
                (Attr::Lcolor, r.to_string(), Some(Look::LineColor(Rgb(c.0, c.1, c.2))))
            } else {
                (Attr::Fcolor, r.to_string(), None)
            }
        }
        "fkind" => match raw.trim() {
            "0" => (Attr::Fkind, "0".to_string(), Some(Look::Fill(Fill::None))),
            "8" => (Attr::Fkind, "8".to_string(), Some(Look::Fill(Fill::Paper))),
            "1" => (Attr::Fkind, "1".to_string(), None),
            _ => return out(w, false, "Füllung: 0 (keine), 8 (weiss) oder 1 (Farbe).", vec![]),
        },
        "tsize" => match num(raw).filter(|v| (4.0..=72.0).contains(v)) {
            Some(v) => (Attr::Tsize, kxewf::num::fmt_num(v), Some(Look::TextSize(v))),
            None => return out(w, false, "Schriftgrösse: 4 bis 72 pt.", vec![]),
        },
        "tjust" => match raw.trim() {
            "0" => (Attr::Tjust, "0".to_string(), Some(Look::Align(Align::Left))),
            "1" => (Attr::Tjust, "1".to_string(), Some(Look::Align(Align::Center))),
            "2" => (Attr::Tjust, "2".to_string(), Some(Look::Align(Align::Right))),
            _ => return out(w, false, "Ausrichtung: 0 links, 1 mittig, 2 rechts.", vec![]),
        },
        other => return out(w, false, format!("Eigenschaft „{other}“ kennt der Befehl nicht."), vec![]),
    };
    let page = w.view.sel_page();
    let targets = style_targets(w, attr);
    if targets.is_empty() {
        return out(w, false, "Dafür ist nichts Passendes gewählt (oder es ist gesperrt).", vec![]);
    }
    let differs = {
        let doc = w.doc.session.as_ref().and_then(|s| s.doc(page)).expect("sheet exists: style_targets was not empty above");
        targets.iter().any(|i| doc.obj(*i).is_some_and(|o| o.style.get(attr).map(|v| v.trim()) != Some(value.as_str())))
    };
    if !differs {
        return out(w, true, "Darstellung unverändert.", vec![]);
    }
    w.doc.checkpoint();
    {
        let s = w.doc.session.as_mut().expect("sheet open: exec_arg checks is_open before every command");
        match look {
            Some(look) => {
                if let Err(e) = kxsdk::ops::apply(s, page, |sheet| Edit::Restyle { sheet, ids: targets.clone(), look }) {
                    w.doc.drop_checkpoint();
                    return out(w, false, e.to_string(), vec![]);
                }
            }
            None => {
                for i in &targets {
                    s.set_obj_style(page, *i, attr, &value);
                }
            }
        }
    }
    w.doc.touch(page);
    out(w, true, format!("Darstellung geändert ({} Objekte).", targets.len()), vec![page])
}
