//! Find and replace, and the target of F2. Works on a copy of the sample project.

use kxcore::search::SearchQuery;
use kxcore::{exec, exec_arg, Workspace};

/// Working copy of the Mehrzweckhalle Nord; hold it as `proj`, it is deleted on drop.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("search-{tag}"))
}

/// Seed distinct case and whole-text matches across two sheets before opening the test workspace.
fn search_copy(tag: &str) -> kxtest::Projekt {
    let proj = work_copy(tag);
    let mut w = Workspace::open(proj.path());
    for (page, text, y) in [(102, "Spez. Rotor", 200.0), (102, "Drehstromrotor", 230.0), (104, "Rotor links", 200.0), (104, "Rotor rechts", 230.0)] {
        crate::zeichnen::hilfe::add_text(&mut w, page, [300.0, y], text, 9.0);
    }
    w.save().unwrap();
    proj
}

fn bytes(w: &mut Workspace, page: i64) -> Vec<u8> {
    w.doc.page_bytes(page).0
}

fn q(text: &str, case: bool, whole: bool) -> SearchQuery {
    SearchQuery { text: text.into(), case, whole }
}

/// The text of the element `obj`: a free text, a text of a device, a loose device text or a form field.
fn text_of(w: &Workspace, page: i64, obj: kxmodel::ElementId) -> String {
    let m = w.doc.model(page).unwrap();
    let free = m.texts.iter().find(|t| t.id == obj).map(|t| t.text.clone());
    let device = m.devices.iter().chain(&m.locked_devices).flat_map(|d| d.texts.iter()).chain(&m.loose_texts).find(|t| t.id == obj).map(|t| t.text.clone());
    let form = m.form_items.iter().find(|f| f.id == obj).and_then(|f| f.text.clone());
    free.or(device).or(form).expect("an element with a text")
}

fn tags(w: &Workspace, page: i64) -> Vec<String> {
    w.doc.model(page).unwrap().devices.iter().map(|d| d.tag()).filter(|t| !t.is_empty()).collect()
}

#[test]
fn search_lists_hits_over_all_pages_with_options() {
    let proj = search_copy("list");
    let mut w = Workspace::open(proj.path());
    let all = w.doc.search(&q("rotor", false, false));
    assert!(all.hits.len() >= 4, "{}", all.hits.len());
    assert!(!all.truncated);
    // ordered by sheet and object, with character position and point on the sheet
    assert!(all.hits.windows(2).all(|p| (p[0].page, p[0].obj) < (p[1].page, p[1].obj)));
    let h = all.hits.iter().find(|h| h.text == "Spez. Rotor").expect("Treffer Spez. Rotor");
    assert_eq!((h.start, h.len), (6, 5));
    assert!(h.at.is_some());
    // match case: only "Drehstromrotor" holds a lower-case "rotor"
    let case = w.doc.search(&q("rotor", true, false));
    assert!(case.hits.iter().all(|h| h.text.contains("rotor")) && !case.hits.is_empty() && case.hits.len() < all.hits.len());
    // whole text
    assert!(w.doc.search(&q("rotor", false, true)).hits.is_empty());
    let whole = w.doc.search(&q("drehstromrotor", false, true));
    assert_eq!(whole.hits.len(), 1, "{:?}", whole.hits.iter().map(|h| &h.text).collect::<Vec<_>>());
    // empty search text: nothing
    assert!(w.doc.search(&q("", false, false)).hits.is_empty());
    // umlauts and special characters are no special cases
    assert!(w.doc.search(&q("ÄÖÜ-gibtesnicht", false, false)).hits.is_empty());
}

