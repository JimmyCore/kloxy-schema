//! Numbering through the operations gives what the EWF session numbers itself, on both stores.

use super::open;
use super::parity::kloxy_copy;
use kxmodel::edit::Schematic;
use kxmodel::{Class, DeviceId, ElementId};
use kxsdk::api::plant::numbering::{self, Numbered};

/// Names of the first connection of every terminal and cable symbol, by sheet and element.
fn names(s: &mut dyn Schematic) -> Vec<(i64, ElementId, String)> {
    let numbers: Vec<i64> = s.sheets().iter().map(|i| i.number).collect();
    let mut out = Vec::new();
    for n in numbers {
        let Some(m) = s.open_sheet(n).and_then(|id| s.sheet(id)) else { continue };
        out.extend(m.devices.iter().filter(|d| matches!(d.class, Class::Terminal | Class::Cable)).map(|d| (n, d.id, d.pins.first().map(|p| p.name.clone()).unwrap_or_default())));
    }
    out
}

/// Id and tag of every device, sorted.
fn tags(s: &dyn Schematic) -> Vec<(DeviceId, String)> {
    s.devices().devices().iter().map(|d| (d.id, d.tag.clone())).collect()
}

#[test]
fn terminals_and_cores_are_numbered_as_the_ewf_session_does_on_both_stores() {
    let cases = [
        (Numbered::Terminals, Some("104X2"), 200, true, ""),
        (Numbered::Terminals, None, 1, false, ""),
        (Numbered::Terminals, None, 5, true, "R"),
        (Numbered::Cores, Some("104W2"), 7, true, ""),
        (Numbered::Cores, None, 50, false, ""),
    ];
    for (n, (what, strip, start, only, reserve)) in cases.into_iter().enumerate() {
        let (mut ewf, _a) = open(&format!("numbering-ewf-{n}"));
        let (mut ops, b) = open(&format!("numbering-ops-{n}"));
        let mut k = kloxy_copy(&mut ops, &b.dir().join("copy.kxs"));
        let kind = if what == Numbered::Terminals { "Kle_X" } else { "Kab_W" };
        let ken = strip.and_then(|t| numbering::strips(&ops.devices(), what).into_iter().find(|(_, x)| x.trim() == t).map(|x| x.0));
        assert_eq!(strip.is_some(), ken.is_some(), "the strip {strip:?} exists");
        // the EWF session numbers by the tag record, which a strip and a cable both have
        let record = ken.map(|k| match k {
            numbering::Strip::Terminals(d) => d,
            numbering::Strip::Cable(c) => kxmodel::DeviceId::from_i64(c.as_i64()),
        });
        let want = ewf.number_terminals(kind, record, start, only, reserve).unwrap();
        let got = numbering::number(&mut ops, what, ken, start, only, reserve).unwrap();
        assert_eq!(got, want, "{what:?} {strip:?} from {start}: the count on the EWF store");
        assert_eq!(names(&mut ops), names(&mut ewf), "{what:?} {strip:?} from {start}: on the EWF store");
        assert_eq!(numbering::number(&mut k, what, ken, start, only, reserve).unwrap(), want, "{what:?} {strip:?} from {start}: the count on the kloxy store");
        assert_eq!(names(&mut k), names(&mut ewf), "{what:?} {strip:?} from {start}: on the kloxy store");
        assert_eq!(numbering::number(&mut k, what, ken, start, only, reserve).unwrap(), 0, "a second run changes nothing");
    }
}

#[test]
fn tags_are_renumbered_as_the_ewf_session_does_on_both_stores() {
    let (mut ewf, _a) = open("renumber-ewf");
    let (mut ops, b) = open("renumber-ops");
    let mut k = kloxy_copy(&mut ops, &b.dir().join("copy.kxs"));
    let start = tags(&ops);
    let want = ewf.renumber_tags().unwrap();
    assert!(want > 0, "the sample is not numbered running");
    assert_eq!(numbering::renumber_tags(&mut ops, false).unwrap(), want);
    assert_eq!(tags(&ops), tags(&ewf));
    assert_eq!(numbering::renumber_tags(&mut k, false).unwrap(), want);
    assert_eq!(tags(&k), tags(&ewf));
    assert_ne!(tags(&k), start);
    assert_eq!(numbering::renumber_tags(&mut k, false).unwrap(), 0, "a second run changes nothing");
}

#[test]
fn break_points_are_paired_on_both_stores() {
    let (mut ops, b) = open("breaks-ops");
    let mut k = kloxy_copy(&mut ops, &b.dir().join("copy.kxs"));
    numbering::renumber_tags(&mut ops, false).unwrap();
    numbering::renumber_tags(&mut k, false).unwrap();
    let a = numbering::link_breaks(&mut ops).unwrap();
    assert_eq!(numbering::link_breaks(&mut k).unwrap(), a, "the same breaks change");
    assert_eq!(numbering::link_breaks(&mut ops).unwrap(), 0, "paired already");
    assert_eq!(numbering::link_breaks(&mut k).unwrap(), 0);
}
