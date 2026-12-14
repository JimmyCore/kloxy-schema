//! Tests von „Verweise folgen“: Doppelklick, Strg+Klick, Taste J, Lage aus dem Text, Wahl bei mehreren Zielen, Verlauf
//! (Alt+←/→). Arbeitet mit einer Kopie des Beispielprojekts (Blätter 10 bis 13).

use kxcore::{exec, exec_arg, InputEv, Workspace};

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("xlink-{tag}"))
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("xlink-{tag}"))
}

fn ev(kind: &str, page: i64, p: [f64; 2]) -> InputEv {
    InputEv { kind: kind.into(), page, x: p[0], y: p[1], tol: 2.0, shift: false, alt: false, ctrl: false }
}

fn center(w: &Workspace, page: i64, obj: usize) -> [f64; 2] {
    let b = w.doc.session.as_ref().unwrap().doc(page).unwrap().objects[obj].bbox().expect("Umriss");
    [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
}

fn select(w: &mut Workspace, page: i64, objs: &[usize]) {
    w.view.set_sel_page(page);
    w.set_sel(objs.to_vec());
}

/// Erstes Objekt auf `page` mit dem Text `text` und der Art `kind`.
fn find_obj(w: &Workspace, page: i64, kind: &str, text: &str) -> usize {
    let d = w.doc.session.as_ref().unwrap().doc(page).unwrap();
    d.objects.iter().position(|o| o.raw_kind() == kind && o.text().as_deref() == Some(text)).unwrap_or_else(|| panic!("{kind} {text:?} fehlt auf Blatt {page}"))
}

#[test]
fn j_follows_an_interruption_point_to_its_counterpart_and_back_and_forward() {
    let proj = work_copy_a3("j");
    let mut w = Workspace::open_ewf(proj.path());
    // Blatt 10: Abbruchstelle "Verweis <" (Q1, L1) führt auf Blatt 11
    let obj = find_obj(&w, 10, "sLge", "/11.1");
    select(&mut w, 10, &[obj]);
    let r = exec(&mut w, "xlink.follow");
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Verweis"), "{}", r.message);
    let g = w.take_goto().expect("Sprungbitte");
    assert_eq!(g.page, 11);
    assert!(!g.selection.is_empty() && g.focus.is_some() && g.flash.is_some() && g.scroll);
    assert_eq!((w.view.sel_page(), w.sel_ids()), (11, g.selection.clone()));
    assert_eq!(w.nav_depth(), (1, 0));
    // das Ziel ist das Gerät mit der Gegenstelle ("Verweis >" auf Blatt 11, Lage /10.x)
    let doc = w.doc.session.as_ref().unwrap().doc(11).unwrap();
    assert!(g.selection.iter().any(|i| doc.obj(*i).unwrap().raw_kind() == "Symb"));
    // zurück: Blatt 10 mit der alten Auswahl
    let r = exec(&mut w, "nav.back");
    assert!(r.ok, "{}", r.message);
    assert_eq!((w.view.sel_page(), w.sel()), (10, vec![obj]));
    let g = w.take_goto().unwrap();
    assert_eq!(g.page, 10);
    assert_eq!(w.nav_depth(), (0, 1));
    assert!(!exec(&mut w, "nav.back").ok, "nichts mehr zurück");
    // vor: wieder auf Blatt 11
    assert!(exec(&mut w, "nav.forward").ok);
    assert_eq!(w.view.sel_page(), 11);
    assert!(!exec(&mut w, "nav.forward").ok);
    // ein neuer Sprung leert den Vorwärts-Verlauf
    assert!(exec(&mut w, "nav.back").ok);
    select(&mut w, 10, &[obj]);
    assert!(exec(&mut w, "xlink.follow").ok);
    assert_eq!(w.nav_depth().1, 0);
    // der Sprung ändert das Schema nicht
    assert!(!w.info().dirty && !w.info().can_undo);
}

#[test]
fn double_click_and_ctrl_click_follow_links_on_the_sheet() {
    let proj = work_copy_a3("click");
    let mut w = Workspace::open_ewf(proj.path());
    // Doppelklick auf den Lagetext einer Abbruchstelle
    let obj = find_obj(&w, 11, "sLge", "/12.1");
    let at = center(&w, 11, obj);
    let out = w.input(ev("double", 11, at));
    let g = out.goto.expect("Sprung durch Doppelklick");
    assert_eq!(g.page, 12);
    assert!(out.message.contains("Verweis"), "{}", out.message);
    assert_eq!(w.nav_depth().0, 1);
    // Doppelklick ins Leere: kein Sprung, kein Verlauf
    let out = w.input(ev("double", 12, [3.0, 3.0]));
    assert!(out.goto.is_none());
    assert_eq!(w.nav_depth().0, 1);
    // Strg+Klick auf einen Kontaktspiegel-Platz springt zum Kontakt auf Blatt 11
    let obj = find_obj(&w, 12, "sLge", "/11.2");
    let at = center(&w, 12, obj);
    let out = w.input(ev("follow", 12, at));
    let g = out.goto.expect("Sprung durch Strg+Klick");
    assert_eq!(g.page, 11, "{}", out.message);
    assert_eq!(w.nav_depth().0, 2);
    // Strg+Klick auf etwas ohne Verweis wirkt wie ein gewöhnlicher Klick (wählt, springt nicht)
    let out = w.input(ev("follow", 11, [3.0, 3.0]));
    assert!(out.goto.is_none());
    assert_eq!(w.nav_depth().0, 2);
}

#[test]
fn a_place_text_without_counterpart_leads_to_the_column_it_names() {
    let proj = work_copy_a3("place");
    let mut w = Workspace::open_ewf(proj.path());
    // Blatt 12: Lagetext "/13.2" ohne verbundenes Gegenstück
    let obj = find_obj(&w, 12, "sLge", "/13.2");
    select(&mut w, 12, &[obj]);
    let r = exec(&mut w, "xlink.follow");
    assert!(r.ok, "{}", r.message);
    let g = w.take_goto().unwrap();
    assert_eq!(g.page, 13);
    assert!(g.selection.is_empty() && g.focus.is_some() && g.flash.is_some());
    let [x0, _, x1, _] = g.flash.unwrap();
    let col = kxewf::session::nav::column_x(w.doc.session.as_ref().unwrap().doc(13).unwrap(), 2);
    assert!(x0 < col && col < x1, "Spalte 2 liegt im Rahmen: {x0} < {col} < {x1}");
    assert!(r.message.contains("Blatt 13"), "{}", r.message);
    assert!(exec(&mut w, "nav.back").ok);
    assert_eq!(w.view.sel_page(), 12);
}

#[test]
fn j_without_a_link_says_so_and_changes_nothing() {
    let proj = work_copy("nolink");
    let mut w = Workspace::open_ewf(proj.path());
    assert!(!exec(&mut w, "xlink.follow").ok, "ohne Auswahl");
    // eine Leitung hat keinen Verweis
    let line = w.doc.session.as_ref().unwrap().doc(102).unwrap().objects.iter().position(|o| o.raw_kind() == "Line").unwrap();
    select(&mut w, 102, &[line]);
    let r = exec(&mut w, "xlink.follow");
    assert!(!r.ok && r.message.contains("keinen Verweis"), "{}", r.message);
    assert_eq!(w.nav_depth(), (0, 0));
    assert!(w.take_goto().is_none());
    assert!(!exec_arg(&mut w, "xlink.goto", Some("sym=abc")).ok);
    assert!(!exec_arg(&mut w, "xlink.goto", Some("sym=99999999")).ok);
    assert!(!exec(&mut w, "xlink.goto").ok);
}

#[test]
fn a_web_address_in_a_text_is_handed_to_the_surface() {
    let proj = work_copy_a3("url");
    let mut w = Workspace::open_ewf(proj.path());
    let obj = find_obj(&w, 23, "Text", "Drehstrommotor");
    w.doc.session.as_mut().unwrap().set_object_text_slots(23, obj, "Datenblatt https://example.com/motor.pdf, Seite 2");
    select(&mut w, 23, &[obj]);
    let r = exec(&mut w, "xlink.follow");
    assert!(r.ok, "{}", r.message);
    let g = w.take_goto().unwrap();
    assert_eq!(g.url.as_deref(), Some("https://example.com/motor.pdf"));
    assert_eq!(w.nav_depth(), (0, 0), "ein Link ist kein Sprung im Schema");
}

#[test]
fn several_targets_are_offered_for_a_choice_and_the_choice_jumps() {
    let proj = work_copy("choice");
    let mut w = Workspace::open_ewf(proj.path());
    // ein Objekt mit mehr als einem Ziel suchen (Spule mit mehreren Kontakten)
    let found = {
        let s = w.doc.session.as_ref().unwrap();
        s.page_list().iter().find_map(|(n, _)| {
            let d = s.doc(*n)?;
            (0..d.objects.len()).find_map(|i| (s.link_targets_slots(*n, i).len() >= 2).then_some((*n, i)))
        })
    };
    let Some((page, obj)) = found else {
        eprintln!("kein Objekt mit mehreren Zielen im Beispielprojekt: Wahl nicht geprüft");
        return;
    };
    select(&mut w, page, &[obj]);
    let r = exec(&mut w, "xlink.follow");
    assert!(r.ok, "{}", r.message);
    let g = w.take_goto().unwrap();
    assert!(g.choices.len() >= 2, "{:?}", g.choices);
    assert_eq!(w.nav_depth(), (0, 0), "noch nicht gesprungen");
    let pick = g.choices[1].clone();
    let r = exec_arg(&mut w, "xlink.goto", Some(&format!("sym={}", pick.sym)));
    assert!(r.ok, "{}", r.message);
    let g = w.take_goto().unwrap();
    assert!(!g.selection.is_empty());
    assert_eq!(w.nav_depth(), (1, 0));
    assert!(exec(&mut w, "nav.back").ok);
    assert_eq!(w.view.sel_page(), page);
}

#[test]
fn history_entries_are_checked_before_they_are_taken_and_stale_selections_drop() {
    let proj = work_copy_a3("nav");
    let mut w = Workspace::open_ewf(proj.path());
    let d = w.doc.session.as_ref().unwrap().doc(10).unwrap();
    let obj = d.objects.iter().position(|o| o.raw_kind() == "sLge" && o.text().as_deref() == Some("/11.1")).expect("Verweis auf Blatt 10");
    w.view.set_sel_page(10);
    w.set_sel(vec![obj]);
    assert!(exec(&mut w, "xlink.follow").ok);
    assert_eq!(w.view.sel_page(), 11);
    assert_eq!(w.nav_depth(), (1, 0));
    // das Ausgangsblatt verschwindet: Zurück sagt es, der Verlauf bleibt heil und „vor“ bekommt keine Leiche
    w.page_remove(10).unwrap();
    let r = exec(&mut w, "nav.back");
    assert!(!r.ok && r.message.contains("nicht mehr"), "{}", r.message);
    assert_eq!(w.nav_depth(), (0, 0), "der tote Eintrag ist weg, nichts wurde nach vorn gelegt");
    assert!(exec(&mut w, "edit.undo").ok, "Blatt 10 ist wieder da");

    // Nummern nach Löschen: die Auswahl im Verlauf zeigt nur auf Objekte der gleichen Art
    let proj = work_copy_a3("nav2");
    let mut w = Workspace::open_ewf(proj.path());
    w.view.set_sel_page(10);
    w.set_sel(vec![obj]);
    assert!(exec(&mut w, "xlink.follow").ok);
    // alle Objekte vor dem gemerkten löschen: seine Nummer zeigt nun auf etwas anderes oder ins Leere
    w.doc.checkpoint();
    let n_before = w.doc.session.as_ref().unwrap().doc(10).unwrap().objects.len();
    let victims: Vec<usize> = (0..obj).filter(|i| !w.doc.session.as_ref().unwrap().doc(10).unwrap().objects[*i].is_locked()).take(3).collect();
    w.doc.session.as_mut().unwrap().delete_objects_slots(10, &victims);
    assert!(w.doc.session.as_ref().unwrap().doc(10).unwrap().objects.len() < n_before);
    assert!(exec(&mut w, "nav.back").ok);
    assert_eq!(w.view.sel_page(), 10);
    let doc = w.doc.session.as_ref().unwrap().doc(10).unwrap();
    assert!(w.sel().iter().all(|i| doc.objects.get(*i).map(|o| o.raw_kind() == "sLge").unwrap_or(false)), "Auswahl {:?}", w.view.selection());
}

#[test]
fn an_abandoned_choice_between_targets_does_not_poison_a_later_goto_from_the_command_line() {
    let proj = work_copy("xfrom");
    let mut w = Workspace::open_ewf(proj.path());
    let found = {
        let s = w.doc.session.as_ref().unwrap();
        s.page_list().iter().find_map(|(n, _)| {
            let d = s.doc(*n)?;
            (0..d.objects.len()).find_map(|i| (s.link_targets_slots(*n, i).len() >= 2).then_some((*n, i)))
        })
    };
    let Some((page, obj)) = found else {
        eprintln!("kein Objekt mit mehreren Zielen im Beispielprojekt: nicht geprüft");
        return;
    };
    w.view.set_sel_page(page);
    w.set_sel(vec![obj]);
    assert!(exec(&mut w, "xlink.follow").ok);
    let g = w.take_goto().unwrap();
    assert!(g.choices.len() >= 2);
    // die Wahl wird abgebrochen, der Nutzer geht auf ein anderes Blatt und springt per Befehlszeile
    let other = w.doc.session.as_ref().unwrap().page_list().iter().map(|p| p.0).find(|n| *n != page).unwrap();
    w.set_view_page(other);
    let r = exec_arg(&mut w, "xlink.goto", Some(&format!("sym={}", g.choices[0].sym)));
    assert!(r.ok, "{}", r.message);
    // ein zweiter Sprung braucht die Wahl nicht mehr: der Verlauf kennt das Blatt, von dem aus er ging
    assert_eq!(w.nav_depth(), (1, 0));
    let landed = w.view.sel_page();
    w.set_view_page(landed);
    assert!(exec(&mut w, "nav.back").ok);
    assert_eq!(w.view.sel_page(), other, "zurück führt dorthin, wo der Nutzer wirklich war, nicht zum Blatt der verlassenen Wahl");
}
