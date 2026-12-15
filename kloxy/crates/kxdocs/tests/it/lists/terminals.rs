//! The terminal plan and the sheet functions as records of the model: the cells the list objects of an EWF project show,
//! and the same rows for the order of the strips and the order of placing.

use kxdocs::lists::{self as li, Record};
use kxewf::lists::{ListSource, ProjectLists};
use kxewf::session::listrows::{terminal_entries, terminal_placement};
use kxewf::session::Session;
use kxmodel::words::{natural_key, TerminalOrder};
use std::collections::BTreeMap;

fn open(tag: &str) -> (kxtest::Projekt, Session) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    s.load_terminal_pages().unwrap();
    (p, s)
}

/// What the terminal plan of the project shows, read from its terminal entries and the wiring as it is drawn.
fn plan_cells(s: &Session, order: TerminalOrder) -> Vec<(String, Vec<(&'static str, String)>)> {
    let p = s.project().unwrap();
    let links = s.terminal_links();
    let lists = ProjectLists::new(p, &[]).with_terminal_links(&links);
    let cols = [
        ("strip.tag", "kle_ken"),
        ("number", "kle_ans"),
        ("article", "kle_typ"),
        ("inner.device.tag", "int_ken"),
        ("inner.name", "int_ans"),
        ("outer.device.tag", "ext_ken"),
        ("outer.name", "ext_ans"),
        ("cable.tag", "kab_ken"),
        ("core.name", "kab_ans"),
        ("location", "kle_lge"),
    ];
    let mut strip = String::new();
    terminal_entries(p, order)
        .into_iter()
        .map(|i| {
            let cells = cols
                .iter()
                .map(|(path, col)| {
                    let mut v = lists.cell("Kle_box", i, col).unwrap_or_default();
                    // a terminal without a tag stands in the strip before it
                    if *path == "strip.tag" {
                        if v.is_empty() {
                            v.clone_from(&strip);
                        } else {
                            strip.clone_from(&v);
                        }
                    }
                    (*path, v)
                })
                .collect();
            (format!("{:?}", terminal_placement(p, i)), cells)
        })
        .collect()
}

fn text(r: &Record, path: &str) -> String {
    match r.get(path) {
        Some(li::Val::Text(t)) => t.clone(),
        Some(li::Val::Number(n)) => n.to_string(),
        None => String::new(),
    }
}

fn shown(r: &Record, paths: &[&'static str]) -> Vec<(&'static str, String)> {
    paths.iter().map(|p| (*p, text(r, p))).collect()
}

#[test]
fn the_terminal_records_are_the_cells_of_the_terminal_plan_in_both_orders() {
    let (_p, s) = open("kxdocs-terminals-cells");
    for order in [TerminalOrder::Strip, TerminalOrder::Ewf] {
        let expected = plan_cells(&s, order);
        let got = li::terminal_records(&s, order);
        assert!(expected.len() > 10, "{order:?}");
        assert_eq!(got.len(), expected.len(), "{order:?}");
        for (r, (placement, cells)) in got.iter().zip(&expected) {
            let paths: Vec<&'static str> = cells.iter().map(|c| c.0).collect();
            assert_eq!(&shown(r, &paths), cells, "{order:?}");
            assert_eq!(&format!("{:?}", r.syms.first().copied()), placement, "{order:?}");
            assert!(r.page > 0, "every row has its sheet");
        }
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
    let names: BTreeMap<String, String> = s.page_groups().into_iter().map(|g| (g.anl.clone(), format!("Name {}", g.anl))).collect();
    let rows = li::sheet_function_records(&s, &names);
    let mut expected = 0;
    for g in s.page_groups() {
        for (n, _) in &g.pages {
            let fns = s.page_functions(*n);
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
