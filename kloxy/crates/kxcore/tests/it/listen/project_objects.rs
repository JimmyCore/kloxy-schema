//! Project articles and data points in the lists of the app: added as a row of their list, changed in its cells and
//! deleted there, each one undo step; an article counts in the bill of materials. A schematic without a project keeps
//! its own and hands them to the project it joins; a data point the project holds differently waits for a choice.

use kxcore::listrows::NewRow;
use kxcore::settings::Scope;
use kxcore::Workspace;
use kxdocs::lists::{CellSet, ListField, RowRef};
use kxproject::{PointFunction, Project};
use kxsdk::api::project::solution::Choice;
use serde_json::json;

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
    assert!(w.project_create().ok);
    let file = p.path().with_extension("kxp");
    let plant = Project::read(&file).unwrap().objects().plants.iter().map(|(_, x)| x.code.clone()).next().expect("a plant of the sample");

    let out = w.doc.list_row_add("projektartikel", &NewRow { plant: plant.clone(), ..new.clone() }).expect("added");
    assert!(out.message.contains("PG16"), "{}", out.message);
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
    assert!(add(&mut w, PointFunction::Measure).unwrap().message.contains("PU001.X01"));
    assert!(add(&mut w, PointFunction::Measure).unwrap().message.contains("PU001.X02"), "the next number of its function");
    assert!(add(&mut w, PointFunction::Switch).unwrap().message.contains("PU001.S01"));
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

/// A plant the sample draws on a sheet.
fn drawn_plant(w: &Workspace) -> String {
    w.doc.page_nums().into_iter().map(|n| w.doc.plant_and_place(n).0).find(|c| !c.is_empty()).expect("a sheet of the sample names its plant")
}

fn col(headers: &[String], h: &str) -> usize {
    headers.iter().position(|x| x == h).unwrap_or_else(|| panic!("column {h}"))
}

#[test]
fn without_a_project_the_schematic_keeps_its_own_articles_and_data_points_and_hands_them_to_the_project() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("own-objects");
    let mut w = Workspace::open(p.path());
    let plant = drawn_plant(&w);
    w.doc.list_row_add("projektartikel", &NewRow { article: "PG16".into(), plant: plant.clone(), ..NewRow::default() }).expect("an article without a project");
    let out = w.doc.list_row_add("datenpunkte", &NewRow { plant: plant.clone(), aggregate: "PU001".into(), function: Some(PointFunction::Measure), ..NewRow::default() }).expect("a data point");
    assert!(out.message.contains("PU001.X01"), "{}", out.message);
    let id = out.object.unwrap();
    let t = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().ctx_page = 102;
    w.ai_set_mode(t, "freigabe").unwrap();
    let edit = serde_json::json!({"cells":[{"object":id.code(),"key":"aggregate","was":"PU001","text":"PU010"}]});
    let result = w.ai_tool(t, "engineering_cells_set", &edit).unwrap().0;
    assert_eq!(result["point_changes"].as_array().unwrap().len(), 1);
    w.discard_proposal().unwrap();
    assert!(w.doc.project.is_none());
    let none = w.doc.list_row_add("datenpunkte", &NewRow { plant: "ZZ99".into(), aggregate: "PU001".into(), ..NewRow::default() });
    assert!(none.unwrap_err().contains("weder im Projekt noch im Schema"), "a plant the schematic does not draw");

    let (list, refs, h) = rows(&mut w, "projektartikel");
    assert_eq!((list.len(), list[0][col(&h, "Anlage")].as_str()), (1, plant.as_str()));
    assert!(w.list_set_cells(&[cell(&refs[0], ListField::Quantity, "12")], false).unwrap().set == 1);
    let (bom, _, bh) = rows(&mut w, "stueck");
    assert_eq!(bom.iter().find(|x| x[0] == "PG16").expect("in the bill of materials")[col(&bh, "Anzahl")], "12");
    let (points, _, ph) = rows(&mut w, "datenpunkte");
    assert!(points.iter().any(|r| r[col(&ph, "Aggregat")] == "PU001" && r[col(&ph, "Datenpunkt")] == "X01"));
    assert!(w.undo(), "a change of the own objects is an undo step");
    assert_eq!(rows(&mut w, "projektartikel").0[0][col(&h, "Menge")], "1");
    assert!(w.redo());

    // saved with the schematic and there again when it opens
    w.save().unwrap();
    drop(w);
    let mut w = Workspace::open(p.path());
    assert_eq!(rows(&mut w, "projektartikel").0[0][col(&h, "Menge")], "12");

    // a new project takes them; the schematic keeps none of its own
    let r = w.project_create();
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Ins Projekt übernommen: 1 Projektartikel, 1 Datenpunkte"), "{}", r.message);
    let file = p.path().with_extension("kxp");
    let saved = Project::read(&file).unwrap();
    assert_eq!((saved.objects().articles.len(), saved.objects().data_points.len()), (1, 1));
    assert_eq!(w.doc.kloxy.as_ref().unwrap().own_objects(), "");
    assert_eq!(rows(&mut w, "projektartikel").0.len(), 1, "now shown from the project file");
    // undo of the project gives them back to the schematic
    assert!(w.undo());
    assert!(w.doc.project.is_none());
    assert!(!w.doc.kloxy.as_ref().unwrap().own_objects().is_empty());
    assert_eq!(rows(&mut w, "projektartikel").0[0][col(&h, "Menge")], "12");
}

