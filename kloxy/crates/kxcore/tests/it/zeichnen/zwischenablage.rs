//! Tests der Zwischenablage und der Pfeiltasten: Kopieren, Ausschneiden, Einfügen (an der Zeigerstelle und an der
//! Originalposition), Rückgängig, Pfeilschritte. Arbeitet mit einer Kopie des Beispielprojekts.

use kxcore::{exec, exec_arg, InputEv, Workspace};

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("clipboard-{tag}"))
}

fn count(w: &Workspace, page: i64) -> usize {
    w.doc.session.as_ref().unwrap().doc(page).unwrap().objects.len()
}

fn bytes(w: &mut Workspace, page: i64) -> Vec<u8> {
    w.doc.page_bytes(page).0
}

/// Gerät mit Kennzeichen `tag` auf Blatt `page`: alle Objekte der Gruppe.
fn select_device(w: &mut Workspace, page: i64, tag: &str) {
    let doc = w.doc.session.as_ref().unwrap().doc(page).unwrap();
    let (a, b) = doc
        .groups()
        .into_iter()
        .find(|(a, b)| doc.objects[*a..=*b].iter().any(|o| o.raw_kind() == "sKen" && o.text().as_deref() == Some(tag)))
        .unwrap_or_else(|| panic!("{tag} nicht auf Blatt {page}"));
    w.select(page, (a..=b).collect::<Vec<usize>>());
}

/// A point on a selectable device of sheet `page` (closed path with an object).
fn device_point(w: &mut Workspace, page: i64) -> [f64; 2] {
    use kxewf::draw::Prim;
    let items = w.doc.page_items(page);
    let ok = w.doc.selectable(page);
    for it in items.iter() {
        if let (Some(o), Prim::Path { pts, closed: true, .. }) = (it.obj, &it.prim) {
            if ok(o) && pts.len() >= 4 {
                return pts[0];
            }
        }
    }
    panic!("kein Gerät auf Blatt {page}");
}

/// Selects some device of sheet `page` by clicking it.
fn select_any_device(w: &mut Workspace, page: i64) -> [f64; 2] {
    let p = device_point(w, page);
    let ev = |kind: &str| InputEv { kind: kind.into(), page, x: p[0], y: p[1], tol: 3.0, shift: false, alt: false, ctrl: false };
    w.input(ev("down"));
    w.input(ev("up"));
    assert!(!w.view.selection().is_empty());
    p
}

fn tags(w: &Workspace, page: i64) -> Vec<String> {
    w.doc.session.as_ref().unwrap().doc(page).unwrap().objects.iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).collect()
}

/// Linke untere Ecke der Auswahl.
fn corner(w: &Workspace) -> [f64; 2] {
    let doc = w.doc.session.as_ref().unwrap().doc(w.view.sel_page()).unwrap();
    let bb = w.sel().iter().filter_map(|i| doc.objects[*i].bbox()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, c| [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[2]), b[3].max(c[3])]);
    [bb[0], bb[1]]
}

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("review-fixes2-{tag}"))
}

#[test]
fn copy_needs_a_selection_and_does_not_touch_the_sheet() {
    let proj = work_copy_a3("copy");
    let mut w = Workspace::open(proj.path());
    w.view.set_sel_page(11);
    assert!(!exec(&mut w, "edit.copy").ok);
    assert!(!exec(&mut w, "edit.paste").ok, "leere Zwischenablage");
    select_device(&mut w, 11, "-M1");
    let (n0, b0) = (count(&w, 11), bytes(&mut w, 11));
    let r = exec(&mut w, "edit.copy");
    assert!(r.ok, "{}", r.message);
    assert!(r.changed.is_empty() && !r.flags.unwrap().can_undo);
    assert_eq!((count(&w, 11), bytes(&mut w, 11)), (n0, b0));
    assert!(w.clip_info().unwrap() > 1, "ein Gerät hat mehrere Objekte");
}

