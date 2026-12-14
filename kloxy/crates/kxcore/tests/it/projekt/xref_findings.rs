//! The cross reference findings of `check.texts` and their repairs, on a kloxy project and on its EWF original.

use kxcore::{exec, exec_arg, Workspace};
use kxmodel::edit::Edit;

fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    (ewf, k, p)
}

/// What the check lists: rule, severity, sheet and text.
fn listed(w: &mut Workspace) -> Vec<(String, &'static str, i64, String)> {
    w.doc.chan_check().expect("checked").items.into_iter().map(|f| (f.rule, f.severity, f.page, f.text)).collect()
}

/// A principle symbol without a link and without a label record, and the tag of a device on an electrical sheet.
fn pick(ewf: &Workspace) -> (i64, kxmodel::PlacementId, String) {
    let devs = ewf.doc.devices();
    let page = ewf.doc.principle_pages()[0];
    let m = ewf.doc.model(page).unwrap();
    let labels = ewf.doc.plant_model().map(|p| p.princ_labels.clone()).unwrap_or_default();
    // alone: no other symbol within reach of the text
    let alone = |d: &kxmodel::Placement| m.devices.iter().filter(|o| o.placement != d.placement).all(|o| (o.at[0] - d.at[0]).hypot(o.at[1] - d.at[1]) > 115.0);
    let free = m
        .devices
        .iter()
        .filter(|d| alone(d))
        .filter_map(|d| d.placement)
        .find(|p| devs.placement(*p).is_some_and(|i| i.master.is_none()) && !labels.iter().any(|l| l.page == page && l.sym == *p))
        .expect("a principle symbol without a link");
    let tag = devs.devices().iter().find(|d| devs.placements_of(d.id).any(|p| !ewf.doc.is_principle_sheet(p.page))).map(|d| d.tag.clone()).expect("a device on an electrical sheet");
    (page, free, tag)
}

/// Writes the tag of a device as a text at the lower left corner of a principle symbol.
fn name_a_device_next_to_a_symbol(w: &mut Workspace, page: i64, sym: kxmodel::PlacementId, tag: &str) {
    let m = w.doc.model(page).unwrap();
    let d = m.devices.iter().find(|d| d.placement == Some(sym)).expect("the symbol");
    let at = m.extent(d.symbol).map(|r| [r[0], r[1]]).unwrap_or(d.at);
    w.doc
        .edit(page, |s| {
            let sheet = s.open_sheet(page).expect("sheet");
            s.apply(&Edit::AddText { sheet, at, text: format!("-{tag}"), size: 9.0 }).map(|_| ())
        })
        .expect("a text");
}

#[test]
fn a_principle_symbol_next_to_a_device_tag_is_suggested_for_linking_as_on_the_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-xref");
    let none = listed(&mut ewf);
    assert_eq!(listed(&mut k), none, "nothing to suggest before");
    let (page, sym, tag) = pick(&ewf);
    name_a_device_next_to_a_symbol(&mut ewf, page, sym, &tag);
    name_a_device_next_to_a_symbol(&mut k, page, sym, &tag);
    let (a, b) = (listed(&mut ewf), listed(&mut k));
    assert!(a.iter().any(|f| f.0 == "Verknüpfung vorgeschlagen" && f.2 == page && f.3.contains(&tag)), "on EWF: {a:?}");
    assert_eq!(b, a, "the same findings");
    let r = exec_arg(&mut k, "check.texts", None);
    assert!(r.ok && r.message.contains("Befunde"), "{}", r.message);
    // the repair links the symbol with the device on either store
    let device = |w: &Workspace| w.doc.devices().devices().iter().find(|d| d.tag.eq_ignore_ascii_case(&tag)).map(|d| d.id).expect("the device");
    for w in [&mut ewf, &mut k] {
        let found = w.doc.chan_check().unwrap();
        let f = found.items.iter().find(|f| f.rule == "Verknüpfung vorgeschlagen").expect("the suggestion");
        assert_eq!(f.fix.as_deref(), Some("Verknüpfen"), "the link is offered");
        let r = w.chan_fix(found.gen, Some(f.idx));
        assert!(r.ok, "{}", r.message);
        let master = w.doc.devices().placement(sym).and_then(|p| p.master).expect("the symbol is linked");
        assert_eq!(w.doc.devices().placement(master).map(|p| p.device), Some(Some(device(w))));
        assert!(w.doc.plant_model().unwrap().princ_labels.iter().any(|l| l.sym == sym && l.native));
    }
    assert_eq!(listed(&mut k).len(), listed(&mut ewf).len(), "the same findings after the link");
    assert!(!listed(&mut k).iter().any(|f| f.0 == "Verknüpfung vorgeschlagen"));
    // one undo step
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    assert!(k.doc.devices().placement(sym).is_some_and(|p| p.master.is_none()) && ewf.doc.devices().placement(sym).is_some_and(|p| p.master.is_none()));
    assert!(listed(&mut k).iter().any(|f| f.0 == "Verknüpfung vorgeschlagen"));
}

