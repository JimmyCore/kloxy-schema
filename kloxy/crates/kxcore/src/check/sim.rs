//! „Schema einschalten“ und „Bereich prüfen“ (Paket D): Leitungen nach Potential färben, Taster, Schalter und
//! Schutzgeräte schalten, Kontakte erzwingen, Zeitrelais ablaufen lassen, das Potential einer Leitung über alle Blätter
//! zeigen. Logik aus `msedit` (panels/checkui.rs, sheet/areasim.rs); gerechnet wird in `kxewf::session::sim`.
//!
//! Der Zustand liegt im Kern (`CheckRt::sim`), gehört nicht zum Schema und nicht zum Rückgängig-Verlauf: Schalten ändert
//! nichts am Schema. Potentiale und Ergebnis sind nach Stand des Schemas (`gen`) und des Schaltzustands zwischengespeichert.

use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxewf::session::nets::Potentials;
use kxewf::session::sim::{self, simulate, Operator, Phase, SimResult, SimState, TimerKind};
use kxmodel::ElementId;
use serde::Serialize;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Default)]
pub struct SimRt {
    pub on: bool,
    pub state: SimState,
    /// Potential, dessen Verlauf über alle Blätter gezeigt wird
    pub focus: Option<usize>,
    pot: Option<(u64, Arc<Potentials>)>,
    res: Option<(u64, SimState, Rc<SimResult>)>,
}

/// Leitungen eines Potentials auf einem Blatt, mit der Farbe der Spannung.
#[derive(Serialize, Clone, Debug)]
pub struct SimGroup {
    pub pot: usize,
    pub name: String,
    /// Quellen, die das Potential speisen (leer = spannungslos)
    pub live: Vec<String>,
    /// `#rrggbb`
    pub color: String,
    pub objs: Vec<ElementId>,
    pub focus: bool,
}

