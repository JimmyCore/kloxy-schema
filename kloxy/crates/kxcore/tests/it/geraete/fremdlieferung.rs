//! Devices supplied by others: the switch on the selected device, its undo, the project file and the parts list.

use kxcore::{exec, exec_arg, Workspace};

fn parts_tags(w: &Workspace) -> Vec<String> {
    let s = w.doc.session.as_ref().unwrap();
    let t = kxdocs::lists::table(s, w.doc.kp.as_ref(), "stueck", "Stückliste").unwrap();
    t.rows.iter().map(|r| r[3].clone()).collect()
}

#[test]
fn a_device_supplied_by_others_leaves_the_parts_list_and_undo_brings_it_back() {
    let _p = kxtest::Projekt::mehrzweckhalle("foreign");
    let mut w = Workspace::open(_p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    // a device with an article, as the parts list shows it
    let (page, sym, tag) = {
        let s = w.doc.session.as_ref().unwrap();
        let devs = s.devices();
        let x = devs.placements().iter().find(|x| x.role == kxmodel::Role::Main && !x.article.is_empty() && x.device.is_some()).expect("a device with an article");
        (x.page, x.id, devs.device(x.device.unwrap()).unwrap().tag.clone())
    };
    w.doc.session.as_mut().unwrap().ensure_loaded(page).unwrap();
    let symbol = w.doc.session.as_ref().unwrap().model(page).unwrap().devices.iter().find(|d| d.placement == Some(sym)).unwrap().symbol;
    w.select_ids(page, [symbol]);
    assert!(parts_tags(&w).iter().any(|t| t.contains(&tag)), "{tag} in the parts list");

    let r = exec(&mut w, "dev.foreign");
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Fremdlieferung"), "{}", r.message);
    assert!(!parts_tags(&w).iter().any(|t| t.contains(&tag)), "{tag} supplied by others is not ordered");
    // stored in the project file next to the schematic
    let file = std::fs::read_to_string(kxsdk::project::sidecar::sidecar_path(_p.path())).unwrap();
    assert!(file.contains("\"foreign\""), "{file}");

    assert!(exec(&mut w, "edit.undo").ok);
    assert!(w.doc.kp.as_ref().unwrap().foreign.is_empty());
    assert!(parts_tags(&w).iter().any(|t| t.contains(&tag)));

    w.select_ids(page, [symbol]);
    assert!(exec_arg(&mut w, "dev.foreign", Some("an")).ok);
    assert!(exec_arg(&mut w, "dev.foreign", Some("an")).message.contains("schon"));
    assert!(exec_arg(&mut w, "dev.foreign", Some("aus")).ok);
    assert!(w.doc.kp.as_ref().unwrap().foreign.is_empty());
    assert!(!exec_arg(&mut w, "dev.foreign", Some("vielleicht")).ok);
}
