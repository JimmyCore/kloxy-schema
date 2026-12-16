//! The terminals of the twin are the terminal plan the EWF project keeps: the same terminals in both orders, each with
//! its strip, number, article and place and the devices, cables and cores its wiring leads to.

use kxewf::lists::{ListSource, ProjectLists};
use kxewf::session::listrows::{terminal_entries, terminal_placement};
use kxewf::session::Session;
use kxmodel::edit::{Book, Store};
use kxmodel::termplan::{terminal_links, PinAt, TerminalLinks};
use kxmodel::words::{natural_key, TerminalOrder};
use kxmodel::{Class, Devices, PlacementId, Tagged};
use std::collections::HashMap;

/// The columns of the terminal plan: the EWF column of each.
const COLUMNS: [&str; 10] = ["kle_ken", "kle_ans", "kle_typ", "int_ken", "int_ans", "ext_ken", "ext_ans", "kab_ken", "kab_ans", "kle_lge"];

/// One row of the plan: the terminal and its cells.
type Row = (Option<PlacementId>, Vec<String>);

/// What the terminal plan of the EWF project shows, read from its terminal entries and the wiring as it is drawn. A
/// terminal without a tag stands in the strip before it.
fn ewf_rows(s: &Session, order: TerminalOrder) -> Vec<Row> {
    let p = s.project().unwrap();
    let links = s.terminal_links();
    let lists = ProjectLists::new(p, &[]).with_terminal_links(&links);
    let mut strip = String::new();
    terminal_entries(p, order)
        .into_iter()
        .map(|i| {
            let cells = COLUMNS
                .iter()
                .map(|col| {
                    let mut v = lists.cell("Kle_box", i, col).unwrap_or_default();
                    if *col == "kle_ken" {
                        if v.is_empty() {
                            v.clone_from(&strip);
                        } else {
                            strip.clone_from(&v);
                        }
                    }
                    v
                })
                .collect();
            (terminal_placement(p, i), cells)
        })
        .collect()
}

/// A tag as the plan prints it: `=plant-tag`, `-tag`, or `+place` for something that has only a place.
fn printed(t: Tagged) -> String {
    let (plant, tag, place) = (t.plant().trim(), t.tag().trim(), t.place().trim());
    match (tag.is_empty(), plant.is_empty()) {
        (true, _) if place.is_empty() => String::new(),
        (true, _) => format!("+{place}"),
        (false, true) => format!("-{tag}"),
        (false, false) => format!("={plant}-{tag}"),
    }
}

/// The device and the name of the connection at one side of a terminal.
fn side(devs: &Devices, at: Option<PinAt>) -> [String; 2] {
    let Some(at) = at else { return Default::default() };
    let tag = devs.tagged_of(at.placement).map(printed).unwrap_or_default();
    let pin = devs.placement(at.placement).and_then(|p| p.pins.get(at.index)).cloned().unwrap_or_default();
    [tag, pin]
}

/// The same plan read from the model of the twin: its terminals, their strips and the wiring of its sheets.
fn twin_rows(p: &kxkxp::store::Project, order: TerminalOrder) -> Vec<Row> {
    let devs = p.devices();
    let links: HashMap<PlacementId, TerminalLinks> = p.sheets().into_iter().filter_map(|i| Store::sheet(p, p.sheet_of(i.number)?)).flat_map(|m| terminal_links(&m)).collect();
    let mut strip = String::new();
    let mut rows: Vec<(String, String, Row)> = Vec::new();
    for t in devs.placements().iter().filter(|t| t.class == Class::Terminal) {
        let own = devs.tagged_of(t.id).map(printed).unwrap_or_default();
        if !own.is_empty() {
            strip = own;
        }
        let number = t.pins.first().cloned().unwrap_or_default();
        let l = links.get(&t.id).copied().unwrap_or_default();
        let ([inner, inner_name], [outer, outer_name], [cable, core]) = (side(&devs, l.inner), side(&devs, l.outer), side(&devs, l.cable));
        let cells = vec![strip.clone(), number.clone(), t.article.clone(), inner, inner_name, outer, outer_name, cable, core, t.location.clone()];
        rows.push((strip.clone(), number, (Some(t.id), cells)));
    }
    if order == TerminalOrder::Strip {
        rows.sort_by_cached_key(|(strip, number, _)| (natural_key(strip), natural_key(number)));
    }
    rows.into_iter().map(|(_, _, r)| r).collect()
}

#[test]
fn the_terminals_of_the_twin_are_the_terminal_plan_of_the_ewf_project_in_both_orders() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-terminal-plan");
    let mut s = Session::open(p.path()).unwrap();
    s.load_terminal_pages().unwrap();
    let twin = kxadapter::ewf::open_twin(p.path(), None).expect("the twin").project;
    for order in [TerminalOrder::Strip, TerminalOrder::Ewf] {
        let (ewf, kloxy) = (ewf_rows(&s, order), twin_rows(&twin, order));
        assert!(ewf.len() > 10, "{order:?}");
        assert_eq!(kloxy.len(), ewf.len(), "{order:?}");
        for (k, (a, b)) in kloxy.iter().zip(&ewf).enumerate() {
            assert_eq!(a, b, "{order:?}, row {k}");
        }
    }
}
