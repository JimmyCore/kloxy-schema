//! The company standard maps old symbols to new ones: the check finds the devices in the old style, the fix swaps them in
//! one undo step with tag, article and wires kept; devices it cannot swap are named.

use kxcore::settings::SettingsHere;
use kxcore::{exec, Workspace};
use kxmodel::ElementId;
use kxsdk::api::standard::drawing::{Standard, StdRule};
use kxsdk::api::symbols::style::{pin_difference, StyleMap};

/// A main device of the sample with a library symbol of the same kind that has its pins exactly where the device has
/// them: the device, its page, the id of its symbol and the id of the new one.
fn swappable(w: &mut Workspace) -> (ElementId, i64, String, String) {
    for page in w.doc.page_nums() {
        let m = w.doc.model(page).unwrap();
        let reg = w.doc.devices();
        for d in m.devices.iter().filter(|d| d.role == kxmodel::Role::Main && !d.tag().is_empty() && d.pins.len() > 1 && d.master.is_none()).take(20) {
            let Some(old) = d.placement.and_then(|p| reg.placement(p)).map(|i| i.symbol.trim().to_uppercase()).filter(|s| !s.is_empty()) else { continue };
            w.select_ids(page, [d.id]);
            let placed: Vec<(String, [f64; 2])> = d.pins.iter().map(|p| (p.name.clone(), [p.at[0] - d.at[0], p.at[1] - d.at[1]])).collect();
            for c in kxcore::insert::swap_candidates(w, "", false, 400).into_iter().filter(|c| c.id.trim().to_uppercase() != old) {
                let Some(file) = w.doc.book.find(&c.id).and_then(|i| w.doc.book.symbol(&i.path)) else { continue };
                if pin_difference(&placed, &file.pin_list()).is_none() {
                    w.view.clear_selection();
                    return (d.id, page, old, c.id.trim().to_uppercase());
                }
            }
        }
    }
    panic!("a device and a symbol of its group with the same pins in the libraries");
}

/// The standard with only the symbol rule, mapping `from` to `to`.
fn standard(w: &mut Workspace, from: &str, to: &str) {
    let mut s: Standard = w.doc.std_get().standard;
    s.check_texts = false;
    s.check_grid = false;
    s.check_terminals = false;
    s.check_bands = false;
    s.check_tags = false;
    s.check_wires = false;
    s.check_symbols = true;
    s.symbol_map = vec![StyleMap { from: from.into(), to: to.into() }];
    w.doc.std_save(s, "Symbolstil").expect("the standard is saved");
}

#[test]
fn devices_in_the_old_symbol_style_are_found_and_swapped_in_one_undo_step_with_tag_and_wires_kept() {
    let _settings = SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("symbol-style");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = Workspace::open(p.path());
    let (device, page, old, new) = swappable(&mut w);
    standard(&mut w, &old, &new);

    // the check names the devices in the old style and offers the fix
    let run = w.doc.std_run().expect("the check runs");
    let style: Vec<_> = run.findings.iter().filter(|f| f.text.contains("im alten Stil")).collect();
    assert_eq!(style.len(), 1, "{:?}", run.findings.iter().map(|f| &f.text).collect::<Vec<_>>());
    assert!(run.fixable >= 1 && run.by_rule.iter().any(|(r, n)| r == StdRule::Symbol.name() && *n >= 1), "{:?}", run.by_rule);

    // the fix swaps every device of the old symbol; tag, article and connections stay
    let before = w.doc.model(page).unwrap();
    let old_dev = before.devices.iter().find(|d| d.id == device).unwrap().clone();
    let count_old = |w: &Workspace| w.doc.devices().placements().iter().filter(|i| i.symbol.trim().eq_ignore_ascii_case(&old)).count();
    let n_old = count_old(&w);
    assert!(n_old >= 1);
    let r = w.std_fix(w.doc.gen, None);
    assert!(r.ok && r.message.contains("Standard angewendet"), "{}", r.message);
    assert_eq!(count_old(&w), 0, "no device is in the old style any more");
    let after = w.doc.model(page).unwrap();
    let swapped = after.devices.iter().find(|d| d.tag() == old_dev.tag()).expect("the device is there under its tag");
    assert_eq!(swapped.article, old_dev.article, "the article stays");
    assert_eq!(swapped.at, old_dev.at, "the place stays");
    assert_eq!(swapped.pins.iter().map(|p| (p.name.clone(), p.at)).collect::<Vec<_>>(), old_dev.pins.iter().map(|p| (p.name.clone(), p.at)).collect::<Vec<_>>(), "the pins stay where the wires are");
    let nets = |m: &kxmodel::Sheet| {
        let mut v: Vec<Vec<String>> = m
            .nets
            .iter()
            .map(|n| n.pins.iter().filter_map(|p| m.devices.iter().find_map(|d| d.pins.iter().find(|x| x.id == *p).map(|x| format!("{}:{}", d.tag(), x.name.trim())))).collect::<Vec<_>>())
            .filter(|v| v.len() > 1)
            .collect();
        v.iter_mut().for_each(|n| n.sort());
        v.sort();
        v
    };
    assert_eq!(nets(&after), nets(&before), "the connections are the same");
    assert!(w.doc.std_run().unwrap().findings.iter().all(|f| !f.text.contains("im alten Stil")), "nothing left in the old style");

    // one undo step brings every device back; redo swaps them again
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count_old(&w), n_old);
    assert_eq!(nets(&w.doc.model(page).unwrap()), nets(&before));
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(count_old(&w), 0);
}

