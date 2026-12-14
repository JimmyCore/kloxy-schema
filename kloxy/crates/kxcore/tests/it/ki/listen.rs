//! AI tools for lists, without a model, on the sample project Mehrzweckhalle Nord (own project): read overview and
//! tables, set article, designation and terminal number in the proposal (discarding takes everything back), add sheets,
//! output as Excel, and in mode "Fragen" only read. One file, one test: the company folder applies to the whole
//! flow.

use kxagents::agents::Store;
use kxagents::flow::Mode;
use kxcore::Workspace;
use serde_json::{json, Value};

fn rows(v: &Value) -> &Vec<Value> {
    v["rows"].as_array().unwrap()
}

#[test]
fn the_agent_reads_and_edits_lists_in_its_proposal_and_exports_them() {
    let _p = kxtest::Projekt::mehrzweckhalle("ai-lists");
    let dir = _p.dir().to_path_buf();
    let firma = _p.firma();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firma);
    let mut w = Workspace::open(_p.path());
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(dir.join("auftraege"));
    let z = w.ai_new_task(1).unwrap();
    // the task works on the first sheet (the starting state of the proposal is there)
    let (pages, _) = w.ai_tool(z, "list_pages", &json!({})).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = pages[0]["page"].as_i64().unwrap();

    // overview: kinds and sheets
    let (ov, _) = w.ai_tool(z, "read_list", &json!({})).unwrap();
    assert!(ov["kinds"].as_array().unwrap().iter().any(|k| k["kind"] == "klemmen"), "{ov}");
    assert!(w.ai_tool(z, "read_list", &json!({ "kind": "gibtsnicht" })).unwrap_err().contains("stueck"));

    // parts list: set the article of a type for all devices, in the proposal, discarding takes it back
    let (stk, _) = w.ai_tool(z, "read_list", &json!({ "kind": "stueck", "definition": true })).unwrap();
    assert!(stk["definition"]["columns"].as_array().is_some_and(|c| !c.is_empty()), "the definition comes with the table: {}", stk["definition"]);
    assert_eq!(stk["editable"][0]["field"], "typ", "{stk}");
    let row = rows(&stk).iter().find(|r| r["syms"].as_array().unwrap().len() > 1).unwrap_or(&rows(&stk)[0]).clone();
    let (old_typ, n) = (row["cells"][0].as_str().unwrap().to_string(), row["syms"].as_array().unwrap().len());
    let (r, line) = w.ai_tool(z, "set_list_cells", &json!({ "field": "typ", "syms": row["syms"], "value": "PROBE-TYP-1" })).unwrap();
    assert!(line.contains(&format!("{n} Geräten")), "{line} {r}");
    assert!(w.proposal_open(), "Änderung liegt im Vorschlag");
    let ai = w.doc.proposal_placements();
    assert!(row["syms"].as_array().unwrap().iter().all(|s| ai.iter().any(|p| p.as_i64() == s.as_i64().unwrap())), "the grid shows the row in the AI colour: {ai:?}");
    let (after, _) = w.ai_tool(z, "read_list", &json!({ "kind": "stueck", "query": "PROBE-TYP-1" })).unwrap();
    assert_eq!(after["found"], 1, "{after}");
    assert_eq!(rows(&after)[0]["cells"][1], n.to_string());
    w.discard_proposal();
    let (back, _) = w.ai_tool(z, "read_list", &json!({ "kind": "stueck", "query": old_typ })).unwrap();
    assert!(rows(&back).iter().any(|r| r["cells"][0] == old_typ.as_str()), "verworfen: {back}");
    let (gone, _) = w.ai_tool(z, "read_list", &json!({ "kind": "stueck", "query": "PROBE-TYP-1" })).unwrap();
    assert_eq!(gone["found"], 0);

    // missing articles of the device list filled in one call, each row its own value, as one proposal
    let (dev, _) = w.ai_tool(z, "read_list", &json!({ "kind": "geraete" })).unwrap();
    let cells: Vec<Value> = rows(&dev).iter().take(5).enumerate().map(|(i, r)| json!({ "field": "typ", "syms": r["syms"], "value": format!("PROBE-ART-{i}") })).collect();
    let (r, _) = w.ai_tool(z, "set_list_cells", &json!({ "cells": cells })).unwrap();
    assert_eq!(r["set"], 5, "{r}");
    let (filled, _) = w.ai_tool(z, "read_list", &json!({ "kind": "geraete", "query": "PROBE-ART" })).unwrap();
    assert_eq!(filled["found"], 5, "{filled}");
    // a cell that cannot be set: nothing is set and the answer names it
    let (klm, _) = w.ai_tool(z, "read_list", &json!({ "kind": "klemmen" })).unwrap();
    let bad = json!([{ "field": "klemme", "syms": rows(&klm)[0]["syms"], "value": "7799" }, { "field": "klemme", "syms": rows(&klm)[1]["syms"], "value": " " }]);
    let e = w.ai_tool(z, "set_list_cells", &json!({ "cells": bad })).unwrap_err();
    assert!(e.contains("cells[1]"), "{e}");
    let (none, _) = w.ai_tool(z, "read_list", &json!({ "kind": "klemmen", "query": "7799" })).unwrap();
    assert_eq!(none["found"], 0, "nothing set: {none}");
    w.discard_proposal();
    let (gone, _) = w.ai_tool(z, "read_list", &json!({ "kind": "geraete", "query": "PROBE-ART" })).unwrap();
    assert_eq!(gone["found"], 0, "one proposal, discarded: {gone}");

    // device list: the sample's symbols have no field Bezeichnung; it arises under the tag, in the
    // proposal, discarding takes it back
    let (dev, _) = w.ai_tool(z, "read_list", &json!({ "kind": "geraete" })).unwrap();
    let d = rows(&dev)[0].clone();
    assert_eq!(d["cells"][3], "", "{d}");
    let (r, line) = w.ai_tool(z, "set_list_cells", &json!({ "field": "bezeichnung", "syms": d["syms"], "value": "Probe Bezeichnung" })).unwrap();
    assert!(line.contains("Geräten"), "{line} {r}");
    assert!(w.proposal_open());
    let (hit, _) = w.ai_tool(z, "read_list", &json!({ "kind": "geraete", "query": "Probe Bezeichnung" })).unwrap();
    assert_eq!(hit["found"], 1, "{hit}");
    assert_eq!(rows(&hit)[0]["cells"][0], d["cells"][0]);
    // a second time sets the same field, no second one
    w.ai_tool(z, "set_list_cells", &json!({ "field": "bezeichnung", "syms": d["syms"], "value": "Probe neu" })).unwrap();
    let (hit, _) = w.ai_tool(z, "read_list", &json!({ "kind": "geraete", "query": "Probe" })).unwrap();
    assert_eq!(hit["found"], 1, "{hit}");
    assert_eq!(rows(&hit)[0]["cells"][3], "Probe neu", "{hit}");
    w.discard_proposal();
    let (gone, _) = w.ai_tool(z, "read_list", &json!({ "kind": "geraete", "query": "Probe" })).unwrap();
    assert_eq!(gone["found"], 0, "verworfen: {gone}");
    // a sensor of the company HLK has the field Bezeichnung: set (in the proposal), read, discarding takes it back
    let hlk = kxsdk::library::field::create_company_library(&firma).unwrap();
    let mut libs = kxcore::symbols::library_paths();
    libs.push(hlk);
    w.doc.reload_libraries(&libs);
    let all_syms = |v: &Value| rows(v).iter().flat_map(|r| r["syms"].as_array().unwrap().iter().filter_map(|s| s.as_i64()).collect::<Vec<_>>()).collect::<Vec<_>>();
    let before = all_syms(&dev);
    let ctx = w.ai.sessions.iter().find(|s| s.id == z).unwrap().ctx_page;
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = d["page"].as_i64().unwrap();
    w.ai_tool(z, "place_symbol", &json!({ "symbol_id": "FHB001", "x": 900, "y": 700 })).unwrap();
    w.accept_proposal().unwrap();
    let (dev2, _) = w.ai_tool(z, "read_list", &json!({ "kind": "geraete" })).unwrap();
    let new: Vec<i64> = all_syms(&dev2).into_iter().filter(|s| !before.contains(s)).collect();
    assert_eq!(new.len(), 1, "ein neues Gerät: {new:?}");
    let (r, line) = w.ai_tool(z, "set_list_cells", &json!({ "field": "bezeichnung", "syms": new, "value": "Aussenfühler Nord" })).unwrap();
    assert!(line.contains("1 Geräten"), "{line} {r}");
    assert!(w.proposal_open());
    let (hit, _) = w.ai_tool(z, "read_list", &json!({ "kind": "geraete", "query": "Aussenfühler Nord" })).unwrap();
    assert_eq!(hit["found"], 1, "{hit}");
    assert_eq!(rows(&hit)[0]["syms"][0], new[0]);
    w.discard_proposal();
    let (gone, _) = w.ai_tool(z, "read_list", &json!({ "kind": "geraete", "query": "Aussenfühler Nord" })).unwrap();
    assert_eq!(gone["found"], 0, "verworfen");
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = ctx;
    // set the article of a device and accept
    let tag = d["cells"][0].as_str().unwrap().to_string();
    w.ai_tool(z, "set_list_cells", &json!({ "field": "typ", "syms": d["syms"], "value": "PROBE-TYP-2" })).unwrap();
    w.accept_proposal().unwrap();
    let (dev, _) = w.ai_tool(z, "read_list", &json!({ "kind": "geraete", "query": tag })).unwrap();
    assert!(rows(&dev).iter().any(|r| r["cells"][0] == tag.as_str() && r["cells"][4] == "PROBE-TYP-2"), "{dev}");

    // terminal plan: terminal number
    let (kle, _) = w.ai_tool(z, "read_list", &json!({ "kind": "klemmen" })).unwrap();
    if let Some(k) = rows(&kle).first() {
        w.ai_tool(z, "set_list_cells", &json!({ "field": "klemme", "syms": k["syms"], "value": "99" })).unwrap();
        let (kle2, _) = w.ai_tool(z, "read_list", &json!({ "kind": "klemmen", "query": "99" })).unwrap();
        assert!(rows(&kle2).iter().any(|r| r["cells"][1] == "99"), "{kle2}");
        assert!(w.ai_tool(z, "set_list_cells", &json!({ "field": "klemme", "syms": k["syms"], "value": " " })).unwrap_err().contains("leer"));
        w.accept_proposal().unwrap();
    }
    assert!(w.ai_tool(z, "set_list_cells", &json!({ "field": "farbe", "syms": [1], "value": "x" })).unwrap_err().contains("bezeichnung"));
    assert!(w.ai_tool(z, "set_list_cells", &json!({ "field": "typ", "syms": [], "value": "x" })).unwrap_err().contains("syms"));

    // create a list sheet, in the proposal
    let pages_before = w.ai_tool(z, "read_list", &json!({})).unwrap().0["sheets"].as_array().unwrap().len();
    let (r, _) = w.ai_tool(z, "add_list_sheets", &json!({ "kind": "kabel", "title": "Kabel Probe" })).unwrap();
    assert!(r["page"].as_i64().unwrap() > 0, "{r}");
    assert!(w.proposal_open());
    let (ov, _) = w.ai_tool(z, "read_list", &json!({})).unwrap();
    assert_eq!(ov["sheets"].as_array().unwrap().len(), pages_before + 1, "{ov}");
    let (r, _) = w.ai_tool(z, "add_list_sheets", &json!({ "fill": true })).unwrap();
    assert!(r["message"].is_string(), "{r}");
    w.accept_proposal().unwrap();

    // Excel, never overwrite, only in the project or company folder
    let to = dir.join("aus").join("Listen.xlsx");
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    let (r, _) = w.ai_tool(z, "export_lists", &json!({ "kinds": ["stueck", "klemmen"], "to": to.display().to_string() })).unwrap();
    assert!(r["rows"].as_u64().unwrap() > 0, "{r}");
    assert!(to.is_file());
    assert!(w.ai_tool(z, "export_lists", &json!({ "kinds": ["stueck"], "to": to.display().to_string() })).unwrap_err().contains("gibt es schon"));
    assert!(w.ai_tool(z, "export_lists", &json!({ "kinds": ["stueck"], "to": "Listen.xlsx" })).unwrap_err().contains("ganzer Pfad"));

    // in mode "Fragen": read yes, change no
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().mode = Mode::Ask;
    assert!(w.ai_tool(z, "read_list", &json!({ "kind": "stueck" })).is_ok());
    assert!(w.ai_tool(z, "set_list_cells", &json!({ "field": "typ", "syms": row["syms"], "value": "X" })).unwrap_err().contains("wird nichts gezeichnet"));
    assert!(w.ai_tool(z, "add_list_sheets", &json!({ "fill": true })).is_err());

    let specs = kxcore::ai::prompt::tool_specs(&w.ai.agents.get(1).unwrap().perms, kxcore::ai::prompt::Role::Solo);
    for t in ["read_list", "set_list_cells", "add_list_sheets", "export_lists"] {
        assert!(specs.iter().any(|s| s.name == t), "{t} fehlt");
    }
}

#[test]
fn the_agent_adds_a_list_sheet_on_a_kloxy_project_as_table_sheets_in_its_proposal() {
    let _einst = kxcore::settings::SettingsHere::enter();
    crate::projekt::twin::switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("ai-lists-kloxy");
    let _firma = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = Workspace::open(p.path());
    assert!(w.doc.kloxy.is_some(), "{:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(p.dir().join("auftraege"));
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = 102;
    let sheets = |w: &Workspace| w.doc.page_nums().len();
    let before = sheets(&w);
    let (r, _) = w.ai_tool(z, "add_list_sheets", &json!({ "kind": "kabel", "title": "Kabel Probe" })).unwrap();
    let page = r["page"].as_i64().unwrap();
    assert!(page > 0 && sheets(&w) > before, "{r}");
    assert!(w.proposal_open());
    assert!(w.doc.page_items(page).len() > 30, "the new sheet carries the rows as text and lines");
    w.discard_proposal().unwrap();
    assert_eq!(sheets(&w), before, "discarding takes the sheet away");
}
