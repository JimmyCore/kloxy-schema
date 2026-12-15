//! Devices supplied by others: the switch on the selected device, its undo, the project file and the parts list.

use kxcore::{exec, exec_arg, Workspace};

fn parts_tags(w: &mut Workspace) -> Vec<String> {
    let t = w.doc.list_data("stueck").unwrap();
    let col = t.headers.iter().position(|h| h == "Kennzeichen").expect("the tag column");
    t.rows.iter().map(|r| r[col].clone()).collect()
}

#[test]
fn a_device_supplied_by_others_leaves_the_parts_list_and_undo_brings_it_back() {
    let _p = kxtest::Projekt::mehrzweckhalle("foreign");
    let mut w = Workspace::open(_p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    // a device with an article, as the parts list shows it
    let (page, sym, dev, tag) = {
        let devs = w.doc.devices();
        let x = devs.placements().iter().find(|x| x.role == kxmodel::Role::Main && !x.article.is_empty() && x.device.is_some()).expect("a device with an article");
        (x.page, x.id, x.device.unwrap(), devs.device(x.device.unwrap()).unwrap().tag.clone())
    };
    let symbol = w.doc.model(page).unwrap().devices.iter().find(|d| d.placement == Some(sym)).unwrap().symbol;
    w.select_ids(page, [symbol]);
    assert!(parts_tags(&mut w).iter().any(|t| t.contains(&tag)), "{tag} in the parts list");

    let r = exec(&mut w, "dev.foreign");
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Fremdlieferung"), "{}", r.message);
    assert!(!parts_tags(&mut w).iter().any(|t| t.contains(&tag)), "{tag} supplied by others is not ordered");
    // kept in the project, with saving
    assert!(w.doc.device_attrs(dev).foreign);
    w.save().unwrap();
    let mut again = Workspace::open(_p.path());
    assert!(again.doc.device_attrs(dev).foreign, "the supply by others survives saving");
    assert!(!parts_tags(&mut again).iter().any(|t| t.contains(&tag)));

    assert!(exec(&mut w, "edit.undo").ok);
    assert!(!w.doc.device_attrs(dev).foreign);
    assert!(parts_tags(&mut w).iter().any(|t| t.contains(&tag)));

    w.select_ids(page, [symbol]);
    assert!(exec_arg(&mut w, "dev.foreign", Some("an")).ok);
    assert!(exec_arg(&mut w, "dev.foreign", Some("an")).message.contains("schon"));
    assert!(exec_arg(&mut w, "dev.foreign", Some("aus")).ok);
    assert!(!w.doc.device_attrs(dev).foreign);
    assert!(!exec_arg(&mut w, "dev.foreign", Some("vielleicht")).ok);
}
