//! Parts list per cabinet, auxiliary block assignment, table sheets, translation.

mod common;
use common::*;
use msformat::library::load_articles;
use msformat::session::tables::{TableSpec, Translation};
use msformat::session::Session;
use std::collections::HashMap;

#[test]
fn cabinet_parts_list() {
    let Some((_b, dir)) = setup("cab") else { return };
    let s = Session::open(&dir).unwrap();
    let arts = load_articles(&vendor().join("MacSchema_Data/Artikeldaten"));
    assert!(arts.len() > 500, "{} articles", arts.len());
    let mut prices = HashMap::new();
    prices.insert("LC1D32P7".to_string(), msformat::session::cabinet::PriceEntry { price: Some(100.0), supplier: "Muster AG".into(), etim: "EC000066".into(), ..Default::default() });
    let cabs = s.cabinet_parts(&arts, &prices);
    assert!(!cabs.is_empty());
    for c in &cabs {
        println!("cabinet [{}]: {} lines, price {:.2}, mass {:.2} kg, width {:.0} mm, {} without price", c.cabinet, c.parts.len(), c.total_price(), c.total_mass(), c.total_width(), c.missing_price());
        for p in c.parts.iter().take(6) {
            println!("  {}x {} | {} | {} | tags {:?} | w {:?}", p.qty, p.typ, p.name, p.supplier, p.tags, p.width);
        }
    }
    let c = cabs.iter().find(|c| c.cabinet == "3E2").expect("cabinet 3E2");
    let contactor = c.parts.iter().find(|p| p.typ == "LC1D32P7").expect("contactor");
    assert_eq!(contactor.price, Some(100.0), "company price wins");
    assert_eq!(contactor.supplier, "Muster AG");
    assert!(contactor.qty >= 2);
    assert_eq!(contactor.total(), Some(100.0 * contactor.qty as f64));
    // every master device is counted once
    let n: usize = cabs.iter().flat_map(|c| &c.parts).map(|p| p.qty).sum();
    let masters = s
        .project()
        .unwrap()
        .symbols()
        .filter(|r| {
            r.get_str("kind")
                .map(|k| {
                    let k = k.trim().to_string();
                    k.starts_with('M') && !k.contains("Kab") && !k.contains("Abb")
                })
                .unwrap_or(false)
        })
        .count();
    assert_eq!(n, masters);
}

#[test]
fn aux_block_moves_to_another_coil() {
    let Some((_b, dir)) = setup("aux") else { return };
    let mut s = Session::open(&dir).unwrap();
    // Sym 149: auxiliary block of coil 143 (-K11); hand it to coil 144 (second contactor)
    let cands = s.master_candidates(msformat::devices::placement_id(149));
    assert!(cands.iter().any(|c| c.0.as_i64() == 143) && cands.iter().any(|c| c.0.as_i64() == 144));
    let ken_of = |s: &Session, id: i64| s.project().unwrap().sym(id).unwrap().get_str("ken").unwrap();
    let (k143, k144) = (ken_of(&s, 143), ken_of(&s, 144));
    assert_ne!(k143, k144);
    s.assign_master(msformat::devices::placement_id(149), msformat::devices::placement_id(144)).unwrap();
    assert_eq!(ken_of(&s, 149), k144);
    assert_eq!(msformat::session::xref::master_of(s.project().unwrap().sym(149).unwrap()), Some(144));
    // contacts assigned to the block follow (Sym 93 / 112 in its slots)
    assert_eq!(ken_of(&s, 93), k144);
    // wrong family refused
    assert!(s.assign_master(msformat::devices::placement_id(149), msformat::devices::placement_id(31)).is_err());
    s.save().unwrap();
    verify(&dir, 0);
}

#[test]
fn table_sheets_and_translation() {
    let Some((base, dir)) = setup("tabs") else { return };
    let mut s = Session::open(&dir).unwrap();
    let form = vendor().join("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    let spec = TableSpec {
        title: "Geräteliste".into(),
        headers: ["Kennzeichen", "Benennung", "Lage"].iter().map(|s| s.to_string()).collect(),
        widths: vec![2.0, 5.0, 1.0],
        rows: (0..200).map(|i| vec![format!("-K{i}"), format!("Schütz Nummer {i}"), format!("12.{}", i % 8 + 1)]).collect(),
    };
    let pages = s.write_table_pages(100, &[], &spec, &form).unwrap();
    println!("{pages:?}");
    assert!(pages.len() >= 3, "200 rows need several sheets: {pages:?}");
    let count_texts = |s: &Session, n: i64| s.doc(n).unwrap().objects.iter().filter(|o| o.raw_kind() == "Text").count();
    assert!(count_texts(&s, pages[0]) > 60);
    // regenerate with fewer rows: pages reused, surplus removed, no duplicate texts
    let mut spec2 = spec.clone();
    spec2.rows.truncate(20);
    let pages2 = s.write_table_pages(100, &pages, &spec2, &form).unwrap();
    assert_eq!(pages2, vec![pages[0]], "one sheet left");
    assert!(s.project().unwrap().page_by_num(pages[1]).is_none(), "surplus sheets removed");
    assert_eq!(s.doc(pages2[0]).unwrap().objects.iter().filter(|o| o.text().as_deref() == Some("-K5")).count(), 1);
    s.save().unwrap();
    verify(&dir, 0);

    // translation: EWF's own table
    let tr = Translation::load(&vendor().join("MacSchema_Package/MacSchema_Pro/Texte_en.txt")).unwrap();
    assert_eq!(tr.language, "Englisch");
    assert_eq!(tr.get("Datum"), Some("Date"));
    let mut s2 = Session::open(&dir).unwrap();
    let (n, unknown) = s2.translate_texts(&tr).unwrap();
    println!("{n} translated, {} unknown", unknown.len());
    assert!(n > 80, "form labels on every sheet: {n}");
    s2.ensure_loaded(12).unwrap();
    let texts: Vec<String> = s2.doc(12).unwrap().objects.iter().filter(|o| o.raw_kind() == "Text_lck").filter_map(|o| o.text()).collect();
    assert!(texts.iter().any(|t| t == "Date") && texts.iter().any(|t| t == "Page"), "{texts:?}");
    // and back
    let (m, _) = s2.translate_texts(&tr.reversed()).unwrap();
    assert!(m > 80);
    s2.save().unwrap();
    verify(&dir, 0);
    let _ = base;
}