/// Geräte, die der Schaltzustand hervorhebt (Spule an, betätigt, ausgelöst, erzwungen).
#[derive(Serialize, Clone, Debug)]
pub struct SimMark {
    pub color: String,
    pub objs: Vec<ElementId>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct SimPage {
    pub page: i64,
    pub wires: Vec<SimGroup>,
    pub devices: Vec<SimMark>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SimFocus {
    pub pot: usize,
    pub name: String,
    pub live: Vec<String>,
    pub pages: Vec<i64>,
}

/// Leitungen eines Kurzschlusses auf einem Blatt.
#[derive(Serialize, Clone, Debug)]
pub struct SimShortPage {
    pub page: i64,
    pub objs: Vec<ElementId>,
}

/// Ein Kurzschluss: Quellen verschiedener Potentiale (Phase und Rückleiter, zwei Phasen) sind über geschlossene Schaltglieder
/// verbunden. Die Oberfläche zeichnet die Leitungen rot.
#[derive(Serialize, Clone, Debug)]
pub struct SimShort {
    /// die Quellen, die sich treffen, z. B. `L+`, `0V`
    pub potentials: Vec<String>,
    /// die geschlossenen Schaltglieder dazwischen (Kennzeichen und Anschlüsse)
    pub contacts: Vec<String>,
    /// Leitungen und Punkte je Blatt
    pub pages: Vec<SimShortPage>,
    /// Klartext, z. B. „Kurzschluss zwischen L+ und 0V über -K1 (13–14)“
    pub message: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct SimView {
    pub on: bool,
    pub gen: u64,
    /// false: die Spulen schalten dauernd (schwingende Schaltung)
    pub stable: bool,
    pub focus: Option<SimFocus>,
    pub pages: Vec<SimPage>,
    /// Kurzschlüsse im jetzigen Schaltzustand (leer: keine)
    pub shorts: Vec<SimShort>,
}

/// Ein Gerät im Bereich oder auf dem Blatt: Zustand und Farbe.
#[derive(Serialize, Clone, Debug)]
pub struct SimDevice {
    pub sym: kxmodel::PlacementId,
    pub page: i64,
    pub tag: String,
    pub state: String,
    /// "spule", "taster", "schutz", "last"
    pub kind: &'static str,
    /// Spule oder Last unter Spannung, Taster betätigt, Schutzgerät ausgelöst
    pub active: bool,
    pub color: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct SimTimer {
    pub sym: kxmodel::PlacementId,
    pub tag: String,
    /// "an" (anzugsverzögert) oder "aus" (abfallverzögert)
    pub kind: &'static str,
    /// "aus", "Zeit läuft", "Kontakte geschaltet", "fällt ab, Zeit läuft"
    pub phase: &'static str,
    pub waiting: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct SimClick {
    /// ein Gerät wurde bedient oder ein Potential gewählt
    pub handled: bool,
    pub message: String,
}

/// Farbe einer Leitung nach dem Namen ihres Potentials (IEC 60445 / EN 60204-1 üblich).
pub fn potential_color(name: &str, id: usize) -> String {
    let parts: Vec<String> = name.split('/').map(|s| s.trim().to_ascii_uppercase()).collect();
    let has = |f: &dyn Fn(&str) -> bool| parts.iter().any(|p| f(p));
    let c: (u8, u8, u8) = if has(&|p| p.starts_with("PE") || p == "PEN") {
        (40, 150, 60)
    } else if has(&|p| p == "N" || p.starts_with("N ")) {
        (30, 100, 220)
    } else if has(&|p| p == "L1") {
        (140, 80, 30)
    } else if has(&|p| p == "L2") {
        (25, 25, 25)
    } else if has(&|p| p == "L3") {
        (130, 130, 130)
    } else if has(&|p| p == "L+" || p.contains("24V") || p.contains("24 V") || p == "+") {
        (210, 40, 40)
    } else if has(&|p| p == "M" || p == "L-" || p == "0V" || p == "0 V" || p == "-") {
        (20, 50, 150)
    } else {
        // unbenannt: eine feste Farbe je Potential, abseits der Normfarben
        const PAL: [(u8, u8, u8); 8] = [(230, 120, 0), (160, 60, 190), (0, 150, 150), (200, 60, 120), (110, 140, 0), (0, 120, 200), (180, 110, 60), (90, 90, 200)];
        PAL[id % PAL.len()]
    };
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

const DEAD: &str = "#bebebe";
const ENERGIZED: &str = "#e8590c";
const FORCED: &str = "#c800a0";
const PRESSED: &str = "#006ee6";
const TRIPPED: &str = "#d63031";
const OFF: &str = "#a0a0a0";
const FINE: &str = "#008c5a";

impl Workspace {
    /// Potentiale des Projekts, zwischengespeichert nach Stand. Ein Einzelblatt hat eines je Netz des Blatts.
    fn sim_potentials(&mut self) -> Result<Arc<Potentials>, String> {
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

    /// Ergebnis der Simulation für den Schaltzustand, zwischengespeichert nach Stand und Zustand. Spulen und Zeitrelais
    /// merken sich ihren Zustand für den nächsten Lauf (haltende Schaltungen halten).
    fn sim_result(&mut self) -> Result<(Arc<Potentials>, Rc<SimResult>), String> {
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

    /// Schema ein- oder ausschalten. Ausschalten vergisst die Wahl des Potentials, nicht den Schaltzustand.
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

    /// Das Potential einer Leitung (Name, Speisung, Blätter) und merken, damit die Ansicht es über alle Blätter zeigt.
    pub fn sim_focus(&mut self, page: i64, obj: ElementId) -> Result<Option<SimFocus>, String> {
        let (pot, r) = self.sim_result()?;
        let Some(id) = pot.of_object(page, obj) else {
            self.doc.chk.sim.focus = None;
            return Ok(None);
        };
        self.doc.chk.sim.focus = Some(id);
        Ok(Some(focus_info(&pot, &r, id)))
    }

    /// Das Potential, das an einem Punkt eines Blatts liegt (Wert für Prüfungen und Oberfläche).
    pub fn sim_potential_at(&mut self, page: i64, x: f64, y: f64, tol: f64) -> Result<Option<SimFocus>, String> {
        let items = self.doc.page_items(page);
        let Some(obj) = crate::base::geometry::hit(&items, [x, y], tol, |_| true) else { return Ok(None) };
        let (pot, r) = self.sim_result()?;
        Ok(pot.of_object(page, obj).map(|id| focus_info(&pot, &r, id)))
    }

    /// Gerät `sym` bedienen: Taster betätigen oder loslassen, Wahlschalter weiterdrehen, Schutzgerät aus/ein; mit
    /// `force` den Kontakt von Hand umschalten. Liefert, ob etwas bedient wurde, und die Meldung (was anzieht und abfällt).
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
                    // Wahlschalter: 0 → 1 → 2 → 0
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

    /// Klick auf das Blatt bei eingeschaltetem Schema: ein Gerät bedienen, sonst das Potential der Leitung wählen.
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

    /// Zeitrelais: die Zeit ist abgelaufen.
    pub fn sim_timer_elapsed(&mut self, coil: kxmodel::PlacementId) -> Result<(), String> {
        self.sim_result()?;
        let cur = self.doc.chk.sim.state.timers.get(&coil).copied().unwrap_or(Phase::Idle);
        self.doc.chk.sim.state.timers.insert(coil, cur.elapsed());
        self.sim_result()?;
        Ok(())
    }

    /// Zeitrelais mit Zustand.
    pub fn sim_timers(&mut self) -> Result<Vec<SimTimer>, String> {
        let (pot, r) = self.sim_result()?;
        let page = self.view.page();
        let mut v: Vec<SimTimer> = r
            .timers
            .iter()
            .filter_map(|(c, ph)| {
                let kind = sim::timer_kind(pot.sym_names.get(c)?)?;
                Some(SimTimer {
                    sym: *c,
                    tag: self.doc.tag(*c, page),
                    kind: if kind == TimerKind::On { "an" } else { "aus" },
                    phase: match ph {
                        Phase::Idle => "aus",
                        Phase::Running => "Zeit läuft",
                        Phase::Active => "Kontakte geschaltet",
                        Phase::Releasing => "fällt ab, Zeit läuft",
                    },
                    waiting: ph.waiting(),
                })
            })
            .collect();
        v.sort_by(|a, b| a.tag.cmp(&b.tag));
        Ok(v)
    }

    /// Färbung aller Blätter: Leitungen nach Potential (lebend = Farbe der Quelle, tot = grau), dazu Geräte unter
    /// Spannung, betätigt, ausgelöst oder erzwungen.
    pub fn sim_view(&mut self) -> Result<SimView, String> {
        if !self.doc.chk.sim.on {
            return Ok(SimView { on: false, gen: self.doc.gen, stable: true, ..Default::default() });
        }
        let (pot, r) = self.sim_result()?;
        let focus = self.doc.chk.sim.focus;
        let state = self.doc.chk.sim.state.clone();
        let mut nums: Vec<i64> = pot.graphs.keys().copied().collect();
        nums.sort();
        let mut pages = Vec::new();
        for page in nums {
            let g = &pot.graphs[&page];
            let model = self.doc.session.as_ref().and_then(|s| s.model(page));
            let mut by_pot: BTreeMap<usize, Vec<ElementId>> = BTreeMap::new();
            for (k, net) in g.nets.iter().enumerate() {
                if let Some(&id) = pot.of_net.get(&(page, k)) {
                    by_pot.entry(id).or_default().extend(net.wires.iter().chain(net.dots.iter()));
                }
            }
            let wires = by_pot
                .into_iter()
                .filter(|(_, objs)| !objs.is_empty())
                .map(|(id, objs)| {
                    let name = pot.name(id);
                    let live: Vec<String> = r.live_names(id).map(|l| l.iter().cloned().collect()).unwrap_or_default();
                    let color = if !live.is_empty() {
                        potential_color(&live.join("/"), id)
                    } else if name.to_ascii_uppercase().contains("PE") {
                        potential_color("PE", id)
                    } else {
                        DEAD.to_string()
                    };
                    SimGroup { pot: id, name, live, color, objs, focus: focus == Some(id) }
                })
                .collect();
            let mut marks: BTreeMap<&'static str, Vec<ElementId>> = BTreeMap::new();
            if let Some(m) = model {
                for d in &m.devices {
                    let Some(id) = d.placement else { continue };
                    let root = sim::root_of(&pot, id);
                    let c = if r.energized.contains(&id) {
                        Some(ENERGIZED)
                    } else if state.forced.contains(&id) {
                        Some(FORCED)
                    } else if state.actuated.contains(&root) {
                        Some(PRESSED)
                    } else if state.tripped.contains(&root) {
                        Some(TRIPPED)
                    } else {
                        None
                    };
                    if let Some(c) = c {
                        marks.entry(c).or_default().extend(d.members.iter().copied());
                    }
                }
            }
            let devices = marks.into_iter().map(|(c, objs)| SimMark { color: c.to_string(), objs }).collect();
            pages.push(SimPage { page, wires, devices });
        }
        let shorts = self.sim_shorts(&pot, &r);
        Ok(SimView { on: true, gen: self.doc.gen, stable: r.stable, focus: focus.map(|id| focus_info(&pot, &r, id)), pages, shorts })
    }

    /// Kurzschlüsse des Ergebnisses mit Leitungen und Klartext.
    fn sim_shorts(&self, pot: &Potentials, r: &SimResult) -> Vec<SimShort> {
        let page_hint = self.view.page();
        r.shorts
            .iter()
            .map(|sh| {
                let mut pages: Vec<SimShortPage> = Vec::new();
                let mut nums: Vec<i64> = pot.graphs.keys().copied().collect();
                nums.sort();
                for page in nums {
                    let mut objs: Vec<ElementId> = Vec::new();
                    for (id, grp) in &r.group {
                        if *grp == sh.group {
                            objs.extend(pot.objects_on(*id, page));
                        }
                    }
                    objs.sort_unstable();
                    objs.dedup();
                    if !objs.is_empty() {
                        pages.push(SimShortPage { page, objs });
                    }
                }
                let contacts: Vec<String> = sh.contacts.iter().map(|(sym, a, b)| format!("{} ({a}–{b})", self.doc.tag(*sym, page_hint))).collect();
                let mut shown: Vec<String> = Vec::new();
                for c in &contacts {
                    if !shown.contains(c) {
                        shown.push(c.clone());
                    }
                }
                let via = if shown.is_empty() { String::new() } else { format!(" über {}", shown.iter().take(4).cloned().collect::<Vec<_>>().join(", ")) };
                SimShort { potentials: sh.potentials.clone(), message: format!("Kurzschluss zwischen {}{via}", sh.potentials.join(" und ")), contacts: shown, pages }
            })
            .collect()
    }

    /// Spulen, Lasten und bediente Geräte eines Blatts, mit `area` (x0, y0, x1, y1) nur die im Bereich.
    pub fn sim_devices(&mut self, page: i64, area: Option<[f64; 4]>) -> Result<Vec<SimDevice>, String> {
        let (pot, r) = self.sim_result()?;
        let state = self.doc.chk.sim.state.clone();
        let Some(m) = self.doc.session.as_ref().and_then(|s| s.model(page)) else { return Ok(vec![]) };
        let mut syms: Vec<kxmodel::PlacementId> = Vec::new();
        for d in &m.devices {
            let Some(id) = d.placement else { continue };
            let pt = d.at;
            let inside = area.map(|b| pt[0] >= b[0] && pt[0] <= b[2] && pt[1] >= b[1] && pt[1] <= b[3]).unwrap_or(true);
            if inside && !syms.contains(&id) {
                syms.push(id);
            }
        }
        let mut v = Vec::new();
        for id in syms {
            let kind = pot.kinds.get(&id).cloned().unwrap_or_default();
            let root = sim::root_of(&pot, id);
            let energized = r.energized.contains(&id);
            let (state_txt, kind_id, active, color): (String, &'static str, bool, &str) = match sim::operator_of(&kind) {
                Some(Operator::Coil) if root == id => (if energized { "Spule angezogen" } else { "Spule abgefallen" }.into(), "spule", energized, if energized { ENERGIZED } else { OFF }),
                Some(Operator::Manual) if root == id => {
                    let pos = state.position.get(&root).copied();
                    let pressed = state.actuated.contains(&root);
                    let txt = match pos {
                        Some(p) => format!("Stellung {p}"),
                        None if pressed => "betätigt".to_string(),
                        None => "Ruhe".to_string(),
                    };
                    let act = pressed || pos.unwrap_or(0) > 0;
                    (txt, "taster", act, if act { PRESSED } else { OFF })
                }
                Some(Operator::Breaker | Operator::Isolator | Operator::Overload) if root == id => {
                    let off = state.tripped.contains(&root);
                    (if off { "aus / ausgelöst" } else { "ein" }.into(), "schutz", off, if off { TRIPPED } else { FINE })
                }
                _ if kind.contains("Ger_H") || kind.contains("Ger_M") || kind.contains("Ger_E") || kind.contains("Ger_Y") => {
                    (if energized { "an" } else { "aus" }.into(), "last", energized, if energized { ENERGIZED } else { OFF })
                }
                _ => continue,
            };
            v.push(SimDevice { sym: id, page, tag: self.doc.tag(root, page), state: state_txt, kind: kind_id, active, color: color.to_string() });
        }
        v.sort_by(|a, b| a.tag.cmp(&b.tag).then(a.state.cmp(&b.state)));
        v.dedup_by(|a, b| a.tag == b.tag && a.state == b.state);
        Ok(v)
    }

    /// Der Bereich der gewählten Objekte: Blatt und Rahmen mit 20 pt Rand (für „Bereich prüfen“).
    pub fn sim_area_of_selection(&mut self) -> Option<(i64, [f64; 4])> {
        if self.view.selection().is_empty() {
            return None;
        }
        let page = self.view.sel_page();
        let items = self.doc.page_items(page);
        let sel: std::collections::HashSet<ElementId> = self.sel_ids().into_iter().collect();
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for it in items.iter() {
            if it.obj.map(|o| sel.contains(&o)).unwrap_or(false) {
                let r = kxsdk::geom::prim_bbox(&it.prim);
                if r[0].is_finite() && r[2].is_finite() && r[0] <= r[2] {
                    b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[2]), b[3].max(r[3])];
                }
            }
        }
        if b[0] > b[2] {
            return None;
        }
        let m = 20.0;
        Some((page, [b[0] - m, b[1] - m, b[2] + m, b[3] + m]))
    }
}

impl Document {
    pub fn sim_on(&self) -> bool {
        self.chk.sim.on
    }

    /// Ausgangszustand: alle Taster los, Sicherungen ein, nichts erzwungen, Zeitrelais aus.
    pub fn sim_reset(&mut self) {
        self.chk.sim.state = SimState::default();
        self.chk.sim.focus = None;
    }

    fn tag(&self, sym: kxmodel::PlacementId, page: i64) -> String {
        self.session.as_ref().map(|s| s.tag_of(sym, page)).unwrap_or_default()
    }
}

fn focus_info(pot: &Potentials, r: &SimResult, id: usize) -> SimFocus {
    let pages: Vec<i64> = pot.pages_of(id).into_iter().filter(|p| !pot.objects_on(id, *p).is_empty()).collect();
    SimFocus { pot: id, name: pot.name(id), live: r.live_names(id).map(|l| l.iter().cloned().collect()).unwrap_or_default(), pages }
}

/// `sim.toggle` (Schema ein- oder ausschalten; Argument `ein`/`aus`, sonst umschalten) und `sim.reset`
/// (Ausgangszustand). Die Befehle ändern das Schema nicht.
pub fn command(w: &mut Workspace, id: &str, arg: Option<&str>) -> CommandOut {
    if w.doc.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if id == "sim.reset" {
        w.doc.sim_reset();
        return out(w, true, "Simulation zurückgesetzt.", vec![]);
    }
    let want = match arg.map(|a| a.trim().to_lowercase()).as_deref() {
        Some("ein" | "an" | "1" | "ja" | "on") => true,
        Some("aus" | "0" | "nein" | "off") => false,
        _ => !w.doc.sim_on(),
    };
    match w.sim_set(want) {
        Ok(()) => out(
            w,
            true,
            if want {
                "Schema eingeschaltet: Klick auf Taster/Schalter betätigt, auf Sicherung/Schutzschalter schaltet aus, Alt+Klick erzwingt einen Kontakt, Klick auf eine Leitung zeigt ihr Potential."
            } else {
                "Schema ausgeschaltet."
            },
            vec![],
        ),
        Err(e) => out(w, false, e, vec![]),
    }
}
