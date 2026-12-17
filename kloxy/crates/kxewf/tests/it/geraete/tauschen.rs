//! Swap a device for another symbol; paste with new tags.

use crate::common::*;
use kxewf::library::{Library, SymbolFile};
use kxewf::session::swap::compatible;
use kxewf::session::Session;

fn lib_symbols(kind: &str) -> Vec<SymbolFile> {
    let lib = Library::open(&vendor().join("MacSchema_Data/Symbols.ewl"));
    let mut v = Vec::new();
    for sec in &lib.sectors {
        for g in &sec.groups {
            for it in &g.items {
                if let Ok(sf) = SymbolFile::load(&lib.path_of(&sec.code, &g.code, it)) {
                    if sf.kind().trim() == kind {
                        v.push(sf);
                    }
                }
            }
        }
    }
    v
}

fn tag_group(s: &Session, page: i64, tag: &str) -> usize {
    let doc = s.doc(page).unwrap();
    let (a, b) = doc.groups().into_iter().find(|(a, b)| doc.objects[*a..=*b].iter().any(|o| o.raw_kind() == "sKen" && o.text().as_deref() == Some(tag))).unwrap();
    (a + b) / 2
}

#[test]
fn swap_motor_keeps_tag_and_wires() {
    let (_b, dir) = setup("swap1").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(11).unwrap();
    let motors = lib_symbols("MGer_M");
    let cur_sign = {
        let doc = s.doc(11).unwrap();
        let i = tag_group(&s, 11, "-M1");
        let sym = doc.objects.iter().find(|o| o.raw_kind() == "Symb" && doc.group_of(i).map(|(a, b)| doc.objects[a..=b].iter().any(|x| std::ptr::eq(x, *o))).unwrap_or(false)).unwrap();
        sym.raw_int("sym").unwrap()
    };
    let _ = cur_sign;
    let other = motors.iter().find(|m| m.id() != "ETM017").expect("another motor symbol");
    let before_findings = s.check();
    assert!(before_findings.is_empty());
    let i = tag_group(&s, 11, "-M1");
    let r = s.swap_symbol(11, eid(&s, 11, i), other).unwrap();
    let doc = s.doc(11).unwrap();
    let tags: Vec<String> = doc.objs(&r).into_iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).collect();
    assert_eq!(tags, vec!["-M1".to_string()], "tag kept");
    s.save().unwrap();
    verify(&dir, 0);
    // the project knows the new symbol, the old one is gone
    let s2 = Session::open(&dir).unwrap();
    let p = s2.project().unwrap();
    assert!(p.symbols().any(|r| r.get_str("sign").map(|x| x.trim() == other.id()).unwrap_or(false)));
    assert!(!p.symbols().any(|r| r.get_str("sign").map(|x| x.trim() == "ETM017").unwrap_or(false)));
    // wrong group is refused
    assert!(!compatible("MGer_M", "MKon_K"));
    // Prinzip-Symbole (ohne Art, verknüpft `LGer`) ersetzen einander, aber kein Gerät
    assert!(compatible("LGer", "") && compatible("", "") && compatible("", "LGer"));
    assert!(!compatible("LGer", "MGer_B") && !compatible("", "MGer_B"));
    let mut s3 = Session::open(&dir).unwrap();
    s3.ensure_loaded(11).unwrap();
    let i = tag_group(&s3, 11, "-M1");
    let contactor = lib_symbols("MKon_K").remove(0);
    assert!(s3.swap_symbol(11, eid(&s3, 11, i), &contactor).is_err());
}

#[test]
fn swap_contactor_coil_keeps_contacts() {
    let (_b, dir) = setup("swap2").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    let coils = lib_symbols("MKon_K");
    // -K12: auxiliary relay with contacts on several pages, no sub symbols
    let i = tag_group(&s, 12, "-K12");
    let sign = s
        .doc(12)
        .unwrap()
        .objects
        .iter()
        .find(|o| o.raw_kind() == "Symb" && s.doc(12).unwrap().group_of(i).map(|(a, b)| s.doc(12).unwrap().objects[a..=b].iter().any(|x| std::ptr::eq(x, *o))).unwrap_or(false))
        .map(|o| o.raw_get("kind").unwrap_or_default())
        .unwrap();
    println!("coil kind {sign}");
    let slots = |s: &Session| {
        let p = s.project().unwrap();
        p.symbols().filter(|r| r.get_str("kind").map(|k| k.starts_with('L') && k.contains("Kon")).unwrap_or(false) && kxewf::session::xref::master_of(r).is_some()).count()
    };
    let linked_before = slots(&s);
    let old_sign = s
        .project()
        .unwrap()
        .symbols()
        .find(|r| {
            r.get_str("kind").map(|k| k.trim() == "MKon_K").unwrap_or(false)
                && r.get_str("ken").and_then(|k| s.project().unwrap().ken(k.trim().parse().ok()?).and_then(|kr| kr.get_str("txt"))).as_deref() == Some("K12")
        })
        .and_then(|r| r.get_str("sign"))
        .unwrap();
    // a coil with fewer contacts than are assigned is refused, nothing changes
    let fewer = coils.iter().find(|c| c.id() != old_sign.trim() && kxewf::session::xref::library_slots(c).len() < 4).unwrap();
    let n0 = s.doc(12).unwrap().objects.len();
    assert!(s.swap_symbol(12, eid(&s, 12, i), fewer).is_err());
    assert_eq!(s.doc(12).unwrap().objects.len(), n0, "refused before anything was changed");
    // the same symbol again: fresh Sym, same tag, contacts re-linked
    let same = coils.iter().find(|c| c.id() == old_sign.trim()).unwrap();
    match s.swap_symbol(12, eid(&s, 12, i), same) {
        Ok(_) => {}
        Err(e) => panic!("{e}"),
    }
    assert_eq!(slots(&s), linked_before, "contacts of the coil stay linked");
    s.save().unwrap();
    verify(&dir, 0);
}

