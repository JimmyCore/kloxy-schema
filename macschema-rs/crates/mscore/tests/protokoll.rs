//! Etappe E2.3: Jedes ändernde Werkzeug der KI ist eine Transaktion. Sein Ergebnis nennt die Operationen (`changes`,
//! je Zeile mit Handle), der Vorschlag zählt Neues, Gelöschtes und Geändertes aus den Operationen, und Verwerfen nimmt
//! alles zurück. Am Beispielprojekt Mehrzweckhalle Nord, ohne Symbolbibliothek.

use mscore::ai::agents::Store;
use mscore::{exec, Workspace};
use serde_json::{json, Value};
use std::path::Path;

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

/// Arbeitskopie des Beispielprojekts Mehrzweckhalle Nord.
fn mehrzweckhalle(tag: &str) -> Workspace {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = std::env::temp_dir().join(format!("mscore-protokoll-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.schemagpt.json"), dir.join("Mehrzweckhalle_Nord.schemagpt.json")).unwrap();
    let mut w = Workspace::open(&dir.join("Mehrzweckhalle_Nord.ewf"));
    assert!(w.is_open(), "{:?}", w.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    w
}

fn changes(v: &Value) -> Vec<String> {
    v["changes"].as_array().map(|a| a.iter().filter_map(|l| l.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// Das Handle in eckigen Klammern am Ende einer Zeile.
fn handle_in(line: &str) -> u64 {
    line.rsplit('[').next().and_then(|r| r.strip_suffix(']')).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("kein Handle in „{line}“"))
}

#[test]
fn every_changing_tool_reports_its_operations_and_the_proposal_counts_them() {
    let mut w = mehrzweckhalle("ops");
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = 102;
    let original = w.session.as_ref().unwrap().model(102);

    // Lesen ändert nichts und meldet nichts
    let (page, _) = w.ai_tool(z, "get_page", &json!({"page": 102})).unwrap();
    assert!(page.get("changes").is_none());
    let dev = page["devices"].as_array().unwrap().iter().find(|d| d["tag"].as_str().is_some_and(|t| t.starts_with('-'))).expect("ein Gerät mit Kennzeichen").clone();
    let (dh, tag) = (dev["handle"].as_u64().unwrap(), dev["tag"].as_str().unwrap().to_string());

    // eine neue Leitung: das Ergebnis nennt sie mit ihrem Handle
    let (v, _) = w.ai_tool(z, "draw_wire", &json!({"points": [[200, 300], [200, 400]]})).unwrap();
    let lines = changes(&v);
    let new = lines.iter().find(|l| l.starts_with("neu: Leitung (200, 300)–(200, 400)")).unwrap_or_else(|| panic!("{lines:?}"));
    let wire = handle_in(new);
    let m = w.session.as_ref().unwrap().model(102).unwrap();
    assert!(m.wires.iter().any(|x| msformat::model::handle(x.id) == wire), "das Handle ist die neue Leitung");

    // ein Gerät verschieben: das Gerät als eine Operation, die mitgezogenen Leitungen dazu
    let (v, _) = w.ai_tool(z, "move_objects", &json!({"handles": [dh], "dx": 20, "dy": 0})).unwrap();
    let lines = changes(&v);
    assert!(lines.iter().any(|l| l.starts_with(&format!("verschoben um (20, 0): Gerät {tag}")) && handle_in(l) == dh), "{lines:?}");

    // ein Text: alt und neu stehen im Protokoll
    let (v, _) = w.ai_tool(z, "add_text", &json!({"x": 300, "y": 300, "text": "Probe"})).unwrap();
    let text = handle_in(changes(&v).iter().find(|l| l.starts_with("neu: Text „Probe“")).unwrap());
    let (v, _) = w.ai_tool(z, "set_text", &json!({"handle": text, "text": "Probe 2"})).unwrap();
    assert_eq!(changes(&v), vec![format!("„Probe“ → „Probe 2“: Text „Probe 2“ [{text}]")]);

    // der Vorschlag zählt aus den Operationen: Leitung und Text neu, das Gerät geändert; grün sind genau die neuen
    let p = w.ai_snapshot().proposal.expect("Vorschlag offen");
    assert_eq!(p.new_objects, 2);
    assert!(p.modified >= 1 && p.removed == 0, "{} geändert, {} gelöscht", p.modified, p.removed);
    assert!(p.new.contains(&wire) && p.new.contains(&text) && !p.new.contains(&dh), "{:?}", p.new);

    // Verwerfen nimmt alles zurück
    w.discard_proposal();
    assert_eq!(w.session.as_ref().unwrap().model(102), original);
}

/// Bytes und Kennungen aller geladenen Blätter.
fn pages_now(w: &Workspace) -> Vec<(i64, Vec<u8>, Vec<u32>)> {
    let s = w.session.as_ref().unwrap();
    let mut v: Vec<(i64, Vec<u8>, Vec<u32>)> = s.page_list().iter().filter_map(|(n, _)| s.doc(*n).map(|d| (*n, d.to_bytes(), d.ids()))).collect();
    v.sort_by_key(|x| x.0);
    v
}

#[test]
fn undo_and_redo_run_on_the_changes_and_say_what_they_take_back() {
    let mut w = mehrzweckhalle("undo");
    w.session.as_mut().unwrap().ensure_loaded(102).unwrap();
    let original = pages_now(&w);
    let m = w.session.as_ref().unwrap().model(102).unwrap();
    let dev = m.devices.iter().find(|d| d.tag().starts_with('-')).unwrap().clone();
    let wire = m.wires.iter().find(|x| !dev.pins.iter().any(|p| x.ends_at(p.at))).unwrap().id;

    // zwei Schritte: Gerät verschieben (die Leitungen gehen mit), dann eine Leitung löschen
    w.checkpoint();
    w.session.as_mut().unwrap().move_objects(102, &dev.members, 20.0, 0.0);
    let moved = pages_now(&w);
    w.checkpoint();
    w.session.as_mut().unwrap().delete_objects(102, &[wire]);
    let deleted = pages_now(&w);

    let out = exec(&mut w, "edit.undo");
    assert!(out.ok && out.message.starts_with("Rückgängig: Leitung") && out.message.ends_with("gelöscht."), "{}", out.message);
    assert!(pages_now(&w) == moved, "erster Schritt zurück: wie nach dem Verschieben");
    let out = exec(&mut w, "edit.undo");
    assert!(out.ok && out.message.starts_with("Rückgängig: "), "{}", out.message);
    assert!(pages_now(&w) == original, "beide Schritte zurück: Bytes und Kennungen wie vorher");
    assert!(!exec(&mut w, "edit.undo").ok, "nichts mehr");

    let out = exec(&mut w, "edit.redo");
    assert!(out.ok && out.message.starts_with("Wiederholt: "), "{}", out.message);
    assert!(pages_now(&w) == moved);
    exec(&mut w, "edit.redo");
    assert!(pages_now(&w) == deleted, "wiederholt bis zum letzten Stand");

    // und wieder zurück, nach dem Wiederholen
    exec(&mut w, "edit.undo");
    exec(&mut w, "edit.undo");
    assert!(pages_now(&w) == original);
}
