//! Tests von „Verweise folgen“: Doppelklick, Strg+Klick, Taste J, Lage aus dem Text, Wahl bei mehreren Zielen, Verlauf
//! (Alt+←/→). Arbeitet mit einer Kopie des Beispielprojekts (Blätter 101 bis 104).

use kxcore::{exec, exec_arg, InputEv, Workspace};
use kxmodel::edit::Edit;
use kxmodel::{ElementId, Field};

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("xlink-{tag}"))
}

fn ev(kind: &str, page: i64, p: [f64; 2]) -> InputEv {
    InputEv { kind: kind.into(), page, x: p[0], y: p[1], tol: 2.0, shift: false, alt: false, ctrl: false }
}

fn center(w: &Workspace, page: i64, obj: ElementId) -> [f64; 2] {
    let b = w.doc.appearances(page).get(&obj).and_then(|a| a.outline.or(a.text_box)).expect("Umriss");
    [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
}

fn select(w: &mut Workspace, page: i64, objs: &[ElementId]) {
    w.select_ids(page, objs.iter().copied());
}

/// Der Lagetext `text` eines Geräts auf `page`.
fn find_place_text(w: &Workspace, page: i64, text: &str) -> ElementId {
    let m = w.doc.model(page).unwrap();
    let texts = m.devices.iter().chain(&m.locked_devices).flat_map(|d| d.texts.iter()).chain(&m.loose_texts);
    texts.filter(|t| t.field == Field::Location && t.text.trim() == text).map(|t| t.id).next().unwrap_or_else(|| panic!("Lagetext {text:?} fehlt auf Blatt {page}"))
}

/// Ein Objekt mit mindestens zwei Verweiszielen: Blatt und Element.
fn with_several_targets(w: &Workspace) -> (i64, ElementId) {
    w.doc
        .page_nums()
        .into_iter()
        .find_map(|n| w.doc.model(n)?.order.iter().copied().find(|id| w.doc.link_targets(n, *id).len() >= 2).map(|id| (n, id)))
        .expect("ein Objekt mit mehr als einem Ziel im Beispielprojekt")
}

#[test]
fn j_follows_an_interruption_point_to_its_counterpart_and_back_and_forward() {
    let proj = work_copy("j");
    let mut w = Workspace::open(proj.path());
    // Blatt 101: Abbruchstelle "Verweis <" (Q1, L1) führt auf Blatt 102
    let obj = find_place_text(&w, 101, "/102.1");
    select(&mut w, 101, &[obj]);
    let r = exec(&mut w, "xlink.follow");
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Verweis"), "{}", r.message);
    let g = w.take_goto().expect("Sprungbitte");
    assert_eq!(g.page, 102);
    assert!(!g.selection.is_empty() && g.focus.is_some() && g.flash.is_some() && g.scroll);
    assert_eq!((w.view.sel_page(), w.sel_ids()), (102, g.selection.clone()));
    assert_eq!(w.nav_depth(), (1, 0));
    // das Ziel ist das Gerät mit der Gegenstelle ("Verweis >" auf Blatt 102, Lage /101.x)
    let m = w.doc.model(102).unwrap();
    assert!(g.selection.iter().any(|i| m.devices.iter().any(|d| d.symbol == *i)));
    // zurück: Blatt 101 mit der alten Auswahl
    let r = exec(&mut w, "nav.back");
    assert!(r.ok, "{}", r.message);
    assert_eq!((w.view.sel_page(), w.sel_ids()), (101, vec![obj]));
    let g = w.take_goto().unwrap();
    assert_eq!(g.page, 101);
    assert_eq!(w.nav_depth(), (0, 1));
    assert!(!exec(&mut w, "nav.back").ok, "nichts mehr zurück");
    // vor: wieder auf Blatt 102
    assert!(exec(&mut w, "nav.forward").ok);
    assert_eq!(w.view.sel_page(), 102);
    assert!(!exec(&mut w, "nav.forward").ok);
    // ein neuer Sprung leert den Vorwärts-Verlauf
    assert!(exec(&mut w, "nav.back").ok);
    select(&mut w, 101, &[obj]);
    assert!(exec(&mut w, "xlink.follow").ok);
    assert_eq!(w.nav_depth().1, 0);
    // der Sprung ändert das Schema nicht
    assert!(!w.info().dirty && !w.info().can_undo);
}

#[test]
fn double_click_and_ctrl_click_follow_links_on_the_sheet() {
    let proj = work_copy("click");
    let mut w = Workspace::open(proj.path());
    // Doppelklick auf den Lagetext einer Abbruchstelle
    let obj = find_place_text(&w, 101, "/102.1");
    let at = center(&w, 101, obj);
    let out = w.input(ev("double", 101, at));
    let g = out.goto.expect("Sprung durch Doppelklick");
    assert_eq!(g.page, 102);
    assert!(out.message.contains("Verweis"), "{}", out.message);
    assert_eq!(w.nav_depth().0, 1);
    // Doppelklick ins Leere: kein Sprung, kein Verlauf
    let out = w.input(ev("double", 103, [3.0, 3.0]));
    assert!(out.goto.is_none());
    assert_eq!(w.nav_depth().0, 1);
    // Strg+Klick auf einen Kontaktspiegel-Platz springt zum Kontakt auf Blatt 102
    super::mirrored_contact(&mut w);
    let obj = w.doc.model(102).unwrap().devices.iter().flat_map(|d| &d.texts).find(|t| t.field == Field::Source && t.text.contains("/103.")).unwrap().id;
    let at = center(&w, 102, obj);
    let out = w.input(ev("follow", 102, at));
    let g = out.goto.expect("Sprung durch Strg+Klick");
    assert_eq!(g.page, 103, "{}", out.message);
    assert_eq!(w.nav_depth().0, 2);
    // Strg+Klick auf etwas ohne Verweis wirkt wie ein gewöhnlicher Klick (wählt, springt nicht)
    let out = w.input(ev("follow", 102, [3.0, 3.0]));
    assert!(out.goto.is_none());
    assert_eq!(w.nav_depth().0, 2);
}

#[test]
fn a_place_text_without_counterpart_leads_to_the_column_it_names() {
    let proj = work_copy("place");
    let mut w = Workspace::open(proj.path());
    // An unpaired break has only the destination printed beside it.
    use kxmodel::edit::{Splice, Symbol};
    let added = super::apply_edit(&mut w, 102, |sheet| Edit::Place { sheet, symbol: Symbol::Named("ET6003".into()), at: [1400.0, 360.0], tag: None, turn: vec![], splice: Splice::default() });
    let device = w.doc.model(102).unwrap().devices.iter().find(|d| added.contains(&d.symbol)).unwrap().symbol;
    super::apply_edit(&mut w, 102, |sheet| Edit::SetDeviceText { sheet, device, field: Field::Location, text: "/104.2".into() });
    let obj = find_place_text(&w, 102, "/104.2");
    select(&mut w, 102, &[obj]);
    let r = exec(&mut w, "xlink.follow");
    assert!(r.ok, "{}", r.message);
    let g = w.take_goto().unwrap();
    assert_eq!(g.page, 104);
    assert!(g.selection.is_empty() && g.focus.is_some() && g.flash.is_some());
    let [x0, _, x1, _] = g.flash.unwrap();
    let col = w.doc.header(104).unwrap().path_mid(2);
    assert!(x0 < col && col < x1, "Spalte 2 liegt im Rahmen: {x0} < {col} < {x1}");
    assert!(r.message.contains("Blatt 104"), "{}", r.message);
    assert!(exec(&mut w, "nav.back").ok);
    assert_eq!(w.view.sel_page(), 102);
}

#[test]
fn j_without_a_link_says_so_and_changes_nothing() {
    let proj = work_copy("nolink");
    let mut w = Workspace::open(proj.path());
    assert!(!exec(&mut w, "xlink.follow").ok, "ohne Auswahl");
    // eine Leitung hat keinen Verweis
    let line = w.doc.model(102).unwrap().wires[0].id;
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
    let proj = work_copy("url");
    let mut w = Workspace::open(proj.path());
    let obj = crate::zeichnen::hilfe::add_text(&mut w, 102, [300.0, 200.0], "Motor", 9.0);
    super::apply_edit(&mut w, 102, |sheet| Edit::SetFreeText { sheet, text: obj, to: "Datenblatt https://example.com/motor.pdf, Seite 2".into() });
    select(&mut w, 102, &[obj]);
    let r = exec(&mut w, "xlink.follow");
    assert!(r.ok, "{}", r.message);
    let g = w.take_goto().unwrap();
    assert_eq!(g.url.as_deref(), Some("https://example.com/motor.pdf"));
    assert_eq!(w.nav_depth(), (0, 0), "ein Link ist kein Sprung im Schema");
}

#[test]
fn several_targets_are_offered_for_a_choice_and_the_choice_jumps() {
    let proj = work_copy("choice");
    let mut w = Workspace::open(proj.path());
    // ein Objekt mit mehr als einem Ziel suchen (Spule mit mehreren Kontakten)
    let (page, obj) = with_several_targets(&w);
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
    let proj = work_copy("nav");
    let mut w = Workspace::open(proj.path());
    let obj = find_place_text(&w, 101, "/102.1");
    select(&mut w, 101, &[obj]);
    assert!(exec(&mut w, "xlink.follow").ok);
    assert_eq!(w.view.sel_page(), 102);
    assert_eq!(w.nav_depth(), (1, 0));
    // das Ausgangsblatt verschwindet: Zurück sagt es, der Verlauf bleibt heil und „vor“ bekommt keine Leiche
    w.page_remove(101).unwrap();
    let r = exec(&mut w, "nav.back");
    assert!(!r.ok && r.message.contains("nicht mehr"), "{}", r.message);
    assert_eq!(w.nav_depth(), (0, 0), "der tote Eintrag ist weg, nichts wurde nach vorn gelegt");
    assert!(exec(&mut w, "edit.undo").ok, "Blatt 101 ist wieder da");

    // Nummern nach Löschen: die Auswahl im Verlauf zeigt nur auf Objekte der gleichen Art
    let proj = work_copy("nav2");
    let mut w = Workspace::open(proj.path());
    let obj = find_place_text(&w, 101, "/102.1");
    select(&mut w, 101, &[obj]);
    assert!(exec(&mut w, "xlink.follow").ok);
    // alle Objekte vor dem gemerkten löschen: die Auswahl im Verlauf bleibt bei ihrem Objekt
    let m = w.doc.model(101).unwrap();
    let locked = w.doc.locked_set(101);
    let n_before = m.order.len();
    let victims: Vec<ElementId> = m.order.iter().copied().take_while(|id| *id != obj).filter(|id| !locked.contains(id) && !m.form.contains(id)).take(3).collect();
    assert!(!victims.is_empty());
    super::apply_edit(&mut w, 101, |sheet| Edit::Delete { sheet, ids: victims });
    assert!(w.doc.model(101).unwrap().order.len() < n_before);
    assert!(exec(&mut w, "nav.back").ok);
    assert_eq!(w.view.sel_page(), 101);
    assert_eq!(w.sel_ids(), vec![obj], "die Auswahl im Verlauf zeigt auf das gemerkte Objekt");
}

#[test]
fn an_abandoned_choice_between_targets_does_not_poison_a_later_goto_from_the_command_line() {
    let proj = work_copy("xfrom");
    let mut w = Workspace::open(proj.path());
    let (page, obj) = with_several_targets(&w);
    select(&mut w, page, &[obj]);
    assert!(exec(&mut w, "xlink.follow").ok);
    let g = w.take_goto().unwrap();
    assert!(g.choices.len() >= 2);
    // die Wahl wird abgebrochen, der Nutzer geht auf ein anderes Blatt und springt per Befehlszeile
    let other = w.doc.page_nums().into_iter().find(|n| *n != page).unwrap();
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
