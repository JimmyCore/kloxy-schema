//! Tagging by path through the operations names every device as the rule of the EWF session does, on both stores.

use super::open;
use super::parity::{both, kloxy_copy, spot, PAGE};
use super::placing::{symbols, with_libraries};
use kxewf::session::Session;
use kxmodel::edit::{Edit, Schematic, Splice, Store, Symbol, Wires};
use kxmodel::pathtags::PathTagOptions;
use kxmodel::placing::split_tag;
use kxmodel::{Class, Role, SheetKind};
use std::collections::HashSet;

/// The sample project with every sheet read and some devices tagged against their path (`-K90`, `-M91` …).
fn spoiled(tag: &str) -> (Session, kxtest::Projekt) {
    let (mut s, p) = open(tag);
    for n in s.page_list().iter().map(|p| p.0).collect::<Vec<_>>() {
        s.ensure_loaded(n).unwrap();
    }
    let devs = s.devices();
    let mains: Vec<(kxmodel::PlacementInfo, String)> = devs
        .placements()
        .iter()
        .filter(|p| p.role == Role::Main && p.device.is_some())
        .filter_map(|p| devs.device(p.device?).filter(|d| !matches!(d.class, Class::Break | Class::Cable)).map(|d| (p.clone(), split_tag(&d.tag).0)))
        .filter(|(_, letter)| !letter.is_empty() && letter.chars().all(|c| c.is_ascii_alphabetic()))
        .take(4)
        .collect();
    assert_eq!(mains.len(), 4, "the sample has tagged devices");
    for (i, (p, letter)) in mains.iter().enumerate() {
        let sheet = s.sheet_id(p.page).unwrap();
        let view = s.model(p.page).unwrap().devices.iter().find(|d| d.placement == Some(p.id)).unwrap().id;
        s.apply(&Edit::RenameDevice { sheet, device: view, tag: format!("-{letter}{}", 90 + i) }).unwrap();
    }
    (s, p)
}

/// Device id and tag of every device, sorted.
fn tags(s: &dyn Schematic) -> Vec<(i64, String)> {
    let mut v: Vec<(i64, String)> = s.devices().devices().iter().map(|d| (d.id.as_i64(), d.tag.clone())).collect();
    v.sort();
    v
}

#[test]
fn tagging_by_path_gives_the_tags_of_the_ewf_rule_on_both_stores() {
    let options = [PathTagOptions::default(), PathTagOptions { reorder: true, ..Default::default() }, PathTagOptions { cables: false, pattern: "{bk}{blatt}{pfad}".into(), ..Default::default() }];
    for (n, opts) in options.iter().enumerate() {
        let none = HashSet::new();
        let (mut ewf, _a) = spoiled(&format!("pathtags-ewf-{n}"));
        let (mut ops, b) = spoiled(&format!("pathtags-ops-{n}"));
        let mut k = kloxy_copy(&mut ops, &b.dir().join("copy.kxs"));
        let want = ewf.apply_path_tags(&none, opts).unwrap();
        assert!(!want.renamed.is_empty(), "{opts:?}: the spoiled tags change");
        let got = kxsdk::pathtags::apply(&mut ops, &none, opts).unwrap();
        assert_eq!(sorted(&got.renamed), sorted(&want.renamed), "{opts:?}: on the EWF store");
        assert_eq!(tags(&ops), tags(&ewf), "{opts:?}: on the EWF store");
        let got = kxsdk::pathtags::apply(&mut k, &none, opts).unwrap();
        assert_eq!(sorted(&got.renamed), sorted(&want.renamed), "{opts:?}: on the kloxy store");
        assert_eq!(tags(&k), tags(&ewf), "{opts:?}: on the kloxy store");
        assert!(kxsdk::pathtags::apply(&mut k, &none, opts).unwrap().renamed.is_empty(), "{opts:?}: a second run changes nothing");
    }
}

