//! Terminals: two feeders make two strips, the path rule names them by sheet, a terminal taken out leaves a gap that the
//! numbering closes, the terminal plan lists them; saved, the EWF project has the strips and the plan.

use super::hilfe::*;
use kxcore::settings::SettingsHere;
use kxcore::{exec, exec_arg, Workspace};
use kxmodel::{Class, Sheet};

/// The feeder of the field device whose name contains `part`, clicked at `x` (share of the paper width).
fn feeder(w: &mut Workspace, num: i64, paper: [f64; 4], part: &str, x: f64) {
    let name = w.doc.field_devices().into_iter().find(|d| d.name.contains(part)).unwrap_or_else(|| panic!("a field device {part}")).name;
    assert!(exec_arg(w, "tool.feeder", Some(&name)).ok);
    let out = click(w, num, paper[0] + paper[2] * x, paper[1] + paper[3] * 0.5);
    assert!(out.committed.is_some(), "{}", out.message);
    w.input(mouse("cancel", num, 0.0, 0.0));
    assert!(exec(w, "tool.select").ok);
}

/// The strips of a sheet: tag and the pin names of its terminals, left to right.
fn strips(w: &Workspace, num: i64) -> Vec<(String, Vec<String>)> {
    let m: std::sync::Arc<Sheet> = w.doc.model(num).unwrap();
    let reg = w.doc.devices();
    let mut by_strip: std::collections::BTreeMap<kxmodel::DeviceId, Vec<(f64, String)>> = Default::default();
    for t in m.devices.iter().filter(|d| d.class == Class::Terminal) {
        let Some(dev) = t.placement.and_then(|p| reg.device_of(p)) else { continue };
        by_strip.entry(dev.id).or_default().push((t.at[0], t.pins.first().map(|p| p.name.trim().to_string()).unwrap_or_default()));
    }
    let mut out: Vec<(String, Vec<String>)> = by_strip
        .into_iter()
        .map(|(id, mut list)| {
            list.sort_by(|a, b| a.0.total_cmp(&b.0));
            (reg.device(id).map(|d| d.tag.clone()).unwrap_or_default(), list.into_iter().map(|l| l.1).collect())
        })
        .collect();
    out.sort();
    out
}

#[test]
fn strips_named_by_path_renumbered_after_a_gap_and_listed_in_the_terminal_plan_survive_save_and_reopen() {
    let _settings = SettingsHere::enter();
    let (mut w, p) = open("terminals");
    let (num, paper) = new_sheet(&mut w, "Klemmen", "elektro");
    feeder(&mut w, num, paper, "PT100", 0.3);
    feeder(&mut w, num, paper, "Magnetventil", 0.7);
    let made = strips(&w, num);
    assert_eq!(made.iter().map(|s| s.1.len()).collect::<Vec<_>>(), [3, 2], "two strips: {made:?}");

    // the path rule names every strip by its sheet and path (it is the rule of the sample); switching it on again changes nothing
    let r = exec_arg(&mut w, "proj.tagrule", Some("pfad"));
    assert!(r.ok, "{}", r.message);
    let by_path = strips(&w, num);
    assert_eq!(by_path.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), [format!("{num}X3"), format!("{num}X6")], "sheet, X, and the path the feeder stands in");
    assert_eq!(by_path, made);

    // a terminal taken out of the first strip leaves 1 and 3; numbering the strip closes the gap
    let (first, second) = (by_path[0].0.clone(), by_path[1].0.clone());
    let m = w.doc.model(num).unwrap();
    let reg = w.doc.devices();
    let middle = m
        .devices
        .iter()
        .filter(|d| d.class == Class::Terminal && reg.device_of(d.placement.unwrap()).is_some_and(|x| x.tag == first))
        .find(|d| d.pins[0].name.trim() == "2")
        .expect("terminal 2")
        .clone();
    w.select_ids(num, middle.members.clone());
    let r = exec(&mut w, "mod.delete");
    assert!(r.ok, "{}", r.message);
    assert_eq!(strips(&w, num).iter().find(|s| s.0 == first).map(|s| s.1.clone()), Some(vec!["1".to_string(), "3".to_string()]));
    let r = exec_arg(&mut w, "term.number", Some(&format!("leiste={first}")));
    assert!(r.ok && r.message.contains("neu nummeriert"), "{}", r.message);
    assert_eq!(strips(&w, num).iter().find(|s| s.0 == first).map(|s| s.1.clone()), Some(vec!["1".to_string(), "2".to_string()]), "the gap is closed");
    let again = exec_arg(&mut w, "term.number", Some(&format!("leiste={first}")));
    assert!(again.ok && again.message.contains("nichts zu ändern"), "numbering twice changes nothing: {}", again.message);

    // the terminal plan lists the strips of the sheet with their numbers
    let plan = w.doc.table_data("klemmen").expect("terminal plan");
    let rows_of = |tag: &str| plan.rows.iter().filter(|r| r[0].trim_start_matches(['=', '-']).ends_with(tag.trim_start_matches('-'))).count();
    assert_eq!((rows_of(&first), rows_of(&second)), (2, 2), "{:?}", plan.rows.iter().map(|r| r[..2].to_vec()).collect::<Vec<_>>());
    let r = exec(&mut w, "term.plan");
    assert!(r.ok, "{}", r.message);

    // saved, the EWF project has the same strips and numbers, and opens again with them
    save(&mut w);
    let s = ewf(p.path());
    let ewf_pins = |tag: &str| -> Vec<String> {
        let e = s.model(num).unwrap();
        let reg = s.devices();
        let mut v: Vec<(f64, String)> = e
            .devices
            .iter()
            .filter(|d| d.class == Class::Terminal && reg.device_of(d.placement.unwrap()).is_some_and(|x| x.tag == tag))
            .map(|d| (d.at[0], d.pins[0].name.trim().to_string()))
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|x| x.1).collect()
    };
    for (tag, pins) in strips(&w, num) {
        assert_eq!(ewf_pins(&tag), pins, "strip {tag} in the EWF project");
    }
    assert_eq!(strips(&Workspace::open(p.path()), num), strips(&w, num), "reopened");
}
