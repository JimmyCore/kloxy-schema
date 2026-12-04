//! Tests von „Verweise folgen“: Doppelklick, Strg+Klick, Taste J, Lage aus dem Text, Wahl bei mehreren Zielen, Verlauf
//! (Alt+←/→). Arbeitet mit einer Kopie des Beispielprojekts (Blätter 10 bis 13).

use mscore::{exec, exec_arg, InputEv, Workspace};
use std::path::{Path, PathBuf};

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

/// Arbeitskopie von Schema_A3.ewf in einem frischen Ordner.
fn work_copy(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    assert!(src.is_dir(), "Beispielprojekt fehlt: {}", src.display());
    let dir = std::env::temp_dir().join(format!("mscore-xlink-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    dst
}

fn ev(kind: &str, page: i64, p: [f64; 2]) -> InputEv {
    InputEv { kind: kind.into(), page, x: p[0], y: p[1], tol: 2.0, shift: false, alt: false, ctrl: false }
}

fn center(w: &Workspace, page: i64, obj: usize) -> [f64; 2] {
    let b = w.session.as_ref().unwrap().doc(page).unwrap().objects[obj].bbox().expect("Umriss");
    [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
}

fn select(w: &mut Workspace, page: i64, objs: &[usize]) {
    w.sel_page = page;
    w.selection = objs.to_vec();
}

/// Erstes Objekt auf `page` mit dem Text `text` und der Art `kind`.
fn find_obj(w: &Workspace, page: i64, kind: &str, text: &str) -> usize {
    let d = w.session.as_ref().unwrap().doc(page).unwrap();
    d.objects.iter().position(|o| o.raw_kind() == kind && o.text().as_deref() == Some(text)).unwrap_or_else(|| panic!("{kind} {text:?} fehlt auf Blatt {page}"))
}

#[test]
fn j_follows_an_interruption_point_to_its_counterpart_and_back_and_forward() {
    let mut w = Workspace::open(&work_copy("j"));
    // Blatt 10: Abbruchstelle "Verweis <" (Q1, L1) führt auf Blatt 11
    let obj = find_obj(&w, 10, "sLge", "/11.1");
    select(&mut w, 10, &[obj]);
    let r = exec(&mut w, "xlink.follow");
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Verweis"), "{}", r.message);
    let g = w.take_goto().expect("Sprungbitte");
    assert_eq!(g.page, 11);
    assert!(!g.selection.is_empty() && g.focus.is_some() && g.flash.is_some() && g.scroll);
    assert_eq!((w.sel_page, w.selection.clone()), (11, g.selection.clone()));
    assert_eq!(w.nav_depth(), (1, 0));
    // das Ziel ist das Gerät mit der Gegenstelle ("Verweis >" auf Blatt 11, Lage /10.x)
    let doc = w.session.as_ref().unwrap().doc(11).unwrap();
    assert!(g.selection.iter().any(|i| doc.objects[*i].raw_kind() == "Symb"));
    // zurück: Blatt 10 mit der alten Auswahl
    let r = exec(&mut w, "nav.back");
    assert!(r.ok, "{}", r.message);
    assert_eq!((w.sel_page, w.selection.clone()), (10, vec![obj]));
    let g = w.take_goto().unwrap();
    assert_eq!(g.page, 10);
    assert_eq!(w.nav_depth(), (0, 1));
    assert!(!exec(&mut w, "nav.back").ok, "nichts mehr zurück");
    // vor: wieder auf Blatt 11
    assert!(exec(&mut w, "nav.forward").ok);
    assert_eq!(w.sel_page, 11);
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
    let mut w = Workspace::open(&work_copy("click"));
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
    let mut w = Workspace::open(&work_copy("place"));
    // Blatt 12: Lagetext "/13.2" ohne verbundenes Gegenstück
    let obj = find_obj(&w, 12, "sLge", "/13.2");
    select(&mut w, 12, &[obj]);
    let r = exec(&mut w, "xlink.follow");
    assert!(r.ok, "{}", r.message);
    let g = w.take_goto().unwrap();
    assert_eq!(g.page, 13);
    assert!(g.selection.is_empty() && g.focus.is_some() && g.flash.is_some());
    let [x0, _, x1, _] = g.flash.unwrap();
    let col = msformat::session::nav::column_x(w.session.as_ref().unwrap().doc(13).unwrap(), 2);
    assert!(x0 < col && col < x1, "Spalte 2 liegt im Rahmen: {x0} < {col} < {x1}");
    assert!(r.message.contains("Blatt 13"), "{}", r.message);
    assert!(exec(&mut w, "nav.back").ok);
    assert_eq!(w.sel_page, 12);
}

#[test]
fn j_without_a_link_says_so_and_changes_nothing() {
    let mut w = Workspace::open(&work_copy("nolink"));
    assert!(!exec(&mut w, "xlink.follow").ok, "ohne Auswahl");
    // eine Leitung hat keinen Verweis
    let line = w.session.as_ref().unwrap().doc(12).unwrap().objects.iter().position(|o| o.raw_kind() == "Line").unwrap();
    select(&mut w, 12, &[line]);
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
    let mut w = Workspace::open(&work_copy("url"));
    let obj = find_obj(&w, 23, "Text", "Drehstrommotor");
    w.session.as_mut().unwrap().set_object_text(23, obj, "Datenblatt https://example.com/motor.pdf, Seite 2");
    select(&mut w, 23, &[obj]);
    let r = exec(&mut w, "xlink.follow");
    assert!(r.ok, "{}", r.message);
    let g = w.take_goto().unwrap();
    assert_eq!(g.url.as_deref(), Some("https://example.com/motor.pdf"));
    assert_eq!(w.nav_depth(), (0, 0), "ein Link ist kein Sprung im Schema");
}

#[test]
fn several_targets_are_offered_for_a_choice_and_the_choice_jumps() {
    let mut w = Workspace::open(&work_copy("choice"));
    // ein Objekt mit mehr als einem Ziel suchen (Spule mit mehreren Kontakten)
    let found = {
        let s = w.session.as_ref().unwrap();
        s.page_list().iter().find_map(|(n, _)| {
            let d = s.doc(*n)?;
            (0..d.objects.len()).find_map(|i| (s.link_targets(*n, i).len() >= 2).then_some((*n, i)))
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
    assert_eq!(w.sel_page, page);
}
