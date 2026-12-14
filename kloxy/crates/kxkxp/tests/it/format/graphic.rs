//! A graphic is an item of the sheet file: the model reads it, it is drawn by its symbol where it stands, it is locked
//! by the user, turned about its insertion point and copied with its symbol, and a store without a symbol reader
//! refuses to place one.

use crate::format::fixture::{project, sheet, Dir};
use kxkxp::file::Item;
use kxkxp::store::Project;
use kxkxp::Folder;
use kxmodel::draw::Prim;
use kxmodel::edit::{Edit, Store, Turn};
use kxmodel::{ElementId, SheetId, What};

fn opened(d: &Dir) -> Project {
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    let mut p = Project::new(Folder::open(d.path()).unwrap());
    p.folder.sheet(2).unwrap();
    p
}

const GRAPHIC: u32 = 9;

fn graphic(p: &Project) -> Item {
    p.folder.loaded(2).unwrap().items.iter().find(|i| i.id() == GRAPHIC).cloned().expect("the graphic")
}

#[test]
fn the_model_reads_a_graphic_with_its_symbol_place_and_outline() {
    let d = Dir::new("graphic-model");
    let p = opened(&d);
    let m = Store::sheet(&p, SheetId::from_u32(2)).unwrap();
    let id = ElementId::from_u32(GRAPHIC);
    assert!(matches!(m.what(id), What::Graphic(0)));
    let g = &m.graphics[0];
    assert_eq!((g.symbol_name.as_str(), g.at, g.frame), ("FXG001", [500.0, 300.0], Some([495.0, 295.0, 545.0, 325.0])));
    assert_eq!(m.extent(id), Some([495.0, 295.0, 545.0, 325.0]));
    assert!(m.user_locked.contains(&id), "the lock of the item is the lock of the element");
}

#[test]
fn a_graphic_is_drawn_by_its_symbol_with_its_pose() {
    let d = Dir::new("graphic-draw");
    let mut p = opened(&d);
    let f = p.folder.loaded(2).unwrap().clone();
    let seen = std::cell::RefCell::new(Vec::new());
    let drawn = kxkxp::draw::sheet_items(
        &f,
        &|name, at, turn, mirror| {
            seen.borrow_mut().push((name.to_string(), at, turn, mirror));
            vec![Prim::Path { pts: vec![at], closed: false, stroke: None, fill: None }]
        },
        &[],
    );
    assert!(seen.borrow().contains(&("FXG001".to_string(), [500.0, 300.0], 3, true)));
    assert!(drawn.iter().any(|i| i.obj == Some(ElementId::from_u32(GRAPHIC))));
    // without a reader of symbols nothing of it is drawn, and placing is refused
    assert!(p.draw(SheetId::from_u32(2)).unwrap().iter().all(|i| i.obj != Some(ElementId::from_u32(GRAPHIC))));
}

#[test]
fn a_graphic_turns_about_its_insertion_point_and_the_pose_follows() {
    let d = Dir::new("graphic-turn");
    let mut p = opened(&d);
    let sheet = SheetId::from_u32(2);
    // unlocked first: a locked element does not turn
    p.apply(&Edit::SetLock { sheet, ids: vec![ElementId::from_u32(GRAPHIC)], on: false }).unwrap();
    p.apply(&Edit::Turn { sheet, ids: vec![ElementId::from_u32(GRAPHIC)], turn: Turn::Left }).unwrap();
    let Item::Graphic { at, turn, mirror, frame, .. } = graphic(&p) else { panic!("a graphic") };
    // mirrored and turned three quarters, a quarter more: mirrored and not turned
    assert_eq!((at, turn, mirror), ([500.0, 300.0], 0, true));
    // the box of 50 by 30 about its point turned a quarter: width and height swap, the point stays inside
    let f = frame.unwrap();
    assert_eq!((f[2] - f[0], f[3] - f[1]), (30.0, 50.0));
    assert_eq!(f, [475.0, 295.0, 505.0, 345.0]);
    p.apply(&Edit::Move { sheet, ids: vec![ElementId::from_u32(GRAPHIC)], by: [10.0, -5.0], wires: kxmodel::edit::Wires::Stay }).unwrap();
    let Item::Graphic { at, frame, .. } = graphic(&p) else { panic!("a graphic") };
    assert_eq!(at, [510.0, 295.0]);
    let moved = frame.unwrap();
    assert_eq!((moved[0], moved[1]), (f[0] + 10.0, f[1] - 5.0), "the outline moves with it");
    p.apply(&Edit::Delete { sheet, ids: vec![ElementId::from_u32(GRAPHIC)] }).unwrap();
    assert!(Store::sheet(&p, sheet).unwrap().graphics.is_empty());
}

#[test]
fn placing_a_graphic_without_a_symbol_reader_is_refused() {
    let d = Dir::new("graphic-refuse");
    let mut p = opened(&d);
    let def = std::sync::Arc::new(kxmodel::edit::SymbolDef { name: "FXG001".into(), library: None, body: kxmodel::edit::SymbolBody::Ewf(vec![]) });
    let place = Edit::Place { sheet: SheetId::from_u32(2), symbol: kxmodel::edit::Symbol::Defined(def), at: [0.0, 0.0], tag: None, turn: vec![], splice: Default::default() };
    assert!(p.apply(&place).is_err());
}
