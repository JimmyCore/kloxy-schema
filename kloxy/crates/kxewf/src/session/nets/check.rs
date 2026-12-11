//! The connection check on an EWF project: the pages' continuation marks come from the raw sheets; the rules are the
//! model's (`kxmodel::connections`).

use super::*;
use crate::devices::placement_id;
use kxmodel::connections::{self, PageCheck, PageMarks, Sources, Unpaired};
use kxmodel::graph::Pt;

pub use kxmodel::connections::{Finding, Severity};

impl Session {
    /// Connection check over all pages ("Verbindungen prüfen").
    pub fn check_connections(&mut self) -> std::io::Result<Vec<Finding>> {
        let pot = self.potentials()?;
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut pages: Vec<(i64, Arc<PageCheck>)> = Vec::new();
        for n in &nums {
            // a principle diagram has pipes, no wires: nothing to check
            if self.is_principle_sheet(*n) {
                continue;
            }
            let g = &pot.graphs[n];
            let known = self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).checks.get(n).filter(|(og, _)| Arc::ptr_eq(og, g)).map(|(_, c)| c.clone());
            let check = match known {
                Some(c) => c,
                None => {
                    let c = Arc::new(connections::page_check(*n, g, &page_marks(g, &self.pages[n].doc)));
                    self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).checks.insert(*n, (g.clone(), c.clone()));
                    c
                }
            };
            pages.push((*n, check));
        }
        // checks of deleted pages drop out
        self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).checks.retain(|n, _| pot.graphs.contains_key(n));
        let devices = self.devices();
        let place_of = |id: kxmodel::PlacementId| {
            let p = devices.placement(id)?;
            let objs = self.page_facts(p.page).and_then(|f| f.symbol_group(id)).unwrap_or_default();
            Some(Unpaired { page: p.page, name: p.pins.first().cloned().unwrap_or_default(), objs })
        };
        let tag_of = |p: kxmodel::PlacementId, page: i64| self.tag_of(p, page);
        Ok(connections::check(&pot, &Sources { pages, tag_of: &tag_of, place_of: &place_of }))
    }

    /// Tag of the placement `p` for messages ("-K1", or "Sym 12" when it has none).
    pub fn tag_of(&self, p: kxmodel::PlacementId, page: i64) -> String {
        self.tag_of_sym(p.as_i64(), page)
    }

    /// Tag of the device `d` as it stands on page `page`, in one line (`=plant` and `+place` only where they differ
    /// from the page); empty when the device does not exist.
    pub fn device_tag(&self, d: kxmodel::DeviceId, page: i64) -> String {
        self.project().and_then(|p| p.ken(d.as_i64())).map(|k| self.display_tag(k, page).replace('\n', "")).unwrap_or_default()
    }

    /// "-K1" (or "Sym 12") for messages.
    pub(crate) fn tag_of_sym(&self, sym: i64, page: i64) -> String {
        let p = match self.project() {
            Some(p) => p,
            None => return format!("Sym {sym}"),
        };
        let t = p
            .sym(sym)
            .and_then(|r| r.get_str("ken"))
            .and_then(|k| k.trim().parse::<i64>().ok())
            .and_then(|k| p.ken(k).cloned())
            .map(|k| self.display_tag(&k, page).replace('\n', ""))
            .unwrap_or_default();
        if t.is_empty() {
            format!("Sym {sym}")
        } else {
            t
        }
    }
}

/// What a page shows beside its nets that the check reads: slanted lines, and the symbols that point to the sheet before.
fn page_marks(g: &PageGraph, doc: &Doc) -> PageMarks {
    let lines =
        doc.objects.iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line").filter(|v| v.len() >= 4).map(|v| (key([v[0], v[1]]), key([v[2], v[3]])))).collect::<Vec<(Pt, Pt)>>();
    let from_before = doc
        .objects
        .iter()
        .filter(|o| o.raw_kind() == "Symb" && o.raw_get("kind").is_some_and(|k| k.trim().eq_ignore_ascii_case("lAbb_prv")))
        .filter_map(|o| o.raw_int("sym"))
        .map(placement_id)
        .collect();
    PageMarks::new(g, lines, from_before)
}