#[test]
fn a_symbol_the_libraries_do_not_have_is_named_and_nothing_is_swapped() {
    let _settings = SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("symbol-style-missing");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = Workspace::open(p.path());
    let (_, _, old, _) = swappable(&mut w);
    standard(&mut w, &old, "GIBTESNICHT");
    let run = w.doc.std_run().expect("the check runs");
    let named: Vec<_> = run.findings.iter().filter(|f| f.text.contains("nicht tauschbar")).collect();
    assert!(!named.is_empty() && named.iter().all(|f| f.text.contains("in keiner Bibliothek")), "{:?}", run.findings.iter().map(|f| &f.text).collect::<Vec<_>>());
    assert!(run.findings.iter().all(|f| !f.text.contains("im alten Stil")), "nothing can be swapped");
    let r = w.std_fix(w.doc.gen, None);
    assert!(r.ok && r.message.contains("nichts zu korrigieren"), "{}", r.message);
    assert!(!w.info().dirty);
}

#[test]
fn the_ai_tools_find_the_old_style_and_swap_it_in_the_proposal_which_keeps_tag_article_and_nets_when_accepted() {
    let _settings = SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("symbol-style-ai");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = Workspace::open(p.path());
    let (device, page, old, new) = swappable(&mut w);
    standard(&mut w, &old, &new);
    let z = crate::alltag::hilfe::task_on(&mut w, page);
    let before = w.doc.model(page).unwrap();
    let old_dev = before.devices.iter().find(|d| d.id == device).unwrap().clone();
    let n_page = |w: &Workspace| {
        let reg = w.doc.devices();
        w.doc.model(page).unwrap().devices.iter().filter(|d| d.placement.and_then(|p| reg.placement(p)).is_some_and(|i| i.symbol.trim().eq_ignore_ascii_case(&old))).count()
    };
    let on_page = n_page(&w);
    assert!(on_page >= 1);

    // the check reports the same finding as the menu, with a fix
    let (v, line) = w.ai_tool(z, "check_standard", &serde_json::json!({ "page": page })).expect("check_standard");
    let found: Vec<_> = v["findings"].as_array().unwrap().iter().filter(|f| f["text"].as_str().is_some_and(|t| t.contains("im alten Stil"))).collect();
    assert_eq!(found.len(), 1, "{v} / {line}");
    assert_eq!(found[0]["fixable"], true);
    assert!(!w.proposal_open(), "a check opens no proposal");

    // the fix swaps in the proposal; the sheet shows the new symbols and tag, article, place and connections stay
    let (v, line) = w.ai_tool(z, "fix_standard", &serde_json::json!({ "rule": StdRule::Symbol.name() })).expect("fix_standard");
    assert_eq!(v["applied"].as_u64(), Some(on_page as u64), "{v} / {line}");
    assert!(w.proposal_open());
    assert_eq!(n_page(&w), 0, "no device of the page is in the old style");
    let after = w.doc.model(page).unwrap();
    let swapped = after.devices.iter().find(|d| d.tag() == old_dev.tag()).expect("the device is there under its tag");
    assert_eq!((swapped.article.clone(), swapped.at), (old_dev.article.clone(), old_dev.at));
    let nets = |m: &kxmodel::Sheet| {
        let mut v: Vec<Vec<String>> = m
            .nets
            .iter()
            .map(|n| n.pins.iter().filter_map(|p| m.devices.iter().find_map(|d| d.pins.iter().find(|x| x.id == *p).map(|x| format!("{}:{}", d.tag(), x.name.trim())))).collect::<Vec<_>>())
            .filter(|v| v.len() > 1)
            .collect();
        v.iter_mut().for_each(|n| n.sort());
        v.sort();
        v
    };
    assert_eq!(nets(&after), nets(&before), "the connections are the same");

    // accepted, it stays; one undo brings the old symbols back
    w.accept_proposal().expect("accepted");
    assert_eq!(n_page(&w), 0);
    let kept = w.doc.model(page).unwrap();
    assert_eq!(kept.devices.iter().find(|d| d.tag() == old_dev.tag()).map(|d| d.article.clone()), Some(old_dev.article.clone()));
    assert_eq!(nets(&kept), nets(&before));
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(n_page(&w), on_page);
}
