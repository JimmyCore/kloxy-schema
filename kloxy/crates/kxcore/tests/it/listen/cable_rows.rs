//! Rows of the cable list: in a kloxy project a cable is added there before it is drawn (also several with their data),
//! renamed and deleted there with its symbol and cores, each one undo step; an EWF project refuses all with the reason.

use kxcore::listrows::{NewCable, NewRow};
use kxcore::{exec, Workspace};
use kxdocs::lists::ListField;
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
    let mut ewf = Workspace::open_ewf(p.path()); // needs the EWF session: the converted project and its source are compared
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

    // renaming: every view follows, a tag taken at plant and place is refused, one undo step
    let list = k.doc.list_data(KIND).unwrap();
    let w1 = list.refs[list.rows.iter().position(|r| r[0] == "-W1").unwrap()].clone();
    assert_eq!(k.doc.list_row_rename(KIND, &w1, "-W7").map(|o| o.message), Ok("Kabel -W1 heisst jetzt -W7.".to_string()));
    assert!(tags(&mut k).contains(&"-W7".to_string()));
    let taken = list.rows.iter().find(|r| r[0] != "-W1").map(|r| r[0].clone()).unwrap();
    assert!(k.doc.list_row_rename(KIND, &w1, &taken).is_err(), "{taken} is taken");
    assert!(k.doc.list_row_rename(KIND, &w1, " ").is_err(), "an empty tag");
    assert!(exec(&mut k, "edit.undo").ok);
    assert!(tags(&mut k).contains(&"-W1".to_string()), "one undo step");
    let refused = kxewf::session::store::EWF_CABLES;
    assert_eq!(ewf.doc.list_row_rename(KIND, &w1, "W7").map(|o| o.message), Err(refused.to_string()));

    // several cables with their data in one step; one refused value adds none
    let at = |tag: &str, data: Vec<(ListField, &str)>| NewCable { row: NewRow { tag: tag.into(), page: 104, ..NewRow::default() }, data: data.into_iter().map(|(f, v)| (f, v.to_string())).collect() };
    let before = tags(&mut k);
    let bad = [at("", vec![(ListField::CableLength, "12,5 m")]), at("", vec![(ListField::CableLength, "zwölf")])];
    assert!(k.doc.cables_add(&bad).is_err());
    assert_eq!(tags(&mut k), before, "nothing added");
    assert!(k.doc.cables_add(&[at("", vec![(ListField::Bezeichnung, "x")])]).is_err(), "a column that is no data of the cable");
    let good = [at("", vec![(ListField::CableLength, "12,5 m"), (ListField::CableLaying, "Kanal")]), at("", vec![])];
    let (ids, message) = k.doc.cables_add(&good).expect("added");
    assert_eq!((ids.len(), message.as_str()), (2, "Kabel -W2, -W3 angelegt."), "the numbers count the cables of the same call");
    let devs = k.doc.devices();
    let c = devs.cable(ids[0]).unwrap();
    assert_eq!((c.attrs.length_m.as_ref().map(|k| k.value), c.attrs.laying.as_ref().map(|k| k.value.as_str())), (Some(12.5), Some("Kanal")));
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(tags(&mut k), before, "one undo step for both");

    assert_eq!(ewf.doc.list_row_add(KIND, &new).map(|o| o.message), Err(refused.to_string()));
    assert_eq!(ewf.doc.list_rows_delete(KIND, &refs).map(|o| o.message), Err(refused.to_string()));
    assert!(tags(&mut ewf).contains(&"-104W2".to_string()), "EWF keeps it");
}