/// The first reference text at an electrical device the sample has: sheet, element and text.
fn reference(w: &Workspace) -> (i64, kxmodel::ElementId, String) {
    let rec = w.doc.plant_model().unwrap().elec_refs.first().expect("a reference record").clone();
    let m = w.doc.model(rec.page).unwrap();
    let t = m.texts.iter().find(|t| rec.lines.iter().any(|l| l.text == t.text)).expect("its text");
    (rec.page, t.id, t.text.clone())
}

#[test]
fn a_reference_text_typed_over_is_found_and_reset_alike_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-xref-typed");
    let none = listed(&mut ewf);
    assert_eq!(listed(&mut k), none);
    let (page, id, text) = reference(&ewf);
    assert_eq!(reference(&k), (page, id, text.clone()));
    for w in [&mut ewf, &mut k] {
        w.doc.edit(page, |s| kxsdk::ops::set_text(s, page, id, "/99.9")).expect("typed over");
    }
    let (a, b) = (listed(&mut ewf), listed(&mut k));
    assert!(a.iter().any(|f| f.0 == "Verweis geändert" && f.2 == page && f.3.contains("/99.9") && f.3.contains(&text)), "on EWF: {a:?}");
    assert_eq!(b, a, "the same findings");
    for w in [&mut ewf, &mut k] {
        let found = w.doc.chan_check().unwrap();
        let f = found.items.iter().find(|f| f.rule == "Verweis geändert").expect("the finding");
        assert_eq!(f.fix.as_deref(), Some("Verweis zurücksetzen"));
        let r = w.chan_fix(found.gen, Some(f.idx));
        assert!(r.ok && r.changed == vec![page], "{}", r.message);
        assert_eq!(reference(w).2, text, "the text is as it was");
    }
    assert_eq!(listed(&mut k), none);
    assert!(exec(&mut k, "edit.undo").ok);
    assert!(k.doc.model(page).unwrap().texts.iter().any(|t| t.id == id && t.text == "/99.9"));
}

#[test]
fn a_reference_text_without_its_symbol_and_a_gone_device_are_found_alike_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-xref-orphan");
    let rec = ewf.doc.plant_model().unwrap().elec_refs.first().expect("a reference record").clone();
    // the principle symbol that points at the device of the reference
    let devs = ewf.doc.devices();
    let (ppage, psym) = devs.placements().iter().find(|p| p.master == Some(rec.sym) && ewf.doc.is_principle_sheet(p.page)).map(|p| (p.page, p.id)).expect("a linked principle symbol");
    let element = ewf.doc.model(ppage).unwrap().devices.iter().find(|d| d.placement == Some(psym)).expect("its symbol").symbol;
    for w in [&mut ewf, &mut k] {
        w.doc.edit(ppage, |s| kxsdk::ops::delete(s, ppage, &[element]).map(|_| ())).expect("the principle symbol deleted");
    }
    let (a, b) = (listed(&mut ewf), listed(&mut k));
    assert!(a.iter().any(|f| f.0 == "Verweis ohne Gegenstück" && f.2 == rec.page), "on EWF: {a:?}");
    assert_eq!(b, a, "the same findings");
    for w in [&mut ewf, &mut k] {
        let found = w.doc.chan_check().unwrap();
        let f = found.items.iter().find(|f| f.rule == "Verweis ohne Gegenstück").expect("the finding");
        assert_eq!(f.fix.as_deref(), Some("Verweistext löschen"));
        assert!(w.chan_fix(found.gen, Some(f.idx)).ok);
    }
    assert!(!listed(&mut k).iter().any(|f| f.0 == "Verweis ohne Gegenstück") && !listed(&mut ewf).iter().any(|f| f.0 == "Verweis ohne Gegenstück"));
}

#[test]
fn a_linked_device_that_is_gone_is_found_alike_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-xref-gone");
    let none = listed(&mut ewf);
    assert_eq!(listed(&mut k), none);
    let label = ewf.doc.plant_model().unwrap().princ_labels.iter().find(|l| l.native).expect("a native link").clone();
    let master = ewf.doc.devices().placement(label.sym).and_then(|p| p.master).expect("linked");
    for w in [&mut ewf, &mut k] {
        let page = w.doc.devices().placement(master).expect("the master").page;
        let first = w.doc.model(page).unwrap().devices.iter().find(|d| d.placement == Some(master)).expect("its symbol").id;
        w.doc.edit(page, |s| kxsdk::ops::delete(s, page, &[first]).map(|_| ())).expect("deleted");
    }
    let (a, b) = (listed(&mut ewf), listed(&mut k));
    assert!(a.iter().any(|f| f.0 == "Verknüpftes Gerät fehlt" && f.1 == "fehler" && f.2 == label.page), "on EWF: {a:?}");
    assert_eq!(b, a, "the same findings");
    let found = k.doc.chan_check().unwrap();
    assert!(found.items.iter().filter(|f| f.rule == "Verknüpftes Gerät fehlt").all(|f| f.fix.is_none()), "nothing to correct by itself");
}
