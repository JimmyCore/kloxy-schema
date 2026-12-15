//! Cells of the cable list on a kloxy project: the data of a cable (length, ends, article …) is written into its
//! record, also for a cable without a symbol, all cells one undo step; EWF keeps that data at the symbol and offers no
//! such column.

use kxcore::listrows::NewRow;
use kxcore::{exec, Workspace};
use kxdocs::lists::{CellSet, ListData, ListField};

const KIND: &str = "kabel";

fn col(d: &ListData, header: &str) -> usize {
    d.headers.iter().position(|h| h == header).unwrap_or_else(|| panic!("column {header}"))
}

fn row(d: &ListData, tag: &str) -> usize {
    d.rows.iter().position(|r| r[0] == tag).unwrap_or_else(|| panic!("row {tag}"))
}

fn cell(d: &ListData, tag: &str, field: ListField, value: &str) -> CellSet {
    let r = &d.refs[row(d, tag)];
    CellSet { field, syms: r.syms.clone(), value: value.into(), tag: r.tag, wires: r.wires.clone(), page: r.page }
}

#[test]
fn the_data_of_a_cable_is_set_in_the_cable_list_of_a_kloxy_project_and_not_offered_in_ewf() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("cable-cells");
    let mut ewf = Workspace::open_ewf(p.path()); // needs the EWF session: the converted project and its source are compared
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    k.doc.list_row_add(KIND, &NewRow { page: 104, ..NewRow::default() }).expect("a cable without a symbol");
    let before = k.doc.list_data(KIND).unwrap();
    assert_eq!(before.edit[col(&before, "Länge")], Some(ListField::CableLength));
    assert_eq!(before.edit[col(&before, "Von")], Some(ListField::CableFrom));

    let cells = [
        cell(&before, "-W1", ListField::CableLength, "25,5"),
        cell(&before, "-W1", ListField::CableFrom, "+UV1"),
        cell(&before, "-W1", ListField::Typ, "NYM-J 3x1,5"),
        cell(&before, "-104W2", ListField::CableLength, "40"),
    ];
    let out = k.list_set_cells(&cells, false).expect("set");
    assert_eq!((out.set, out.refused.len()), (4, 0), "{}", out.message);
    let d = k.doc.list_data(KIND).unwrap();
    let w1 = &d.rows[row(&d, "-W1")];
    assert_eq!(w1[col(&d, "Länge")], "25.5");
    assert_eq!(w1[col(&d, "Von")], "UV1");
    assert_eq!(w1[col(&d, "Artikel")], "NYM-J 3x1,5");
    assert_eq!((w1[col(&d, "Adern")].as_str(), w1[col(&d, "Querschnitt")].as_str()), ("3", "1.5"), "type data follow the article");
    assert_eq!(d.rows[row(&d, "-104W2")][col(&d, "Länge")], "40");

    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(k.doc.list_data(KIND).unwrap().rows, before.rows, "all cells are one undo step");

    // a value that does not fit, or a field a cable without a symbol lacks, changes nothing
    let bad = [cell(&before, "-W1", ListField::CableLength, "30"), cell(&before, "-W1", ListField::CableCores, "viele")];
    let out = k.list_set_cells(&bad, false).unwrap();
    assert_eq!((out.set, out.refused.iter().map(|r| r.index).collect::<Vec<_>>()), (0, vec![1]), "{}", out.message);
    let out = k.list_set_cells(&[cell(&before, "-W1", ListField::Bezeichnung, "Speisung")], false).unwrap();
    assert_eq!(out.refused[0].reason, "Ein Kabel ohne Symbol hat keine Bezeichnung.");
    assert_eq!(k.doc.list_data(KIND).unwrap().rows, before.rows);

    let e = ewf.doc.table_data(KIND).unwrap();
    assert_eq!(e.edit[col(&e, "Länge")], None, "EWF keeps the length at the symbol");
    assert_eq!(e.edit[col(&e, "Artikel")], Some(ListField::Typ));
}
