//! Cores of connections on a kloxy project: a core typed into the connection list is assigned to the conductors of
//! that connection, the core list shows where it runs, the check names a core on two connections and the free cores;
//! the properties of the wire show and set the same; deleting the cable takes the cores off. EWF shows a core by its symbol and offers no such column.

use kxcore::listrows::NewRow;
use kxcore::{exec, Workspace};
use kxdocs::lists::{CellSet, ListData, ListField};

fn col(d: &ListData, header: &str) -> usize {
    d.headers.iter().position(|h| h == header).unwrap_or_else(|| panic!("column {header}"))
}

fn core_cell(d: &ListData, row: usize, value: &str) -> CellSet {
    let r = &d.refs[row];
    CellSet { field: ListField::Core, syms: vec![], value: value.into(), tag: None, wires: r.wires.clone(), page: r.page }
}

fn findings(w: &mut Workspace) -> Vec<String> {
    w.doc.connection_findings().expect("check").into_iter().map(|f| f.text).collect()
}

#[test]
fn a_core_typed_into_the_connection_list_runs_there_and_the_check_names_cores_used_twice_and_free() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("core-cells");
    let mut ewf = Workspace::open_ewf(p.path()); // needs the EWF session: the converted project and its source are compared
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);

    // a cable of three cores that is not drawn
    let cable = k.doc.list_row_add("kabel", &NewRow { tag: "W90".into(), page: 104, ..NewRow::default() }).expect("added").cable;
    let cables = k.doc.list_data("kabel").unwrap();
    let row = cables.rows.iter().position(|r| r[0] == "-W90").unwrap();
    let r = &cables.refs[row];
    let article = CellSet { field: ListField::Typ, syms: vec![], value: "NYM-J 3x1,5".into(), tag: r.tag, wires: vec![], page: 0 };
    assert_eq!(k.list_set_cells(&[article], false).unwrap().set, 1);
    assert!(r.tag == cable.map(kxmodel::TagId::Cable));

    let before = k.doc.table_data("verbindungen").unwrap();
    let cores = col(&before, "Adern");
    assert_eq!(before.edit[cores], Some(ListField::Core));
    let (a, b) = (0, before.refs.iter().position(|x| x.page != before.refs[0].page || x.wires != before.refs[0].wires).expect("a second net"));
    let out = k.list_set_cells(&[core_cell(&before, a, "-W90:1")], false).unwrap();
    assert_eq!(out.set, 1, "{}", out.message);
    let after = k.doc.table_data("verbindungen").unwrap();
    assert!(after.rows[a][cores].split(", ").any(|x| x == "-W90:1"), "{:?}", after.rows[a]);

    // the core list shows the connection the core runs in
    let list = k.doc.table_data("adern").unwrap();
    let w1 = list.rows.iter().find(|r| r[0] == "-W90" && r.contains(&"1".to_string())).expect("core 1 of -W90");
    assert!(w1.contains(&before.rows[a][col(&before, "Von")]), "{w1:?}");

    let f = findings(&mut k);
    assert!(f.contains(&"Ader -W90:2 ist frei.".to_string()), "{f:?}");
    assert!(!f.iter().any(|t| t.contains("-W90:1 führt")), "{f:?}");

    // the properties of the wire show and set the same core
    let (pg, ws) = (before.refs[a].page, before.refs[a].wires.clone());
    assert_eq!(k.doc.wire_core(pg, &ws).as_deref(), Some("-W90:1"));
    k.wire_set_core(pg, &ws, "").expect("taken off");
    assert_eq!(k.doc.wire_core(pg, &ws).as_deref(), Some(""));
    k.wire_set_core(pg, &ws, "-W90:1").expect("set again at the wire");
    assert_eq!(ewf.doc.wire_core(pg, &ws), None, "EWF shows a core by its symbol");
    assert_eq!(ewf.wire_set_core(pg, &ws, "-W90:1"), Err(kxewf::session::store::EWF_CORES.to_string()));

    // the same core on a second connection, and a core the cable does not have
    assert_eq!(k.list_set_cells(&[core_cell(&before, b, "-W90:1")], false).unwrap().set, 1);
    assert!(findings(&mut k).iter().any(|t| t.starts_with("Ader -W90:1 führt mehrere Leiter")));
    let refused = k.list_set_cells(&[core_cell(&before, b, "-W90:7")], false).unwrap();
    assert_eq!(refused.refused[0].reason, "Das Kabel -W90 hat keine Ader 7 (Adern 1, 2, 3).");

    // undo takes the second assignment back, deleting the cable takes the first off its conductors
    assert!(exec(&mut k, "edit.undo").ok);
    assert!(!findings(&mut k).iter().any(|t| t.contains("führt mehrere Leiter")));
    let refs = [cables.refs[row].clone()];
    k.doc.list_rows_delete("kabel", &refs).expect("deleted");
    assert!(!k.doc.table_data("verbindungen").unwrap().rows[a][cores].contains("-W90"), "the cores went with the cable");
    assert!(k.doc.core_links().iter().all(|u| u.drawn.is_some()), "no assigned core is left");

    let e = ewf.doc.table_data("verbindungen").unwrap();
    assert_eq!(e.edit[col(&e, "Adern")], None, "EWF draws a core as a symbol");
}
