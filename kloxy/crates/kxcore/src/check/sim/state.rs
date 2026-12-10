//! Simulation state in the core and the cached calculation.

use crate::workspace::{Document, Workspace};
use kxewf::session::nets::Potentials;
use kxewf::session::sim::{simulate, SimResult, SimState};
use std::rc::Rc;
use std::sync::Arc;

#[derive(Default)]
pub struct SimRt {
    pub on: bool,
    pub state: SimState,
    /// Potential whose course is shown across all sheets
    pub focus: Option<usize>,
    pot: Option<(u64, Arc<Potentials>)>,
    res: Option<(u64, SimState, Rc<SimResult>)>,
}

impl Workspace {
    /// Potentials of the project, cached by state. A single sheet has one per net of the sheet.
    pub(super) fn sim_potentials(&mut self) -> Result<Arc<Potentials>, String> {
        if let Some((g, p)) = &self.doc.chk.sim.pot {
            if *g == self.doc.gen {
                return Ok(p.clone());
            }
        }
        let view = self.view.page();
        let s = self.doc.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        let pot = if s.project().is_none() {
            let page = if view != 0 && s.doc(view).is_some() { view } else { s.page_list().first().map(|p| p.0).unwrap_or(0) };
            let doc = s.doc(page).ok_or("Kein Blatt geöffnet.")?;
            let g = kxewf::session::nets::page_graph(doc);
            let mut p = Potentials::default();
            for k in 0..g.nets.len() {
                p.of_net.insert((page, k), k);
            }
            p.graphs.insert(page, Arc::new(g));
            Arc::new(p)
        } else {
            s.potentials().map_err(|e| format!("Potentiale konnten nicht berechnet werden: {e}"))?
        };
        self.doc.chk.sim.pot = Some((self.doc.gen, pot.clone()));
        Ok(pot)
    }

    /// Result of the simulation for the switching state, cached by state and switching state. Coils and timers remember
    /// their state for the next run (latching circuits hold).
    pub(super) fn sim_result(&mut self) -> Result<(Arc<Potentials>, Rc<SimResult>), String> {
        let pot = self.sim_potentials()?;
        if let Some((g, st, r)) = &self.doc.chk.sim.res {
            if *g == self.doc.gen && *st == self.doc.chk.sim.state {
                return Ok((pot, r.clone()));
            }
        }
        let r = simulate(&pot, &self.doc.chk.sim.state);
        self.doc.chk.sim.state.coils_on = r.coils_on.clone();
        self.doc.chk.sim.state.timers = r.timers.clone();
        let r = Rc::new(r);
        self.doc.chk.sim.res = Some((self.doc.gen, self.doc.chk.sim.state.clone(), r.clone()));
        Ok((pot, r))
    }

    /// Switches the sheet on or off. Switching off forgets the chosen potential, not the switching state.
    pub fn sim_set(&mut self, on: bool) -> Result<(), String> {
        if on {
            if self.doc.session.is_none() {
                return Err("Kein Schema geöffnet.".into());
            }
            self.sim_result()?;
        }
        self.doc.chk.sim.on = on;
        self.doc.chk.sim.focus = None;
        Ok(())
    }
}

impl Document {
    pub fn sim_on(&self) -> bool {
        self.chk.sim.on
    }

    /// Initial state: all push buttons released, fuses on, nothing forced, timers off.
    pub fn sim_reset(&mut self) {
        self.chk.sim.state = SimState::default();
        self.chk.sim.focus = None;
    }

    pub(super) fn tag(&self, sym: kxmodel::PlacementId, page: i64) -> String {
        self.session.as_ref().map(|s| s.tag_of(sym, page)).unwrap_or_default()
    }
}
