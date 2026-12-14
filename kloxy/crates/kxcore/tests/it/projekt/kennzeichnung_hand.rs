//! A tag typed by hand stays as typed against the path rule, whichever way it was typed, whether the rule is on or off,
//! and the same on an EWF project and on its kloxy copy. On the sample project Mehrzweckhalle Nord.

use kxagents::agents::Store;
use kxcore::{exec, exec_arg, InputEv, Workspace};
use kxmodel::{ElementId, Field};
use serde_json::json;

const PAGE: i64 = 102;
const PATTERN: &str = "muster={bk}{blatt}{pfad}";

/// The sample project open as an EWF project and as the kloxy copy of it.
fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("hand-{tag}"));
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    assert!(ewf.doc.is_open() && k.doc.kloxy.is_some(), "{:?} {:?}", ewf.doc.error, k.doc.error);
    (ewf, k, p)
}

fn tags(w: &Workspace) -> Vec<String> {
    let mut v: Vec<String> = w.doc.model(PAGE).unwrap().devices.iter().map(|d| d.tag().to_string()).collect();
    v.sort();
    v
}

/// The motors of the sheet, by tag.
fn motors(w: &Workspace) -> Vec<(String, ElementId)> {
    w.doc.model(PAGE).unwrap().devices.iter().filter(|d| d.tag().starts_with("-102M")).map(|d| (d.tag().to_string(), d.symbol)).collect()
}

/// The text element that shows the tag of the device with the symbol `sym`.
fn tag_text(w: &Workspace, sym: ElementId) -> ElementId {
    w.doc.model(PAGE).unwrap().device_of(sym).and_then(|d| d.text(&Field::Tag)).expect("a tag text").id
}

/// Types `text` into the tag field of the device `sym` as the inspector does.
fn type_tag(w: &mut Workspace, sym: ElementId, text: &str) {
    let obj = tag_text(w, sym);
    w.select_ids(PAGE, [sym]);
    let r = exec_arg(w, "obj.text", Some(&format!("{}\n{text}", obj.as_u32())));
    assert!(r.ok, "{}", r.message);
    w.follow_pending();
}

/// The rule runs over everything with a new pattern.
fn renumber(w: &mut Workspace) {
    let r = exec_arg(w, "proj.tagrule", Some(PATTERN));
    assert!(r.ok, "{}", r.message);
    w.follow_pending();
}

#[test]
fn a_tag_typed_in_the_inspector_survives_the_rule_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("inspector");
    let sym = motors(&k)[0].1;
    let others = |w: &Workspace| tags(w).into_iter().filter(|t| t != "-M99").collect::<Vec<_>>();
    for w in [&mut ewf, &mut k] {
        let before = tags(w);
        type_tag(w, sym, "M99");
        assert!(tags(w).contains(&"-M99".to_string()), "typed: {:?}", tags(w));
        assert_eq!(w.doc.fixed_tags().len(), 1, "the tag is fixed at once");
        renumber(w);
        assert!(tags(w).contains(&"-M99".to_string()), "the rule leaves it: {:?}", tags(w));
        assert_ne!(others(w), before.iter().filter(|t| *t != "-M99").cloned().collect::<Vec<_>>(), "the others follow the new pattern");
        assert!(tags(w).iter().any(|t| t.starts_with("-M102")), "{:?}", tags(w));
    }
    assert_eq!(tags(&k), tags(&ewf), "the same on both stores");
    // one undo step takes the typed tag and its mark back together
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut k, "edit.undo").ok);
    assert!(!tags(&k).contains(&"-M99".to_string()) && k.doc.fixed_tags().is_empty(), "{:?}", tags(&k));
}

#[test]
fn a_tag_typed_through_the_command_stays_and_the_rule_can_have_it_back() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("command");
    let sym = motors(&k)[0].1;
    for w in [&mut ewf, &mut k] {
        w.select_ids(PAGE, [sym]);
        assert!(exec_arg(w, "dev.tag", Some("M99")).ok);
        w.follow_pending();
        renumber(w);
        assert!(tags(w).contains(&"-M99".to_string()), "{:?}", tags(w));
        w.select_ids(PAGE, [sym]);
        let r = exec_arg(w, "dev.tag", Some("auto"));
        assert!(r.ok && w.doc.fixed_tags().is_empty(), "{}", r.message);
        w.follow_pending();
        assert!(!tags(w).contains(&"-M99".to_string()), "back with the rule: {:?}", tags(w));
    }
    assert_eq!(tags(&k), tags(&ewf));
}

