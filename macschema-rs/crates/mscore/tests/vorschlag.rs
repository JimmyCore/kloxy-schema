//! Etappe E2.3c-3: Der Vorschlag der KI liegt neben der Arbeit des Nutzers. Der Nutzer zeichnet weiter, auch auf dem
//! Blatt des Vorschlags; Verwerfen nimmt nur die Änderungen der KI zurück, Rückgängig nur seine. Am Beispielprojekt
//! Mehrzweckhalle Nord.

use kxmodel::{ElementId, Placement, Sheet};
use mscore::ai::agents::Store;
use mscore::{exec, exec_arg, InputEv, Workspace};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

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

fn mehrzweckhalle(tag: &str) -> Workspace {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = std::env::temp_dir().join(format!("mscore-vorschlag-{tag}-{}", std::process::id()));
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

fn model(w: &Workspace) -> Arc<Sheet> {
    w.session.as_ref().unwrap().model(PAGE).unwrap()
}

fn device(w: &Workspace, id: ElementId) -> Placement {
    model(w).devices.iter().find(|d| d.id == id).expect("Gerät da").clone()
}

/// Zwei Geräte, die keine Leitung verbindet (eines für die KI, eines für den Nutzer), und eine Leitung an keinem von
/// beiden.
fn two_devices_and_a_wire(w: &Workspace) -> (Placement, Placement, ElementId) {
    let m = model(w);
    let at = |d: &Placement, p: kxmodel::P| d.pins.iter().any(|q| kxmodel::same(q.at, p));
    let wired = |d: &Placement, x: &kxmodel::Wire| at(d, x.a) || at(d, x.b);
    let devs: Vec<&Placement> = m.devices.iter().filter(|d| !d.tag().is_empty() && !d.pins.is_empty()).collect();
    for a in &devs {
        for b in devs.iter().filter(|b| b.id != a.id) {
            if m.wires.iter().any(|x| wired(a, x) && wired(b, x)) {
                continue;
            }
            if let Some(x) = m.wires.iter().find(|x| !wired(a, x) && !wired(b, x)) {
                return ((*a).clone(), (*b).clone(), x.id);
            }
        }
    }
    panic!("keine zwei getrennten Geräte auf Blatt {PAGE}");
}

/// Eine Pfeiltaste schiebt um einen Rasterschritt.
const STEP: f64 = 10.0;

/// Der Nutzer schiebt `d` mit der Pfeiltaste um `dx` Rasterschritte (ein eigener Rückgängig-Schritt).
fn nudge(w: &mut Workspace, d: &Placement, dx: f64) {
    w.age_nudge(Duration::from_secs(60));
    w.select_ids(PAGE, d.members.iter().copied());
    let r = exec_arg(w, "edit.nudge", Some(&format!("dx={dx};dy=0")));
    assert!(r.ok, "{}", r.message);
    w.selection.clear();
}

fn shifted(p: kxmodel::P, dx: f64, dy: f64) -> kxmodel::P {
    [p[0] + dx, p[1] + dy]
}

fn ai_task(w: &mut Workspace) -> u64 {
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = PAGE;
    z
}

#[test]
fn the_user_draws_next_to_the_proposal_and_discard_keeps_his_work() {
    let mut w = mehrzweckhalle("verwerfen");
    let original = model(&w);
    let (ki, mine, wire) = two_devices_and_a_wire(&w);
    let z = ai_task(&mut w);

    // die KI verschiebt ihr Gerät und setzt einen Text
    w.ai_tool(z, "move_objects", &json!({"handles": [msformat::model::handle(ki.id)], "dx": 20, "dy": 0})).unwrap();
    let (v, _) = w.ai_tool(z, "add_text", &json!({"x": 300, "y": 300, "text": "Text der KI"})).unwrap();
    let ai_text = v["handle"].as_u64().or_else(|| v["handles"][0].as_u64());
    assert!(w.proposal_open());

    // der Nutzer arbeitet daneben weiter, auf demselben Blatt: verschieben, löschen, einen Text setzen
    nudge(&mut w, &mine, 1.0);
    w.select_ids(PAGE, [wire]);
    assert!(exec(&mut w, "mod.delete").ok, "Löschen geht bei offenem Vorschlag");
    assert!(exec(&mut w, "tool.text").ok, "Zeichnen geht bei offenem Vorschlag");
    let ev = |kind: &str, x: f64, y: f64| InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt: false, ctrl: false };
    w.input(ev("down", 120.0, 120.0));
    let r = exec_arg(&mut w, "tool.text.commit", Some("10,5\nText des Nutzers"));
    assert!(r.ok, "{}", r.message);
    let user_text = model(&w).texts.iter().find(|t| t.text == "Text des Nutzers").expect("Text des Nutzers").id;
    assert!(exec(&mut w, "tool.select").ok);

    // die KI arbeitet weiter, der Nutzer auch
    w.ai_tool(z, "move_objects", &json!({"handles": [msformat::model::handle(ki.id)], "dx": 0, "dy": 10})).unwrap();
    nudge(&mut w, &mine, 1.0);

    // grün ist nur das Neue der KI, gezählt nur ihre Änderungen
    let p = w.ai_snapshot().proposal.expect("Vorschlag offen");
    let user_h = msformat::model::handle(user_text);
    assert!(!p.new.contains(&user_h), "der Text des Nutzers ist nicht grün: {:?}", p.new);
    if let Some(h) = ai_text {
        assert!(p.new.contains(&h), "der Text der KI ist grün: {:?}", p.new);
    }
    assert_eq!((p.new_objects, p.removed), (1, 0), "neu nur der Text der KI, gelöscht hat sie nichts");

    // Rückgängig nimmt den letzten Schritt des Nutzers zurück, nicht den der KI
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(device(&w, mine.id).at, shifted(mine.at, STEP, 0.0), "nur der zweite Schub ist zurück");
    assert_eq!(device(&w, ki.id).at, shifted(ki.at, 20.0, 10.0), "die KI hat ihr Gerät weiter verschoben");

    // Verwerfen: weg ist nur, was die KI tat
    let msg = w.discard_proposal().expect("Vorschlag offen");
    assert!(msg.starts_with("Vorschlag von") && msg.contains(" verworfen.") && !msg.contains("selbst geändert"), "{msg}");
    assert!(!w.proposal_open());
    let m = model(&w);
    assert_eq!(device(&w, ki.id).at, ki.at, "das Gerät der KI ist zurück");
    assert!(!m.texts.iter().any(|t| t.text == "Text der KI"));
    assert_eq!(device(&w, mine.id).at, shifted(mine.at, STEP, 0.0), "der Schub des Nutzers bleibt");
    assert!(!m.has(wire), "die Leitung bleibt gelöscht");
    assert!(m.has(user_text), "der Text des Nutzers bleibt");

    // der Nutzer nimmt seine Schritte zurück: dann ist alles wie am Anfang
    for _ in 0..3 {
        assert!(exec(&mut w, "edit.undo").ok);
    }
    assert_eq!(model(&w), original, "Text, Leitung und Schub des Nutzers zurück, nichts von der KI übrig");
    assert!(!w.info().can_undo);
}

