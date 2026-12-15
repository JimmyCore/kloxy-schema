//! Project articles and data points in the lists of the app: added as a row of their list, changed in its cells and
//! deleted there, each one undo step of the project file; an article counts in the bill of materials. Without a project
//! file the lists say why.

use kxcore::listrows::NewRow;
use kxcore::Workspace;
use kxdocs::lists::{CellSet, ListField, RowRef};
use kxproject::{PointFunction, Project};

fn rows(w: &mut Workspace, kind: &str) -> (Vec<Vec<String>>, Vec<RowRef>, Vec<String>) {
    let d = w.doc.table_data(kind).unwrap_or_else(|e| panic!("{kind}: {e}"));
    (d.rows, d.refs, d.headers)
}

fn cell(r: &RowRef, field: ListField, value: &str) -> CellSet {
    CellSet { field, syms: vec![], value: value.into(), tag: None, wires: vec![], objects: r.objects.clone(), page: 0 }
}

#[test]
fn a_project_article_is_a_row_of_its_list_and_counts_in_the_bill_of_materials() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("project-articles");
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let new = NewRow { article: "PG16".into(), ..NewRow::default() };
    assert!(w.doc.list_row_add("projektartikel", &new).unwrap_err().contains("keinem Projekt"));
    assert!(w.project_create().ok);
    let file = p.path().with_extension("kxp");
    let plant = Project::read(&file).unwrap().objects().plants.iter().map(|(_, x)| x.code.clone()).next().expect("a plant of the sample");

    let out = w.doc.list_row_add("projektartikel", &NewRow { plant: plant.clone(), ..new.clone() }).expect("added");
    assert_eq!(out.message, "Projektartikel PG16 angelegt.");
    assert!(out.object.is_some());
    let (list, refs, headers) = rows(&mut w, "projektartikel");
    let col = |h: &str| headers.iter().position(|x| x == h).unwrap();
    assert_eq!((list.len(), list[0][col("Menge")].as_str(), list[0][col("Anlage")].as_str()), (1, "1", plant.as_str()));
    assert_eq!(refs[0].objects, vec![out.object.unwrap()]);
    assert_eq!(Project::read(&file).unwrap().objects().articles.len(), 1, "saved in the project file");

    // the cells write the project file; a refused value says why and changes nothing
    let r = refs[0].clone();
    let done = w.list_set_cells(&[cell(&r, ListField::Quantity, "12"), cell(&r, ListField::Purpose, "Verschraubung")], false).expect("set");
    assert_eq!(done.set, 2, "{}", done.message);
    let no = w.list_set_cells(&[cell(&r, ListField::Quantity, "viele")], false).unwrap();
    assert_eq!((no.set, no.refused.len()), (0, 1), "{}", no.message);
    assert!(no.message.contains("keine Zahl"), "{}", no.message);
    let (list, _, _) = rows(&mut w, "projektartikel");
    assert_eq!((list[0][col("Menge")].as_str(), list[0][col("Zweck")].as_str()), ("12", "Verschraubung"));
    let (bom, _, h) = rows(&mut w, "stueck");
    let pg = bom.iter().find(|x| x[0] == "PG16").expect("the article in the bill of materials");
    assert_eq!(pg[h.iter().position(|x| x == "Anzahl").unwrap()], "12");

    // undo: first the cells (one step), then the row
    assert!(w.undo());
    assert_eq!(rows(&mut w, "projektartikel").0[0][col("Menge")], "1");
    assert!(w.undo());
    assert!(rows(&mut w, "projektartikel").0.is_empty());
    assert!(Project::read(&file).unwrap().objects().articles.is_empty());
    assert!(w.redo());

    // deleting the row takes the object out of the project file
    let refs = rows(&mut w, "projektartikel").1;
    let touch = w.doc.list_rows_touch("projektartikel", &refs).unwrap();
    assert!(touch[0].tag.contains("PG16") && touch[0].symbols.is_empty(), "{touch:?}");
    w.doc.list_rows_delete("projektartikel", &refs).expect("deleted");
    assert!(rows(&mut w, "projektartikel").0.is_empty());
    assert!(!rows(&mut w, "stueck").0.iter().any(|x| x[0] == "PG16"));
}

#[test]
fn a_data_point_is_added_in_its_list_with_the_next_number_and_its_values_set_there() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("project-points");
    let mut w = Workspace::open(p.path());
    assert!(w.project_create().ok);
    let file = p.path().with_extension("kxp");
    let plant = Project::read(&file).unwrap().objects().plants.iter().map(|(_, x)| x.code.clone()).next().expect("a plant of the sample");

    let add = |w: &mut Workspace, f: PointFunction| w.doc.list_row_add("datenpunkte", &NewRow { plant: plant.clone(), aggregate: " pu001 ".into(), function: Some(f), ..NewRow::default() });
    assert_eq!(add(&mut w, PointFunction::Measure).unwrap().message, format!("Datenpunkt {plant}.PU001.X01 angelegt."));
    assert_eq!(add(&mut w, PointFunction::Measure).unwrap().message, format!("Datenpunkt {plant}.PU001.X02 angelegt."), "the next number of its function");
    assert_eq!(add(&mut w, PointFunction::Switch).unwrap().message, format!("Datenpunkt {plant}.PU001.S01 angelegt."));
    let none = w.doc.list_row_add("datenpunkte", &NewRow { plant: "ZZ99".into(), aggregate: "PU001".into(), ..NewRow::default() });
    assert!(none.unwrap_err().contains("ZZ99"), "a plant the project does not know");

    let (list, refs, headers) = rows(&mut w, "datenpunkte");
    let col = |h: &str| headers.iter().position(|x| x == h).unwrap();
    let x02 = list.iter().position(|r| r[col("Datenpunkt")] == "X02").expect("the row of X02");
    assert_eq!((list[x02][col("Aggregat")].as_str(), list[x02][col("Kanal")].as_str(), list[x02][col("Funktion")].as_str()), ("PU001", "AI", "Messwert"));
    let done = w.list_set_cells(&[cell(&refs[x02], ListField::Text, "Vorlauftemperatur")], false).expect("set");
    assert_eq!(done.set, 1);
    assert_eq!(rows(&mut w, "datenpunkte").0[x02][col("Text")], "Vorlauftemperatur");
    let no = w.list_set_cells(&[cell(&refs[x02], ListField::BacnetInstance, "minus")], false).unwrap();
    assert_eq!((no.set, no.refused.len()), (0, 1), "{}", no.message);
    let saved = Project::read(&file).unwrap();
    assert!(saved.objects().data_points.iter().any(|(_, d)| d.code() == "X02" && d.text == "Vorlauftemperatur"));
}
