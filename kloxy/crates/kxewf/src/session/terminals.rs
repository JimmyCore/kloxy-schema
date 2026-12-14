use super::Session;
use crate::project::rec_index;
use std::collections::HashMap;

/// Result for one terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalLinks {
    /// cable core on the field side
    pub kab: Option<(i64, usize)>,
    pub ext: Option<(i64, usize)>,
    pub int: Option<(i64, usize)>,
}

impl Session {
    /// Computes the links of all terminals (by terminal Sym id), loading the pages with terminals first.
    pub fn compute_terminal_links(&mut self) -> std::io::Result<HashMap<i64, TerminalLinks>> {
        self.load_terminal_pages()?;
        Ok(self.terminal_links())
    }

    /// Loads the pages with terminals, so `terminal_links` sees all of them.
    pub fn load_terminal_pages(&mut self) -> std::io::Result<()> {
        for (_, num) in self.terminal_syms() {
            self.ensure_loaded(num)?;
        }
        Ok(())
    }

    /// Terminal symbols of the project with the page they are on (Sym id, page number).
    fn terminal_syms(&self) -> Vec<(i64, i64)> {
        let Some(p) = self.project() else { return Vec::new() };
        let page_of: HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
        p.symbols()
            .filter(|r| r.get_str("kind").map(|k| k.contains("Kle_X")).unwrap_or(false))
            .filter_map(|r| Some((rec_index(r), *page_of.get(&r.get_str("pge")?.trim().parse::<i64>().ok()?)?)))
            .collect()
    }

    /// The links of the terminals on the loaded pages, traced along the wiring as it is drawn now: the inner and outer
    /// target and the cable core on the field side.
    pub fn terminal_links(&self) -> HashMap<i64, TerminalLinks> {
        let at = |p: kxmodel::termplan::PinAt| (p.placement.as_i64(), p.index);
        let mut out = HashMap::new();
        for num in self.pages.keys() {
            let Some(model) = self.model(*num) else { continue };
            for (terminal, l) in kxmodel::termplan::terminal_links(&model) {
                out.insert(terminal.as_i64(), TerminalLinks { kab: l.cable.map(at), ext: l.outer.map(at), int: l.inner.map(at) });
            }
        }
        out
    }

    /// Rewrites `kab`/`ext`/`int` of all KLEMMEN entries. Entries without a
    /// result keep their values. Returns the number of changed entries.
    pub fn rebuild_terminal_plan(&mut self) -> std::io::Result<usize> {
        let links = self.compute_terminal_links()?;
        let Some(p) = self.project_mut() else { return Ok(0) };
        let Some(sec) = p.main_mut().section_mut("KLEMMEN") else { return Ok(0) };
        let mut changed = 0;
        for r in sec.records_mut() {
            let Some(t) = r.get("kle").map(|l| crate::num::parse_nums(l.value())).and_then(|v| v.first().map(|x| *x as i64)) else { continue };
            let Some(l) = links.get(&t) else { continue };
            let before = r.clone();
            for (k, v) in [("kab", l.kab), ("ext", l.ext), ("int", l.int)] {
                match v {
                    Some((s, c)) => r.set_ordered(k, &format!("{s} {c}"), &["kle", "kab", "ext", "int"]),
                    None => r.remove(k),
                }
            }
            if *r != before {
                changed += 1;
            }
        }
        if changed > 0 {
            p.mark_modified();
        }
        Ok(changed)
    }
}
