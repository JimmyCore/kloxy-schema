//! A typical on a principle sheet: the tool places it by a click, the command at a spot; undo, redo, save.

use super::hilfe::*;
use kxcore::settings::SettingsHere;
use kxcore::{exec, exec_arg, Workspace};

/// Aggregates the project file next to the EWF project keeps.
fn aggregates_in_ewf(project: &std::path::Path) -> usize {
    kxsdk::project::sidecar::KProject::load(&kxsdk::project::sidecar::sidecar_path(project)).unwrap_or_default().plant.aggregates.len()
}

/// A new principle sheet of plant L01, empty, as the user adds it.
fn principle_sheet(w: &mut Workspace) -> i64 {
    let form = w.doc.structure_info().default_form;
    let num = w.doc.next_page_num();
    w.page_new(num, "Prinzip Ost", &form).expect("new sheet");
    for arg in [format!("blatt={num};titel=Prinzip Ost;anl=L01;ort=TZ01"), format!("blatt={num};art=prinzip")] {
        let cmd = if arg.contains("art=") { "sheet.kind" } else { "sheet.props" };
        let r = exec_arg(w, cmd, Some(&arg));
        assert!(r.ok, "{cmd}: {}", r.message);
    }
    w.set_view_page(num);
    w.view.set_sel_page(num);
    num
}

fn plant_count(w: &Workspace) -> usize {
    w.doc.plant_model().expect("the plant model").aggregates.len()
}

#[test]
fn a_typical_placed_by_tool_and_command_undoes_redoes_and_is_in_the_ewf_project_after_save() {
    let _settings = SettingsHere::enter();
    let (mut w, p) = open("typical");
    let num = principle_sheet(&mut w);
    let (aggs0, items0) = (plant_count(&w), w.doc.model(num).unwrap().order.len());
    let list = w.typical_list();
    let (id, size) = (list.typicals[0].id.clone(), list.typicals[0].size);
    let paper = w.info().pages.iter().find(|p| p.num == num).unwrap().paper;

    // the tool: the preview hangs on the pointer, a click places the typical in plant L01
    let r = exec_arg(&mut w, "tool.typical", Some(&format!("typ={id};anlage=L01")));
    assert!(r.ok, "{}", r.message);
    let (x, y) = (paper[0] + paper[2] * 0.3, paper[1] + paper[3] * 0.3);
    assert!(!w.input(mouse("move", num, x, y)).preview.is_empty(), "the preview shows the typical");
    let out = click(&mut w, num, x, y);
    assert!(out.committed.is_some(), "{}", out.message);
    w.input(mouse("cancel", num, 0.0, 0.0));
    assert!(exec(&mut w, "tool.select").ok);
    let (aggs1, items1) = (plant_count(&w), w.doc.model(num).unwrap().order.len());
    assert!(aggs1 > aggs0 && items1 > items0 + 10, "aggregates {aggs0} -> {aggs1}, objects {items0} -> {items1}");

    // the command at a spot to the right of the first one
    let r = exec_arg(&mut w, "pr.typical", Some(&format!("typ={id};blatt={num};anlage=L01;x={};y={}", paper[0] + paper[2] * 0.3 + size[0] + 120.0, y)));
    assert!(r.ok, "{}", r.message);
    let (aggs2, items2) = (plant_count(&w), w.doc.model(num).unwrap().order.len());
    assert!(aggs2 > aggs1 && items2 > items1, "the second typical adds more aggregates and objects");

    // undo and redo go through both placements, one step each
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!((plant_count(&w), w.doc.model(num).unwrap().order.len()), (aggs1, items1));
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!((plant_count(&w), w.doc.model(num).unwrap().order.len()), (aggs0, items0));
    assert!(exec(&mut w, "edit.redo").ok && exec(&mut w, "edit.redo").ok);
    assert_eq!((plant_count(&w), w.doc.model(num).unwrap().order.len()), (aggs2, items2));

    // saved, the EWF project has the sheet with the same drawing and the project file the aggregates
    save(&mut w);
    assert_same_drawing(&w.doc.model(num).unwrap(), &ewf_sheet(p.path(), num));
    assert_eq!(aggregates_in_ewf(p.path()), aggs2);
    let again = Workspace::open(p.path());
    assert_eq!((plant_count(&again), again.doc.model(num).unwrap().order.len()), (aggs2, items2), "reopened the typicals are there");
}

#[test]
fn a_typical_on_an_electrical_sheet_is_refused_and_leaves_nothing_behind() {
    let _settings = SettingsHere::enter();
    let (mut w, _p) = open("typical-refused");
    let id = w.typical_list().typicals[0].id.clone();
    let steps = w.flags().can_undo;
    let r = exec_arg(&mut w, "pr.typical", Some(&format!("typ={id};blatt=102;anlage=L01")));
    assert!(!r.ok && r.message.contains("kein Prinzipschema"), "{}", r.message);
    assert_eq!(w.flags().can_undo, steps);
    assert!(!w.info().dirty);
}
