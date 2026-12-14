//! A converted sheet draws as its EWF original: the primitives the kloxy store gives (wires, lines, junctions, figures,
//! texts, and symbols and forms from the definitions the project keeps) equal those EWF draws for the same elements, in
//! the same order, also after turning on both stores.

use super::open;
use super::parity::{both, kloxy_copy, spot, step};
use super::placing::with_libraries;
use kxewf::session::Session;
use kxmodel::draw::{Item, Prim};
use kxmodel::edit::{Edit, Splice, Store, Symbol, Turn};
use kxmodel::{DevPart, SheetId, What};

/// Equal up to the four decimals an EWF sheet keeps.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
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

/// The number of primitives the kloxy store draws for sheet `sheet`, and where its picture first differs from EWF's.
pub(super) fn picture(s: &Session, k: &mut kxkxp::store::Project, sheet: SheetId) -> (usize, Option<String>) {
    let num = s.sheet_num(sheet).expect("sheet");
    let m = s.model(num).expect("model");
    let by_store = |i: &&Item| {
        i.obj.is_some_and(|id| {
            let table = m.tables.iter().any(|t| t.id == id);
            match m.what(id) {
                What::Form => !table,
                w => matches!(w, What::Wire(_) | What::Line(_) | What::Junction(_) | What::Shape(_) | What::Text(_) | What::Loose(_) | What::Device { part: DevPart::Text(_) | DevPart::Symbol, .. }),
            }
        })
    };
    let ewf = kxewf::draw::doc_items(s.doc(num).expect("doc"), &s.logos());
    let ewf: Vec<&Item> = ewf.iter().filter(by_store).collect();
    let kloxy = k.draw(sheet).expect("sheet file");
    let wrong = (0..ewf.len().max(kloxy.len())).find(|k| match (ewf.get(*k), kloxy.get(*k)) {
        (Some(a), Some(b)) => a.obj != b.obj || !same(&a.prim, &b.prim),
        _ => true,
    });
    let first = wrong.map(|k| format!("sheet {num} ({} / {} primitives), first at {k}:\n  ewf    {:?}\n  kloxy  {:?}", ewf.len(), kloxy.len(), ewf.get(k), kloxy.get(k)));
    (kloxy.len(), first)
}

#[test]
fn a_converted_sheet_draws_its_elements_symbols_and_form_as_ewf() {
    let (mut s, p) = open("drawing");
    let mut k = kloxy_copy(&mut s, &p.dir().join("copy.kxs"));
    assert_eq!(k.folder.data.forms.len(), 1, "every sheet of the sample is drawn on the same form, kept once");
    let (mut drawn, mut wrong) = (0, Vec::new());
    for sheet in s.page_nums().into_iter().filter_map(|n| s.sheet_id(n)) {
        let (n, first) = picture(&s, &mut k, sheet);
        drawn += n;
        wrong.extend(first);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(drawn > 1200, "the sample draws {drawn} primitives");
}

#[test]
fn turned_and_mirrored_symbols_draw_as_ewf_on_both_stores_and_when_converted_again() {
    let (mut s, mut k, sheet, p) = both("drawing-turn");
    let num = s.sheet_num(sheet).expect("sheet");
    let devices: Vec<kxmodel::ElementId> = s.model(num).unwrap().devices.iter().step_by(3).map(|d| d.id).collect();
    for turn in [Turn::Left, Turn::MirrorX, Turn::Half] {
        for id in &devices {
            step(&mut s, &mut k, sheet, &Edit::Turn { sheet, ids: vec![*id], turn });
            let (_, wrong) = picture(&s, &mut k, sheet);
            assert!(wrong.is_none(), "after {turn:?}: {}", wrong.unwrap_or_default());
        }
    }
    // converted now, a symbol defined by a turned device stands turned in the devices that were not
    let mut again = kloxy_copy(&mut s, &p.dir().join("again.kxs"));
    let f = again.folder.sheet(sheet.as_u32()).expect("sheet file");
    assert!(f.items.iter().any(|i| matches!(i, kxkxp::file::Item::Device(d) if d.turn != 0 || d.mirror)), "a device stands turned against its definition");
    let (_, wrong) = picture(&s, &mut again, sheet);
    assert!(wrong.is_none(), "converted again: {}", wrong.unwrap_or_default());
}

#[test]
fn a_library_symbol_placed_where_the_project_keeps_it_turned_stands_turned_against_it() {
    let (mut s, _k, sheet, p) = both("drawing-place");
    let num = s.sheet_num(sheet).expect("sheet");
    // every device of one symbol turned left, so the project keeps its definition turned
    let name = s.model(num).unwrap().devices[0].symbol_name.clone();
    for page in s.page_nums() {
        let (Some(id), Some(m)) = (s.sheet_id(page), s.model(page)) else { continue };
        for d in m.devices.iter().filter(|d| d.symbol_name == name) {
            s.apply(&Edit::Turn { sheet: id, ids: vec![d.id], turn: Turn::Left }).expect("turned");
        }
    }
    let mut k = kloxy_copy(&mut s, &p.dir().join("turned.kxs"));
    with_libraries(&mut s, &mut k);
    let at = spot(&s, 0.0, 0.0);
    let new = step(&mut s, &mut k, sheet, &Edit::Place { sheet, symbol: Symbol::Named(name), at, tag: None, turn: vec![], splice: Splice::default() });
    let f = k.folder.sheet(sheet.as_u32()).expect("sheet file");
    let placed = f.items.iter().find_map(|i| match i {
        kxkxp::file::Item::Device(d) if new.iter().any(|n| n.as_u32() == d.id) => Some(d),
        _ => None,
    });
    assert_eq!(placed.map(|d| (d.turn, d.mirror)), Some((3, false)), "the library's drawing is the kept one turned right");
    let (_, wrong) = picture(&s, &mut k, sheet);
    assert!(wrong.is_none(), "{}", wrong.unwrap_or_default());
}
