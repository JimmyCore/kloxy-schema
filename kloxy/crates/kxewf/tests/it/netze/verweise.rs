//! Navigation along links (Verweise): interruption points, contact mirror.

use crate::common::*;
use kxewf::session::Session;

#[test]
fn follow_links() {
    let (_base, dir) = setup("nav").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(10).unwrap();
    // interruption point "Verweis >" (Sym 7) on page 10 leads to its counterpart on page 11
    let doc = s.doc(10).unwrap();
    let i = doc.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(7)).unwrap();
    let t = s.link_targets_slots(10, i);
    assert_eq!(t.len(), 1, "{t:?}");
    assert_eq!(t[0].page, 11);
    let (pg, objs) = s.locate(t[0].placement).unwrap();
    assert_eq!(pg, 11);
    assert!(!objs.is_empty());
    // and back
    let back = s.link_targets(11, objs[0]);
    assert!(back.iter().any(|b| b.placement == kxewf::devices::placement_id(7) && b.page == 10), "{back:?}");
    // every contact mirror slot with an assigned contact leads to that contact
    let mut slots = 0;
    for n in s.page_list().iter().map(|p| p.0).collect::<Vec<_>>() {
        s.ensure_loaded(n).unwrap();
        let doc = s.doc(n).unwrap();
        for (k, o) in doc.objects.iter().enumerate() {
            if o.raw_kind() != "sQue" {
                continue;
            }
            let txt = o.text().unwrap_or_default();
            let t = s.link_targets_slots(n, k);
            if txt.trim().starts_with('/') {
                assert_eq!(t.len(), 1, "slot {txt} on page {n}");
                assert!(t[0].label.ends_with(txt.trim()), "{} vs {}", t[0].label, txt);
                slots += 1;
            }
        }
    }
    assert!(slots > 20, "{slots} slots checked");
}
