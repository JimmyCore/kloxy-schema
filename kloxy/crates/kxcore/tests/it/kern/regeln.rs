//! Rules in one place. A locked element stays where and as it is, whether the mouse, a menu command or an AI tool
//! would change it: the whole step is rolled back, all get the same domain message. On the sample project Mehrzweckhalle
//! Nord.

use kxagents::agents::Store;
use kxcore::{exec, exec_arg, InputEv, Workspace};
use kxewf::draw::Prim;
use serde_json::json;

const PAGE: i64 = 102;

/// Working copy of the sample project (the locks are stored next to the copy).
fn mehrzweckhalle(tag: &str) -> Workspace {
    let src = kxtest::mehrzweckhalle().parent().expect("Ordner des Beispielprojekts").to_path_buf();
    let dir = std::env::temp_dir().join(format!("kxcore-regeln-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    kxtest::copy_dir(&kxtest::mehrzweckhalle(), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.kx.json"), dir.join("Mehrzweckhalle_Nord.kx.json")).unwrap();
    let mut w = Workspace::open(&dir.join("Mehrzweckhalle_Nord.ewf"));
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    w.doc.session.as_mut().unwrap().ensure_loaded(PAGE).unwrap();
    w
}

fn model(w: &Workspace) -> std::sync::Arc<kxmodel::Sheet> {
    w.doc.session.as_ref().unwrap().model(PAGE).unwrap()
}

/// A device with a tag and a wire at one of its connections.
fn device_with_wire(w: &Workspace) -> (kxmodel::Placement, kxmodel::ElementId) {
    let m = model(w);
    for d in m.devices.iter().filter(|d| !d.tag().is_empty()) {
        if let Some(wire) = m.wires.iter().find(|x| d.pins.iter().any(|p| kxmodel::same(p.at, x.a) || kxmodel::same(p.at, x.b))) {
            return (d.clone(), wire.id);
        }
    }
    panic!("kein Gerät mit Leitung auf Blatt {PAGE}");
}

fn lock(w: &mut Workspace, ids: &[kxmodel::ElementId]) {
    w.select_ids(PAGE, ids.iter().copied());
    assert!(exec(w, "mod.lock").ok);
    w.view.clear_selection();
}

#[test]
fn the_mouse_cannot_drag_a_locked_wire_along() {
    let mut w = mehrzweckhalle("maus");
    let (dev, wire) = device_with_wire(&w);
    lock(&mut w, &[wire]);
    let before = model(&w);

    // arrow key: the device could move, the locked wire would have to follow
    w.select_ids(PAGE, dev.members.iter().copied());
    let r = exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0"));
    assert!(!r.ok, "{}", r.message);
    assert!(r.message.starts_with("Leitung") && r.message.contains(" ist gesperrt und würde ") && r.message.ends_with(". Erst entsperren."), "{}", r.message);
    assert_eq!(model(&w), before, "nichts geändert");

    // dragging with the mouse: same path, same message
    let items = w.doc.page_items(PAGE);
    let p = items
        .iter()
        .find_map(|it| match (&it.obj, &it.prim) {
            (Some(o), Prim::Path { pts, closed: true, .. }) if dev.members.contains(o) && pts.len() >= 4 => Some(pts[0]),
            _ => None,
        })
        .expect("ein Umriss des Geräts zum Anfassen");
    let ev = |kind: &str, x: f64, y: f64| InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt: false, ctrl: false };
    w.input(ev("down", p[0], p[1]));
    w.input(ev("move", p[0] + 40.0, p[1]));
    let up = w.input(ev("up", p[0] + 40.0, p[1]));
    assert_eq!(up.message, r.message);
    assert_eq!(model(&w), before, "nichts geändert");

    // the refused attempts leave no undo step: the only one is the lock itself
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(!w.info().can_undo);
    assert!(exec(&mut w, "edit.redo").ok);
    // unlocked it works
    w.view.set_sel_page(PAGE);
    assert!(exec(&mut w, "mod.unlock.page").ok);
    w.select_ids(PAGE, dev.members.iter().copied());
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0")).ok);
}

#[test]
fn the_ai_gets_the_same_refusal_and_its_proposal_stays_empty() {
    let mut w = mehrzweckhalle("ki");
    let (dev, wire) = device_with_wire(&w);
    lock(&mut w, &[dev.id]);
    let before = model(&w);
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = PAGE;

    let h = kxewf::model::handle(dev.id);
    let e = w.ai_tool(z, "move_objects", &json!({"handles": [h], "dx": 20, "dy": 0})).unwrap_err();
    assert_eq!(e, format!("{} ist gesperrt und würde verschoben. Erst entsperren.", kxmodel::op::Elem::Device { tag: dev.tag(), class: dev.class }));
    let e = w.ai_tool(z, "delete_objects", &json!({"handles": [h]})).unwrap_err();
    assert!(e.ends_with("ist gesperrt und würde gelöscht. Erst entsperren."), "{e}");
    assert_eq!(model(&w), before, "nichts geändert");
    assert!(w.doc.proposal.current.is_none(), "der eben angelegte Vorschlag ist wieder weg");

    // what is not locked goes on; so does the wire at the device
    let (v, _) = w.ai_tool(z, "move_objects", &json!({"handles": [kxewf::model::handle(wire)], "dx": 0, "dy": 10})).unwrap();
    assert!(v["changes"].as_array().is_some_and(|a| !a.is_empty()), "{v}");
}

#[test]
fn tidying_wires_and_devices_keeps_every_lock() {
    let mut w = mehrzweckhalle("ordnen");
    let (dev, wire) = device_with_wire(&w);
    lock(&mut w, &[dev.id, wire]);
    let n = w.doc.locked_set(PAGE).len();
    assert!(n > 0);
    w.view.set_sel_page(PAGE);
    // the command acts around the locks or is refused, never half
    for id in ["arr.wires", "arr.devices"] {
        exec(&mut w, id);
        assert_eq!(w.doc.locked_set(PAGE).len(), n, "{id}");
    }
}