/// A fixed device keeps its tag, and its tag counts as taken.
#[test]
fn a_fixed_device_keeps_its_tag() {
    let (mut s, p) = spoiled("pathtags-fixed");
    let mut k = kloxy_copy(&mut s, &p.dir().join("copy.kxs"));
    let spoiled: Vec<(i64, String)> = tags(&k).into_iter().filter(|(_, t)| t.ends_with("90")).collect();
    let fixed: HashSet<kxmodel::DeviceId> = spoiled.iter().map(|(id, _)| kxmodel::DeviceId::from_i64(*id)).collect();
    kxsdk::pathtags::apply(&mut k, &fixed, &PathTagOptions::default()).unwrap();
    for d in &spoiled {
        assert!(tags(&k).contains(d), "{d:?} stays");
    }
}

/// The sample project in which the further terminals (two at most) of a terminal strip stand two paths away from their main
/// terminal; with the placement of the main terminal.
fn strip_apart(tag: &str) -> (Session, kxtest::Projekt, kxmodel::PlacementId, Vec<kxmodel::PlacementId>) {
    let (mut s, p) = open(tag);
    for n in s.page_list().iter().map(|p| p.0).collect::<Vec<_>>() {
        s.ensure_loaded(n).unwrap();
    }
    let devs = s.devices();
    let tagged = |q: &kxmodel::PlacementInfo| q.role == Role::Main && q.class == Class::Terminal && q.device.and_then(|d| devs.device(d)).is_some_and(|d| !d.tag.is_empty());
    let parts_of = |main: kxmodel::PlacementId| -> Vec<kxmodel::PlacementInfo> {
        devs.placements().iter().filter(|q| q.role == Role::Part && q.class == Class::Terminal && q.master == Some(main)).cloned().collect()
    };
    let calm = |s: &mut Session, n: i64| s.sheet_id(n).and_then(|id| Store::sheet(s, id)).is_some_and(|m| m.kind.value != SheetKind::Principle);
    let mut found = None;
    for main in devs.placements().iter().filter(|q| tagged(q)) {
        let parts = parts_of(main.id);
        if !parts.is_empty() && parts.iter().all(|q| q.page == main.page) && calm(&mut s, main.page) {
            found = Some((main.clone(), parts));
            break;
        }
    }
    let (main, parts) = found.expect("the sample has a terminal strip with more terminals");
    let sheet = s.sheet_id(main.page).unwrap();
    let model = Store::sheet(&s, sheet).unwrap();
    let width = model.header.path_width();
    let paper = model.header.paper;
    for q in parts.iter().take(2) {
        let view = model.devices.iter().find(|d| d.placement == Some(q.id)).expect("a view of the terminal");
        let by = if view.at[0] + 2.0 * width < paper[0] + paper[2] { [2.0 * width, 0.0] } else { [-2.0 * width, 0.0] };
        s.apply(&Edit::Move { sheet, ids: vec![view.id], by, wires: Wires::Stay }).unwrap();
    }
    (s, p, main.id, parts.iter().take(2).map(|q| q.id).collect())
}

/// Tag of the device and name of the first pin of every terminal, by placement.
fn terminals(s: &mut dyn Schematic) -> std::collections::BTreeMap<i64, (String, String)> {
    let numbers: Vec<i64> = s.sheets().iter().map(|i| i.number).collect();
    let mut out = std::collections::BTreeMap::new();
    for n in numbers {
        let Some(id) = s.open_sheet(n) else { continue };
        let Some(m) = s.sheet(id) else { continue };
        let devs = s.devices();
        for d in m.devices.iter().filter(|d| d.class == Class::Terminal) {
            let Some(p) = d.placement else { continue };
            let tag = devs.device_of(p).map(|x| x.tag.clone()).unwrap_or_default();
            out.insert(p.as_i64(), (tag, d.pins.first().map(|x| x.name.clone()).unwrap_or_default()));
        }
    }
    out
}

