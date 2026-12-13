//! Rows of the cable list: in a kloxy project a cable is added there before it is drawn and deleted there with its
//! symbol and cores, each one undo step; an EWF project refuses both with the reason.

use kxcore::listrows::NewRow;
use kxcore::{exec, Workspace};
use kxmodel::TagId;

const KIND: &str = "kabel";

fn tags(w: &mut Workspace) -> Vec<String> {
    let list = w.doc.list_data(KIND).expect("the cable list");
    list.rows.iter().map(|r| r[0].clone()).collect()
}

#[test]
fn a_cable_is_added_and_deleted_in_the_cable_list_of_a_kloxy_project_and_refused_in_ewf() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("cable-rows");
    let mut ewf = Workspace::open(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    let before = tags(&mut k);
    assert_eq!(before, tags(&mut ewf), "the cable list reads the same on both");

    // plant and place of the sheet the cables of the sample are on
    let new = NewRow { page: 104, ..NewRow::default() };
    let out = k.doc.list_row_add(KIND, &new).expect("added");
    assert_eq!(out.message, "Kabel -W1 angelegt.");
    let list = k.doc.list_data(KIND).unwrap();
    let row = list.rows.iter().position(|r| r[0] == "-W1").expect("a row of the new cable");
    assert_eq!((list.refs[row].tag, list.refs[row].syms.len()), (out.cable.map(TagId::Cable), 0), "not drawn, but a cable the sheet can show");
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(tags(&mut k), before, "one undo step");
    assert!(exec(&mut k, "edit.redo").ok);

    // deleting a drawn cable shows first what goes along, then takes its symbol and cores
    let drawn = list.rows.iter().position(|r| r[0] == "-104W2").expect("a drawn cable");
    let refs = [list.refs[drawn].clone()];
    let touch = k.doc.list_rows_touch(KIND, &refs).expect("what it touches");
    assert_eq!((touch[0].tag.as_str(), touch[0].symbols.len()), ("104W2", 1));
    assert!(!touch[0].cores.is_empty(), "{touch:?}");
    k.doc.list_rows_delete(KIND, &refs).expect("deleted");
    assert!(!tags(&mut k).contains(&"-104W2".to_string()));
    let m = k.doc.model(104).unwrap();
    assert!(refs[0].syms.iter().all(|s| m.placement(*s).is_none()), "no view of it on its sheet");
    assert!(k.doc.list_rows_touch("geraete", &refs).is_err(), "only the cable list has rows of its own");

    let refused = kxewf::session::store::EWF_CABLES;
    assert_eq!(ewf.doc.list_row_add(KIND, &new).map(|o| o.message), Err(refused.to_string()));
    assert_eq!(ewf.doc.list_rows_delete(KIND, &refs).map(|o| o.message), Err(refused.to_string()));
    assert!(tags(&mut ewf).contains(&"-104W2".to_string()), "EWF keeps it");
}
