//! The tables of the engineering objects on the sample project: shown, set by cell and by row, taken to Excel and CSV
//! and back, each change one undo step and saved in the project file.

use kxcore::engineering_tables::CellIn;
use kxcore::{exec, Workspace};
use kxproject::{ObjectId, Project};

/// The sample as a kloxy project whose schematic gave its aggregates to the project.
fn open(tag: &str) -> (kxtest::Projekt, Workspace, std::path::PathBuf) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    assert!(w.project_create().ok);
    assert!(exec(&mut w, "proj.aggregates.take").ok);
    let file = p.path().with_extension("kxp");
    (p, w, file)
}

fn names(w: &Workspace, kind: &str) -> Vec<(String, String)> {
    let t = w.doc.engineering_table(kind).unwrap();
    let at = |key: &str| t.columns.iter().position(|c| c.key == key).unwrap();
    t.rows.iter().map(|r| (r.cells[at("code")].clone(), r.cells[at("name")].clone())).collect()
}

#[test]
fn the_tables_show_what_the_schematic_gave_the_project() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, w, _file) = open("tables-show");
    let kinds: Vec<String> = w.doc.engineering_tables().into_iter().map(|t| t.kind).collect();
    assert_eq!(kinds, ["plant", "aggregate", "data_point", "bus_segment", "bus_device", "station"]);
    let plants = w.doc.engineering_table("plant").unwrap();
    assert!(plants.rows.iter().any(|r| r.cells[0] == "L01"), "{plants:?}");
    let aggregates = w.doc.engineering_table("aggregate").unwrap();
    assert_eq!(aggregates.rows.len(), 6, "the six aggregates of the sample");
    let tag = aggregates.columns.iter().position(|c| c.key == "tag").unwrap();
    assert!(aggregates.rows.iter().any(|r| r.cells[tag] == "KL001"));
    // a link column offers the plants of the schematic, a choice its labels
    let plant = aggregates.columns.iter().find(|c| c.key == "plant").unwrap();
    assert!(plant.choices.contains(&"L01".to_string()) && plant.ty == "link");
    assert!(aggregates.columns.iter().find(|c| c.key == "connection").unwrap().choices.contains(&"Über Bus".to_string()));
    assert!(w.doc.engineering_table("offer").is_err());
}

#[test]
fn cells_rows_and_removals_are_one_undo_step_each_and_saved_in_the_project_file() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, file) = open("tables-edit");
    let held = |f: &std::path::Path| Project::read(f).unwrap().objects().aggregates.iter().map(|(_, a)| (a.tag(), a.name.clone())).collect::<Vec<_>>();
    let table = w.doc.engineering_table("aggregate").unwrap();
    let (first, tag) = (table.rows[0].id, table.rows[0].cells[table.columns.iter().position(|c| c.key == "tag").unwrap()].clone());

    // two cells of two objects, one step
    let second = table.rows[1].id;
    let msg = w
        .doc
        .engineering_cells_set(vec![
            CellIn { object: first, key: "name".into(), text: "Umbenannt A".into() },
            CellIn { object: second, key: "name".into(), text: "Umbenannt B".into() },
            CellIn { object: second, key: "connection".into(), text: "Über Bus".into() },
        ])
        .unwrap();
    assert!(msg.contains("3 Zellen"), "{msg}");
    assert!(held(&file).iter().any(|(t, n)| *t == tag && n == "Umbenannt A"));
    assert!(w.undo());
    assert!(!held(&file).iter().any(|(_, n)| n.starts_with("Umbenannt")), "one undo takes all three cells back");
    assert!(w.redo());
    assert!(held(&file).iter().any(|(_, n)| n == "Umbenannt B"));

    // a refused cell changes none
    let before = std::fs::read(&file).unwrap();
    let e = w
        .doc
        .engineering_cells_set(vec![CellIn { object: first, key: "name".into(), text: "Nie".into() }, CellIn { object: first, key: "connection".into(), text: "Gibt es nicht".into() }])
        .unwrap_err();
    assert!(e.contains("Gibt es nicht"), "{e}");
    assert_eq!(std::fs::read(&file).unwrap(), before);
    assert!(w.doc.engineering_cells_set(vec![CellIn { object: first, key: "tag".into(), text: "X".into() }]).is_err(), "a derived column is not written");

    // rows: a plant, its aggregates and data points, in three steps
    let row = |cells: &[(&str, &str)]| cells.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
    let (_, m) = w.doc.engineering_rows_add("plant", vec![row(&[("code", "H20"), ("name", "Heizgruppe 2")])]).unwrap();
    assert!(m.contains("angelegt"), "{m}");
    let (ids, _) = w
        .doc
        .engineering_rows_add("aggregate", vec![row(&[("plant", "H20"), ("code", "PU"), ("number", "001"), ("name", "Pumpe")]), row(&[("plant", "H20"), ("code", "MV"), ("number", "001")])])
        .unwrap();
    assert_eq!(ids.len(), 2);
    let (points, _) = w
        .doc
        .engineering_rows_add(
            "data_point",
            vec![row(&[("plant", "H20"), ("aggregate", "PU001"), ("function", "Schaltbefehl")]), row(&[("plant", "H20"), ("aggregate", "PU001"), ("function", "Betriebsmeldung")])],
        )
        .unwrap();
    assert_eq!(points.len(), 2);
    assert_eq!(held(&file).len(), 8);

    // removal: the plant is still used, its objects go first
    let e = w.doc.engineering_rows_remove(&[ObjectId::from_code("plant:2").unwrap_or(first)]).unwrap_err();
    assert!(!e.is_empty());
    let plant_id = w.doc.engineering_table("plant").unwrap().rows.iter().find(|r| r.cells[0] == "H20").unwrap().id;
    let e = w.doc.engineering_rows_remove(&[plant_id]).unwrap_err();
    assert!(e.contains("wird noch verwendet"), "{e}");
    let all: Vec<ObjectId> = points.iter().chain(ids.iter()).copied().chain([plant_id]).collect();
    let m = w.doc.engineering_rows_remove(&all).unwrap();
    assert!(m.contains("5 Zeilen"), "{m}");
    assert_eq!(held(&file).len(), 6);
    assert!(w.undo());
    assert_eq!(held(&file).len(), 8, "the removal is one step");
    assert_eq!(names(&w, "aggregate").len(), 8);
}

