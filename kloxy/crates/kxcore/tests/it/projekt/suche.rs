//! Find and replace, and the target of F2. Works on a copy of the sample project.

use kxcore::search::SearchQuery;
use kxcore::{exec, exec_arg, Workspace};

/// Working copy of the Mehrzweckhalle Nord; hold it as `proj`, it is deleted on drop.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("search-{tag}"))
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("search-{tag}"))
}

fn bytes(w: &mut Workspace, page: i64) -> Vec<u8> {
    w.doc.page_bytes(page).0
}

fn q(text: &str, case: bool, whole: bool) -> SearchQuery {
    SearchQuery { text: text.into(), case, whole }
}

fn text_of(w: &Workspace, page: i64, obj: kxmodel::ElementId) -> String {
    w.doc.session.as_ref().unwrap().doc(page).unwrap().obj(obj).unwrap().text().unwrap_or_default()
}

/// Text of the object at place `slot`.
fn text_at(w: &Workspace, page: i64, slot: usize) -> String {
    w.doc.session.as_ref().unwrap().doc(page).unwrap().objects[slot].text().unwrap_or_default()
}

fn tags(w: &Workspace, page: i64) -> Vec<String> {
    w.doc.session.as_ref().unwrap().doc(page).unwrap().objects.iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).collect()
}

#[test]
fn search_lists_hits_over_all_pages_with_options() {
    let proj = work_copy_a3("list");
    let mut w = Workspace::open_ewf(proj.path());
    let all = w.doc.search(&q("motor", false, false));
    assert!(all.hits.len() >= 4, "{}", all.hits.len());
    assert!(!all.truncated);
    // ordered by sheet and object, with character position and point on the sheet
    assert!(all.hits.windows(2).all(|p| (p[0].page, p[0].obj) < (p[1].page, p[1].obj)));
    let h = all.hits.iter().find(|h| h.text == "Spez. Motor").expect("Treffer Spez. Motor");
    assert_eq!((h.start, h.len), (6, 5));
    assert!(h.at.is_some());
    // match case: only "Drehstrommotor" holds a lower-case "motor"
    let case = w.doc.search(&q("motor", true, false));
    assert!(case.hits.iter().all(|h| h.text.contains("motor")) && !case.hits.is_empty() && case.hits.len() < all.hits.len());
    // whole text
    assert!(w.doc.search(&q("motor", false, true)).hits.is_empty());
    let whole = w.doc.search(&q("drehstrommotor", false, true));
    assert_eq!(whole.hits.len(), 1, "{:?}", whole.hits.iter().map(|h| &h.text).collect::<Vec<_>>());
    // empty search text: nothing
    assert!(w.doc.search(&q("", false, false)).hits.is_empty());
    // umlauts and special characters are no special cases
    assert!(w.doc.search(&q("ÄÖÜ-gibtesnicht", false, false)).hits.is_empty());
}

#[test]
fn find_selects_the_hit_and_asks_the_view_to_jump() {
    let proj = work_copy_a3("find");
    let mut w = Workspace::open_ewf(proj.path());
    let hits = w.doc.search(&q("motor", false, false)).hits;
    let r = exec_arg(&mut w, "edit.find", Some("suche=motor\nnr=2"));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Treffer 3 von"), "{}", r.message);
    assert_eq!((w.view.sel_page(), w.sel_ids()), (hits[2].page, vec![hits[2].obj]));
    let g = w.take_goto().expect("Sprungbitte");
    assert_eq!((g.page, g.selection.clone()), (hits[2].page, vec![hits[2].obj]));
    assert!(g.focus.is_some() && g.flash.is_some() && g.scroll);
    assert!(w.take_goto().is_none(), "die Bitte wird nur einmal geliefert");
    // the counter wraps around
    let r = exec_arg(&mut w, "edit.find", Some(&format!("suche=motor\nnr={}", hits.len())));
    assert!(r.ok && r.message.contains("Treffer 1 von"), "{}", r.message);
    // directly by sheet and object, also without a search text
    let h = &hits[1];
    let r = exec_arg(&mut w, "edit.find", Some(&format!("seite={}\nobjekt={}", h.page, h.obj)));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.sel_ids(), vec![h.obj]);
    // errors: no hit, no text, object without text, nonsense
    assert!(!exec_arg(&mut w, "edit.find", Some("suche=gibtesnicht-xyz")).ok);
    assert!(!exec_arg(&mut w, "edit.find", Some("")).ok);
    assert!(!exec_arg(&mut w, "edit.find", Some("seite=11\nobjekt=99999")).ok);
    assert!(!exec_arg(&mut w, "edit.find", Some("quatsch")).ok);
    assert!(!exec_arg(&mut w, "edit.find", Some("wasanderes=1")).ok);
    // finding changes nothing
    assert!(!w.info().dirty);
}

