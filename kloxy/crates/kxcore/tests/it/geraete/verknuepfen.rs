//! Symbols as views of devices: the context menu offers the likeliest device for a loose symbol, linking is one undo
//! step, a device shows further terminals on another sheet one per click, and the AI tools do the same by tag. One
//! file, one test: the company folder holds for the whole flow.

use kxagents::agents::Store;
use kxcore::{exec, exec_arg, InputEv, Tool, Workspace};
use kxmodel::ElementId;
use serde_json::json;

fn ev(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// Symbols of the loose part views (device check) on `page`.
fn loose(w: &mut Workspace, page: i64) -> Vec<ElementId> {
    let f = w.doc.device_check().unwrap();
    let s = w.doc.session.as_ref().unwrap();
    f.items.iter().filter(|x| x.rule == "Teilsymbol lose" && x.page == page).flat_map(|x| x.objs.clone()).filter(|o| s.model(page).unwrap().devices.iter().any(|d| d.symbol == *o)).collect()
}

/// Names of the connections of `tag` with the sheets they are drawn on.
fn connections(w: &Workspace, tag: &str) -> Vec<(String, Vec<i64>)> {
    let devs = w.doc.session.as_ref().unwrap().devices();
    let d = devs.by_tag(tag).unwrap();
    kxsdk::devices::connections(&devs, d.id).into_iter().map(|c| (c.name, c.views.iter().filter_map(|v| devs.placement(*v)).map(|p| p.page).collect())).collect()
}

/// Lower left corner of a 200 × 200 square of the sheet that nothing touches.
fn free_spot(w: &mut Workspace, page: i64) -> kxmodel::P {
    let s = w.doc.session.as_mut().unwrap();
    s.ensure_loaded(page).unwrap();
    let m = s.model(page).unwrap();
    let area = m.header.page_area().expect("page area");
    let boxes: Vec<kxmodel::Rect> =
        m.devices.iter().map(|d| d.id).chain(m.wires.iter().map(|x| x.id)).chain(m.shapes.iter().map(|x| x.id)).chain(m.texts.iter().map(|t| t.id)).filter_map(|id| m.extent(id)).collect();
    let hits = |x: f64, y: f64| boxes.iter().any(|b| b[0] <= x + 200.0 && b[2] >= x && b[1] <= y + 200.0 && b[3] >= y);
    let (x0, y0) = (((area[0] + 60.0) / 20.0).ceil() * 20.0, ((area[1] + 60.0) / 20.0).ceil() * 20.0);
    (0..40)
        .flat_map(|j| (0..60).map(move |i| [x0 + 20.0 * i as f64, y0 + 20.0 * j as f64]))
        .find(|p| p[0] + 260.0 < area[2] && p[1] + 260.0 < area[3] && !hits(p[0], p[1]))
        .expect("a free spot on the sheet")
}

#[test]
fn symbols_are_linked_to_devices_and_devices_show_terminals_elsewhere() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("link");
    let firma = p.firma();
    kxcore::settings::update(&json!({ "paths": { "company_dir": firma.display().to_string() } })).unwrap();
    kxsdk::library::electrical::create_electro_library(&firma).unwrap();
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.doc.session.as_mut().unwrap().ensure_loaded(101).unwrap();

    // the four loose terminals of 101X1: the menu offers the strip, linking is one step
    let terms = loose(&mut w, 101);
    assert_eq!(terms.len(), 4);
    let at = w.doc.session.as_ref().unwrap().model(101).unwrap().devices.iter().find(|d| d.symbol == terms[0]).unwrap().at;
    w.select_ids(101, [terms[0]]);
    let menu = w.context_items(101, at, 3.0);
    assert!(menu.items.iter().any(|i| i.label == "Verknüpfen mit -101X1" && i.cmd == "dev.link"), "{:?}", menu.items.iter().map(|i| &i.label).collect::<Vec<_>>());
    w.select_ids(101, terms.clone());
    let r = exec(&mut w, "dev.link");
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("-101X1"), "{}", r.message);
    assert!(loose(&mut w, 101).is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(loose(&mut w, 101).len(), 4, "undo takes the links back");
    w.select_ids(101, terms.clone());
    assert!(!exec_arg(&mut w, "dev.link", Some("geraet=-ZZ99")).ok);
    assert!(exec_arg(&mut w, "dev.link", Some("geraet=-101X1")).ok);
    assert!(loose(&mut w, 101).is_empty());

    // a contactor of sheet 102 shows two more terminals on sheet 103, one per click; then the tool ends
    let o = free_spot(&mut w, 103);
    let q4 = w.doc.session.as_ref().unwrap().model(102).unwrap().devices.iter().find(|d| d.tag() == "-102Q4").unwrap().symbol;
    w.select_ids(102, [q4]);
    let r = exec_arg(&mut w, "dev.view", Some("anschluss=91 92"));
    assert!(r.ok, "{}", r.message);
    w.input(ev("down", 103, o[0] + 40.0, o[1] + 100.0));
    assert_eq!(w.tool(), Tool::Place, "one more terminal to place");
    w.input(ev("down", 103, o[0] + 120.0, o[1] + 100.0));
    assert_eq!(w.tool(), Tool::Select, "the tool ends after the last terminal");
    let c = connections(&w, "102Q4");
    assert!(c.contains(&("91".into(), vec![103])) && c.contains(&("92".into(), vec![103])), "{c:?}");

    // the AI: terminals of a device by tag, and linking by handle
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(p.dir().join("auftraege"));
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = 103;
    let (r, _) = w.ai_tool(z, "add_device_terminals", &json!({ "tag": "-102Q4", "pins": ["95", "96"], "x": o[0] + 40.0, "y": o[1] + 40.0 })).unwrap();
    assert_eq!(r["terminals"].as_array().unwrap().len(), 2, "{r}");
    let c = connections(&w, "102Q4");
    assert!(c.iter().any(|x| x.0 == "95") && c.iter().any(|x| x.0 == "96"), "{c:?}");
    let h = r["terminals"][0]["handle"].clone();
    let (r, _) = w.ai_tool(z, "link_to_device", &json!({ "handles": [h], "tag": "-101X1" })).unwrap();
    assert_eq!(r["linked"], 1, "{r}");
    assert!(w.ai_tool(z, "link_to_device", &json!({ "handles": [h], "tag": "-ZZ99" })).unwrap_err().contains("gibt es nicht"));
}