#[test]
fn an_own_data_point_the_project_holds_differently_waits_for_the_drafters_choice() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("own-conflict");
    let second = p.dir().join("Schrank 2").join("Halle_Sued.ewf");
    kxtest::copy_dir(p.path(), &second);
    let file = p.path().with_extension("kxp");

    // the first schematic makes the project, with plant codes unique in it, and a data point X01
    let mut a = Workspace::open(p.path());
    let plant = drawn_plant(&a);
    assert!(a.project_create().ok);
    let r = a.setting_set("plants.code_scope", Scope::Project, Some(json!("projekt")), "");
    assert!(r.ok, "{}", r.message);
    let point = || NewRow { plant: plant.clone(), aggregate: "PU001".into(), function: Some(PointFunction::Measure), ..NewRow::default() };
    a.doc.list_row_add("datenpunkte", &point()).unwrap();
    let (_, refs, _) = rows(&mut a, "datenpunkte");
    let x01 = refs.iter().find(|r| !r.objects.is_empty()).unwrap().clone();
    assert_eq!(a.list_set_cells(&[cell(&x01, ListField::Text, "Vorlauf")], false).unwrap().set, 1);
    a.save().unwrap();
    drop(a);

    // the second one, on its own, has an X01 of its own and an X02
    let mut b = Workspace::open(&second);
    assert!(b.project_state().file.is_none());
    b.doc.list_row_add("datenpunkte", &point()).unwrap();
    b.doc.list_row_add("datenpunkte", &point()).unwrap();
    let (list, refs, h) = rows(&mut b, "datenpunkte");
    let at = list.iter().position(|r| r[col(&h, "Datenpunkt")] == "X01").unwrap();
    assert_eq!(b.list_set_cells(&[cell(&refs[at], ListField::Text, "Rücklauf")], false).unwrap().set, 1);

    let r = b.project_add_to(&file);
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("1 Datenpunkte stehen im Projekt anders"), "{}", r.message);
    let key = format!("{plant}.PU001.X01");
    let st = b.project_state();
    assert_eq!(st.own_points.len(), 1, "{st:?}");
    assert_eq!(st.own_points[0].key, key);
    assert!(st.own_points[0].schematic.contains("Rücklauf") && st.own_points[0].project.as_deref().is_some_and(|x| x.contains("Vorlauf")), "{:?}", st.own_points);
    let text_of = |code: &str| Project::read(&file).unwrap().objects().data_points.iter().find(|(_, d)| d.code() == code).map(|(_, d)| d.text.clone());
    assert_eq!(text_of("X02").as_deref(), Some(""), "the point the project lacked went in");

    // into the project: the schematic's values replace the project's, one undo step
    let r = b.project_own_resolve(&key, Choice::IntoProject);
    assert!(r.ok, "{}", r.message);
    assert_eq!(text_of("X01").as_deref(), Some("Rücklauf"));
    assert!(b.project_state().own_points.is_empty());
    assert!(b.undo());
    assert_eq!(text_of("X01").as_deref(), Some("Vorlauf"));
    assert_eq!(b.project_state().own_points.len(), 1);
    // keep the project's: the own one goes
    let r = b.project_own_resolve(&key, Choice::UseProject);
    assert!(r.ok, "{}", r.message);
    assert!(b.project_state().own_points.is_empty());
    assert_eq!(text_of("X01").as_deref(), Some("Vorlauf"));
    assert!(!b.project_own_resolve(&key, Choice::UseProject).ok, "nothing waits any more");
}