#[test]
fn the_export_edited_in_excel_and_imported_again_gives_the_same_model_plus_the_changes() {
    let _s = kxcore::settings::SettingsHere::enter();
    let _company = kxcore::projdata::CompanyDirHere::enter(kxtest::Temp::new("tables-company").join("Firma"));
    let (p, mut w, file) = open("tables-excel");
    let dir = p.dir().to_path_buf();
    let book = dir.join("anlage.xlsx");
    let msg = w.doc.engineering_export(&book, None).unwrap();
    assert!(msg.contains("Zeilen"), "{msg}");

    // untouched, the import changes nothing
    let read = w.doc.engineering_import_read(&book).unwrap();
    assert_eq!(read.sheets.iter().map(|s| s.kind.as_str()).collect::<Vec<_>>(), ["plant", "aggregate", "data_point", "bus_segment", "bus_device", "station"]);
    let specs: Vec<kxcore::engineering_tables::SheetSpec> =
        read.sheets.iter().map(|s| kxcore::engineering_tables::SheetSpec { sheet: s.sheet, kind: s.kind.clone(), header_row: s.header_row, mapping: s.mapping.clone() }).collect();
    let was = std::fs::read(&file).unwrap();
    let m = w.doc.engineering_import_apply(&book, &specs).unwrap();
    assert!(m.starts_with("0 angelegt, 0 geändert"), "{m}");
    assert_eq!(std::fs::read(&file).unwrap(), was, "the project file is as it was");

    // edited in Excel: a name changed, a row added (a new plant and an aggregate on it)
    let mut sheets = kxcatalog::import::read_sheets("anlage.xlsx", &std::fs::read(&book).unwrap()).unwrap();
    let plants = sheets.iter_mut().find(|s| s.name == "Anlagen").unwrap();
    plants.rows.push(vec![String::new(), "H30".into(), "Heizgruppe 3".into()]);
    let aggregates = sheets.iter_mut().find(|s| s.name == "Aggregate").unwrap();
    let head = aggregates.rows[0].clone();
    let at = |label: &str| head.iter().position(|h| h == label).unwrap();
    aggregates.rows[1][at("Name")] = "Aussenluftklappe neu".into();
    let mut added = vec![String::new(); head.len()];
    added[at("Anlage")] = "H30".into();
    added[at("Code")] = "PU".into();
    added[at("Nummer")] = "001".into();
    added[at("Name")] = "Ladepumpe".into();
    aggregates.rows.push(added);
    let edited = dir.join("anlage-neu.xlsx");
    std::fs::write(&edited, kxcatalog::xlsx_write::write(&sheets)).unwrap();
    let read = w.doc.engineering_import_read(&edited).unwrap();
    let specs: Vec<_> = read.sheets.iter().map(|s| kxcore::engineering_tables::SheetSpec { sheet: s.sheet, kind: s.kind.clone(), header_row: s.header_row, mapping: s.mapping.clone() }).collect();
    let m = w.doc.engineering_import_apply(&edited, &specs).unwrap();
    assert!(m.starts_with("2 angelegt, 1 geändert"), "{m}");
    let held = Project::read(&file).unwrap();
    assert!(held.objects().aggregates.iter().any(|(_, a)| a.name == "Aussenluftklappe neu") && held.objects().aggregates.iter().any(|(_, a)| a.name == "Ladepumpe"));
    // one undo step for the whole import
    assert!(w.undo());
    // the objects are as they were (the counters of the ids go on: a number once given is never given again)
    let (now, then) = (Project::read(&file).unwrap(), Project::from_text(&String::from_utf8(was).unwrap()).unwrap());
    let items = |p: &Project| (p.objects().plants.iter().map(|(i, x)| (i, x.clone())).collect::<Vec<_>>(), p.objects().aggregates.iter().map(|(i, x)| (i, x.clone())).collect::<Vec<_>>());
    assert!(items(&now) == items(&then), "the plants and aggregates are as they were");
}

