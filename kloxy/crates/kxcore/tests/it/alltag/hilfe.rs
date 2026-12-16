//! Helpers of the everyday workflows: a project copy opened as the app does, and a fresh read of the EWF project.

use kxcore::{exec_arg, InputEv, Workspace};
use kxmodel::edit::{Book, Store};
use kxmodel::Class;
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

/// The EWF project as written, read anew through the adapter into a folder of its own (not the twin of the project).
pub(super) struct EwfRead {
    store: kxkxp::store::Project,
    _dir: kxtest::Temp,
}

impl EwfRead {
    /// The numbers of its sheets.
    pub(super) fn page_nums(&self) -> Vec<i64> {
        self.store.sheets().into_iter().map(|i| i.number).collect()
    }

    /// Its sheets: number and title.
    pub(super) fn page_list(&self) -> Vec<(i64, String)> {
        self.store.sheets().into_iter().map(|i| (i.number, i.title)).collect()
    }

    /// The model of sheet `page`.
    pub(super) fn model(&self, page: i64) -> Option<Arc<Sheet>> {
        Store::sheet(&self.store, self.store.sheet_of(page)?)
    }

    /// Its register of devices and cables.
    pub(super) fn devices(&self) -> Arc<kxmodel::Devices> {
        self.store.devices()
    }
}

/// The EWF project at `project`, read anew with every sheet.
pub(super) fn ewf(project: &Path) -> EwfRead {
    let dir = kxtest::Temp::new("alltag-ewf-read");
    let kxs = dir.join("read.kxs");
    kxadapter::ewf::convert_project(project, &kxs).unwrap_or_else(|e| panic!("the EWF project reads: {e}"));
    let store = kxadapter::ewf::open_kxs(&kxs, None).unwrap_or_else(|e| panic!("its kloxy copy opens: {e}"));
    EwfRead { store, _dir: dir }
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

/// The sheet as written back to EWF shows what the twin shows: the same objects, wires, devices and the same form.
pub(super) fn assert_same_drawing(twin: &Sheet, ewf: &Sheet) {
    let form = |m: &Sheet| m.form_items.iter().map(|f| format!("{:?} {:?}", f.kind, f.text)).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(form(twin), form(ewf), "the form the sheet was drawn on");
    assert_eq!((twin.order.len(), twin.wires.len(), twin.devices.len(), twin.texts.len()), (ewf.order.len(), ewf.wires.len(), ewf.devices.len(), ewf.texts.len()), "objects, wires, devices, texts");
}

/// A new electrical sheet of plant L01, place TZ01, on the default form as the "new sheet" dialog makes it; it is the
/// sheet of the view. Gives its number and paper.
pub(super) fn new_sheet(w: &mut Workspace, title: &str, kind: &str) -> (i64, [f64; 4]) {
    let form = w.doc.structure_info().default_form;
    assert!(!form.is_empty(), "the company standard or the library gives a default form");
    let num = w.doc.next_page_num();
    w.page_new(num, title, &form).unwrap_or_else(|e| panic!("new sheet: {e}"));
    for (cmd, arg) in [("sheet.props", format!("blatt={num};titel={title};anl=L01;ort=TZ01")), ("sheet.kind", format!("blatt={num};art={kind}"))] {
        let r = exec_arg(w, cmd, Some(&arg));
        assert!(r.ok, "{cmd}: {}", r.message);
    }
    w.set_view_page(num);
    w.view.set_sel_page(num);
    let paper = w.info().pages.iter().find(|p| p.num == num).expect("the new sheet").paper;
    (num, paper)
}

/// The devices of a class on a sheet.
pub(super) fn of_class(sheet: &Sheet, class: Class) -> Vec<&kxmodel::Placement> {
    sheet.devices.iter().filter(|d| d.class == class).collect()
}

/// Do the pins `a` and `b` of a sheet share a net?
pub(super) fn same_net(sheet: &Sheet, a: ElementId, b: ElementId) -> bool {
    matches!((sheet.net_of(a), sheet.net_of(b)), (Some(x), Some(y)) if x == y)
}

/// A task of the first agent that works on `page`.
pub(crate) fn task_on(w: &mut Workspace, page: i64) -> u64 {
    w.ai.agents = kxagents::agents::Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    let z = w.ai_new_task(1).expect("a task");
    w.ai.sessions.iter_mut().find(|s| s.id == z).expect("its session").ctx_page = page;
    z
}
