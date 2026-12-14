//! The form editor: a form file opens with its parts free, takes data fields where the field tool clicks, a new path
//! grid and the frame of a drawing, each as one undo step, and is written locked again; lists lay out in the areas kept
//! next to it.

use kxcore::{InputEv, Workspace};
use kxmodel::form::layout::{Form, ListArea};
use kxmodel::form::FieldKey;
use kxsdk::standard::forms::{AreaFor, Paper, Preset, TitleStyle};

fn click(page: i64, at: [f64; 2]) -> InputEv {
    InputEv { kind: "down".into(), page, x: at[0], y: at[1], tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// The form the open form file shows.
fn form(w: &Workspace) -> Form {
    let doc = w.doc.session.as_ref().expect("a session").form_doc(0).expect("the form");
    Form::of("", &kxewf::model::sheet(&doc))
}

#[test]
fn a_form_is_made_from_a_preset_edited_in_undo_steps_and_written_locked() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-form-editor");
    let dir = p.firma().join("Formulare");
    let blank = Workspace::open(p.path());
    let preset = Preset { paper: Paper::A3Landscape, title: TitleStyle::Band, first: 1, count: 8 };
    let path = blank.form_new(preset, Some(&dir)).expect("a new form");
    assert!(blank.form_new(preset, Some(&dir)).is_err(), "a form of that name is kept");

    let mut w = Workspace::open(&path);
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let state = w.form_state();
    assert!(state.open);
    assert_eq!((state.first, state.count), (1, 8));
    assert_eq!(state.missing, Vec::<String>::new(), "a preset has every field ISO 7200 asks for");

    // the field tool asks for the field at the spot it was clicked
    let page = w.doc.page_nums()[0];
    let tb = form(&w).title_block.rect.expect("a title block");
    assert!(kxcore::commands::exec(&mut w, "tool.field").ok);
    let out = w.input(click(page, [tb[0] + 60.0, tb[1] + 30.0]));
    assert!(out.ask_field.is_some(), "the field tool asks which field");
    w.form_add_field("kx:project.number", 12.0).expect("the field");
    let key = FieldKey::parse("kx:project.number");
    let f = form(&w);
    assert!(f.title_block.fields.iter().chain(f.zones.fields.iter()).any(|x| x.key == key), "the new field is in the title block");
    assert!(w.form_add_field("kx:project.number", 12.0).is_err(), "a field needs a new spot");

    // the path grid is one undo step
    w.form_set_paths(0, 6).expect("six paths");
    assert_eq!((w.form_state().first, w.form_state().count), (0, 6));
    assert!(w.undo());
    assert_eq!((w.form_state().first, w.form_state().count), (1, 8));
    assert!(w.form_set_paths(1, 41).is_err(), "at most 40 paths");

    // the frame of a drawing comes in in the units of the form
    let dxf = p.firma().join("rahmen.dxf");
    std::fs::write(&dxf, "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n420\n21\n0\n0\nENDSEC\n0\nEOF\n").unwrap();
    let r = w.form_import_frame(&dxf).expect("the frame");
    assert!(r.message.contains("1 Teile"), "{}", r.message);

    // saved, every part is locked again
    w.save().expect("saved");
    let doc = kxewf::doc::Doc::parse(&std::fs::read(&path).unwrap()).unwrap();
    assert!(doc.objects.iter().all(|o| o.raw_kind().ends_with("_lck")), "a form file holds locked parts only");
    let reopened = Workspace::open(&path);
    let f = form(&reopened);
    assert!(f.title_block.fields.iter().chain(f.zones.fields.iter()).any(|x| x.key == key), "the field is kept");
}

#[test]
fn a_list_lays_out_in_the_area_its_form_binds_to_it() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-form-areas");
    let dir = p.firma().join("Formulare");
    let mut project = Workspace::open(p.path());
    let preset = Preset { paper: Paper::A3Landscape, title: TitleStyle::Block, first: 1, count: 8 };
    let path = project.form_new(preset, Some(&dir)).expect("a new form");
    let (before, rows) = project.doc.list_pdf_pages("geraete", Some(&path)).expect("the device list");
    assert!(rows > 3, "the sample has devices: {rows}");

    // an area for three rows only, bound to the device list
    let mut w = Workspace::open(&path);
    let area = ListArea { rect: [100.0, 600.0, 1000.0, 660.0], header_size: 10.0, size: 9.0, header_gap: 20.0, row_height: 12.5 };
    let msg = w.form_set_list_areas(vec![AreaFor { area, lists: vec!["geraete".into()] }]).expect("saved");
    assert_eq!(msg, "1 Listenfläche gespeichert.");
    assert_eq!(w.form_state().list_areas.len(), 1);

    let (after, _) = project.doc.list_pdf_pages("geraete", Some(&path)).expect("the device list");
    assert!(after.len() > before.len(), "fewer rows a sheet, more sheets: {} → {}", before.len(), after.len());
    w.form_set_list_areas(vec![AreaFor { area, lists: vec!["klemmen".into()] }]).expect("saved");
    let (unbound, _) = project.doc.list_pdf_pages("geraete", Some(&path)).expect("the device list");
    assert_eq!(unbound.len(), before.len(), "a list the area is not bound to keeps the area of the frame");
}
