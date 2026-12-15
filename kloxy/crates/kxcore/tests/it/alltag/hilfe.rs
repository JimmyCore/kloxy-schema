//! Helpers of the everyday workflows: a project copy opened as the app does, and a direct read of the EWF project.

use kxcore::{exec_arg, InputEv, Workspace};
use kxewf::session::Session;
use kxmodel::{ElementId, Sheet};
use std::path::Path;
use std::sync::Arc;

/// The sample project copy opened on its twin; hold the copy as `_p`.
pub(super) fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("alltag-{tag}"));
    let w = Workspace::open(p.path());
    assert!(w.doc.twin.is_some(), "the project opens as its twin: {:?}", w.info().error);
    (w, p)
}

/// The EWF project read directly, every sheet loaded.
pub(super) fn ewf(project: &Path) -> Session {
    let mut s = Session::open(project).expect("the EWF project reads");
    for n in s.page_nums() {
        s.ensure_loaded(n).expect("a sheet loads");
    }
    s
}

/// The model of sheet `page` in the EWF project at `project`.
pub(super) fn ewf_sheet(project: &Path, page: i64) -> Arc<Sheet> {
    ewf(project).model(page).unwrap_or_else(|| panic!("sheet {page} is in the EWF project"))
}

/// Tags of the devices on a sheet, sorted.
pub(super) fn tags(sheet: &Sheet) -> Vec<String> {
    let mut t: Vec<String> = sheet.devices.iter().map(|d| d.tag()).filter(|t| !t.is_empty()).collect();
    t.sort();
    t
}

/// Saves as the Save command does and checks it went through.
pub(super) fn save(w: &mut Workspace) {
    let r = exec_arg(w, "file.save", None);
    assert!(r.ok, "{}", r.message);
    assert!(!w.info().dirty, "saved");
}

pub(super) fn mouse(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// A click: move, press, release.
pub(super) fn click(w: &mut Workspace, page: i64, x: f64, y: f64) -> kxcore::InputOut {
    w.input(mouse("move", page, x, y));
    let out = w.input(mouse("down", page, x, y));
    w.input(mouse("up", page, x, y));
    out
}

/// Ids of the devices on a sheet by tag.
pub(super) fn device(w: &Workspace, page: i64, tag: &str) -> ElementId {
    let m = w.doc.model(page).expect("the sheet");
    m.devices.iter().find(|d| d.tag().trim_start_matches('-') == tag.trim_start_matches('-')).unwrap_or_else(|| panic!("device {tag} on sheet {page}")).id
}

/// The sheet as written back to EWF shows what the twin shows: the same objects, wires, devices and the same form.
pub(super) fn assert_same_drawing(twin: &Sheet, ewf: &Sheet) {
    let form = |m: &Sheet| m.form_items.iter().map(|f| format!("{:?} {:?}", f.kind, f.text)).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(form(twin), form(ewf), "the form the sheet was drawn on");
    assert_eq!((twin.order.len(), twin.wires.len(), twin.devices.len(), twin.texts.len()), (ewf.order.len(), ewf.wires.len(), ewf.devices.len(), ewf.texts.len()), "objects, wires, devices, texts");
}
