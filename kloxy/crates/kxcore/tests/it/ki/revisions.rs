//! What an agent's answer was read from: a sheet keeps its revision until its model changes, the project objects
//! rise with every change of them, undo, redo and discarding.

use super::both::on_kloxy_sample;
use kxmodel::edit::Edit;
use kxmodel::Field;

#[test]
fn a_sheet_keeps_its_revision_until_its_model_changes() {
    on_kloxy_sample("rev-sheet", |mut w| {
        let then = w.doc.revision_of(&[102, 104]);
        assert_eq!(w.doc.revision_of(&[102, 104]), then, "nothing changed");
        let m = w.doc.model(104).unwrap();
        let function = m.devices.iter().find(|d| d.tag() == "-104R2").and_then(|d| d.text(&Field::Text(2))).map(|t| t.id).expect("function text of -104R2");
        crate::projekt::apply_edit(&mut w, 104, |sheet| Edit::SetText { sheet, text: function, to: "Fortlufttemperatur".into() });
        let now = w.doc.revision_of(&[102, 104]);
        assert_eq!(then.changed_sheets(&now), [w.doc.sheet_id(104).unwrap()], "only the edited sheet");
        assert_eq!(then.project, now.project, "a drawing edit leaves the project objects");
        // undo rebuilds every model; the sheet it gave back differs from the edited one, the others keep theirs
        assert!(kxcore::exec(&mut w, "edit.undo").ok);
        let back = w.doc.revision_of(&[102, 104]);
        assert_eq!(now.changed_sheets(&back), [w.doc.sheet_id(104).unwrap()]);
        assert_eq!(back.sheet(w.doc.sheet_id(102).unwrap()), then.sheet(w.doc.sheet_id(102).unwrap()));
    });
}

#[test]
fn project_objects_rise_with_a_change_undo_and_discarding() {
    on_kloxy_sample("rev-project", |mut w| {
        let t = w.ai_new_task(1).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().ctx_page = 104;
        let r0 = w.doc.project_revision();
        w.ai_tool(t, "add_data_points", &serde_json::json!({ "points": [{ "plant": "L01", "aggregate": "PU001", "function": "X", "text": "Vorlauf" }] })).unwrap();
        let r1 = w.doc.project_revision();
        assert!(r1 > r0, "a change of the objects");
        w.discard_proposal().expect("a proposal");
        let r2 = w.doc.project_revision();
        assert!(r2 > r1, "discarding takes it back");
        w.ai_tool(t, "add_data_points", &serde_json::json!({ "points": [{ "plant": "L01", "aggregate": "PU001", "function": "X", "text": "Vorlauf" }] })).unwrap();
        w.accept_proposal().unwrap();
        let r3 = w.doc.project_revision();
        assert!(kxcore::exec(&mut w, "edit.undo").ok);
        let r4 = w.doc.project_revision();
        assert!(r4 > r3, "undo");
        assert!(kxcore::exec(&mut w, "edit.redo").ok);
        assert!(w.doc.project_revision() > r4, "redo");
    });
}

/// The sample in a project with its plants, a drafting task on sheet 104 and the first version recorded.
fn restorable(tag: &str) -> (kxtest::Projekt, kxcore::Workspace, kxcore::projdata::CompanyDirHere, u64, String) {
    let (p, mut w, _file, firm) = crate::listen::engineering_plants::open(tag);
    let t = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().ctx_page = 104;
    w.ver_save("Anfang").unwrap();
    let first = w.doc.versions().rows[0].id.clone();
    (p, w, firm, t, first)
}

#[test]
fn a_sheet_back_at_an_older_version_is_not_reported_unchanged() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _firm, t, first) = restorable("rev-restore-ctx");
    let m = w.doc.model(104).unwrap();
    let function = m.devices.iter().find(|d| d.tag() == "-104R2").and_then(|d| d.text(&Field::Text(2))).map(|t| t.id).expect("function text of -104R2");
    crate::projekt::apply_edit(&mut w, 104, |sheet| Edit::SetText { sheet, text: function, to: "Fortlufttemperatur".into() });
    let _ = w.ai_message_context(t, 104).unwrap();
    w.ver_save("Text").unwrap();
    w.ver_restore(&first).unwrap();
    let c = w.ai_message_context(t, 104).unwrap();
    assert!(!c.contains("Unverändert"), "sheet 104 went back to the first version: {c}");
}

#[test]
fn a_base_read_before_a_restore_is_stale_after_it() {
    let _s = kxcore::settings::SettingsHere::enter();
    // a schematic without a project: its own objects go back with a version
    let p = kxtest::Projekt::mehrzweckhalle("rev-restore-base");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    crate::listen::engineering_plants::write_catalog(&p.firma().join("Katalog"));
    let mut w = kxcore::Workspace::open(p.path());
    w.ai.agents = kxagents::agents::Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    let new = kxcore::engineering_plants::NewPlantIn { plant_type: "plant.heating".into(), code: "H01".into(), name: "Heizgruppe".into(), options: [("pump".to_string(), "wired".to_string())].into() };
    let (plant, _) = w.doc.engineering_plant_make(&new).unwrap();
    w.ver_save("Anfang").unwrap();
    let first = w.doc.versions().rows[0].id.clone();
    let t = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().ctx_page = 102;
    let set = |w: &mut kxcore::Workspace, key: &str, text: &str| {
        w.doc.engineering_cells_set(vec![kxcore::engineering_tables::CellIn { object: plant, key: key.into(), text: text.into() }]).unwrap();
    };
    // the agent reads a name the user gave after the first version
    set(&mut w, "name", "Gelesen");
    let table = w.ai_tool(t, "engineering_table", &serde_json::json!({ "kind": "plant" })).unwrap().0;
    let base = table["revision"]["project"].as_u64().unwrap();
    w.ver_save("Name").unwrap();
    // back at the first version, the user works on until the project has seen as many changes as when it was read
    w.ver_restore(&first).unwrap();
    assert_eq!(w.doc.engineering_table("plant").unwrap().rows.iter().find(|r| r.id == plant).map(|r| r.cells.clone()).unwrap_or_default().iter().filter(|c| *c == "Gelesen").count(), 0);
    for n in 0..20 {
        if w.doc.project_revision() >= base {
            break;
        }
        set(&mut w, "function", &format!("F{n}"));
    }
    let cells = serde_json::json!({ "base": base, "cells": [{ "object": plant, "key": "name", "text": "Neu", "was": "Gelesen" }] });
    let e = w.ai_tool(t, "engineering_cells_set", &cells).expect_err("the name read is gone");
    assert!(e.contains("\"stale\""), "{e}");
}