#[test]
fn a_project_article_and_a_data_point_have_a_form_with_every_field() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("object-form");
    let mut w = Workspace::open(p.path());
    let plant = drawn_plant(&w);
    let art = w.doc.list_row_add("projektartikel", &NewRow { article: "PG16".into(), plant: plant.clone(), ..NewRow::default() }).unwrap().object.unwrap();
    let pt = w.doc.list_row_add("datenpunkte", &NewRow { plant: plant.clone(), aggregate: "PU001".into(), function: Some(PointFunction::Switch), ..NewRow::default() }).unwrap().object.unwrap();

    let f = w.doc.project_object_form(art).unwrap();
    let labels: Vec<&str> = f.fields.iter().map(|x| x.label).collect();
    assert_eq!(labels, ["Zweck", "Artikel", "Menge", "Einheit", "Text", "Anlage", "Schrank"]);
    let plant_field = f.fields.iter().find(|x| x.field == ListField::Plant).unwrap();
    assert!(plant_field.value == plant && plant_field.choices.contains(&plant), "{plant_field:?}");

    let f = w.doc.project_object_form(pt).unwrap();
    assert_eq!(f.title, format!("Datenpunkt {plant}.PU001.S01"));
    let code = f.fields.iter().find(|x| x.field == ListField::PointCode).unwrap();
    assert_eq!(code.value, "S01");
    // a field of the form is set like a cell: the key changes and the number goes to the next free one
    let set =
        |w: &mut Workspace, field: ListField, v: &str| w.list_set_cells(&[CellSet { field, syms: vec![], value: v.into(), tag: None, wires: vec![], objects: vec![pt], page: 0 }], false).unwrap();
    assert_eq!(set(&mut w, ListField::PointCode, "R").set, 1);
    assert_eq!(w.doc.project_object_form(pt).unwrap().title, format!("Datenpunkt {plant}.PU001.R01"));
    assert_eq!(set(&mut w, ListField::Aggregate, "pu002").set, 1);
    assert_eq!(set(&mut w, ListField::Bacnet, "Binary Input").set, 1);
    let f = w.doc.project_object_form(pt).unwrap();
    assert_eq!(f.title, format!("Datenpunkt {plant}.PU002.R01"));
    assert_eq!(f.fields.iter().find(|x| x.field == ListField::Bacnet).unwrap().value, "Binary Input");
    assert!(w.doc.project_object_form(kxproject::ObjectId::from_code("plant:1").unwrap()).is_err());
}

#[test]
fn planning_preview_cancellation_and_standalone_handoff() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("planning-handoff");
    let mut w = Workspace::open(p.path());
    let read = |w: &mut Workspace| w.planning(json!({"revision":"","actions":[]}), None).unwrap()["snapshot"].clone();
    let before = read(&mut w);
    let input = json!({"revision":before["revision"],"actions":[{"op":"add","id":"K","kind":"room_type","name":"Klasse","quantity":24,"source":{"document":"Brief","author":"A","version":"1","location":"1"}}]});
    let preview = w.planning(input.clone(), None).unwrap();
    assert_eq!(read(&mut w), before);
    let token = preview["token"].as_str().unwrap().to_string();
    let mut changed = input.clone();
    changed["actions"][0]["quantity"] = json!(30);
    assert!(w.planning(changed, Some(token.clone())).is_err());
    w.planning(input, Some(token)).unwrap();
    assert_eq!(read(&mut w)["counts"]["K"]["planned"], 24);
    assert!(w.undo());
    assert_eq!(read(&mut w), before);
    assert!(w.redo());
    w.save().unwrap();
    drop(w);
    let mut w = Workspace::open(p.path());
    assert_eq!(read(&mut w)["counts"]["K"]["remaining"], 24);
    assert!(w.project_create().ok);
    let file = p.path().with_extension("kxp");
    assert_eq!(Project::read(&file).unwrap().planning().items().len(), 1);
    w.save().unwrap();
    drop(w);
    let mut w = Workspace::open(p.path());
    assert_eq!(read(&mut w)["counts"]["K"]["assigned"], 0);
}
