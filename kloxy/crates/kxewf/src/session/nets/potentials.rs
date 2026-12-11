//! Potentials of the project: page nets joined across terminals, cable cores and interruption points, cached per state.

use super::*;
use crate::devices::placement_id;
use crate::model::KindCode;
use kxmodel::connections::PageCheck;
use kxmodel::{Known, PlacementFacts, Potentials, SheetKind};

/// Cache of the nets of a session (`Session::potentials`).
#[derive(Default)]
pub(crate) struct NetCache {
    /// per page: state of the page, whether it counts as a principle diagram, its page net
    pub(super) graphs: HashMap<i64, (u64, bool, Arc<PageGraph>)>,
    /// the potentials and the state they are built from
    pub(super) pot: Option<(NetStamp, Arc<Potentials>)>,
    /// channel report on these potentials (`Session::channel_report`)
    pub(crate) chan: Option<(Arc<Potentials>, Arc<crate::session::chantext::ChanReport>)>,
    /// per page the connection check of its page net
    pub(super) checks: HashMap<i64, (Arc<PageGraph>, Arc<PageCheck>)>,
}

/// State of the project for the nets: per page (number, state, principle schematic) and the state of the project file.
#[derive(PartialEq)]
pub(super) struct NetStamp {
    pages: Vec<(i64, u64, bool)>,
    main: u64,
}

impl Session {
    /// What page `num` is: the person's choice (`sheet_kind_override`, set) comes first; else a page title with
    /// "Prinzip" (estimated); else the kind of its model, read from the content. A page that is not loaded and has no
    /// choice or title counts as an electrical schematic (estimated).
    pub fn sheet_kind(&self, num: i64) -> Known<SheetKind> {
        if let Some(k) = self.sheet_kind_override.get(&num) {
            return Known::set(*k);
        }
        let title = match self.project() {
            Some(p) => p.page_by_num(num).map(|pg| pg.txt.clone()).unwrap_or_default(),
            None => self.title(),
        };
        if let Some(k) = crate::estimate::sheet_kind_of_title(&title) {
            return k;
        }
        self.model(num).map(|m| m.kind).unwrap_or_default()
    }

    /// Is this page a principle diagram (pipes, ducts, symbols without a tag), not an electrical schematic
    /// (`sheet_kind`)? Nets, the connection check and the wire lists leave such pages out: a pipe is no wire.
    pub fn is_principle_sheet(&self, num: i64) -> bool {
        self.sheet_kind(num).value == SheetKind::Principle
    }

    /// Nets of all pages joined to potentials. Loads all pages. Principle diagrams get an empty graph.
    /// Once per state: without a change since the last question the same potentials; after a change only
    /// changed pages rebuild their net (see the module description).
    pub fn potentials(&mut self) -> std::io::Result<Arc<Potentials>> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let pages: Vec<(i64, u64, bool)> = nums.iter().map(|n| (*n, self.pages[n].doc.gen(), self.is_principle_sheet(*n))).collect();
        let stamp = NetStamp { pages, main: self.main_gen };
        // locked only to look up and store: when a worker computes on a read copy, the core does not wait
        let known = {
            let cache = self.nets_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((st, pot)) = &cache.pot {
                if *st == stamp {
                    return Ok(pot.clone());
                }
            }
            cache.graphs.clone()
        };
        let pages: Vec<(i64, Arc<PageGraph>)> = stamp
            .pages
            .iter()
            .map(|(n, gen, princ)| {
                let graph = match known.get(n) {
                    Some((g, p, graph)) if g == gen && p == princ => graph.clone(),
                    _ => Arc::new(if *princ { PageGraph::default() } else { page_graph(&self.pages[n].doc) }),
                };
                (*n, graph)
            })
            .collect();
        let facts = self.project().map(|p| p.symbols().map(|s| (placement_id(rec_index(s)), facts_of(s))).collect()).unwrap_or_default();
        let pot = Potentials::build(&pages, facts);
        let pot = Arc::new(pot);
        let mut cache = self.nets_cache.lock().unwrap_or_else(|e| e.into_inner());
        // keep only the pages of this state (deleted ones drop out)
        cache.graphs = stamp.pages.iter().map(|(n, gen, princ)| (*n, (*gen, *princ, pot.graphs[n].clone()))).collect();
        cache.pot = Some((stamp, pot.clone()));
        Ok(pot)
    }
}

/// What the potentials need to know of a symbol record.
pub(crate) fn facts_of(s: &crate::raw::Record) -> PlacementFacts {
    let code = KindCode::parse(&s.get_str("kind").unwrap_or_default());
    PlacementFacts {
        class: code.class(),
        role: code.role,
        family: code.family(),
        master: master_of(s).filter(|m| *m > 0).map(placement_id),
        name: s.get_str("name").unwrap_or_default().trim().to_string(),
    }
}
