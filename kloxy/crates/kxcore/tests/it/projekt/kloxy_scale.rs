//! Drawing a device at another size on a kloxy schematic: the command, its steps, the context menu and the AI route.

use kxcore::{exec, exec_arg, Workspace};
use kxmodel::scale::STEPS;

fn kloxy(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    (super::kxs_of(p.path()), p)
}

/// Devices on `page` that offer 150 %, in sheet order.
fn candidates(w: &Workspace, page: i64) -> Vec<kxmodel::ElementId> {
    let m = w.doc.model(page).unwrap();
    m.devices
        .iter()
        .filter(|d| {
            let ends: Vec<[f64; 2]> = d.pins.iter().map(|p| [p.at[0] - d.at[0], p.at[1] - d.at[1]]).collect();
            d.scale == 100 && kxmodel::scale::steps_placed(&ends, 100, kxmodel::scale::GRID).contains(&150)
        })
        .map(|d| d.symbol)
        .collect()
}

/// The first device on `page` that takes 150 %, drawn at 150 % and selected (one with a contact mirror refuses).
fn scaled_device(w: &mut Workspace, page: i64) -> kxmodel::ElementId {
    for id in candidates(w, page) {
        w.select_ids(page, [id]);
        if exec_arg(w, "arr.scale", Some("150")).ok {
            return id;
        }
    }
    panic!("a device that takes 150 %");
}

fn scale_of(w: &Workspace, page: i64, id: kxmodel::ElementId) -> u32 {
    w.doc.model(page).unwrap().device_of(id).expect("the device").scale
}

#[test]
fn a_device_is_drawn_at_a_chosen_size_and_back_with_one_undo_step_each() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = kloxy("kxs-scale");
    let id = scaled_device(&mut w, 102);
    assert_eq!(scale_of(&w, 102, id), 150);
    assert!(!w.sel_ids().is_empty(), "the device stays selected");
    let r = exec_arg(&mut w, "arr.scale", Some("150"));
    assert!(!r.ok && r.message.contains("schon"), "{}", r.message);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(scale_of(&w, 102, id), 100, "one step takes it back");
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(scale_of(&w, 102, id), 150);
}

#[test]
fn without_a_size_the_next_step_the_symbol_offers_is_taken_and_a_wrong_size_is_refused() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = kloxy("kxs-scale-next");
    let id = scaled_device(&mut w, 102);
    assert!(exec(&mut w, "arr.scale").ok);
    assert_eq!(scale_of(&w, 102, id), 200);
    assert!(exec(&mut w, "arr.scale").ok);
    assert_eq!(scale_of(&w, 102, id), STEPS[0], "after the last step it starts again");
    let before = scale_of(&w, 102, id);
    let r = exec_arg(&mut w, "arr.scale", Some("175"));
    assert!(!r.ok && r.message.contains("keine Grösse"), "{}", r.message);
    assert_eq!(scale_of(&w, 102, id), before);
    w.view.clear_selection();
    assert!(!exec(&mut w, "arr.scale").ok, "nothing to scale without a selection");
}

#[test]
fn the_standard_size_is_the_one_of_the_company_standard_and_the_menu_offers_the_steps() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = kloxy("kxs-scale-menu");
    // no entry for the role: the standard is the library size. A device whose pins touch another device's cannot go
    // back (the rule keeps the nets apart), so the first that does is taken.
    let mut found = None;
    'search: for page in w.doc.page_nums() {
        for c in candidates(&w, page) {
            w.select_ids(page, [c]);
            if !exec_arg(&mut w, "arr.scale", Some("150")).ok {
                continue;
            }
            assert_eq!(scale_of(&w, page, c), 150);
            if exec(&mut w, "arr.scale.default").ok {
                found = Some((page, c));
                break 'search;
            }
            assert!(exec(&mut w, "edit.undo").ok);
        }
    }
    let (page, id) = found.expect("a device that goes there and back");
    assert_eq!(scale_of(&w, page, id), 100);

    let at = w.doc.model(page).unwrap().device_of(id).unwrap().at;
    let menu = w.context_items(page, at, 2.0);
    let sub = menu.items.iter().find(|i| i.kind == "sub" && i.items.iter().any(|j| j.cmd == "arr.scale")).expect("the size submenu");
    assert!(sub.items.iter().any(|j| j.label == "150 %") && sub.items.iter().any(|j| j.cmd == "arr.scale.default"), "{:?}", sub.items);
}

fn ev(kind: &str, page: i64, at: [f64; 2]) -> kxcore::InputEv {
    kxcore::InputEv { kind: kind.into(), page, x: at[0], y: at[1], tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// Places the symbol of the role `key` on `page` at `at`; gives the device.
fn place_role(w: &mut Workspace, page: i64, key: &str, at: [f64; 2]) -> kxmodel::ElementId {
    let id = w.doc.book.role(key).expect("a symbol for the role").id.clone();
    assert!(exec_arg(w, "tool.place", Some(&id)).ok);
    w.input(ev("move", page, at));
    let out = w.input(ev("down", page, at));
    assert!(out.committed.is_some(), "{}", out.message);
    let placed = w.sel_ids()[0];
    assert!(exec(w, "tool.select").ok);
    w.doc.model(page).unwrap().device_of(placed).expect("a device").symbol
}

#[test]
fn a_symbol_is_placed_at_the_size_the_company_standard_gives_its_role() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, p) = kloxy("kxs-scale-place");
    let _here = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut std = w.doc.std_get().standard;
    let wanted = ["ls.1l", "leuchte", "taster", "motorschutz", "trennschalter"];
    for role in wanted {
        std.symbol_scales.insert(role.into(), 150);
    }
    for (role, percent) in [("gibt.es.nicht", 150), ("relais", 100), ("heizung", 175)] {
        std.symbol_scales.insert(role.into(), percent);
    }
    let saved = w.doc.std_save(std, "Grössen").unwrap();
    let mut kept: Vec<&str> = saved.standard.symbol_scales.keys().map(String::as_str).collect();
    kept.sort_unstable();
    let mut expected = wanted.to_vec();
    expected.sort_unstable();
    assert_eq!(kept, expected, "unknown roles, library size and no step are dropped");

    // a symbol that offers the size is drawn at it right after placing, in the step of placing; one that does not stays
    let paper = w.doc.header(102).unwrap().paper;
    let at = [paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.5];
    let sizes: Vec<u32> = wanted
        .iter()
        .enumerate()
        .map(|(i, role)| {
            let d = place_role(&mut w, 102, role, [at[0] + 80.0 * i as f64, at[1]]);
            scale_of(&w, 102, d)
        })
        .collect();
    assert!(sizes.contains(&150), "a symbol of the roles takes 150 %: {sizes:?}");
    let relay = place_role(&mut w, 102, "relais", [at[0], at[1] + 120.0]);
    assert_eq!(scale_of(&w, 102, relay), 100, "a role without an entry is drawn as the library has it");
    // placing and drawing at the standard size is one undo step
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(w.doc.model(102).unwrap().device_of(relay).is_none(), "undo takes the device out in one step");
}
