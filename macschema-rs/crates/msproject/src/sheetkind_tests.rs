//! Sheet kind on real sheets (copy of the sample project).

use super::*;
use crate::testutil::{setup, vendor};
use msformat::library::{Library, SymbolFile};
use msformat::session::Session;

fn principle_sheet(s: &mut Session, num: i64, title: &str, n: usize) {
    let hlk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    let pump = SymbolFile::load(&hlk.find("KTM003").unwrap()).unwrap();
    s.ensure_loaded(12).unwrap();
    let mut doc = s.doc(12).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(num, doc, title).unwrap();
    for i in 0..n {
        s.place_symbol(num, &pump, [300.0 + 200.0 * i as f64, 500.0], None).unwrap();
    }
}

#[test]
fn a_sheet_is_guessed_chosen_and_left_out_of_the_checks() {
    let Some((_scratch, dir)) = setup("sheetkind") else { return };
    let mut s = Session::open(&dir).unwrap();
    // three pumps without a tag on a sheet with a neutral title: guessed as principle
    principle_sheet(&mut s, 60, "Heizgruppe", 3);
    assert!(is_principle(&s, 60));
    // a title with "Prinzip" is enough even without symbols
    principle_sheet(&mut s, 61, "Prinzipschema Lüftung", 0);
    assert!(is_principle(&s, 61));
    // one stray symbol is no principle diagram
    principle_sheet(&mut s, 62, "Logo", 1);
    assert!(!is_principle(&s, 62));
    // the sample's electrical sheets stay electrical
    assert!(!principle_pages(&s).iter().any(|p| *p < 50), "{:?}", principle_pages(&s));

    // the person's choice wins in both directions and is kept in the sidecar file
    let mut kp = KProject::default();
    set_kind(&mut kp, &mut s, 60, SheetKind::Electrical);
    set_kind(&mut kp, &mut s, 62, SheetKind::Principle);
    assert!(!is_principle(&s, 60) && is_principle(&s, 62));
    assert_eq!(choice(&kp, 60), SheetKind::Electrical);
    let json = serde_json::to_string(&kp).unwrap();
    let back: KProject = serde_json::from_str(&json).unwrap();
    assert_eq!(back.sheet_kinds, kp.sheet_kinds);
    set_kind(&mut kp, &mut s, 60, SheetKind::Auto);
    assert!(is_principle(&s, 60) && !kp.sheet_kinds.contains_key(&60));
    // a project file without the key (old files) reads as no choice
    let old: KProject = serde_json::from_str(r#"{"version":1,"schema":"A.ewf","attributes":[]}"#).unwrap();
    assert!(old.sheet_kinds.is_empty());

    // the checks: two wires on top of each other are a finding on an electrical sheet, not on a principle one
    // two wires on top of each other
    let style = msformat::session::default_line_style();
    s.add_line(60, [300.0, 600.0], [500.0, 600.0], &style).unwrap();
    s.add_line(60, [300.0, 600.0], [500.0, 600.0], &style).unwrap();
    let on = |s: &mut Session, p: i64| s.check_connections().unwrap().iter().filter(|f| f.page == p).count();
    assert_eq!(on(&mut s, 60), 0, "principle: no findings");
    set_kind(&mut kp, &mut s, 60, SheetKind::Electrical);
    assert!(on(&mut s, 60) > 0, "electrical: the double wire is reported");
    // nets: a principle sheet has no nets
    set_kind(&mut kp, &mut s, 60, SheetKind::Principle);
    let pot = s.potentials().unwrap();
    assert!(pot.graphs[&60].nets.is_empty());
}