#[test]
fn replace_one_and_all_are_single_undo_steps_and_respect_case() {
    let proj = work_copy_a3("replace");
    let mut w = Workspace::open_ewf(proj.path());
    let b0 = bytes(&mut w, 23);
    let hits = w.doc.search(&q("motor", false, false)).hits;
    // one hit
    let h = hits.iter().find(|h| h.text == "Spez. Motor").unwrap().clone();
    let r = exec_arg(&mut w, "edit.replace", Some(&format!("suche=motor\nersatz=Antrieb\nseite={}\nobjekt={}", h.page, h.obj)));
    assert!(r.ok, "{}", r.message);
    assert_eq!(text_of(&w, h.page, h.obj), "Spez. Antrieb");
    assert_eq!(w.sel_ids(), vec![h.obj]);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 23), b0);
    // all, matching case: only the lower-case "motor"
    let r = exec_arg(&mut w, "edit.replace", Some("suche=motor\nersatz=Antrieb\ngross=ja"));
    assert!(r.ok && r.message.contains("1 Text"), "{}", r.message);
    assert!(text_at(&w, 23, 149).contains("DrehstromAntrieb"));
    assert!(text_at(&w, 23, 138).contains("Motor"));
    assert!(exec(&mut w, "edit.undo").ok);
    // all without matching case: every hit, also several in one text
    let r = exec_arg(&mut w, "edit.replace", Some("suche=motor\nersatz=X\n"));
    assert!(r.ok && r.message.contains("Texte ersetzt"), "{}", r.message);
    assert!(w.doc.search(&q("motor", false, false)).hits.is_empty());
    assert!(!r.changed.is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 23), b0, "ein Schritt zurück stellt alles her");
    // whole text replaces the whole text
    let r = exec_arg(&mut w, "edit.replace", Some("suche=drehstrommotor\nersatz=Pumpe\nganz=ja"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(text_at(&w, 23, 149), "Pumpe");
    assert!(exec(&mut w, "edit.undo").ok);
}

#[test]
fn replace_without_effect_leaves_no_undo_step() {
    let proj = work_copy("noop");
    let mut w = Workspace::open_ewf(proj.path());
    let b0 = bytes(&mut w, 23);
    for arg in ["suche=gibtesnicht-xyz\nersatz=a", "suche=motor\nersatz=motor", "ersatz=a", "suche=motor\nersatz=a\nseite=23\nobjekt=99999"] {
        assert!(!exec_arg(&mut w, "edit.replace", Some(arg)).ok, "{arg}");
    }
    assert!(!w.info().can_undo, "kein Schritt zurückgeblieben");
    assert_eq!(bytes(&mut w, 23), b0);
}

#[test]
fn form_fields_and_locked_objects_are_found_but_not_replaced() {
    let proj = work_copy_a3("guard");
    let mut w = Workspace::open_ewf(proj.path());
    // a form field with text
    let (page, obj, text) = {
        let s = w.doc.session.as_ref().unwrap();
        s.page_list()
            .iter()
            .find_map(|(n, _)| {
                let d = s.doc(*n)?;
                d.objects
                    .iter()
                    .zip(d.ids())
                    .find_map(|(o, i)| (o.raw_kind().starts_with("Feld") && o.text().map(|t| t.trim().len() >= 3).unwrap_or(false)).then(|| (*n, kxmodel::ElementId::from_u32(i), o.text().unwrap())))
            })
            .expect("Formularfeld mit Text")
    };
    let hits = w.doc.search(&q(text.trim(), true, true)).hits;
    let h = hits.iter().find(|h| h.page == page && h.obj == obj).expect("Feld wird gefunden");
    assert!(!h.replaceable);
    let r = exec_arg(&mut w, "edit.replace", Some(&format!("suche={}\nersatz=Neu\nganz=ja\nseite={page}\nobjekt={obj}", text.trim())));
    assert!(!r.ok, "{}", r.message);
    assert_eq!(text_of(&w, page, obj), text);
    // locked objects: the text stays
    let free = w.doc.search(&q("motor", false, false)).hits.into_iter().find(|h| h.text == "Spez. Motor").unwrap();
    w.select_ids(free.page, vec![free.obj]);
    assert!(exec(&mut w, "mod.lock").ok);
    let hit = w.doc.search(&q("spez. motor", false, true)).hits.into_iter().find(|x| x.obj == free.obj).expect("gesperrt wird gefunden");
    assert!(!hit.replaceable);
    let r = exec_arg(&mut w, "edit.replace", Some("suche=Spez. Motor\nersatz=Neu"));
    assert!(!r.ok, "{}", r.message);
    assert_eq!(text_of(&w, free.page, free.obj), "Spez. Motor");
}

#[test]
fn replacing_a_device_tag_renames_the_device() {
    let proj = work_copy_a3("tag");
    let mut w = Workspace::open_ewf(proj.path());
    assert!(tags(&w, 11).iter().any(|t| t == "-M1"));
    let hit = w.doc.search(&q("-M1", true, true)).hits.into_iter().find(|h| h.page == 11 && h.kind == "Kennzeichen").expect("Kennzeichen -M1");
    assert!(hit.replaceable);
    let r = exec_arg(&mut w, "edit.replace", Some(&format!("suche=-M1\nersatz=-M7\nganz=ja\nseite=11\nobjekt={}", hit.obj)));
    assert!(r.ok, "{}", r.message);
    let t = tags(&w, 11);
    assert!(t.iter().any(|x| x == "-M7") && !t.iter().any(|x| x == "-M1"), "{t:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(tags(&w, 11).iter().any(|x| x == "-M1"));
}

#[test]
fn rename_target_is_the_tag_of_a_device_or_a_free_text() {
    let proj = work_copy_a3("rename");
    let mut w = Workspace::open_ewf(proj.path());
    assert!(w.rename_target().is_none(), "ohne Auswahl nichts");
    // device: the tag, also when only a part is selected
    let (a, b) = {
        let doc = w.doc.session.as_ref().unwrap().doc(11).unwrap();
        doc.groups().into_iter().find(|(a, b)| doc.objects[*a..=*b].iter().any(|o| o.raw_kind() == "sKen" && o.text().as_deref() == Some("-M1"))).unwrap()
    };
    w.view.set_sel_page(11);
    w.set_sel((a..=b).collect::<Vec<usize>>());
    let t = w.rename_target().expect("Kennzeichen");
    assert_eq!((t.kind, t.text.as_str()), ("tag", "-M1"));
    w.set_sel(vec![a]);
    let t = w.rename_target().expect("Kennzeichen über die Gruppe");
    assert_eq!((t.kind, t.text.as_str()), ("tag", "-M1"));
    // free text
    let h = w.doc.search(&q("Spez. Motor", true, true)).hits.into_iter().next().unwrap();
    w.select_ids(h.page, vec![h.obj]);
    let t = w.rename_target().expect("Text");
    assert_eq!((t.kind, t.idx, t.text.as_str()), ("text", h.obj, "Spez. Motor"));
}
