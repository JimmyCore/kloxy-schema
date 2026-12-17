//! The terminal plan and the sheet functions as records of the model: the same for an EWF project and a kloxy project.

use super::engine::Record;
use kxmodel::termplan::{terminal_links, PinAt, TerminalLinks};
use kxmodel::words::{natural_key, TerminalOrder};
use kxmodel::{Class, Devices, PlacementId, Tagged};
use kxsdk::api::plant::sheets::{page_functions, page_groups};
use kxsdk::api::sync::SyncStore;
use std::collections::{BTreeMap, HashMap};

/// A tag as the lists print it: `=plant-tag`, `-tag`, or `+place` for something that has only a place.
fn printed(plant: &str, tag: &str, place: &str) -> String {
    let (plant, tag, place) = (plant.trim(), tag.trim(), place.trim());
    match (tag.is_empty(), plant.is_empty()) {
        (true, _) if place.is_empty() => String::new(),
        (true, _) => format!("+{place}"),
        (false, true) => format!("-{tag}"),
        (false, false) => format!("={plant}-{tag}"),
    }
}

fn printed_tag(t: Tagged) -> String {
    printed(t.plant(), t.tag(), t.place())
}

/// Where the wiring of every terminal leads to, over all sheets the store has read.
fn links_of<S: SyncStore + ?Sized>(s: &S) -> HashMap<PlacementId, TerminalLinks> {
    s.sheets().into_iter().filter_map(|i| s.sheet(s.sheet_of(i.number)?)).flat_map(|m| terminal_links(&m)).collect()
}

/// The device (or cable) at a connection and the name of that connection: the two cells of one side of a terminal.
fn side(devs: &Devices, at: Option<PinAt>) -> (String, String) {
    let Some(at) = at else { return Default::default() };
    let tag = devs.tagged_of(at.placement).map(printed_tag).unwrap_or_default();
    let pin = devs.placement(at.placement).and_then(|p| p.pins.get(at.index)).cloned().unwrap_or_default();
    (tag, pin)
}

/// One record per terminal, in the order of the terminal plan: by strip and number, or as the terminals were placed. A
/// terminal without a tag of its own belongs to the strip of the terminal before it. Targets and cores are those of the
/// wiring as it is drawn now.
pub fn terminal_records<S: SyncStore + ?Sized>(s: &S, order: TerminalOrder) -> Vec<Record> {
    let devs = s.devices();
    let links = links_of(s);
    let mut strip = String::new();
    let mut rows: Vec<(String, String, Record)> = Vec::new();
    for p in devs.placements().iter().filter(|p| p.class == Class::Terminal) {
        let own = devs.tagged_of(p.id).map(printed_tag).unwrap_or_default();
        // a terminal without a tag stands in the strip before it
        if !own.is_empty() {
            strip = own;
        }
        let number = p.pins.first().cloned().unwrap_or_default();
        let l = links.get(&p.id).copied().unwrap_or_default();
        let (inner, inner_name) = side(&devs, l.inner);
        let (outer, outer_name) = side(&devs, l.outer);
        let (cable, core) = side(&devs, l.cable);
        let mut r = Record::new(true);
        r.text("strip.tag", strip.as_str()).text("number", number.as_str()).text("article", p.article.as_str());
        r.text("inner.device.tag", inner).text("inner.name", inner_name).text("outer.device.tag", outer).text("outer.name", outer_name);
        r.text("cable.tag", cable).text("core.name", core).text("location", p.location.as_str());
        r.syms = vec![p.id];
        r.page = p.page;
        rows.push((strip.clone(), number, r));
    }
    if order == TerminalOrder::Strip {
        // stable: the same strip and number stay in the order they were placed
        rows.sort_by_cached_key(|(strip, number, _)| (natural_key(strip), natural_key(number)));
    }
    rows.into_iter().map(|(_, _, r)| r).collect()
}

/// One record per function (column title) of every sheet, or one for a sheet without any, with the names of the plants.
pub fn sheet_function_records<S: SyncStore + ?Sized>(s: &S, names: &BTreeMap<String, String>) -> Vec<Record> {
    let mut out = Vec::new();
    for g in page_groups(s) {
        for (n, t) in &g.pages {
            let mut sheet = Record::new(true);
            sheet.page = *n;
            sheet.text("sheet.plant.code", &g.anl).text("sheet.plant.name", names.get(&g.anl).cloned().unwrap_or_default()).text("sheet.location.code", &g.ort);
            sheet.text("sheet.number", n.to_string()).text("sheet.title", t);
            let fns = page_functions(s, *n);
            if fns.is_empty() {
                out.push(sheet.clone());
            }
            for f in fns {
                let mut r = sheet.clone();
                r.text("column", f.column.to_string()).text("title", f.title);
                out.push(r);
            }
        }
    }
    out
}
