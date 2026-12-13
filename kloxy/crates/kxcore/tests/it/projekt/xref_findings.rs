//! The cross reference findings of `check.texts`, on a kloxy project and on its EWF original.

use kxcore::{exec, Workspace};
use kxmodel::edit::Edit;

fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut ewf = Workspace::open(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open(&p.path().with_extension("kxs"));
    (ewf, k, p)
}

/// What the check lists: rule, severity, sheet and text.
fn listed(w: &mut Workspace) -> Vec<(String, &'static str, i64, String)> {
    w.doc.chan_check().expect("checked").items.into_iter().map(|f| (f.rule, f.severity, f.page, f.text)).collect()
}

/// A principle symbol without a link and without a label record (a kloxy project keeps no label records yet), and the
/// tag of a device on an electrical sheet.
fn pick(ewf: &Workspace) -> (i64, kxmodel::PlacementId, String) {
    let devs = ewf.doc.devices();
    let page = ewf.doc.principle_pages()[0];
    let m = ewf.doc.model(page).unwrap();
    let labels = ewf.doc.kp.as_ref().map(|k| k.plant.princ_labels.clone()).unwrap_or_default();
    // alone: no other symbol within reach of the text, whose label records only the original keeps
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
    let r = kxcore::exec_arg(&mut k, "check.texts", None);
    assert!(r.ok && r.message.contains("Befunde"), "{}", r.message);
    // linking needs the text groups of a principle diagram, which a kloxy project does not keep yet: no repair is offered
    assert!(k.doc.chan_check().unwrap().items.iter().filter(|f| f.rule == "Verknüpfung vorgeschlagen").all(|f| f.fix.is_none()));
}