#[test]
fn accepted_the_proposal_is_one_step_of_its_own() {
    let mut w = mehrzweckhalle("annehmen");
    let original = model(&w);
    let (ki, mine, _) = two_devices_and_a_wire(&w);
    let z = ai_task(&mut w);
    w.ai_tool(z, "move_objects", &json!({"handles": [msformat::model::handle(ki.id)], "dx": 20, "dy": 0})).unwrap();
    nudge(&mut w, &mine, 1.0);
    w.accept_proposal_with(true).unwrap();

    // der übernommene Vorschlag ist der oberste Schritt; darunter der Schub des Nutzers
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(device(&w, ki.id).at, ki.at, "der Vorschlag ist zurück");
    assert_eq!(device(&w, mine.id).at, shifted(mine.at, STEP, 0.0), "der Schub des Nutzers bleibt");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(model(&w), original);
    // und wieder her
    assert!(exec(&mut w, "edit.redo").ok && exec(&mut w, "edit.redo").ok);
    assert_eq!(device(&w, ki.id).at, shifted(ki.at, 20.0, 0.0));
    assert_eq!(device(&w, mine.id).at, shifted(mine.at, STEP, 0.0));
}

#[test]
fn what_the_user_reworked_stays_when_the_proposal_goes() {
    let mut w = mehrzweckhalle("nacharbeit");
    let (ki, _, _) = two_devices_and_a_wire(&w);
    let z = ai_task(&mut w);
    w.ai_tool(z, "move_objects", &json!({"handles": [msformat::model::handle(ki.id)], "dx": 20, "dy": 0})).unwrap();
    // der Nutzer schiebt das Gerät der KI selbst nach
    nudge(&mut w, &ki, 1.0);
    let msg = w.discard_proposal().unwrap();
    assert!(msg.contains("selbst geändert"), "{msg}");
    assert_eq!(device(&w, ki.id).at, shifted(ki.at, 20.0 + STEP, 0.0), "es bleibt, wo der Nutzer es hinterliess");
}
