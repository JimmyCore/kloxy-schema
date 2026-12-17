//! The terminal plan and the sheet functions as records of the model, in the order of the strips and the order of
//! placing.

use kxdocs::lists::{self as li, Record};
use kxkxp::store::Project;
use kxmodel::words::{natural_key, TerminalOrder};
use kxsdk::api::plant::sheets::{page_functions, page_groups};
use std::collections::BTreeMap;

/// The sample project opened on its twin.
fn open(tag: &str) -> (kxtest::Projekt, Project) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let s = super::twin_store(p.path());
    (p, s)
}

fn text(r: &Record, path: &str) -> String {
    match r.get(path) {
        Some(li::Val::Text(t)) => t.clone(),
        Some(li::Val::Number(n)) => n.to_string(),
        None => String::new(),
    }
}

#[test]
fn the_terminal_records_follow_the_strip_and_the_number_or_the_order_of_placing() {
    let (_p, s) = open("kxdocs-terminals-order");
    let by_strip = li::terminal_records(&s, TerminalOrder::Strip);
    let key = |r: &Record| (natural_key(&text(r, "strip.tag")), natural_key(&text(r, "number")));
    assert!(by_strip.windows(2).all(|w| key(&w[0]) <= key(&w[1])));
    assert!(by_strip.iter().all(|r| !text(r, "strip.tag").is_empty()), "every terminal is in a strip");
    let placed = li::terminal_records(&s, TerminalOrder::Ewf);
    let (mut a, b): (Vec<_>, Vec<_>) = (by_strip.iter().map(|r| r.syms.clone()).collect(), placed.iter().map(|r| r.syms.clone()).collect());
    assert!(b.windows(2).all(|w| w[0] < w[1]), "as placed: by the order of the placements");
    a.sort();
    assert_eq!(a, b, "the same terminals");
}

#[test]
fn the_sheet_functions_list_every_sheet_with_its_functions_and_the_names_of_its_plants() {
    let (_p, s) = open("kxdocs-sheet-functions");
    let names: BTreeMap<String, String> = page_groups(&s).into_iter().map(|g| (g.anl.clone(), format!("Name {}", g.anl))).collect();
    let rows = li::sheet_function_records(&s, &names);
    let mut expected = 0;
    for g in page_groups(&s) {
        for (n, _) in &g.pages {
            let fns = page_functions(&s, *n);
            expected += fns.len().max(1);
            let own: Vec<&Record> = rows.iter().filter(|r| r.page == *n).collect();
            assert_eq!(own.len(), fns.len().max(1), "sheet {n}");
            for (r, f) in own.iter().zip(&fns) {
                assert_eq!((text(r, "column"), text(r, "title")), (f.column.to_string(), f.title.clone()), "sheet {n}");
            }
            assert!(own.iter().all(|r| text(r, "sheet.plant.name") == format!("Name {}", g.anl) || g.anl.is_empty()), "sheet {n}");
        }
    }
    assert_eq!(rows.len(), expected);
    assert!(rows.iter().any(|r| !text(r, "title").is_empty()), "the sample has functions");
}