#[test]
fn paste_at_the_pointer_lands_there_with_a_new_tag_and_one_undo_step() {
    let proj = work_copy_a3("paste");
    let mut w = Workspace::open(proj.path());
    select_device(&mut w, 11, "-M1");
    let from = corner(&w);
    assert!(exec(&mut w, "edit.copy").ok);
    let (n0, b0) = (count(&w, 11), bytes(&mut w, 11));
    let r = exec_arg(&mut w, "edit.paste", Some("seite=11;x=700;y=250"));
    assert!(r.ok, "{}", r.message);
    assert!(r.changed.contains(&11));
    let added = count(&w, 11) - n0;
    assert_eq!(added, w.clip_info().unwrap());
    assert_eq!(w.view.selection().len(), added, "die neuen Objekte sind gewählt");
    assert_eq!(w.view.sel_page(), 11);
    // die Ecke der Kopie liegt am Zeiger (aufs Raster gefangen), nicht am Original
    let at = corner(&w);
    assert!((at[0] - 700.0).abs() <= 10.0 && (at[1] - 250.0).abs() <= 10.0, "Kopie bei {at:?}, Original bei {from:?}");
    // das Original behält sein Kennzeichen, die Kopie bekommt ein neues
    let t = tags(&w, 11);
    assert_eq!(t.iter().filter(|x| x.as_str() == "-M1").count(), 1, "{t:?}");
    assert!(r.message.contains("Kennzeichen"), "{}", r.message);
    // der Sprung an die Oberfläche trägt die Auswahl
    let g = w.take_goto().expect("Sprungbitte");
    assert_eq!((g.page, g.selection.len()), (11, added));
    // ein Schritt zurück
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 11), b0);
}

