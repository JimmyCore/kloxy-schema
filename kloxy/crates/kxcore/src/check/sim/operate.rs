//! Operating the switched-on sheet: choose a potential, operate devices, let timers elapse.

use super::types::{SimClick, SimFocus};
use super::view::focus_info;
use crate::workspace::Workspace;
use kxewf::session::sim::{self, Operator, Phase};
use kxmodel::ElementId;

impl Workspace {
    /// The potential of a wire (name, supply, sheets); remembered so that the view shows it across all sheets.
    pub fn sim_focus(&mut self, page: i64, obj: ElementId) -> Result<Option<SimFocus>, String> {
        let (pot, r) = self.sim_result()?;
        let Some(id) = pot.of_object(page, obj) else {
            self.doc.chk.sim.focus = None;
            return Ok(None);
        };
        self.doc.chk.sim.focus = Some(id);
        Ok(Some(focus_info(&pot, &r, id)))
    }

    /// The potential at a point of a sheet (value for checks and the UI).
    pub fn sim_potential_at(&mut self, page: i64, x: f64, y: f64, tol: f64) -> Result<Option<SimFocus>, String> {
        let items = self.doc.page_items(page);
        let Some(obj) = crate::base::geometry::hit(&items, [x, y], tol, |_| true) else { return Ok(None) };
        let (pot, r) = self.sim_result()?;
        Ok(pot.of_object(page, obj).map(|id| focus_info(&pot, &r, id)))
    }

    /// Operates device `sym`: press or release a push button, turn a selector switch on, switch a protective device off/on;
    /// with `force` toggle the contact by hand. Returns whether something was operated and the message (what picks up
    /// and drops out).
    pub fn sim_operate(&mut self, sym: kxmodel::PlacementId, page: i64, force: bool) -> Result<SimClick, String> {
        let (pot, before) = {
            let (pot, r) = self.sim_result()?;
            (pot, r.coils_on.clone())
        };
        let kind = pot.kinds.get(&sym).cloned().unwrap_or_default();
        let tag = self.doc.tag(sym, page);
        let mut msg;
        if force {
            let st = &mut self.doc.chk.sim.state;
            if !st.forced.remove(&sym) {
                st.forced.insert(sym);
            }
            msg = format!("{tag}: Kontakt {}", if st.forced.contains(&sym) { "von Hand umgeschaltet" } else { "wieder normal" });
        } else {
            let root = sim::root_of(&pot, sym);
            let rtag = self.doc.tag(root, page);
            let rkind = pot.kinds.get(&root).map(|k| k.as_str()).unwrap_or(&kind).to_string();
            match sim::operator_of(&rkind) {
                Some(Operator::Manual) if pot.sym_pins.get(&root).map(|p| p.len() == 3).unwrap_or(false) && kind.ends_with("_S") => {
                    // selector switch: 0 → 1 → 2 → 0
                    let cur = self.doc.chk.sim.state.position.get(&root).copied().unwrap_or(0);
                    let next = (cur + 1) % 3;
                    self.doc.chk.sim.state.position.insert(root, next);
                    msg = format!("{rtag} Stellung {next}");
                }
                Some(Operator::Manual) => {
                    let st = &mut self.doc.chk.sim.state;
                    let on = !st.actuated.remove(&root);
                    if on {
                        st.actuated.insert(root);
                    }
                    msg = format!("{rtag} {}", if on { "betätigt" } else { "losgelassen" });
                }
                Some(Operator::Breaker | Operator::Isolator | Operator::Overload) => {
                    let st = &mut self.doc.chk.sim.state;
                    let off = !st.tripped.remove(&root);
                    if off {
                        st.tripped.insert(root);
                    }
                    msg = format!("{rtag} {}", if off { "ausgeschaltet / ausgelöst" } else { "eingeschaltet" });
                }
                Some(Operator::Coil) => {
                    return Ok(SimClick { handled: true, message: format!("{rtag}: Spule und Kontakte folgen dem Stromkreis (Alt+Klick erzwingt einen Kontakt).") });
                }
                None => return Ok(SimClick::default()),
            }
        }
        let (_, r) = self.sim_result()?;
        let mut parts: Vec<String> = Vec::new();
        let mut on: Vec<kxmodel::PlacementId> = r.coils_on.difference(&before).copied().collect();
        on.sort();
        for c in on {
            parts.push(format!("{} zieht an", self.doc.tag(c, page)));
        }
        let mut off: Vec<kxmodel::PlacementId> = before.difference(&r.coils_on).copied().collect();
        off.sort();
        for c in off {
            parts.push(format!("{} fällt ab", self.doc.tag(c, page)));
        }
        if !r.stable {
            parts.push("Schaltung schwingt (kein stabiler Zustand)".into());
        }
        for sh in self.sim_shorts(&pot, &r) {
            parts.push(sh.message);
        }
        if !parts.is_empty() {
            msg = format!("{msg} → {}", parts.join(", "));
        }
        Ok(SimClick { handled: true, message: msg })
    }

    /// Click on the sheet while switched on: operate a device, otherwise choose the potential of the wire.
    pub fn sim_pointer(&mut self, page: i64, x: f64, y: f64, tol: f64, force: bool) -> Result<SimClick, String> {
        if !self.doc.chk.sim.on {
            return Ok(SimClick::default());
        }
        let items = self.doc.page_items(page);
        let Some(obj) = crate::base::geometry::hit(&items, [x, y], tol, |_| true) else {
            self.doc.chk.sim.focus = None;
            return Ok(SimClick::default());
        };
        if let Some(sym) = self.doc.session.as_ref().and_then(|s| s.placement_of_object(page, obj)) {
            let r = self.sim_operate(sym, page, force)?;
            if r.handled {
                return Ok(r);
            }
        }
        match self.sim_focus(page, obj)? {
            Some(f) => {
                let live = if f.live.is_empty() { "spannungslos".to_string() } else { format!("Spannung von {}", f.live.join("/")) };
                let pages = f.pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
                Ok(SimClick { handled: true, message: format!("Potential {}, {live}, Blätter {pages}", if f.name.is_empty() { "(ohne Namen)" } else { &f.name }) })
            }
            None => Ok(SimClick::default()),
        }
    }

    /// Timer: the time has elapsed.
    pub fn sim_timer_elapsed(&mut self, coil: kxmodel::PlacementId) -> Result<(), String> {
        self.sim_result()?;
        let cur = self.doc.chk.sim.state.timers.get(&coil).copied().unwrap_or(Phase::Idle);
        self.doc.chk.sim.state.timers.insert(coil, cur.elapsed());
        self.sim_result()?;
        Ok(())
    }
}
