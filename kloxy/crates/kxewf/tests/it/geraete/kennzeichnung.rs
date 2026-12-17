//! Loop 3: tags, article types, terminal numbering, =Anlage/+Ort.

use crate::common::*;
use kxewf::project::rec_index;
use kxewf::session::Session;
use std::collections::HashMap;

/// sKen text vs Ken record in EWF's own data.
fn tag_mismatches(s: &mut Session) -> Vec<String> {
    let nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    let mut out = Vec::new();
    for n in nums {
        s.ensure_loaded(n).unwrap();
        let p = s.project().unwrap();
        for o in &s.doc(n).unwrap().objects {
            if o.raw_kind() != "sKen" {
                continue;
            }
            let Some(t) = o.text().filter(|t| !t.trim().is_empty()) else { continue };
            let Some(k) = o.raw_int("sym").and_then(|id| p.sym(id)).and_then(|r| r.get_str("ken")).and_then(|v| v.trim().parse::<i64>().ok()) else { continue };
            let Some(kr) = p.ken(k) else {
                out.push(format!("Blatt {n}: {t:?} -> Ken {k} fehlt"));
                continue;
            };
            let want = s.display_tag(kr, n);
            if t != want {
                out.push(format!("Blatt {n}: {t:?} != {want:?}"));
            }
        }
    }
    out
}

#[test]
fn tag_rule_matches_ewf() {
    let (_b, dir) = setup("loop3a").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    let mm = tag_mismatches(&mut s);
    eprintln!("{} mismatches: {:#?}", mm.len(), &mm[..mm.len().min(10)]);
    // One known stale text in the sample: main contact K1 on page 11 shows
    // "-K1" while the same device shows "=LA21.G2" + "-K1" on page 12.
    assert!(mm.len() <= 1 && mm.iter().all(|m| m.starts_with("Blatt 11: \"-K1\"")), "{mm:#?}");
}

