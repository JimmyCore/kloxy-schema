//! Loop 5: list rows.

use crate::common::*;
use kxewf::library::{Library, SymbolFile};
use kxewf::session::Session;

#[test]
fn list_rows_match_ewf() {
    let (_b, dir) = setup("loop5a").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    assert_eq!(s.refresh_lists().unwrap(), 0, "list rows differ from EWF");
    assert!(!s.is_dirty());
}

#[test]
fn new_type_and_terminal_appear_in_lists() {
    let (_b, dir) = setup("loop5b").expect("Testprojekt oder Bibliothek fehlt");
    let lib = Library::open(&vendor().join("MacSchema_Data/Symbols.ewl"));
    let mut s = Session::open(&dir).unwrap();
    let r = s.place_symbol(12, &SymbolFile::load(&lib.find("ETX009").unwrap()).unwrap(), [1400.0, 300.0], Some("-X5")).unwrap();
    s.set_device_type(12, r[1], "UT 10");
    assert!(s.refresh_lists().unwrap() >= 2, "Stückliste and Klemmenplan rows updated");
    s.save().unwrap();
    let p = verify(&dir, 0);
    let rows = |num: i64, fam: &str| -> Vec<i64> {
        let d = p.load_page(num).unwrap();
        d.objects
            .iter()
            .filter(|o| o.raw_kind() == "List" && o.raw_get("kind").map(|k| k.starts_with(fam)).unwrap_or(false))
            .flat_map(|o| o.rec.lines.iter().filter(|l| l.key() == b"row").map(|l| l.value_str().trim().parse::<i64>().unwrap()).collect::<Vec<_>>())
            .collect()
    };
    assert!(rows(22, "Stk").contains(&19), "new type 19 in BOM");
    assert!(rows(20, "Kle").contains(&32), "new terminal 32 in terminal plan");
}
