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
