//! Project attributes into the schema.

use crate::common::*;
use kxewf::session::Session;

#[test]
fn attributes_into_fields_and_header() {
    let (_b, dir) = setup("attrs").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(11).unwrap();
    let ff = s.free_fields(11);
    eprintln!("{:#?}", ff.iter().map(|f| (&f.label, f.rect)).collect::<Vec<_>>());
    let bearb = ff.iter().find(|f| f.label == "Bearb.").expect("field next to Bearb.").rect;
    let gepr = ff.iter().find(|f| f.label == "Gepr.").expect("field next to Gepr.").rect;
    let n = s.apply_field_values(&[(bearb, "A. Witschi".into()), (gepr, "M. Muster".into())]).unwrap();
    assert_eq!(n, 2 * s.page_list().len(), "every page has the same form");
    assert!(s.set_project_header(1, "Querschlepper Neu").unwrap());
    // applying again changes nothing
    assert_eq!(s.apply_field_values(&[(bearb, "A. Witschi".into())]).unwrap(), 0);
    s.save().unwrap();
    let p = verify(&dir, 0);
    assert_eq!(p.header("tx1").as_deref(), Some("Querschlepper Neu"));
    for pg in &p.pages {
        let d = p.load_page(pg.num).unwrap();
        let pro1 = d.objects.iter().find(|o| o.raw_kind().starts_with("Feld") && o.raw_get("kind").map(|k| k.trim() == "Pro_1").unwrap_or(false)).and_then(|o| o.text());
        assert_eq!(pro1.as_deref(), Some("Querschlepper Neu"), "page {}", pg.num);
        assert!(d.objects.iter().any(|o| o.text().as_deref() == Some("A. Witschi")), "page {}", pg.num);
    }
}
