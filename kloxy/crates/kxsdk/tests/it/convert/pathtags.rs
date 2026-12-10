//! Tagging by path through the operations names every device as the rule of the EWF session does, on both stores.

use super::open;
use super::parity::kloxy_copy;
use kxewf::session::Session;
use kxmodel::edit::{Edit, Schematic, Store};
use kxmodel::pathtags::PathTagOptions;
use kxmodel::placing::split_tag;
use kxmodel::{Class, Role};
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

fn sorted(v: &[(String, String)]) -> Vec<(String, String)> {
    let mut v = v.to_vec();
    v.sort();
    v
}