#[test]
fn find_selects_the_hit_and_asks_the_view_to_jump() {
    let proj = search_copy("find");
    let mut w = Workspace::open(proj.path());
    let hits = w.doc.search(&q("rotor", false, false)).hits;
    let r = exec_arg(&mut w, "edit.find", Some("suche=rotor\nnr=2"));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Treffer 3 von"), "{}", r.message);
    assert_eq!((w.view.sel_page(), w.sel_ids()), (hits[2].page, vec![hits[2].obj]));
    let g = w.take_goto().expect("Sprungbitte");
    assert_eq!((g.page, g.selection.clone()), (hits[2].page, vec![hits[2].obj]));
    assert!(g.focus.is_some() && g.flash.is_some() && g.scroll);
    assert!(w.take_goto().is_none(), "die Bitte wird nur einmal geliefert");
    // the counter wraps around
    let r = exec_arg(&mut w, "edit.find", Some(&format!("suche=rotor\nnr={}", hits.len())));
    assert!(r.ok && r.message.contains("Treffer 1 von"), "{}", r.message);
    // directly by sheet and object, also without a search text
    let h = &hits[1];
    let r = exec_arg(&mut w, "edit.find", Some(&format!("seite={}\nobjekt={}", h.page, h.obj)));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.sel_ids(), vec![h.obj]);
    // errors: no hit, no text, object without text, nonsense
    assert!(!exec_arg(&mut w, "edit.find", Some("suche=gibtesnicht-xyz")).ok);
    assert!(!exec_arg(&mut w, "edit.find", Some("")).ok);
    assert!(!exec_arg(&mut w, "edit.find", Some("seite=102\nobjekt=99999")).ok);
    assert!(!exec_arg(&mut w, "edit.find", Some("quatsch")).ok);
    assert!(!exec_arg(&mut w, "edit.find", Some("wasanderes=1")).ok);
    // finding changes nothing
    assert!(!w.info().dirty);
}