#[test]
fn a_tag_replaced_by_search_stays_as_typed() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("search");
    let name = motors(&k)[0].0.clone();
    for w in [&mut ewf, &mut k] {
        let r = exec_arg(
            w,
            "edit.replace",
            Some(&format!(
                "suche={}
ersatz=M77",
                name.trim_start_matches('-')
            )),
        );
        assert!(r.ok, "{}", r.message);
        w.follow_pending();
        assert!(tags(w).contains(&"-M77".to_string()), "{:?}", tags(w));
        renumber(w);
        assert!(tags(w).contains(&"-M77".to_string()), "{:?}", tags(w));
    }
    assert_eq!(tags(&k), tags(&ewf));
}

#[test]
fn switching_the_rule_off_and_on_keeps_the_pattern_and_the_fixed_tags_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("offon");
    let (a, b) = {
        let m = motors(&k);
        (m[0].1, m[1].1)
    };
    for w in [&mut ewf, &mut k] {
        renumber(w);
        type_tag(w, a, "M99");
        assert!(exec_arg(w, "proj.tagrule", Some("nummer")).ok);
        assert!(!w.doc.tag_rule_on());
        assert_eq!(w.doc.tag_pattern(), "{bk}{blatt}{pfad}", "the pattern stays while the rule is off");
        assert_eq!(w.doc.fixed_tags().len(), 1, "the fixed tag stays while the rule is off");
        // a tag typed while the rule is off is fixed as well
        type_tag(w, b, "M98");
        assert_eq!(w.doc.fixed_tags().len(), 2);
        let off = tags(w);
        assert!(exec_arg(w, "proj.tagrule", Some("pfad")).ok);
        w.follow_pending();
        assert!(w.doc.tag_rule_on());
        assert_eq!(w.doc.tag_pattern(), "{bk}{blatt}{pfad}");
        let on = tags(w);
        assert!(on.contains(&"-M99".to_string()) && on.contains(&"-M98".to_string()), "both stay: {on:?}");
        assert_eq!(on, off, "the tags already follow the pattern");
    }
    assert_eq!(tags(&k), tags(&ewf));
}

#[test]
fn a_pattern_and_options_set_while_the_rule_is_off_apply_when_it_is_switched_on() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("offpattern");
    for w in [&mut ewf, &mut k] {
        assert!(exec_arg(w, "proj.tagrule", Some("nummer")).ok);
        let start = tags(w);
        let r = exec_arg(w, "proj.tagrule", Some(PATTERN));
        assert!(r.ok, "{}", r.message);
        assert!(exec_arg(w, "proj.tagrule", Some("index=neu")).ok);
        assert_eq!(tags(w), start, "off: nothing is renamed");
        assert!(w.doc.tag_options().reorder);
        assert!(exec_arg(w, "proj.tagrule", Some("pfad")).ok);
        w.follow_pending();
        assert!(tags(w).iter().any(|t| t.starts_with("-M102")), "{:?}", tags(w));
    }
    assert_eq!(tags(&k), tags(&ewf));
}

fn ev(kind: &str, at: [f64; 2]) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x: at[0], y: at[1], tol: 3.0, shift: false, alt: false, ctrl: false }
}

#[test]
fn the_placing_preview_shows_the_tag_the_device_gets_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("preview");
    assert!(ewf.doc.tag_rule_on() && k.doc.tag_rule_on());
    let paper = ewf.doc.header(PAGE).unwrap().paper;
    let spots = [[paper[0] + paper[2] * 0.3, paper[1] + paper[3] * 0.3], [paper[0] + paper[2] * 0.6, paper[1] + paper[3] * 0.25], [paper[0] + paper[2] * 0.62, paper[1] + paper[3] * 0.4]];
    // a breaker and a motor of the sample: their own symbols, so both have a tag letter
    let symbol_of = |w: &Workspace, prefix: &str| -> String {
        let m = w.doc.model(PAGE).unwrap();
        let device = m.devices.iter().find(|d| d.tag().starts_with(prefix)).expect("a device of the sample");
        w.doc.devices().placement(device.placement.expect("placed")).expect("in the register").symbol.clone()
    };
    for (name, id) in [("breaker", symbol_of(&ewf, "-102Q")), ("motor", symbol_of(&ewf, "-102M"))] {
        for at in spots {
            let mut shown = Vec::new();
            for (store, w) in [("ewf", &mut ewf), ("kloxy", &mut k)] {
                let before = tags(w);
                assert!(exec_arg(w, "tool.place", Some(&id)).ok);
                let plan = w.input(ev("move", at)).place_plan.expect("the preview");
                w.input(ev("down", at));
                exec(w, "tool.select");
                let after = tags(w);
                let mut got = after.clone();
                for t in &before {
                    if let Some(i) = got.iter().position(|g| g == t) {
                        got.remove(i);
                    }
                }
                assert_eq!(got, std::slice::from_ref(&plan.tag), "{store} {name} at {at:?}: the preview and the placed tag ({before:?} -> {after:?})");
                shown.push(plan.tag);
            }
            assert_eq!(shown[0], shown[1], "{name} at {at:?}: both stores show the same");
        }
    }
}

