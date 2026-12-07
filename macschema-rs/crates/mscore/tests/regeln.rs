//! Etappe E2.3c-2: Regeln an einer Stelle. Ein gesperrtes Element bleibt, wo und wie es ist, gleich ob die Maus, ein
//! Menübefehl oder ein Werkzeug der KI es ändern würde: der ganze Schritt wird zurückgenommen, alle bekommen dieselbe
//! Fachmeldung. Am Beispielprojekt Mehrzweckhalle Nord.

use mscore::ai::agents::Store;
use mscore::{exec, exec_arg, InputEv, Workspace};
use msformat::draw::Prim;
use serde_json::json;
use std::path::Path;

const PAGE: i64 = 102;

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

/// Arbeitskopie des Beispielprojekts (die Sperren landen neben der Kopie).
fn mehrzweckhalle(tag: &str) -> Workspace {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = std::env::temp_dir().join(format!("mscore-regeln-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.schemagpt.json"), dir.join("Mehrzweckhalle_Nord.schemagpt.json")).unwrap();
    let mut w = Workspace::open(&dir.join("Mehrzweckhalle_Nord.ewf"));
    assert!(w.is_open(), "{:?}", w.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    w.session.as_mut().unwrap().ensure_loaded(PAGE).unwrap();
    w
}

fn model(w: &Workspace) -> std::sync::Arc<kxmodel::Sheet> {
    w.session.as_ref().unwrap().model(PAGE).unwrap()
}

/// Ein Gerät mit Kennzeichen und eine Leitung an einem seiner Anschlüsse.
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
    w.selection.clear();
}

#[test]
fn the_mouse_cannot_drag_a_locked_wire_along() {
    let mut w = mehrzweckhalle("maus");
    let (dev, wire) = device_with_wire(&w);
    lock(&mut w, &[wire]);
    let before = model(&w);

    // Pfeiltaste: das Gerät ginge, die gesperrte Leitung müsste mit
    w.select_ids(PAGE, dev.members.iter().copied());
    let r = exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0"));
    assert!(!r.ok, "{}", r.message);
    assert!(r.message.starts_with("Leitung") && r.message.contains(" ist gesperrt und würde ") && r.message.ends_with(". Erst entsperren."), "{}", r.message);
    assert_eq!(model(&w), before, "nichts geändert");

    // Ziehen mit der Maus: derselbe Weg, dieselbe Meldung
    let items = w.page_items(PAGE);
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

    // die abgelehnten Versuche hinterlassen keinen Rückgängig-Schritt
    assert!(!w.info().can_undo);
    // entsperrt geht es
    w.sel_page = PAGE;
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

    let h = msformat::model::handle(dev.id);
    let e = w.ai_tool(z, "move_objects", &json!({"handles": [h], "dx": 20, "dy": 0})).unwrap_err();
    assert_eq!(e, format!("{} ist gesperrt und würde verschoben. Erst entsperren.", kxmodel::op::Elem::Device { tag: dev.tag(), class: dev.class }));
    let e = w.ai_tool(z, "delete_objects", &json!({"handles": [h]})).unwrap_err();
    assert!(e.ends_with("ist gesperrt und würde gelöscht. Erst entsperren."), "{e}");
    assert_eq!(model(&w), before, "nichts geändert");
    assert!(w.ai.proposal.is_none(), "der eben angelegte Vorschlag ist wieder weg");

    // was nicht gesperrt ist, geht weiter; die Leitung am Gerät auch
    let (v, _) = w.ai_tool(z, "move_objects", &json!({"handles": [msformat::model::handle(wire)], "dx": 0, "dy": 10})).unwrap();
    assert!(v["changes"].as_array().is_some_and(|a| !a.is_empty()), "{v}");
}