#[test]
fn replace_one_and_all_are_single_undo_steps_and_respect_case() {
    let proj = search_copy("replace");
    let mut w = Workspace::open(proj.path());
    let b0 = bytes(&mut w, 102);
    let hits = w.doc.search(&q("rotor", false, false)).hits;
    // one hit
    let h = hits.iter().find(|h| h.text == "Spez. Rotor").unwrap().clone();
    let r = exec_arg(&mut w, "edit.replace", Some(&format!("suche=rotor\nersatz=Antrieb\nseite={}\nobjekt={}", h.page, h.obj)));
    assert!(r.ok, "{}", r.message);
    assert_eq!(text_of(&w, h.page, h.obj), "Spez. Antrieb");
    assert_eq!(w.sel_ids(), vec![h.obj]);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 102), b0);
    // all, matching case: only the lower-case "rotor"
    let r = exec_arg(&mut w, "edit.replace", Some("suche=rotor\nersatz=Antrieb\ngross=ja"));
    assert!(r.ok && r.message.contains("1 Text"), "{}", r.message);
    let drehstrom = hits.iter().find(|h| h.text.contains("Drehstromrotor")).expect("the text with Drehstromrotor").clone();
    assert!(text_of(&w, drehstrom.page, drehstrom.obj).contains("DrehstromAntrieb"));
    assert!(text_of(&w, h.page, h.obj).contains("Rotor"), "the capital M is no match");
    assert!(exec(&mut w, "edit.undo").ok);
    // all without matching case: every hit, also several in one text
    let r = exec_arg(&mut w, "edit.replace", Some("suche=rotor\nersatz=X\n"));
    assert!(r.ok && r.message.contains("Texte ersetzt"), "{}", r.message);
    assert!(w.doc.search(&q("rotor", false, false)).hits.is_empty());
    assert!(!r.changed.is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 102), b0, "ein Schritt zurück stellt alles her");
    // whole text replaces the whole text
    let r = exec_arg(&mut w, "edit.replace", Some("suche=drehstromrotor\nersatz=Pumpe\nganz=ja"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(text_of(&w, drehstrom.page, drehstrom.obj), "Pumpe");
    assert!(exec(&mut w, "edit.undo").ok);
}

#[test]
fn replace_without_effect_leaves_no_undo_step() {
    let proj = search_copy("noop");
    let mut w = Workspace::open(proj.path());
    let b0 = bytes(&mut w, 102);
    for arg in ["suche=gibtesnicht-xyz\nersatz=a", "suche=rotor\nersatz=rotor", "ersatz=a", "suche=rotor\nersatz=a\nseite=102\nobjekt=99999"] {
        assert!(!exec_arg(&mut w, "edit.replace", Some(arg)).ok, "{arg}");
    }
    assert!(!w.info().can_undo, "kein Schritt zurückgeblieben");
    assert_eq!(bytes(&mut w, 102), b0);
}

#[test]
fn form_fields_and_locked_objects_are_found_but_not_replaced() {
    let proj = search_copy("guard");
    let mut w = Workspace::open(proj.path());
    // a form field with text
    let (page, obj, text) = w
        .doc
        .sheet_models()
        .into_iter()
        .find_map(|(_, n, m)| m.form_items.iter().find_map(|f| f.text.as_ref().filter(|t| t.trim().len() >= 3).map(|t| (n, f.id, t.clone()))))
        .expect("Formularfeld mit Text");
    let hits = w.doc.search(&q(text.trim(), true, true)).hits;
    let h = hits.iter().find(|h| h.page == page && h.obj == obj).expect("Feld wird gefunden");
    assert!(!h.replaceable);
    let r = exec_arg(&mut w, "edit.replace", Some(&format!("suche={}\nersatz=Neu\nganz=ja\nseite={page}\nobjekt={obj}", text.trim())));
    assert!(!r.ok, "{}", r.message);
    assert_eq!(text_of(&w, page, obj), text);
    // locked objects: the text stays
    let free = w.doc.search(&q("rotor", false, false)).hits.into_iter().find(|h| h.text == "Spez. Rotor").unwrap();
    w.select_ids(free.page, vec![free.obj]);
    assert!(exec(&mut w, "mod.lock").ok);
    let hit = w.doc.search(&q("spez. rotor", false, true)).hits.into_iter().find(|x| x.obj == free.obj).expect("gesperrt wird gefunden");
    assert!(!hit.replaceable);
    let r = exec_arg(&mut w, "edit.replace", Some("suche=Spez. Rotor\nersatz=Neu"));
    assert!(!r.ok, "{}", r.message);
    assert_eq!(text_of(&w, free.page, free.obj), "Spez. Rotor");
}

#[test]
fn replacing_a_device_tag_renames_the_device() {
    let proj = search_copy("tag");
    let mut w = Workspace::open(proj.path());
    assert!(tags(&w, 102).iter().any(|t| t == "-102M2"));
    let hit = w.doc.search(&q("-102M2", true, true)).hits.into_iter().find(|h| h.page == 102 && h.kind == "Kennzeichen").expect("Kennzeichen -102M2");
    assert!(hit.replaceable);
    let r = exec_arg(&mut w, "edit.replace", Some(&format!("suche=-102M2\nersatz=-102M7\nganz=ja\nseite=102\nobjekt={}", hit.obj)));
    assert!(r.ok, "{}", r.message);
    let t = tags(&w, 102);
    assert!(t.iter().any(|x| x == "-102M7") && !t.iter().any(|x| x == "-102M2"), "{t:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(tags(&w, 102).iter().any(|x| x == "-102M2"));
}

#[test]
fn rename_target_is_the_tag_of_a_device_or_a_free_text() {
    let proj = search_copy("rename");
    let mut w = Workspace::open(proj.path());
    assert!(w.rename_target().is_none(), "ohne Auswahl nichts");
    // device: the tag, also when only a part is selected
    let rotor = w.doc.model(102).unwrap().devices.iter().find(|d| d.tag() == "-102M2").cloned().expect("the device -102M2");
    w.select_ids(102, rotor.members.clone());
    let t = w.rename_target().expect("Kennzeichen");
    assert_eq!((t.kind, t.text.as_str()), ("tag", "-102M2"));
    w.select_ids(102, [rotor.symbol]);
    let t = w.rename_target().expect("Kennzeichen über die Gruppe");
    assert_eq!((t.kind, t.text.as_str()), ("tag", "-102M2"));
    // free text
    let h = w.doc.search(&q("Spez. Rotor", true, true)).hits.into_iter().next().unwrap();
    w.select_ids(h.page, vec![h.obj]);
    let t = w.rename_target().expect("Text");
    assert_eq!((t.kind, t.idx, t.text.as_str()), ("text", h.obj, "Spez. Rotor"));
}