#[test]
fn paste_gets_new_tags() {
    let (_b, dir) = setup("swaptag").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(11).unwrap();
    let i = tag_group(&s, 11, "-M1");
    let clip = s.copy(11, &[eid(&s, 11, i)]).unwrap();
    let r = s.paste(11, &clip, 0.0, -150.0).unwrap();
    // plain paste keeps the tag (EWF behaviour)
    let t0: Vec<String> = s.doc(11).unwrap().objs(&r).into_iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).collect();
    assert_eq!(t0, vec!["-M1".to_string()]);
    let n = s.retag_pasted(11, &r);
    assert_eq!(n, 1);
    let t1: Vec<String> = s.doc(11).unwrap().objs(&r).into_iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).collect();
    assert_eq!(t1, vec!["-M3".to_string()], "next free number of the letter (-M2 exists): {t1:?}");
    // the original keeps its tag
    assert!(s.doc(11).unwrap().objects.iter().any(|o| o.raw_kind() == "sKen" && o.text().as_deref() == Some("-M1")));
    s.save().unwrap();
    verify(&dir, 0);
}

#[test]
fn other_kind_gets_its_own_tag() {
    let (_b, dir) = setup("swapkind").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(13).unwrap();
    // a lamp (-H1, MGer_H) replaced by a motor symbol (MGer_M) of the same group: letter M, not H
    let motor = lib_symbols("MGer_M").remove(0);
    let i = tag_group(&s, 13, "-H1");
    let r = s.swap_symbol(13, eid(&s, 13, i), &motor).unwrap();
    let t: Vec<String> = s.doc(13).unwrap().objs(&r).into_iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).collect();
    assert_eq!(t.len(), 1);
    assert!(t[0].starts_with("-M"), "{t:?}");
    s.save().unwrap();
    verify(&dir, 0);
}

#[test]
fn new_devices_follow_the_tag_profile() {
    use kxewf::session::designation::Profile;
    let (_b, dir) = setup("profnew").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(13).unwrap();
    let lamp = lib_symbols("MGer_H").remove(0);
    // DIN: letter H
    let r = s.place_symbol(13, &lamp, [1000.0, 300.0], None).unwrap();
    let t = |s: &Session, r: Vec<kxmodel::ElementId>| s.doc(13).unwrap().objs(&r).into_iter().find(|o| o.raw_kind() == "sKen").and_then(|o| o.text()).unwrap();
    assert!(t(&s, r).starts_with("-H"));
    // IEC 81346-2: PF, numbered per code
    s.tag_profile = Profile::Iec81346_2009;
    let r1 = s.place_symbol(13, &lamp, [1000.0, 340.0], None).unwrap();
    let r2 = s.place_symbol(13, &lamp, [1040.0, 340.0], None).unwrap();
    assert_eq!(t(&s, r1), "-PF1");
    assert_eq!(t(&s, r2), "-PF2");
    // a coil with main contacts gets QA, an auxiliary relay KF
    let coils = lib_symbols("MKon_K");
    let power = coils.iter().find(|c| kxewf::session::xref::library_slots(c).iter().any(|(k, _)| k.starts_with("L1"))).unwrap();
    let rq = s.place_symbol(13, power, [1100.0, 340.0], None).unwrap();
    assert_eq!(t(&s, rq), "-QA1");
    s.save().unwrap();
    verify(&dir, 0);
}

/// Kennung des Objekts an Platz `i` (die Tests zählen Plätze).
fn eid(s: &kxewf::session::Session, page: i64, i: usize) -> kxmodel::ElementId {
    kxmodel::ElementId::from_u32(s.doc(page).unwrap().ids()[i])
}