#[test]
fn tag_operations() {
    let (base, dir) = setup("loop3b").expect("Testprojekt oder Bibliothek fehlt");
    let findings0 = kxewf::project::Project::open(&dir).unwrap().check().len();
    let mut s = Session::open(&dir).unwrap();

    // renumber: afterwards tags per letter are 1..n and every sKen matches
    let changed = s.renumber_tags().unwrap();
    eprintln!("renumber changed {changed} tags");
    // renumbering rewrites all tag texts, so even the stale one is fixed
    let mm = tag_mismatches(&mut s);
    assert!(mm.is_empty(), "{mm:#?}");
    let p = s.project().unwrap();
    let mut per_letter: HashMap<String, Vec<i64>> = HashMap::new();
    for r in p.kens() {
        let kind = r.get_str("kind").unwrap_or_default();
        if !kind.starts_with('M') || kind.contains("Kle") || kind.contains("Kab") || kind.contains("Abb") {
            continue;
        }
        let (l, n) = kxmodel::placing::split_tag(&r.get_str("txt").unwrap_or_default());
        if let Some(n) = n {
            if r.get_str("used").map(|u| u.trim() != "0").unwrap_or(true) {
                per_letter.entry(l).or_default().push(n);
            }
        }
    }
    for (l, mut v) in per_letter {
        v.sort();
        v.dedup();
        assert!(v.windows(2).all(|w| w[1] > w[0]), "{l}: {v:?}");
    }

    // article type: Symb typ == Sym typ == sTyp text
    s.ensure_loaded(11).unwrap();
    let doc = s.doc(11).unwrap();
    let (gs, ge) = doc.groups().into_iter().find(|(a, b)| doc.objects[*a..=*b].iter().any(|o| o.raw_kind() == "sTyp")).unwrap();
    s.set_device_type_slots(11, gs + 1, "3RT20 15-1AP01");
    let doc = s.doc(11).unwrap();
    let g = &doc.objects[gs..=ge];
    let symb = g.iter().find(|o| o.raw_kind() == "Symb").unwrap();
    assert_eq!(symb.raw_get("typ").as_deref(), Some("3RT20 15-1AP01"));
    assert_eq!(g.iter().find(|o| o.raw_kind() == "sTyp").unwrap().text().as_deref(), Some("3RT20 15-1AP01"));
    let id = symb.raw_int("sym").unwrap();
    assert_eq!(s.project().unwrap().sym(id).unwrap().get_str("typ").as_deref(), Some("3RT20 15-1AP01"));

    // terminals of strip X1 numbered 1..n (N/PE kept)
    let x1 = s.strips("Kle_X").into_iter().find(|(_, t)| t == "X1").unwrap().0;
    s.number_terminals("Kle_X", Some(x1), 1, true, "").unwrap();
    let names: Vec<String> =
        s.project().unwrap().symbols().filter(|r| r.get_str("ken").as_deref() == Some(&x1.to_string())).map(|r| r.get_all("ans").next().map(|l| l.value_str()).unwrap_or_default()).collect();
    let numeric: Vec<i64> = names.iter().filter_map(|n| n.parse().ok()).collect();
    let mut sorted = numeric.clone();
    sorted.sort();
    assert_eq!(sorted, (1..=numeric.len() as i64).collect::<Vec<_>>(), "{names:?}");

    // =Anlage for pages 20..22
    s.change_anl_ort(20, 22, Some("LC32"), None).unwrap();
    assert_eq!(s.page_settings(21).unwrap().anl, "LC32");
    assert_eq!(s.page_settings(12).unwrap().anl, "LC31.D2");

    s.save().unwrap();
    let p = verify(&dir, findings0);
    // terminal names on pages equal main.ewm
    for pg in &p.pages {
        let d = p.load_page(pg.num).unwrap();
        let mut first_ans: HashMap<i64, String> = HashMap::new();
        for o in &d.objects {
            if o.raw_kind() == "sAns" {
                if let Some(id) = o.raw_int("sym") {
                    first_ans.entry(id).or_insert(o.text().unwrap_or_default());
                }
            }
        }
        for (id, t) in first_ans {
            if let Some(r) = p.sym(id) {
                if r.get_str("kind").map(|k| k.ends_with("Kle_X")).unwrap_or(false) {
                    assert_eq!(r.get_all("ans").next().map(|l| l.value_str()).unwrap_or_default(), t, "Sym {}", rec_index(r));
                }
            }
        }
    }
    eprintln!("output in {}", base.display());
}

/// A text that grew widens the bound of its group; a bound that already covers the group stays.
#[test]
fn a_widened_text_widens_the_bound_of_its_group() {
    let p = kxtest::Projekt::mehrzweckhalle("widen-bound");
    let mut s = Session::open(p.path()).unwrap();
    s.ensure_loaded(101).unwrap();
    let (id, at) = {
        let d = s.doc(101).unwrap();
        let slot = (0..d.objects.len()).find(|i| d.objects[*i].raw_kind() == "sKen" && d.group_of(*i).is_some()).expect("a tag text in a group");
        (d.ids()[slot], slot)
    };
    let bound_of = |s: &Session| {
        let d = s.doc(101).unwrap();
        let (beg, _) = d.group_of(at).expect("in a group");
        d.objects[beg].raw_nums("bound").unwrap()
    };
    s.widen_group_bounds(101, &[kxmodel::ElementId::from_u32(id)]);
    let covering = bound_of(&s);
    // a rect far to the left of the group is covered after the widening, the rest of the bound stays
    let doc = s.doc_mut(101).unwrap();
    let r = doc.objects[at].raw_nums("rect").unwrap();
    doc.objects[at].raw_set_nums("rect", &[covering[0] - 50.0, r[1], r[2] + 50.0, r[3]]);
    s.widen_group_bounds(101, &[kxmodel::ElementId::from_u32(id)]);
    let widened = bound_of(&s);
    assert_eq!(widened[0], (covering[0] - 50.0).floor());
    assert!(widened[0] + widened[2] >= covering[0] + covering[2], "the right edge stays");
}
