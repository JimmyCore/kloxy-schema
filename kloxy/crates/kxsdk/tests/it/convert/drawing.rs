//! A converted sheet draws as its EWF original: the primitives the kloxy file gives by itself (wires, lines, junctions,
//! figures, texts) equal those EWF draws for the same elements, in the same order.

use super::open;
use kxmodel::draw::{Item, Prim};
use kxmodel::{DevPart, SheetId, What};
use kxsdk::convert;

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn near_pts(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| near(p[0], q[0]) && near(p[1], q[1]))
}

/// Equal up to float noise.
fn same(a: &Prim, b: &Prim) -> bool {
    match (a, b) {
        (Prim::Path { pts: p, closed: c, stroke: s, fill: f }, Prim::Path { pts: q, closed: d, stroke: t, fill: g }) => {
            near_pts(p, q) && c == d && f == g && s.as_ref().map(|s| (s.width, s.color, &s.dash)) == t.as_ref().map(|t| (t.width, t.color, &t.dash))
        }
        (
            Prim::Text { origin: o, w, h, text, size, just, bold, italic, line, rotate, color, font, kern },
            Prim::Text { origin: o2, w: w2, h: h2, text: text2, size: size2, just: just2, bold: bold2, italic: italic2, line: line2, rotate: rotate2, color: color2, font: font2, kern: kern2 },
        ) => {
            near_pts(&[*o], &[*o2])
                && near(*w, *w2)
                && near(*h, *h2)
                && text == text2
                && near(*size, *size2)
                && just == just2
                && (bold, italic, color, font) == (bold2, italic2, color2, font2)
                && near(*line, *line2)
                && near(*rotate, *rotate2)
                && near(*kern, *kern2)
        }
        _ => false,
    }
}

#[test]
fn a_converted_sheet_draws_its_wires_lines_figures_and_texts_as_ewf() {
    let (mut s, _p) = open("drawing");
    let c = convert::to_kloxy(&mut s);
    let (mut drawn, mut wrong) = (0, Vec::new());
    for f in &c.sheets {
        let num = s.sheet_num(SheetId::from_u32(f.head.id)).expect("sheet");
        let m = s.model(num).expect("model");
        let by_file = |i: &&Item| {
            i.obj.is_some_and(|id| {
                matches!(m.what(id), What::Wire(_) | What::Line(_) | What::Junction(_) | What::Shape(_) | What::Text(_) | What::Loose(_) | What::Device { part: DevPart::Text(_), .. })
            })
        };
        let ewf = kxewf::draw::doc_items(s.doc(num).expect("doc"), &());
        let ewf: Vec<&Item> = ewf.iter().filter(by_file).collect();
        let kloxy = kxkxp::draw::sheet_items(f);
        drawn += kloxy.len();
        if let Some(k) = (0..ewf.len().max(kloxy.len())).find(|k| match (ewf.get(*k), kloxy.get(*k)) {
            (Some(a), Some(b)) => a.obj != b.obj || !same(&a.prim, &b.prim),
            _ => true,
        }) {
            wrong.push(format!("sheet {} ({} / {} primitives), first at {k}:\n  ewf    {:?}\n  kloxy  {:?}", f.head.number, ewf.len(), kloxy.len(), ewf.get(k), kloxy.get(k)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(drawn > 250, "the sample draws {drawn} primitives from its files");
}
