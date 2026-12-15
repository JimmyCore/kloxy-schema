//! A symbol that is no device is a graphic: placed, moved, turned and deleted the same on both stores, undone the same,
//! and kept by the way to EWF and back with its drawing, its place and its pose.

use super::open;
use super::parity::{both, compare, spot, step};
use super::placing::place;
use kxadapter::ewf as convert;
use kxewf::library::SymbolFile;
use kxewf::symwrite::{graphic_bytes, SymbolSpec};
use kxmodel::edit::{Edit, History, Splice, Store, Symbol, Turn, Undo, Wires};
use kxmodel::{Sheet, What};
use std::sync::Arc;

/// A symbol that is a drawing only: a frame of `w` by `h` with a diagonal.
pub(crate) fn drawing(id: &str, w: f64, h: f64) -> Symbol {
    let spec = SymbolSpec { id: id.into(), name: format!("Rahmen {id}"), frame: [-5.0, -5.0, w, h], stream: vec![format!("Rect -5-5 {w} {h}"), "Line -5-5 20 10".into()], ..Default::default() };
    let file = SymbolFile::parse(&graphic_bytes(&spec)).expect("a symbol file");
    assert!(!file.is_device());
    Symbol::Defined(Arc::new(kxewf::session::store::definition(&file, None)))
}

fn put(s: &mut kxewf::session::Session, k: &mut kxkxp::store::Project, sheet: kxmodel::SheetId, symbol: &Symbol, at: kxmodel::P, turn: Vec<Turn>) -> Vec<kxmodel::ElementId> {
    step(s, k, sheet, &Edit::Place { sheet, symbol: symbol.clone(), at, tag: None, turn, splice: Splice::default() })
}

#[test]
fn a_graphic_is_placed_moved_turned_and_deleted_the_same_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("graphic");
    let (frame, small) = (drawing("FXG001", 50.0, 30.0), drawing("FXG002", 20.0, 20.0));
    let at = spot(&s, 0.0, 0.0);
    let a = place(&mut s, &mut k, sheet, &frame, at, None);
    assert_eq!(a.len(), 1, "a graphic is one element");
    let m = Store::sheet(&k, sheet).unwrap();
    assert!(matches!(m.what(a[0]), What::Graphic(_)) && m.graphics.len() == 1 && m.devices.iter().all(|d| !a.contains(&d.id)));
    assert_eq!(m.graphics[0].symbol_name, "FXG001");
    // turned and mirrored as it is placed, and the same symbol a second time
    let (at_b, at_c) = (spot(&s, 80.0, 0.0), spot(&s, 0.0, 60.0));
    let b = put(&mut s, &mut k, sheet, &frame, at_b, vec![Turn::MirrorX, Turn::Left]);
    let c = put(&mut s, &mut k, sheet, &small, at_c, vec![]);
    assert_eq!(Store::sheet(&k, sheet).unwrap().graphics.len(), 3);
    let frames = |k: &kxkxp::store::Project| Store::sheet(k, sheet).unwrap().graphics.iter().map(|g| g.frame.map(|f| (f[2] - f[0], f[3] - f[1]))).collect::<Vec<_>>();
    assert_ne!(frames(&k)[0], frames(&k)[1], "the turned one stands on its side");
    // move, turn and mirror
    step(&mut s, &mut k, sheet, &Edit::Move { sheet, ids: vec![a[0], c[0]], by: [10.0, 20.0], wires: Wires::Stay });
    step(&mut s, &mut k, sheet, &Edit::Turn { sheet, ids: vec![a[0]], turn: Turn::Left });
    step(&mut s, &mut k, sheet, &Edit::Turn { sheet, ids: vec![b[0]], turn: Turn::MirrorY });
    step(&mut s, &mut k, sheet, &Edit::Turn { sheet, ids: vec![a[0], c[0]], turn: Turn::Half });
    // locked, it refuses to move on both
    step(&mut s, &mut k, sheet, &Edit::SetLock { sheet, ids: vec![c[0]], on: true });
    assert_eq!(
        s.apply(&Edit::Move { sheet, ids: vec![c[0]], by: [1.0, 1.0], wires: Wires::Stay }).is_err(),
        k.apply(&Edit::Move { sheet, ids: vec![c[0]], by: [1.0, 1.0], wires: Wires::Stay }).is_err()
    );
    step(&mut s, &mut k, sheet, &Edit::SetLock { sheet, ids: vec![c[0]], on: false });
    step(&mut s, &mut k, sheet, &Edit::Order { sheet, ids: vec![a[0]], front: true });
    step(&mut s, &mut k, sheet, &Edit::Delete { sheet, ids: vec![b[0]] });
    assert_eq!(Store::sheet(&k, sheet).unwrap().graphics.len(), 2);
}

