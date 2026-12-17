//! Interruption points (Verweis < / >) of supply rails: connection name in
//! main.ewm and pairing with the neighbouring sheet.

use crate::common::*;
use kxewf::library::{Library, SymbolFile};
use kxewf::session::Session;

fn sym_ans(s: &Session, id: i64) -> Vec<String> {
    s.project().unwrap().sym(id).unwrap().get_all("ans").map(|l| l.value_str().trim().to_string()).collect()
}

#[test]
fn editing_a_connection_name_also_changes_main() {
    let (base, dir) = setup("breaks_ans").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(11).unwrap();
    // Sym 18 is `Verweis >` L1 on sheet 11
    let idx = s.doc(11).unwrap().objects.iter().position(|o| o.raw_kind() == "sAns" && o.raw_int("sym") == Some(18)).unwrap();
    s.set_object_text_slots(11, idx, "L9");
    assert_eq!(sym_ans(&s, 18), ["L9"]);
    // a device with several connections: the `kind` of the sAns says which line
    let (i, sym) = s.doc(11).unwrap().objects.iter().enumerate().find(|(_, o)| o.raw_kind() == "sAns" && o.raw_int("kind") == Some(2)).map(|(i, o)| (i, o.raw_int("sym").unwrap())).unwrap();
    let before = sym_ans(&s, sym);
    s.set_object_text_slots(11, i, "X3");
    let after = sym_ans(&s, sym);
    assert_eq!(after[2], "X3");
    assert_eq!(after.len(), before.len());
    assert_eq!(after[..2], before[..2]);
    s.save().unwrap();
    verify(&dir, 0);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn a_new_point_takes_the_tag_of_its_counterpart_and_pairs() {
    let (base, dir) = setup("breaks_pair").expect("Testprojekt oder Bibliothek fehlt");
    let lib = vendor().join("MacSchema_Data/Symbols.ewl");
    assert!(lib.join("_index.txt").exists(), "Testdaten fehlen: {}", lib.join("_index.txt").display());
    let lib = Library::open(&lib);
    let mut s = Session::open(&dir).unwrap();
    for n in [11, 12, 13] {
        s.ensure_loaded(n).unwrap();
    }
    // sheet 11 ends L2 with `>` (tag Q1), sheet 12 has no L2; sheet 13 starts L1 with `<` (tag F2)
    assert_eq!(s.break_tag_for(12, "L2", false).as_deref(), Some("Q1"));
    assert_eq!(s.break_tag_for(12, "L1", true).as_deref(), Some("F2"));
    // place `Verweis <` L2 on sheet 12 like the Netz command does
    let prv = SymbolFile::load(&lib.find("ET6004").unwrap()).unwrap();
    let tag = s.break_tag_for(12, "L2", false);
    let range = s.place_symbol(12, &prv, [120.0, 1014.0], tag.as_deref()).unwrap();
    let doc = s.doc(12).unwrap();
    let ai = range.iter().copied().find(|i| doc.obj(*i).unwrap().raw_kind() == "sAns").unwrap();
    let id = doc.objs(&range).into_iter().find(|o| o.raw_kind() == "Symb").unwrap().raw_int("sym").unwrap();
    s.set_object_text(12, ai, "L2");
    s.reassign_breaks().unwrap();
    // Sym 19 is `Verweis >` L2 on sheet 11: now linked with the new point
    let p = s.project().unwrap();
    assert_eq!(p.sym(19).unwrap().get_str("sym").map(|v| v.trim().to_string()), Some(id.to_string()));
    assert_eq!(p.sym(id).unwrap().get_str("sym").map(|v| v.trim().to_string()), Some("19".to_string()));
    s.save().unwrap();
    verify(&dir, 0);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn an_own_net_layout_pairs_with_the_sheet_before() {
    let (base, dir) = setup("breaks_ownnet").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    for n in [11, 13] {
        s.ensure_loaded(n).unwrap();
    }
    // the net of sheet 11 (rails Q1 / k1E) saved as own net, everything but the form
    let net = base.join("netz.ewd");
    let doc11 = s.doc(11).unwrap();
    let idx: Vec<kxmodel::ElementId> = doc11.ids().into_iter().zip(&doc11.objects).filter(|(_, o)| !o.is_locked()).map(|(id, _)| kxmodel::ElementId::from_u32(id)).collect();
    s.save_macro(11, &idx, &net).unwrap();
    // new sheet 14 with the form of sheet 13
    let mut form = s.doc(13).unwrap().clone();
    form.objects.retain(|o| o.is_locked());
    s.add_page_doc(14, form, "Eigenes Netz").unwrap();
    let clip = Session::macro_clipboard(&net).unwrap();
    let r = s.paste(14, &clip, 0.0, 0.0).unwrap();
    let changed = s.fit_breaks(14, &r).unwrap();
    assert!(changed > 0, "the points of sheet 11 had other tags than the ends of sheet 13");
    // every `<` on 14 whose potential ends with `>` on 13 is now linked to it
    let p = s.project().unwrap();
    let idx14 = p.page_by_num(14).unwrap().index;
    let idx13 = p.page_by_num(13).unwrap().index;
    let first_ans = |r: &kxewf::raw::Record| r.get_all("ans").next().map(|l| l.value_str().trim().to_string()).unwrap_or_default();
    let on = |pge: i64, kind: &str| -> Vec<(i64, String)> {
        p.symbols()
            .filter(|r| r.get_str("pge").map(|v| v.trim().parse::<i64>().ok() == Some(pge)).unwrap_or(false))
            .filter(|r| r.get_str("kind").map(|k| k.trim().eq_ignore_ascii_case(kind)).unwrap_or(false))
            .map(|r| (kxewf::project::rec_index(r), first_ans(r)))
            .collect()
    };
    let prv14 = on(idx14, "lAbb_prv");
    let nxt13 = on(idx13, "lAbb_nxt");
    let mut linked = 0;
    for (id, ans) in &prv14 {
        if let Some((n, _)) = nxt13.iter().find(|(_, a)| a == ans) {
            let link = p.sym(*id).unwrap().get_str("sym").map(|v| v.trim().to_string());
            assert_eq!(link, Some(n.to_string()), "{ans}");
            linked += 1;
        }
    }
    assert!(linked > 0);
    // the `>` ends have no counterpart after sheet 14: no old place text from sheet 11
    let d = s.doc(14).unwrap();
    let ids = d.ids();
    for (a, b) in d.groups().into_iter().filter(|(a, _)| r.iter().any(|i| i.as_u32() == ids[*a])) {
        let objs = &d.objects[a..=b];
        if objs.iter().any(|o| o.raw_kind() == "Symb" && o.raw_int("ref").unwrap_or(0) <= 0 && o.raw_get("kind").map(|k| k.trim().eq_ignore_ascii_case("lAbb_nxt")).unwrap_or(false)) {
            for o in objs.iter().filter(|o| o.raw_kind() == "sLge") {
                assert_eq!(o.text().unwrap_or_default().trim(), "");
            }
        }
    }
    s.save().unwrap();
    verify(&dir, 0);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn references_are_links_also_in_the_pdf() {
    let (base, dir) = setup("breaks_links").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    let pages: Vec<i64> = s.page_list().into_iter().map(|p| p.0).collect();
    for n in &pages {
        s.ensure_loaded(*n).unwrap();
    }
    // EWF writes the interruption points of sheets 12/13 as `LAbb_*`: links too
    let d13 = s.doc(13).unwrap();
    let big = (0..d13.objects.len()).find(|i| d13.objects[*i].raw_kind() == "Symb" && d13.objects[*i].raw_get("kind").map(|k| k.trim().starts_with("LAbb")).unwrap_or(false)).unwrap();
    assert!(s.is_link_object(13, eid(&s, 13, big)));
    // every place text of the project leads to the page it shows (the three
    // points of sheet 11 without counterpart by their text)
    let mut all: Vec<(i64, kxewf::session::nav::PageLink)> = Vec::new();
    for n in &pages {
        for l in s.page_links(*n) {
            all.push((*n, l));
        }
    }
    assert!(all.len() >= 100, "{}", all.len());
    for n in &pages {
        let d = s.doc(*n).unwrap().clone();
        for o in d.objects.iter().filter(|o| matches!(o.raw_kind().as_str(), "sQue" | "sLge")) {
            let t = o.text().unwrap_or_default();
            let Some((want, _)) = s.place_of_text(&t) else { continue };
            let bb = o.bbox().unwrap();
            let l = all.iter().find(|(m, l)| m == n && (l.rect[0] + 1.0 - bb[0]).abs() < 0.01 && (l.rect[1] + 1.0 - bb[1]).abs() < 0.01);
            assert_eq!(l.map(|x| x.1.page), Some(want), "sheet {n} '{t}'");
        }
    }
    // in the PDF: one link annotation per reference
    let mut pp = Vec::new();
    let mut links = Vec::new();
    for n in &pages {
        let d = s.doc(*n).unwrap();
        let h = d.header();
        pp.push(kxewf::pdf::PdfPage { width: h.paper[2], height: h.paper[3], items: kxewf::draw::doc_items(d, &()) });
        links.push(
            all.iter().filter(|(m, _)| m == n).map(|(_, l)| kxewf::pdf::PdfLink { rect: l.rect, page: pages.iter().position(|p| *p == l.page).unwrap(), at: l.at, uri: None }).collect::<Vec<_>>(),
        );
    }
    let pdf = kxewf::pdf::to_pdf_linked(&pp, &links);
    let text = String::from_utf8_lossy(&pdf);
    assert_eq!(text.matches("/Subtype /Link").count(), all.len());
    std::fs::write(base.join("links.pdf"), &pdf).unwrap();
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn web_addresses_in_texts_are_found_and_open_from_the_pdf() {
    use kxewf::session::nav::url_in;
    assert_eq!(url_in("Datenblatt NV24A\nhttps://www.belimo.com/a.pdf").as_deref(), Some("https://www.belimo.com/a.pdf"));
    assert_eq!(url_in("siehe www.belimo.ch.").as_deref(), Some("https://www.belimo.ch"));
    assert_eq!(url_in("(http://x.org/p?q=1)").as_deref(), Some("http://x.org/p?q=1"));
    assert_eq!(url_in("Klemme X1.3"), None);
    assert_eq!(url_in("www."), None);
    let (base, dir) = setup("breaks_urls").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(13).unwrap();
    let i = s.add_text(13, [300.0, 300.0], "Datenblatt\nhttps://www.belimo.com/nv24a.pdf", 8.0).unwrap();
    assert_eq!(s.url_of(13, i).as_deref(), Some("https://www.belimo.com/nv24a.pdf"));
    let links = s.url_links(13);
    let (rect, url) = links.iter().find(|(_, u)| u.contains("nv24a")).expect("the new text is a link");
    let d = s.doc(13).unwrap();
    let h = d.header();
    let pp = vec![kxewf::pdf::PdfPage { width: h.paper[2], height: h.paper[3], items: kxewf::draw::doc_items(d, &()) }];
    let pdf = kxewf::pdf::to_pdf_linked(&pp, &[vec![kxewf::pdf::PdfLink { rect: *rect, uri: Some(url.clone()), ..Default::default() }]]);
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/S /URI") && text.contains("(https://www.belimo.com/nv24a.pdf)"), "URI action in the PDF");
    let _ = std::fs::remove_dir_all(base);
}

/// Kennung des Objekts an Platz `i` (die Tests zählen Plätze).
fn eid(s: &kxewf::session::Session, page: i64, i: usize) -> kxmodel::ElementId {
    kxmodel::ElementId::from_u32(s.doc(page).unwrap().ids()[i])
}
