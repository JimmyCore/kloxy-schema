//! The files of a `.kxs` folder: canonical, read back to the same data, saved only where something changed.

use super::fixture::{plant, project, sheet, Dir};
use kxkxp::file::*;
use kxkxp::{io, Folder};
use std::path::Path;

fn text_of(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

#[test]
fn writing_reading_and_writing_again_gives_the_same_bytes() {
    let d = Dir::new("same");
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    let first: Vec<String> = ["project.json", "devices.jsonl", "placements.jsonl", "potentials.jsonl", "symbols.jsonl", "forms.jsonl", "sheets/101.jsonl", "sheets/102.jsonl"]
        .iter()
        .map(|n| text_of(d.path(), n))
        .collect();

    let mut g = Folder::open(d.path()).unwrap();
    assert_eq!(g.data, project());
    let s = g.sheet(2).unwrap().clone();
    assert_eq!(s.items.iter().map(|i| i.id()).collect::<Vec<_>>(), vec![1, 2, 6, 7, 8, 9], "sorted by id");
    assert!(matches!(&s.items[0], Item::Wire { b, .. } if *b == [300.0, 700.0]), "numbers rounded");
    let other = Dir::new("same-again");
    let mut h = Folder::create(other.path(), g.data.clone());
    h.put_sheet(g.sheet(1).unwrap().clone());
    h.put_sheet(s);
    h.save().unwrap();
    let again: Vec<String> = ["project.json", "devices.jsonl", "placements.jsonl", "potentials.jsonl", "symbols.jsonl", "forms.jsonl", "sheets/101.jsonl", "sheets/102.jsonl"]
        .iter()
        .map(|n| text_of(other.path(), n))
        .collect();
    assert_eq!(first, again);

    let sheet_text = &first[7];
    assert!(sheet_text.lines().next().unwrap().starts_with(r#"{"id":2,"number":102,"next_id":10,"#), "head first, keys in the order of the type: {sheet_text}");
    assert!(sheet_text.contains(r#"{"type":"wire","id":1,"a":[300,640],"b":[300,700],"#), "{sheet_text}");
    assert!(sheet_text.contains(r#""points":[[0,0],[10,0],[5,0]]"#), "no -0: {sheet_text}");
    assert!(sheet_text.ends_with('\n') && !sheet_text.contains('\r'));
}

#[test]
fn saving_writes_only_what_changed_and_renames_sheets_that_got_another_number() {
    let d = Dir::new("changed");
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    assert_eq!(f.save().unwrap().written.len(), 9);
    assert_eq!(f.save().unwrap(), kxkxp::Saved::default(), "nothing changed, nothing written");

    // the two sheets swap their numbers; neither is read
    let mut g = Folder::open(d.path()).unwrap();
    g.data.project.sheets = vec![SheetEntry { id: 2, number: 101 }, SheetEntry { id: 1, number: 102 }];
    let saved = g.save().unwrap();
    assert_eq!(saved.written, vec!["project.json".to_string()]);
    assert_eq!(saved.renamed.len(), 2);
    let mut h = Folder::open(d.path()).unwrap();
    assert_eq!(h.sheet(2).unwrap().head.id, 2);
    assert_eq!(h.sheet(1).unwrap().head.id, 1);

    // a read sheet that changed is written under its number; a sheet that left the book goes
    h.sheet(2).unwrap().items.push(Item::Junction { id: 9, at: [0.0, 0.0], user_lock: false });
    h.data.project.sheets.retain(|s| s.id == 2);
    let saved = h.save().unwrap();
    assert_eq!(saved.written, vec!["sheets/101.jsonl".to_string(), "project.json".to_string()]);
    assert_eq!(saved.removed, vec!["sheets/102.jsonl".to_string()]);
    let sheet = io::read_sheet("101", &text_of(d.path(), "sheets/101.jsonl")).unwrap();
    assert_eq!((sheet.head.id, sheet.head.number, sheet.items.len()), (2, 101, 7), "the head carries its number");
    assert!(!d.path().join("sheets/101.tmp").exists());
}

#[test]
fn save_preparation_cannot_replace_a_later_edit_or_cross_a_reopen() {
    let d = Dir::new("prepared");
    let mut book = Folder::create(d.path(), project());
    book.put_sheet(sheet(1, 101));
    book.put_sheet(sheet(2, 102));
    book.save().unwrap();
    let edit = |book: &mut Folder, y| {
        let item = book.sheet(1).unwrap().items.iter_mut().find(|i| i.id() == 1).unwrap();
        let Item::Wire { b, .. } = item else { panic!("wire expected") };
        b[1] = y;
    };
    edit(&mut book, 710.0);
    let prepare = book.prepare_save();
    let later = book.prepare_save();
    edit(&mut book, 720.0);
    assert!(book.accept_prepared(std::thread::spawn(prepare).join().unwrap()));
    assert_eq!(book.save().unwrap().written, vec!["sheets/101.jsonl"]);
    let mut reopened = Folder::open(d.path()).unwrap();
    assert!(!reopened.accept_prepared(later()));
    assert!(matches!(&reopened.read(1).unwrap().items[0], Item::Wire { b, .. } if b[1] == 720.0));
    edit(&mut book, 730.0);
    let prepared = book.prepare_save()();
    assert!(book.accept_prepared(prepared));
    assert_eq!(book.save().unwrap().written, vec!["sheets/101.jsonl"]);
    assert_eq!(text_of(d.path(), "sheets/101.jsonl"), io::sheet_text(book.read(1).unwrap()));
}

/// A save serializes only the sheets changed since the last save: a sheet it wrote and that was only read since (or shared
/// with a read copy) is not even compared with its file again.
#[test]
fn a_sheet_the_last_save_wrote_and_nobody_changed_is_not_written_again() {
    let d = Dir::new("unchanged");
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    // the file of sheet 101 changes outside; the sheet in memory is only read and shared with a read copy
    std::fs::write(d.path().join("sheets/101.jsonl"), "outside\n").unwrap();
    assert_eq!(f.read(1).unwrap().head.number, 101);
    let view = f.read_view();
    f.sheet(2).unwrap().items.push(Item::Junction { id: 9, at: [0.0, 0.0], user_lock: false });
    let saved = f.save().unwrap();
    assert_eq!(saved.written, vec!["sheets/102.jsonl".to_string()], "only the changed sheet");
    assert_eq!(text_of(d.path(), "sheets/101.jsonl"), "outside\n", "the read sheet was not compared again");
    assert_eq!(view.loaded(2).map(|s| s.items.len()), Some(6), "the read copy keeps the sheet as it was");
    // a sheet changed after the save is written again
    f.sheet(1).unwrap().items.push(Item::Junction { id: 9, at: [0.0, 0.0], user_lock: false });
    assert_eq!(f.save().unwrap().written, vec!["sheets/101.jsonl".to_string()]);
}

#[test]
fn the_facts_of_the_forms_are_written_when_known_and_files_without_them_still_read() {
    let d = Dir::new("facts");
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.save().unwrap();
    assert!(text_of(d.path(), "project.json").contains(r#""texts":["Mehrzweckhalle","","Nord"]"#));
    assert!(text_of(d.path(), "sheets/101.jsonl").lines().next().unwrap().contains(r#""title":"Steuerung","index":"a","created":"2026-12-10""#));
    // a project and a sheet without them: no keys written, read back empty
    let mut data = project();
    data.project.texts = Default::default();
    let mut s = sheet(1, 101);
    (s.head.title, s.head.index, s.head.created) = (String::new(), String::new(), String::new());
    let e = Dir::new("facts-none");
    let mut g = Folder::create(e.path(), data.clone());
    g.put_sheet(s.clone());
    g.save().unwrap();
    let (pj, sh) = (text_of(e.path(), "project.json"), text_of(e.path(), "sheets/101.jsonl"));
    assert!(
        !pj.contains("texts") && !sh.contains("title") && !sh.contains("created"),
        "{pj}
{sh}"
    );
    let mut h = Folder::open(e.path()).unwrap();
    assert_eq!(h.data, data);
    assert_eq!(h.sheet(1).unwrap().head, s.head);
}

#[test]
fn a_folder_of_another_format_or_a_broken_line_is_refused_with_the_place() {
    let d = Dir::new("refused");
    std::fs::write(d.path().join("project.json"), r#"{"format":"ewf","version":1,"name":"x","next_sheet":1,"next_placement":1,"next_device":1,"next_potential":1,"sheets":[]}"#).unwrap();
    let e = Folder::open(d.path()).err().unwrap().to_string();
    assert!(e.starts_with("Kein KXS-Schema"), "{e}");

    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    std::fs::write(d.path().join("devices.jsonl"), "{\"id\":1,\"tag\":\"F1\",\"class\":\"protection\"}\n{\"id\":2}\n").unwrap();
    let e = Folder::open(d.path()).err().unwrap().to_string();
    assert!(e.starts_with("devices.jsonl, Zeile 2:"), "{e}");
}

/// The schema of the files is generated from the types and stands in `docs/reference/kxs.schema.json`. Write it anew:
/// `KX_WRITE_SCHEMA=1 cargo test -p kxkxp --test it`.
#[test]
fn the_schema_file_follows_the_types() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/reference/kxs.schema.json");
    let now = kxkxp::schema();
    assert!(now.contains("\"project.json\"") && now.contains("cross_section_mm2"), "{now}");
    if std::env::var_os("KX_WRITE_SCHEMA").is_some() {
        std::fs::write(&path, &now).unwrap();
    }
    let file = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(file == now, "docs/reference/kxs.schema.json ist veraltet: KX_WRITE_SCHEMA=1 cargo test -p kxkxp --test it");
}

#[test]
fn a_form_is_kept_once_for_all_its_sheets() {
    let mut data = project();
    let body = "OBJECTS 0\r\nEND\r\n".to_string();
    let form = |name: &str, body: &str| FormRec { name: name.into(), format: "ewf".into(), body: body.into(), list_areas: vec![] };
    assert_eq!(form("Firma", &body).keep(&mut data.forms), "A3 quer", "the same drawing is the kept form");
    assert_eq!(form("A3 quer", "OBJECTS 1\r\n").keep(&mut data.forms), "A3 quer 2", "another drawing under a taken name");
    assert_eq!(form("A4", "OBJECTS 2\r\n").keep(&mut data.forms), "A4");
    assert_eq!(data.forms.len(), 3);
    let def = data.forms[0].definition().expect("an EWF form");
    assert_eq!(def.body, kxmodel::edit::SymbolBody::Ewf(body.into_bytes()));
    assert!(FormRec { format: "dxf".into(), ..data.forms[0].clone() }.definition().is_none(), "a format no reader knows");
}

#[test]
fn the_files_of_a_folder_are_listed_and_put_back_exactly() {
    let d = Dir::new("files");
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    // strangers in the folder do not belong to the schematic
    std::fs::write(d.path().join("notes.txt"), "mine").unwrap();
    std::fs::write(d.path().join("sheets/readme.md"), "mine").unwrap();
    let files = io::folder_files(d.path()).unwrap();
    assert_eq!(
        files.keys().map(String::as_str).collect::<Vec<_>>(),
        ["cables.jsonl", "devices.jsonl", "forms.jsonl", "placements.jsonl", "potentials.jsonl", "project.json", "sheets/101.jsonl", "sheets/102.jsonl", "symbols.jsonl"]
    );
    assert_eq!(files["sheets/102.jsonl"], text_of(d.path(), "sheets/102.jsonl").into_bytes());
    assert_eq!((io::sheet_number("sheets/102.jsonl"), io::sheet_number("sheets/x.jsonl"), io::sheet_number("102.jsonl")), (Some(102), None, None));

    // another state: sheet 102 gone, 103 new, 101 changed
    let mut other = files.clone();
    other.remove("sheets/102.jsonl");
    other.insert("sheets/103.jsonl".into(), b"{}\n".to_vec());
    other.insert("sheets/101.jsonl".into(), b"changed\n".to_vec());
    io::put_folder_files(d.path(), &other).unwrap();
    assert_eq!(io::folder_files(d.path()).unwrap(), other);
    assert_eq!(text_of(d.path(), "notes.txt"), "mine");
    assert!(d.path().join("sheets/readme.md").is_file());
    io::put_folder_files(d.path(), &files).unwrap();
    assert_eq!(io::folder_files(d.path()).unwrap(), files, "back to the first state");
    other.insert("elsewhere.txt".into(), vec![]);
    assert!(io::put_folder_files(d.path(), &other).is_err(), "a file that is no part of the format is refused");
}

#[test]
fn saving_as_writes_the_whole_project_elsewhere_and_leaves_the_old_folder_alone() {
    let d = Dir::new("save-as");
    let first = d.path().join("a.kxs");
    let mut f = Folder::create(&first, project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    // one sheet is read and changed, the other is not read
    let mut g = Folder::open(&first).unwrap();
    g.sheet(1).unwrap().items.push(Item::Junction { id: 9, at: [0.0, 0.0], user_lock: false });
    let second = d.path().join("b.kxs");
    let saved = g.save_as(&second).unwrap();
    assert_eq!(saved.written.len(), 9);
    assert_eq!(g.dir(), second);
    let (a, b) = (io::folder_files(&first).unwrap(), io::folder_files(&second).unwrap());
    assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
    assert_ne!(a["sheets/101.jsonl"], b["sheets/101.jsonl"], "the change is only in the copy");
    assert_eq!(a["sheets/102.jsonl"], b["sheets/102.jsonl"], "an unread sheet is copied as it is");
    assert_eq!(g.save().unwrap(), kxkxp::Saved::default(), "the copy is the folder of the project now");
    // an existing target is refused and the folder stays where it was
    let e = g.save_as(&first).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(g.dir(), second);
}

#[test]
fn the_plant_model_has_a_file_only_while_it_has_content() {
    let d = Dir::new("plant");
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    assert!(!d.path().join("plant.json").exists(), "a project without a plant model has no file");

    f.data.plant = plant();
    assert_eq!(f.save().unwrap().written, vec!["plant.json".to_string()]);
    let text = text_of(d.path(), "plant.json");
    assert!(text.starts_with(r#"{"next_id":2,"aggregates":[{"id":1,"anl":"L01","#) && text.ends_with("}\n"), "{text}");
    assert_eq!(f.save().unwrap(), kxkxp::Saved::default(), "unchanged, nothing written");
    assert_eq!(Folder::open(d.path()).unwrap().data.plant, plant(), "read back as written");
    assert!(io::folder_files(d.path()).unwrap().contains_key("plant.json") && io::is_format_file("plant.json"));

    f.data.plant = Default::default();
    assert_eq!(f.save().unwrap().removed, vec!["plant.json".to_string()]);
    assert!(!d.path().join("plant.json").exists());
}

#[test]
fn a_sidecar_plant_without_the_newer_fields_still_reads() {
    // the sidecar of an EWF project carries the same object with only some of the fields
    let model: kxmodel::PlantModel = serde_json::from_str(r#"{"next_id":1,"aggregates":[{"id":1,"anl":"L01","code":"PU","num":"001","name":"P"}],"unknown":1}"#).unwrap();
    assert_eq!((model.next_id, model.aggregates.len(), model.princ_labels.len()), (1, 1, 0));
}

#[test]
fn project_attributes_are_read_back_and_a_project_without_them_writes_no_key() {
    let with = Dir::new("attributes-with");
    Folder::create(with.path(), project()).save().unwrap();
    assert!(text_of(with.path(), "project.json").contains(r#""attributes""#));
    assert_eq!(Folder::open(with.path()).unwrap().data.project.attributes, project().project.attributes);
    assert!(project().project.attributes.as_ref().is_some_and(|a| a.iter().any(|r| r.field.is_some()) && a.iter().any(|r| r.field.is_none())), "a row with a field and one without");

    let without = Dir::new("attributes-without");
    let mut data = project();
    data.project.attributes = None;
    Folder::create(without.path(), data).save().unwrap();
    assert!(!text_of(without.path(), "project.json").contains("attributes"));
    assert_eq!(Folder::open(without.path()).unwrap().data.project.attributes, None);
}

#[test]
fn a_project_logo_is_read_back_and_a_project_without_one_writes_no_key() {
    let with = Dir::new("logo-with");
    Folder::create(with.path(), project()).save().unwrap();
    assert!(text_of(with.path(), "project.json").contains(r#""logo""#));
    assert_eq!(Folder::open(with.path()).unwrap().data.project.logo, project().project.logo);
    assert!(project().project.logo.is_some());

    // a picture keeps every byte, a drawing its stream
    let mut data = project();
    let bytes: Vec<u8> = (0..=255).collect();
    data.project.logo = Some(LogoRec::Picture { png: LogoRec::text_of(&bytes) });
    let pic = Dir::new("logo-picture");
    Folder::create(pic.path(), data).save().unwrap();
    let back = Folder::open(pic.path()).unwrap().data.project.logo;
    assert!(matches!(&back, Some(LogoRec::Picture { png }) if LogoRec::bytes_of(png) == bytes), "{back:?}");

    let without = Dir::new("logo-without");
    let mut data = project();
    data.project.logo = None;
    Folder::create(without.path(), data).save().unwrap();
    assert!(!text_of(without.path(), "project.json").contains("logo"));
    assert_eq!(Folder::open(without.path()).unwrap().data.project.logo, None);
}

#[test]
fn a_plc_record_is_read_back_and_a_project_without_one_writes_no_key() {
    let with = Dir::new("plc-with");
    Folder::create(with.path(), project()).save().unwrap();
    assert!(text_of(with.path(), "project.json").contains(r#""plc""#));
    let back = Folder::open(with.path()).unwrap().data.project.plc;
    assert_eq!(back, project().project.plc);
    assert!(back.as_ref().is_some_and(|r| r.controllers == ["SPS1"] && r.uses[0].signal.is_some()));

    let without = Dir::new("plc-without");
    let mut data = project();
    data.project.plc = None;
    Folder::create(without.path(), data).save().unwrap();
    assert!(!text_of(without.path(), "project.json").contains("plc"));
    assert_eq!(Folder::open(without.path()).unwrap().data.project.plc, None);
}

#[test]
fn cabinet_records_are_read_back_and_a_project_without_them_writes_no_key() {
    let with = Dir::new("cabinets-with");
    Folder::create(with.path(), project()).save().unwrap();
    assert!(text_of(with.path(), "project.json").contains(r#""cabinets""#));
    let back = Folder::open(with.path()).unwrap().data.project.cabinets.expect("the record");
    assert_eq!(Some(&back), project().project.cabinets.as_ref());
    assert_eq!((back.views[0].place.as_str(), back.views[0].list.len(), back.types[0].typ.as_str()), ("3E2", 2, "KA"));

    let without = Dir::new("cabinets-without");
    let mut data = project();
    data.project.cabinets = None;
    Folder::create(without.path(), data).save().unwrap();
    assert!(!text_of(without.path(), "project.json").contains("cabinets"));
    assert_eq!(Folder::open(without.path()).unwrap().data.project.cabinets, None);
}

#[test]
fn parallel_sheet_reads_publish_only_complete_results() {
    let dir = Dir::new("parallel-reads");
    let mut data = project();
    data.project.sheets = (1..=8).map(|id| SheetEntry { id, number: 100 + i64::from(id) }).collect();
    let mut folder = Folder::create(dir.path(), data);
    for id in 1..=8 {
        folder.put_sheet(sheet(id, 100 + i64::from(id)));
    }
    folder.save().unwrap();
    let mut stored = kxkxp::store::Project::new(Folder::open(dir.path()).unwrap());
    let last = dir.path().join("sheets/108.jsonl");
    let original = std::fs::read(&last).unwrap();
    std::fs::write(&last, "invalid").unwrap();
    assert!(stored.load_all().is_err());
    assert!(!stored.folder.is_loaded(1));
    std::fs::write(&last, original).unwrap();
    stored.load_all().unwrap();
    assert_eq!(stored.folder.loaded_sheets().count(), 8);
    assert!(stored.folder.save().unwrap().written.is_empty());
}

#[test]
fn placement_batch_discards_the_whole_drawing_after_an_ignored_error() {
    use kxmodel::{edit::Edit, SheetId};
    let dir = Dir::new("batch-error");
    let mut folder = Folder::create(dir.path(), project());
    folder.put_sheet(sheet(1, 101));
    let mut stored = kxkxp::store::Project::new(folder);
    let before = io::sheet_text(stored.folder.loaded(1).unwrap());
    let id = SheetId::from_u32(1);
    let result = stored.placement_batch(id, |s| {
        s.apply(&Edit::AddWires { sheet: id, pieces: vec![([10., 10.], [20., 10.])], stroke: None, junctions: false }).unwrap();
        let _ = s.apply(&Edit::AddWires { sheet: SheetId::from_u32(2), pieces: vec![], stroke: None, junctions: false });
    });
    assert!(result.is_err());
    assert_eq!(before, io::sheet_text(stored.folder.loaded(1).unwrap()));
}

#[test]
fn background_save_only_acknowledges_its_snapshot_and_owner() {
    let d = Dir::new("file-job");
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    drop(f.begin_save().unwrap());
    let job = f.begin_save().unwrap();
    assert!(f.save().is_err());
    f.sheet(1).unwrap().items.push(Item::Junction { id: 9, at: [0.0, 0.0], user_lock: false });
    let done = std::thread::spawn(move || job.run()).join().unwrap().unwrap();
    assert!(f.accept_save(done));
    assert_eq!(f.save().unwrap().written, vec!["sheets/101.jsonl".to_string()]);
    let done = f.begin_save().unwrap().run().unwrap();
    assert!(!Folder::open(d.path()).unwrap().accept_save(done));
    assert!(f.save().unwrap().written.is_empty());
}