#[test]
fn undo_and_redo_of_graphics_give_the_same_model_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("graphic-undo");
    let frame = drawing("FXG001", 50.0, 30.0);
    let (ms, mk) = (s.mark(), k.mark());
    let at = spot(&s, 0.0, 0.0);
    let a = place(&mut s, &mut k, sheet, &frame, at, None);
    step(&mut s, &mut k, sheet, &Edit::Turn { sheet, ids: a.clone(), turn: Turn::Left });
    step(&mut s, &mut k, sheet, &Edit::Move { sheet, ids: a.clone(), by: [30.0, 0.0], wires: Wires::Stay });
    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    compare(&s, &k, sheet, "undo of a graphic");
    assert!(Store::sheet(&k, sheet).unwrap().graphics.is_empty());
    assert_eq!((ds.apply(&mut s), dk.apply(&mut k)), (0, 0));
    compare(&s, &k, sheet, "redo of a graphic");
    assert_eq!(Store::sheet(&k, sheet).unwrap().graphics.len(), 1);
    // deleted and brought back
    let (ms, mk) = (s.mark(), k.mark());
    step(&mut s, &mut k, sheet, &Edit::Delete { sheet, ids: a.clone() });
    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    compare(&s, &k, sheet, "undo of deleting a graphic");
}

/// What a sheet keeps of its graphics, with the drawing as the sheet holds it: symbol, place, outline, drawing bytes.
type GraphicRow = (String, kxmodel::P, Option<kxmodel::Rect>, Option<Vec<u8>>);

fn graphics_of(s: &mut kxewf::session::Session, page: i64) -> Vec<GraphicRow> {
    let (doc, m): (&kxewf::doc::Doc, Arc<Sheet>) = (s.doc(page).expect("loaded"), s.model(page).expect("model"));
    m.graphics.iter().map(|g| (g.symbol_name.clone(), g.at, g.frame, kxewf::symio::graphic_definition(doc, g))).collect()
}

#[test]
fn graphics_survive_the_way_to_ewf_and_back_with_their_drawing_and_pose() {
    let (mut s, p) = open("graphic-round");
    s.ensure_loaded(102).expect("loaded");
    let sheet = s.sheet_id(102).expect("sheet");
    let (frame, small) = (drawing("FXG001", 50.0, 30.0), drawing("FXG002", 20.0, 20.0));
    let f = s.model(102).unwrap().header.frame;
    let at = |dx: f64, dy: f64| [(f[0] + f[2] * 0.7 / 10.0).round() * 10.0 + dx, (f[1] + f[3] * 0.5 / 10.0).round() * 10.0 + dy];
    let placed = [(&frame, at(0.0, 0.0), vec![]), (&frame, at(80.0, 0.0), vec![Turn::MirrorX, Turn::Left]), (&small, at(0.0, 60.0), vec![Turn::Half]), (&frame, at(80.0, 60.0), vec![Turn::Right])];
    for (symbol, at, turn) in placed {
        s.apply(&Edit::Place { sheet, symbol: symbol.clone(), at, tag: None, turn, splice: Splice::default() }).expect("placed");
    }
    let before = graphics_of(&mut s, 102);
    assert_eq!(before.len(), 4);
    assert!(before.iter().all(|g| g.3.is_some()));

    let c1 = convert::to_kloxy(&mut s);
    assert!(!c1.report.notes.iter().any(|n| n.contains("ohne Typ")), "{:?}", c1.report.notes);
    let first = c1.sheets.iter().find(|f| f.head.number == 102).unwrap();
    let kept: Vec<&kxkxp::file::Item> = first.items.iter().filter(|i| matches!(i, kxkxp::file::Item::Graphic { .. })).collect();
    assert_eq!(kept.len(), 4, "the graphics are items of the sheet, not elements without type");
    assert!(kept.iter().any(|i| matches!(i, kxkxp::file::Item::Graphic { turn, mirror, .. } if *turn != 0 || *mirror)), "the pose against the kept drawing is read");
    assert!(c1.data.symbols.iter().any(|r| r.name == "FXG001") && c1.data.symbols.iter().any(|r| r.name == "FXG002"));

    let target = p.dir().join("Graphics.ewf");
    let (mut back, report) = convert::to_ewf(&c1.data, &c1.sheets, p.path(), &kxtest::vendor("MacSchema_Data/Formulare/A3-Formular_1.ewp"), &target).expect("written");
    assert!(!report.notes.iter().any(|n| n.contains("Grafik") || n.contains("ohne Typ")), "{:?}", report.notes);
    back.ensure_loaded(102).expect("loaded");
    assert_eq!(graphics_of(&mut back, 102), before, "symbol, place, outline and drawing come back as they were");

    // and once more: the same items
    let c2 = convert::to_kloxy(&mut back);
    let second = c2.sheets.iter().find(|f| f.head.number == 102).unwrap();
    let graphic = |f: &kxkxp::file::SheetFile| -> Vec<(String, [f64; 2], u8, bool)> {
        f.items.iter().filter_map(|i| if let kxkxp::file::Item::Graphic { symbol, at, turn, mirror, .. } = i { Some((symbol.clone(), *at, *turn, *mirror)) } else { None }).collect()
    };
    assert_eq!(graphic(first), graphic(second));
}