#[test]
fn a_csv_with_its_own_headers_is_read_by_the_columns_chosen_once() {
    let _s = kxcore::settings::SettingsHere::enter();
    let _company = kxcore::projdata::CompanyDirHere::enter(kxtest::Temp::new("tables-csv-company").join("Firma"));
    let (p, mut w, file) = open("tables-csv");
    let csv = p.dir().join("pumpen.csv");
    std::fs::write(&csv, "Anlage;AKS;Nr;Bezeichnung;Info\nL01;PU;001;Zuluftpumpe;egal\nL01;PU;002;Abluftpumpe;egal\n").unwrap();

    // headers that name no column: the sheet looks like no table; the person chooses
    let read = w.doc.engineering_import_read(&csv).unwrap();
    let sheet = &read.sheets[0];
    assert_eq!(sheet.rows, 2);
    assert!(sheet.kind.is_empty() || sheet.mapping.iter().filter(|k| !k.is_empty()).count() <= 2, "{sheet:?}");
    let spec = kxcore::engineering_tables::SheetSpec { sheet: 0, kind: "aggregate".into(), header_row: sheet.header_row, mapping: ["plant", "code", "number", "name", ""].map(String::from).to_vec() };
    let m = w.doc.engineering_import_apply(&csv, &[spec]).unwrap();
    assert!(m.starts_with("2 angelegt"), "{m}");
    assert!(Project::read(&file).unwrap().objects().aggregates.iter().any(|(_, a)| a.name == "Abluftpumpe"));

    // the next file with the same headers is read the same way, with the table the person chose
    let again = w.doc.engineering_import_read(&csv).unwrap();
    assert_eq!(again.sheets[0].mapping, ["plant", "code", "number", "name", ""]);
}

#[test]
fn a_plant_is_copied_in_one_undo_step_with_its_aggregates() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, file) = open("tables-copy");
    let count = |file: &std::path::Path| Project::read(file).unwrap().objects().aggregates.iter().count();
    let plant = w.doc.engineering_table("plant").unwrap().rows.iter().find(|r| r.cells[0] == "L01").unwrap().id;
    let (copy, message) = w.doc.engineering_plant_copy(plant, "L02", "Lüftung Halle 2").unwrap();
    assert!(message.contains("=L02 kopiert, 6 Aggregate"), "{message}");
    assert_eq!(count(&file), 12);
    assert!(w.doc.engineering_table("plant").unwrap().rows.iter().any(|r| r.id == copy && r.cells[0] == "L02"));
    assert!(w.doc.engineering_plant_copy(plant, "L02", "").is_err(), "the code is taken");
    assert!(w.undo());
    assert_eq!(count(&file), 6, "one undo takes the whole copy back");
}
