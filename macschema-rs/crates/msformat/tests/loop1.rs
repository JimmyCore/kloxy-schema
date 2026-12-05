//! Loop 1: clipboard, arrange, shapes, transforms, search & replace.

mod common;
use common::*;
use msformat::project::Project;
use msformat::session::{default_line_style, Session, Transform};

#[test]
fn clipboard_and_arrange() {
    let Some((base, dir)) = setup("loop1") else { return };
    let findings0 = Project::open(&dir).unwrap().check().len();
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(11).unwrap();
    s.ensure_loaded(12).unwrap();
    let n_before = s.project().unwrap().symbols().count();

    // copy the motor group (M1) from page 11 to page 12
    let doc = s.doc(11).unwrap();
    let (gs, ge) = doc.groups().into_iter().find(|(a, b)| doc.objects[*a..=*b].iter().any(|o| o.text().as_deref() == Some("-M1"))).unwrap();
    let clip = s.copy(11, &[eid(&s, 11, gs)]).unwrap();
    assert_eq!(clip.objs.len(), ge - gs + 1);
    let r = s.paste(12, &clip, 0.0, -100.0).unwrap();
    assert_eq!(r.len(), ge - gs + 1);
    // duplicate a terminal strip part on page 11 (sub terminal with master)
    let doc = s.doc(11).unwrap();
    let term = doc.groups().into_iter().find(|(a, _)| doc.objects[a + 1].raw_get("kind").map(|k| k.trim() == "mKle_X").unwrap_or(false)).unwrap();
    let clip2 = s.copy(11, &[eid(&s, 11, term.0)]).unwrap();
    s.paste(11, &clip2, 400.0, 0.0).unwrap();

    // shapes, protect, reorder, transform
    let st = default_line_style();
    let rect = s.add_shape(12, "Rect", &[[100.0, 100.0], [160.0, 140.0]], &st).unwrap();
    s.add_shape(12, "Oval", &[[200.0, 100.0], [240.0, 140.0]], &st).unwrap();
    s.add_shape(12, "RRect", &[[300.0, 100.0], [360.0, 140.0]], &st).unwrap();
    s.add_shape(12, "Arc", &[[400.0, 140.0], [440.0, 100.0]], &st).unwrap();
    let poly = s.add_shape(12, "Poly", &[[500.0, 100.0], [540.0, 100.0], [520.0, 140.0], [500.0, 100.0]], &st).unwrap();
    s.add_shape(12, "Line_arr", &[[600.0, 100.0], [660.0, 100.0]], &st).unwrap();
    let txt = s.add_text(12, [700.0, 100.0], "Hallo", 12.0).unwrap();
    s.set_protected(12, &[eid(&s, 12, rect)], true);
    assert_eq!(s.doc(12).unwrap().objects[rect].raw_kind(), "Rect_lck");
    s.set_protected(12, &[eid(&s, 12, rect)], false);
    assert_eq!(s.transform_graphics(12, &[eid(&s, 12, poly), eid(&s, 12, txt)], Transform::Rot90), 0);
    s.transform_graphics(12, &[eid(&s, 12, poly)], Transform::FlipH);
    let skipped = s.transform_graphics(12, &[eid(&s, 12, gs)], Transform::Rot90);
    assert!(skipped > 0, "devices are not rotated");
    let rect_id = eid(&s, 12, rect);
    s.reorder(12, &[rect_id], false);
    assert!(s.doc(12).unwrap().slot_of(rect_id.as_u32()).is_some(), "die Kennung bleibt beim Umordnen");
    s.align_to_grid(12, &[eid(&s, 12, poly)], 10.0);

    // search & replace
    let hits = s.find_text("Hallo");
    assert_eq!(hits.len(), 1);
    assert_eq!(s.replace_all("Hallo", "Servus", false).unwrap(), 1);

    s.save().unwrap();
    let p = verify(&dir, findings0);
    assert_eq!(p.symbols().count(), n_before + clip.syms.len() + clip2.syms.len());

    // paste into a brand new project (different Ken table)
    let form = vendor().join("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    let new_dir = base.join("Neu.ewf");
    let mut s2 = Session::new_project(&dir, &new_dir, &form, 1, "Test").unwrap();
    s2.paste(1, &clip, 0.0, 0.0).unwrap();
    s2.save().unwrap();
    let p2 = verify(&new_dir, 0);
    assert_eq!(p2.symbols().count(), clip.syms.len());
    assert!(p2.kens().any(|k| k.get_str("txt").as_deref() == Some("M1")));
    eprintln!("output in {}", base.display());
}

/// Kennung des Objekts an Platz `i` (die Tests zählen Plätze).
fn eid(s: &msformat::session::Session, page: i64, i: usize) -> kxmodel::ElementId {
    kxmodel::ElementId::from_u32(s.doc(page).unwrap().ids()[i])
}