#[test]
fn a_placed_device_has_its_tag_by_the_rule_at_once_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("placed");
    assert!(ewf.doc.tag_rule_on() && k.doc.tag_rule_on());
    let paper = ewf.doc.header(PAGE).unwrap().paper;
    let at = [paper[0] + paper[2] * 0.6, paper[1] + paper[3] * 0.25];
    let symbol = {
        let m = ewf.doc.model(PAGE).unwrap();
        let d = m.devices.iter().find(|d| d.tag().starts_with("-102Q")).expect("a breaker of the sample");
        ewf.doc.devices().placement(d.placement.expect("placed")).expect("in the register").symbol.clone()
    };
    let mut got = Vec::new();
    for w in [&mut ewf, &mut k] {
        let before = tags(w);
        let place = |s: &mut dyn kxmodel::edit::Schematic| {
            kxsdk::ops::apply(s, PAGE, |sheet| kxmodel::edit::Edit::Place { sheet, symbol: kxmodel::edit::Symbol::Named(symbol.clone()), at, tag: None, turn: vec![], splice: Default::default() })
        };
        w.doc.edit(PAGE, place).expect("placed");
        let mut now = tags(w);
        for t in &before {
            if let Some(i) = now.iter().position(|g| g == t) {
                now.remove(i);
            }
        }
        got.push(now);
    }
    assert_eq!(got[0].len(), 1, "{:?}", got[0]);
    assert!(got[0][0].starts_with("-102Q"), "the tag is the one by the path rule: {:?}", got[0]);
    assert_eq!(got[0], got[1], "the same tag on both stores before any follow-up");
}

/// Working copy of the sample project as an EWF project with one task of the AI.
fn ai_pair(tag: &str) -> (Workspace, u64, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("hand-{tag}"));
    let mut w = Workspace::open_ewf(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    w.doc.session.as_mut().unwrap().ensure_loaded(PAGE).unwrap();
    w.follow_pending();
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = PAGE;
    (w, z, p)
}

#[test]
fn a_tag_the_ai_typed_stays_after_accepting_and_is_given_back_when_discarded() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, z, _p) = ai_pair("ai");
    let m = w.doc.model(PAGE).unwrap();
    let motor = m.devices.iter().find(|d| d.tag().starts_with("-102M")).unwrap();
    let handle = kxewf::model::handle(motor.id);
    // set_device_tag, then set_text on the tag text of another motor
    let second = m.devices.iter().filter(|d| d.tag().starts_with("-102M")).nth(1).unwrap();
    let second_text = kxewf::model::handle(second.text(&Field::Tag).unwrap().id);
    w.ai_tool(z, "set_device_tag", &json!({"handle": handle, "tag": "M98"})).unwrap();
    w.ai_tool(z, "set_text", &json!({"handle": second_text, "text": "-M97"})).unwrap();
    assert_eq!(w.doc.fixed_tags().len(), 2, "both tags are typed by the agent");
    // discarding takes the tags back and gives them to the rule
    let before = tags(&w);
    assert!(before.contains(&"-M98".to_string()) && before.contains(&"-M97".to_string()), "{before:?}");
    w.discard_proposal().expect("a proposal");
    assert!(w.doc.fixed_tags().is_empty(), "free again");
    assert!(!tags(&w).contains(&"-M98".to_string()));
    // typing again and accepting keeps them against the rule
    w.ai_tool(z, "set_device_tag", &json!({"handle": handle, "tag": "M98"})).unwrap();
    w.accept_proposal().expect("accepted");
    renumber(&mut w);
    assert!(tags(&w).contains(&"-M98".to_string()), "{:?}", tags(&w));
    assert_eq!(w.doc.fixed_tags().len(), 1);
}