/// Terminals that stand apart become a strip of their own and are numbered again, and on every store the same as in the EWF rule.
#[test]
fn splitting_strips_by_path_gives_the_result_of_the_ewf_rule_on_both_stores() {
    let none = HashSet::new();
    let options = [PathTagOptions { split_strips: true, ..Default::default() }, PathTagOptions { split_strips: true, reorder: true, ..Default::default() }];
    for (n, opts) in options.iter().enumerate() {
        let (mut ewf, _a, main, _) = strip_apart(&format!("strips-ewf-{n}"));
        let (mut ops, b, _, _) = strip_apart(&format!("strips-ops-{n}"));
        let mut k = kloxy_copy(&mut ops, &b.dir().join("copy.kxs"));
        let before = terminals(&mut ewf);
        let strips = |t: &std::collections::BTreeMap<i64, (String, String)>| t.values().map(|v| v.0.clone()).collect::<HashSet<_>>().len();
        let want = ewf.apply_path_tags(&none, opts).unwrap();
        let after = terminals(&mut ewf);
        assert!(strips(&after) > strips(&before), "{opts:?}: the terminals apart are a strip of their own ({main:?})");
        for (store, tag) in [("ewf", &mut ops as &mut dyn Schematic), ("kloxy", &mut k as &mut dyn Schematic)] {
            let rep = kxsdk::pathtags::apply(tag, &none, opts).unwrap();
            assert_eq!(sorted(&rep.renamed), sorted(&want.renamed), "{opts:?}: renamed on the {store} store");
            assert_eq!(rep.terminals, want.terminals, "{opts:?}: renumbered terminals on the {store} store");
            assert_eq!(terminals(tag), after, "{opts:?}: tags and numbers on the {store} store");
            assert!(kxsdk::pathtags::apply(tag, &none, opts).unwrap().renamed.is_empty(), "{opts:?}: a second run on the {store} store changes nothing");
        }
    }
}

/// A strip is split by hand only at a further terminal, under a name nobody has; both stores answer alike.
#[test]
fn splitting_a_strip_by_hand_refuses_a_main_terminal_and_a_name_in_use_and_splits_otherwise() {
    let (mut s, p, main, parts) = strip_apart("strips-hand");
    let mut k = kloxy_copy(&mut s, &p.dir().join("copy.kxs"));
    let page = s.devices().placement(main).unwrap().page;
    let sheet = s.sheet_id(page).unwrap();
    let view = |m: &kxmodel::Sheet, id: kxmodel::PlacementId| m.devices.iter().find(|d| d.placement == Some(id)).map(|d| d.id).expect("a view");
    let m = Store::sheet(&k, sheet).unwrap();
    let (main_view, part_views) = (view(&m, main), parts.iter().map(|q| view(&m, *q)).collect::<Vec<_>>());
    let taken = s.devices().device_of(main).unwrap().tag.clone();
    let split = |terminal, rest: Vec<kxmodel::ElementId>, tag: &str| Edit::SplitStrip { sheet, terminal, rest, tag: tag.into() };
    for (what, edit) in
        [("a main terminal", split(main_view, vec![], "9X1")), ("a name in use", split(part_views[0], vec![], &taken)), ("a plant in the name", split(part_views[0], vec![], "=A+B-9X1"))]
    {
        let (a, b) = (s.apply(&edit), k.apply(&edit));
        assert!(a.is_err(), "{what}: refused");
        assert_eq!(a, b, "{what}: both stores answer alike");
    }
    let edit = split(part_views[0], part_views[1..].to_vec(), "9X1");
    let (a, b) = (s.apply(&edit), k.apply(&edit));
    assert!(a.is_ok(), "{a:?}");
    assert_eq!(a, b);
    for store in [&mut s as &mut dyn Schematic, &mut k as &mut dyn Schematic] {
        let devs = store.devices();
        let tag = |q: kxmodel::PlacementId| devs.device_of(q).map(|d| d.tag.clone());
        assert_eq!(tag(parts[0]).as_deref(), Some("9X1"));
        assert!(parts.iter().all(|q| tag(*q).as_deref() == Some("9X1")), "the rest follows");
        assert_eq!(tag(main), Some(taken.clone()), "the main terminal keeps its strip");
        assert_eq!(devs.placement(parts[0]).map(|q| q.role), Some(Role::Main));
    }
}

fn sorted(v: &[(String, String)]) -> Vec<(String, String)> {
    let mut v = v.to_vec();
    v.sort();
    v
}