#[test]
fn paste_without_pointer_is_offset_and_original_keeps_the_coordinates() {
    let proj = work_copy_a3("orig");
    let mut w = Workspace::open(proj.path());
    select_device(&mut w, 11, "-M1");
    let from = corner(&w);
    assert!(exec(&mut w, "edit.copy").ok);
    let r = exec(&mut w, "edit.paste");
    assert!(r.ok, "{}", r.message);
    let c = corner(&w);
    assert!((c[0] - from[0] - 20.0).abs() < 0.01 && (c[1] - from[1] + 20.0).abs() < 0.01, "versetzt: {c:?} gegen {from:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    // Originalposition: gleiche Koordinaten, auch auf einem anderen Blatt
    let r = exec_arg(&mut w, "edit.paste.orig", Some("seite=12"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.view.sel_page(), 12);
    let c = corner(&w);
    assert!((c[0] - from[0]).abs() < 0.01 && (c[1] - from[1]).abs() < 0.01, "{c:?} gegen {from:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    // ungültige Angaben
    let b_ok = bytes(&mut w, 11);
    assert!(!exec_arg(&mut w, "edit.paste", Some("seite=abc")).ok);
    assert!(!exec_arg(&mut w, "edit.paste", Some("x=nan;y=1")).ok);
    assert!(!exec_arg(&mut w, "edit.paste", Some("seite=999;x=1;y=1")).ok);
    assert_eq!(bytes(&mut w, 11), b_ok, "Fehlschläge ändern nichts");
}

#[test]
fn cut_removes_and_paste_brings_the_device_back_with_its_tag() {
    let proj = work_copy_a3("cut");
    let mut w = Workspace::open(proj.path());
    select_device(&mut w, 11, "-M1");
    let (n0, b0) = (count(&w, 11), bytes(&mut w, 11));
    let r = exec(&mut w, "edit.cut");
    assert!(r.ok, "{}", r.message);
    let clip = w.clip_info().unwrap();
    assert_eq!(count(&w, 11), n0 - clip);
    assert!(w.view.selection().is_empty());
    assert!(!tags(&w, 11).iter().any(|t| t == "-M1"));
    // wieder einfügen: das Kennzeichen ist frei und bleibt
    let r = exec_arg(&mut w, "edit.paste.orig", Some("seite=11"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(count(&w, 11), n0);
    assert_eq!(tags(&w, 11).iter().filter(|t| t.as_str() == "-M1").count(), 1);
    // zwei Schritte zurück: Zustand vor dem Ausschneiden
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 11), b0);
}

#[test]
fn the_commands_are_registered_in_the_core() {
    let known = kxcore::commands::implemented();
    for id in ["edit.copy", "edit.cut", "edit.paste", "edit.paste.orig", "edit.nudge", "edit.find", "edit.replace", "xlink.follow", "xlink.goto", "nav.back", "nav.forward"] {
        assert!(known.contains(&id), "{id}");
    }
}

#[test]
fn nudge_moves_the_selection_by_grid_steps_and_a_held_key_is_one_undo_step() {
    let proj = work_copy_a3("nudge");
    let mut w = Workspace::open(proj.path());
    select_device(&mut w, 11, "-M1");
    let from = corner(&w);
    let b0 = bytes(&mut w, 11);
    let r = exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0"));
    assert!(r.ok, "{}", r.message);
    let c = corner(&w);
    assert!((c[0] - from[0] - 10.0).abs() < 0.01 && (c[1] - from[1]).abs() < 0.01, "{c:?} gegen {from:?}");
    // Umschalt: fünf Schritte, nach unten; gehaltene Taste = derselbe Schritt
    for _ in 0..3 {
        w.set_nudge_age(std::time::Duration::ZERO);
        assert!(exec_arg(&mut w, "edit.nudge", Some("dx=0;dy=-5")).ok);
    }
    let c = corner(&w);
    assert!((c[1] - from[1] + 150.0).abs() < 0.01, "{c:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 11), b0, "alle Pfeilschritte in einem Schritt zurück");
    // Fehler
    select_device(&mut w, 11, "-M1");
    assert!(!exec_arg(&mut w, "edit.nudge", Some("dx=0;dy=0")).ok);
    assert!(!exec_arg(&mut w, "edit.nudge", Some("dx=abc")).ok);
    assert!(!exec_arg(&mut w, "edit.nudge", Some("dx=1e9")).ok);
    w.view.clear_selection();
    assert!(!exec_arg(&mut w, "edit.nudge", Some("dx=1")).ok);
}

#[test]
fn a_new_selection_starts_a_new_nudge_step() {
    let proj = work_copy_a3("nudge2");
    let mut w = Workspace::open(proj.path());
    select_device(&mut w, 11, "-M1");
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=1")).ok);
    let b1 = bytes(&mut w, 11);
    select_device(&mut w, 11, "-M1");
    let mut fewer = w.sel_ids();
    fewer.pop();
    w.select_ids(11, fewer);
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=1")).ok);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 11), b1, "anderer Auswahl, eigener Schritt");
}

#[test]
fn switching_the_schema_keeps_the_clipboard_and_is_refused_while_the_ai_is_busy() {
    let proj = work_copy("switch");
    let mut w = Workspace::open(proj.path());
    select_any_device(&mut w, 102);
    assert!(exec(&mut w, "edit.copy").ok);
    assert!(w.clip_info().is_some());
    assert!(w.switch_blocker().is_none());
    // Vorschlag offen oder Anfrage unterwegs: kein Wechsel
    let zeichner = w.ai.agents.agents.first().unwrap().id;
    let sid = w.ai_session_for(zeichner).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().status = kxagents::agents::Status::Running;
    assert!(w.switch_blocker().unwrap().contains("KI-Anfrage"));
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().status = kxagents::agents::Status::Ready;
    assert!(w.switch_blocker().is_none());
    // Wechsel: die Zwischenablage zieht mit, die Sitzung bleibt
    let proj = work_copy("switch2");
    let other = Workspace::open(proj.path());
    w.replace_with(other);
    assert!(w.clip_info().is_some(), "die Zwischenablage bleibt");
    assert!(w.ai.sessions.iter().any(|s| s.id == sid), "ruhende KI-Sitzungen bleiben");
    assert!(!w.flags().can_undo, "das neue Schema hat einen eigenen Verlauf");
}