/// A text typed by hand names the device whose tag it set; a free text names none.
#[test]
fn setting_a_text_by_hand_says_whose_tag_it_set_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("path-hand");
    let note = Edit::AddText { sheet, at: spot(&s, 0.0, 0.0), text: "Hinweis".into(), size: 10.0 };
    let free = s.apply(&note).unwrap().new[0];
    assert_eq!(k.apply(&note).unwrap().new[0], free);
    let (ma, mb) = (Store::sheet(&s, sheet).unwrap(), Store::sheet(&k, sheet).unwrap());
    let motor = |m: &kxmodel::Sheet| m.devices.iter().find(|d| d.class == Class::Field(kxmodel::FieldKind::Motor)).map(|d| (d.text(&kxmodel::Field::Tag).unwrap().id, d.placement.unwrap())).unwrap();
    for (store, m) in [(&mut s as &mut dyn Schematic, ma), (&mut k as &mut dyn Schematic, mb)] {
        let (text, placement) = motor(&m);
        let got = kxsdk::ops::set_text_by_hand(store, PAGE, text, "-M99").unwrap();
        assert!(got.is_some() && got == store.devices().placement(placement).and_then(|p| p.device), "the device the view shows now");
        assert_eq!(store.devices().device(got.unwrap()).map(|d| d.tag.as_str()), Some("M99"));
        assert_eq!(kxsdk::ops::set_text_by_hand(store, PAGE, free, "Hinweis").unwrap(), None, "a free text is no tag");
    }
}

/// What a new device gets once the rule has run is what the preview says, at every place and with every option.
#[test]
fn the_preview_gives_the_tag_the_placed_device_gets_on_both_stores() {
    let none = HashSet::new();
    let options = [PathTagOptions::default(), PathTagOptions { reorder: true, ..Default::default() }, PathTagOptions { pattern: "{bk}{blatt}{pfad}".into(), reorder: true, ..Default::default() }];
    for (n, opts) in options.iter().enumerate() {
        let (mut s, mut k, sheet, _p) = both(&format!("path-preview-{n}"));
        with_libraries(&mut s, &mut k);
        let all = symbols(&s, &k);
        let (coil, _) = all.iter().find(|(_, kind)| kind.device && kind.role == Role::Main && !kind.numbered && kind.letters.is_some()).expect("a device symbol");
        let coil = Symbol::Defined(coil.clone());
        let o = spot(&s, 0.0, 0.0);
        let width = Store::sheet(&k, sheet).unwrap().header.path_width();
        for (i, at) in [[o[0], o[1]], [o[0] + width, o[1]], [o[0] + width, o[1] - 40.0], [o[0] - width, o[1]]].into_iter().enumerate() {
            let default = k.default_tag(sheet, &coil).expect("a main device has a tag");
            let a = kxsdk::pathtags::preview(&mut s, PAGE, at, &default, &none, opts);
            let b = kxsdk::pathtags::preview(&mut k, PAGE, at, &default, &none, opts);
            assert_eq!(a, b, "{opts:?} place {i}: both stores preview the same");
            let shown = a.expect("a device in a path gets a tag");
            let edit = Edit::Place { sheet, symbol: coil.clone(), at, tag: None, turn: vec![], splice: Splice::default() };
            let new = s.apply(&edit).unwrap().new;
            assert_eq!(k.apply(&edit).unwrap().new, new);
            kxsdk::pathtags::apply(&mut s, &none, opts).unwrap();
            kxsdk::pathtags::apply(&mut k, &none, opts).unwrap();
            for store in [&mut s as &mut dyn Schematic, &mut k as &mut dyn Schematic] {
                let m = store.sheet(sheet).unwrap();
                let placed = m.devices.iter().find(|d| new.contains(&d.id)).and_then(|d| d.placement).expect("the new device");
                let tag = store.devices().device_of(placed).map(|d| d.tag.clone()).unwrap();
                assert_eq!(tag, shown, "{opts:?} place {i}: the preview and the placed tag");
            }
        }
    }
}
