//! "Schema einschalten": a simple switching simulation on top of the
//! potentials ([`super::nets`]).
//!
//! * Sources are potentials named by interruption points: L1, L2, L3, L, L+,
//!   24V, + (phase side) and N, 0V, M, L-, − (return side). PE carries no
//!   current.
//! * Contact type: from the library name of the symbol ("Schliesser",
//!   "Öffner", "Umschalter", "Hauptkontakt", "Schaltglied NC"), else from the
//!   connection numbers (IEC 60947: x1–x2 / x5–x6 break, x3–x4 / x7–x8 make,
//!   single digit 1–2, 3–4, 5–6 main poles). EWF's own kind letters
//!   are not used: in the sample `LKon_NC` is a make contact ("Schliesser").
//! * Who operates a contact: the root of its master chain (contact →
//!   auxiliary block → coil, contact → cross reference block → switch).
//!   Coils (`…Kon_K`) by their state; protective devices (`…_Q`, `…_F`)
//!   are switched on (main poles closed; aux contacts of a circuit breaker
//!   actuated while on, those of an overload relay only when tripped);
//!   everything else (push buttons, switches, sensors) by hand.
//! * A contact can be forced to the other state by hand (`forced`).
//! * Coils and loads (`…Ger_M/H/E/R/Y`) are energized when their
//!   connections see a phase and a return (or two different phases).
//! * Coil states are iterated to a fixed point starting from the previous
//!   state, so self-holding circuits keep holding.

use super::nets::Potentials;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Kind of a time relay, from the library name of its coil
/// ("Relais Ausschaltv." = off-delay, "Einschaltverzögert" = on-delay).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerKind {
    /// contacts switch after the delay once the coil is energized
    On,
    /// contacts switch at once and fall back after the delay when the coil drops
    Off,
}

pub fn timer_kind(name: &str) -> Option<TimerKind> {
    let n = name.to_lowercase();
    if n.contains("ausschaltv") || n.contains("abfallv") || n.contains("ausschaltverz") {
        Some(TimerKind::Off)
    } else if n.contains("einschaltv") || n.contains("anzugsv") || n.contains("anzugv") {
        Some(TimerKind::On)
    } else {
        None
    }
}

/// Where a time relay is in its cycle. The delay itself is not counted:
/// the user lets the time run out (`Running`/`Releasing` → next state).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    /// on-delay: coil energized, time running, contacts not yet switched
    Running,
    /// contacts switched
    Active,
    /// off-delay: coil dropped, time running, contacts still switched
    Releasing,
}

impl Phase {
    /// The time is up.
    pub fn elapsed(self) -> Phase {
        match self {
            Phase::Running => Phase::Active,
            Phase::Releasing => Phase::Idle,
            p => p,
        }
    }

    pub fn waiting(self) -> bool {
        matches!(self, Phase::Running | Phase::Releasing)
    }
}

/// Side of a source potential.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    Phase,
    Return,
}

/// Classifies a potential name.
pub fn source_side(name: &str) -> Option<Side> {
    let n = name.trim().to_ascii_uppercase().replace(' ', "");
    match n.as_str() {
        "L1" | "L2" | "L3" | "L" | "L+" | "+" | "24V" | "+24V" | "24VDC" | "230V" | "24VAC" | "P" => Some(Side::Phase),
        "N" | "0V" | "M" | "L-" | "-" | "0VDC" | "0VAC" => Some(Side::Return),
        _ => None,
    }
}

/// Inputs of the simulation, kept by the editor between runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SimState {
    /// manually operated devices that are pressed / switched (root symbols)
    pub actuated: HashSet<kxmodel::PlacementId>,
    /// protective devices that are off / tripped
    pub tripped: HashSet<kxmodel::PlacementId>,
    /// contacts forced to the other state
    pub forced: HashSet<kxmodel::PlacementId>,
    /// position of selector switches (1-0-2): 0 = middle, 1, 2
    pub position: HashMap<kxmodel::PlacementId, u8>,
    /// coils energized after the last run
    pub coils_on: HashSet<kxmodel::PlacementId>,
    /// state of the time relays (by coil)
    pub timers: HashMap<kxmodel::PlacementId, Phase>,
}

/// A short circuit: sources of different potentials (a phase and a return, or two phases) are joined by closed contacts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Short {
    /// group (as in [`SimResult::group`]) in which the sources meet
    pub group: usize,
    /// names of the sources that meet, e.g. {"L+", "0V"}
    pub potentials: Vec<String>,
    /// closed contact paths inside the group: (sym, from, to)
    pub contacts: Vec<(kxmodel::PlacementId, String, String)>,
}

/// Sources in one group that must never meet: a phase side and a return side, or two different phases L1/L2/L3.
pub fn is_short(names: &BTreeSet<String>) -> bool {
    let norm = |n: &String| n.trim().to_ascii_uppercase().replace(' ', "");
    let phase = names.iter().any(|n| source_side(n) == Some(Side::Phase));
    let ret = names.iter().any(|n| source_side(n) == Some(Side::Return));
    let ac: BTreeSet<String> = names.iter().map(norm).filter(|n| matches!(n.as_str(), "L1" | "L2" | "L3")).collect();
    (phase && ret) || ac.len() >= 2
}

/// Result of a run.
#[derive(Clone, Debug, Default)]
pub struct SimResult {
    /// group of every potential after closing the contacts
    pub group: HashMap<usize, usize>,
    /// source names reaching each group, e.g. {"L1"} or {"N"}
    pub live: HashMap<usize, BTreeSet<String>>,
    /// energized coils and loads
    pub energized: HashSet<kxmodel::PlacementId>,
    pub coils_on: HashSet<kxmodel::PlacementId>,
    pub timers: HashMap<kxmodel::PlacementId, Phase>,
    /// false if the coils kept switching (oscillating circuit)
    pub stable: bool,
    /// closed contact paths: (sym, from, to, potential a, potential b)
    pub closed: Vec<(kxmodel::PlacementId, String, String, usize, usize)>,
    /// short circuits: groups in which a phase and a return (or two phases) are joined
    pub shorts: Vec<Short>,
}

impl SimResult {
    /// Source names on potential `pot` (None = de-energized).
    pub fn live_names(&self, pot: usize) -> Option<&BTreeSet<String>> {
        self.live.get(self.group.get(&pot)?)
    }
}

/// How a device is operated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Coil,
    Breaker,
    Overload,
    /// fuse, disconnector: main poles closed unless switched off
    Isolator,
    Manual,
}

/// Kind parts: prefix letter, group ("Kon", "Ger" …), letter after '_'.
fn parts(kind: &str) -> (char, &str, &str) {
    let k = kind.trim();
    let pre = k.chars().next().unwrap_or(' ');
    let rest = k.get(1..).unwrap_or("");
    let (grp, letter) = rest.split_once('_').unwrap_or((rest, ""));
    (pre, grp, letter)
}

pub fn operator_of(kind: &str) -> Option<Operator> {
    let (_, g, l) = parts(kind);
    match (g, l) {
        ("Kon", "K") => Some(Operator::Coil),
        ("Kon", "Q") => Some(Operator::Breaker),
        ("Kon", "F") => Some(Operator::Overload),
        ("Ger", "Q") | ("Ger", "F") => Some(Operator::Isolator),
        ("Kon", _) | ("Ger", "B") | ("Ger", "S") => Some(Operator::Manual),
        _ => None,
    }
}

fn is_coil(kind: &str) -> bool {
    operator_of(kind) == Some(Operator::Coil)
}

fn is_load(kind: &str) -> bool {
    let (_, g, l) = parts(kind);
    g == "Ger" && matches!(l, "M" | "H" | "E" | "R" | "Y")
}

/// Contact type from the library name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Named {
    Make,
    Break,
    Change,
    Main,
    Unknown,
}

fn named(name: &str) -> Named {
    let l = name.to_lowercase();
    if l.contains("umschalt") || l.contains("wechsler") {
        Named::Change
    } else if l.contains("ffner") || l.ends_with(" nc") || l.contains("öffn") {
        Named::Break
    } else if l.contains("schliess") || l.contains("schließ") || l.ends_with(" no") {
        Named::Make
    } else if l.contains("hauptkontakt") {
        Named::Main
    } else {
        Named::Unknown
    }
}

/// Contact paths of a symbol: (pin a, pin b, normally open?, main pole?).
pub fn paths(names: &[String], lib_name: &str) -> Vec<(usize, usize, bool, bool)> {
    let num: Vec<Option<u32>> = names.iter().map(|n| n.trim().parse::<u32>().ok()).collect();
    match named(lib_name) {
        Named::Make | Named::Break if names.len() == 2 => return vec![(0, 1, named(lib_name) == Named::Make, false)],
        Named::Change if names.len() == 3 => {
            // common: units digit 1 or 5; NC partner x2 / x6, NO partner x4 / x8
            if let Some(c) = (0..3).find(|i| matches!(num[*i].map(|n| n % 10), Some(1) | Some(5))) {
                let mut v = Vec::new();
                for i in (0..3).filter(|i| *i != c) {
                    match num[i].map(|n| n % 10) {
                        Some(2) | Some(6) => v.push((c, i, false, false)),
                        Some(4) | Some(8) => v.push((c, i, true, false)),
                        _ => {}
                    }
                }
                return v;
            }
        }
        _ => {}
    }
    let mut v = Vec::new();
    for i in 0..names.len() {
        for j in 0..names.len() {
            if i == j {
                continue;
            }
            let (Some(a), Some(b)) = (num[i], num[j]) else { continue };
            if a < 10 && b < 10 {
                if a % 2 == 1 && b == a + 1 {
                    v.push((i, j, true, true));
                }
                continue;
            }
            if a / 10 != b / 10 {
                continue;
            }
            match (a % 10, b % 10) {
                (1, 2) | (5, 6) => v.push((i, j, false, false)),
                (3, 4) | (7, 8) => v.push((i, j, true, false)),
                (1, 4) if !num.contains(&Some(a + 2)) => v.push((i, j, true, false)),
                (5, 8) if !num.contains(&Some(a + 2)) => v.push((i, j, true, false)),
                _ => {}
            }
        }
    }
    v
}

/// Root of the master chain (contact → block → coil).
pub fn root_of(pot: &Potentials, sym: kxmodel::PlacementId) -> kxmodel::PlacementId {
    let mut s = sym;
    for _ in 0..6 {
        match pot.masters.get(&s) {
            Some(&m) if m != s && pot.kinds.contains_key(&m) => s = m,
            _ => break,
        }
    }
    s
}

struct Dsu(Vec<usize>);
impl Dsu {
    fn find(&mut self, x: usize) -> usize {
        let mut r = x;
        while self.0[r] != r {
            r = self.0[r];
        }
        self.0[x] = r;
        r
    }
    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.0[a.max(b)] = a.min(b);
        }
    }
}

/// Runs the simulation.
pub fn simulate(pot: &Potentials, state: &SimState) -> SimResult {
    let ids: Vec<usize> = pot.of_net.values().copied().collect::<BTreeSet<_>>().into_iter().collect();
    let idx: HashMap<usize, usize> = ids.iter().enumerate().map(|(i, p)| (*p, i)).collect();
    let pot_of = |page: i64, net: usize| pot.of_net.get(&(page, net)).and_then(|p| idx.get(p)).copied();
    let mut syms: Vec<kxmodel::PlacementId> = pot.sym_pins.keys().copied().collect();
    syms.sort();
    // static part: paths and their operator per symbol
    struct Path {
        sym: kxmodel::PlacementId,
        a: usize,
        b: usize,
        no: bool,
        main: bool,
        op: kxmodel::PlacementId,
        how: Operator,
        /// selector switch: closed in this position
        pos: Option<u8>,
        /// names of the two connections of the path
        na: String,
        nb: String,
    }
    let mut all: Vec<Path> = Vec::new();
    for &s in &syms {
        let kind = pot.kinds.get(&s).map(|k| k.as_str()).unwrap_or("");
        if kind.contains("Kle") || kind.contains("Kab") || kind.to_ascii_lowercase().contains("abb") || is_coil(kind) || is_load(kind) {
            continue;
        }
        let op = root_of(pot, s);
        let Some(how) = operator_of(pot.kinds.get(&op).map(|k| k.as_str()).unwrap_or(kind)) else { continue };
        let pins = &pot.sym_pins[&s];
        let names: Vec<String> = pins.iter().map(|p| p.2.clone()).collect();
        let lib = pot.sym_names.get(&s).map(|n| n.as_str()).unwrap_or("");
        // selector switch (1-0-2): three connections, first = common,
        // second = position 1, third = position 2
        if how == Operator::Manual && names.len() == 3 && parts(kind).2 == "S" {
            // each pole (symbol) of the switch belongs to one position, in
            // the order of the symbols: first pole = position 1, second = 2
            let ordinal = syms.iter().filter(|o| **o < s && root_of(pot, **o) == op && pot.sym_pins[*o].len() == 3 && parts(pot.kinds.get(*o).map(|k| k.as_str()).unwrap_or("")).2 == "S").count();
            let pos = (ordinal as u8 + 1).min(2);
            for b in [1usize, 2] {
                if let (Some(x), Some(y)) = (pot_of(pins[0].0, pins[0].1), pot_of(pins[b].0, pins[b].1)) {
                    all.push(Path { sym: s, a: x, b: y, no: true, main: false, op, how, pos: Some(pos), na: pins[0].2.clone(), nb: pins[b].2.clone() });
                }
            }
            continue;
        }
        let mut ps = paths(&names, lib);
        if ps.is_empty() && names.len() == 2 {
            // two connections without known numbering (e.g. "N"/"N" of a
            // neutral disconnector): one path, a main pole for protective
            // devices and isolators, else a make contact
            ps.push((0, 1, true, matches!(how, Operator::Isolator | Operator::Breaker | Operator::Overload)));
        }
        for (a, b, no, main) in ps {
            let (Some(x), Some(y)) = (pot_of(pins[a].0, pins[a].1), pot_of(pins[b].0, pins[b].1)) else { continue };
            all.push(Path { sym: s, a: x, b: y, no, main, op, how, pos: None, na: pins[a].2.clone(), nb: pins[b].2.clone() });
            let _ = (a, b);
        }
    }
    // sources: per name the potential that appears first (the supply at the
    // start of the schema); later potentials with the same name are fed
    // through fuses / switches and are live only when connected
    let mut first_page: HashMap<usize, i64> = HashMap::new();
    for ((pg, _), p) in &pot.of_net {
        let e = first_page.entry(*p).or_insert(*pg);
        *e = (*e).min(*pg);
    }
    let mut by_name: HashMap<String, (i64, usize)> = HashMap::new();
    let mut named_pots: Vec<(&usize, &BTreeSet<String>)> = pot.names.iter().collect();
    named_pots.sort_by_key(|(p, _)| **p);
    for (p, names) in named_pots {
        for n in names {
            if source_side(n).is_none() {
                continue;
            }
            let fp = first_page.get(p).copied().unwrap_or(i64::MAX);
            let e = by_name.entry(n.clone()).or_insert((fp, *p));
            if fp < e.0 {
                *e = (fp, *p);
            }
        }
    }
    let sources: Vec<(String, usize)> = by_name.into_iter().filter_map(|(n, (_, p))| Some((n, *idx.get(&p)?))).collect();
    let mut coils_on = state.coils_on.clone();
    // time relays: coils whose library name says so
    let timer_kinds: HashMap<kxmodel::PlacementId, TimerKind> =
        syms.iter().filter(|s| is_coil(pot.kinds.get(s).map(|k| k.as_str()).unwrap_or(""))).filter_map(|s| Some((*s, timer_kind(pot.sym_names.get(s)?)?))).collect();
    let mut phases: HashMap<kxmodel::PlacementId, Phase> = timer_kinds.keys().map(|c| (*c, state.timers.get(c).copied().unwrap_or(Phase::Idle))).collect();
    let mut out = SimResult::default();
    let mut stable = false;
    for _round in 0..30 {
        let mut dsu = Dsu((0..ids.len()).collect());
        let mut closed_list = Vec::new();
        for p in &all {
            let mut closed = match p.how {
                _ if p.pos.is_some() => state.position.get(&p.op).copied().unwrap_or(0) == p.pos.unwrap_or(0),
                Operator::Coil => {
                    let actuated = match timer_kinds.get(&p.op) {
                        Some(TimerKind::On) => phases.get(&p.op) == Some(&Phase::Active),
                        Some(TimerKind::Off) => matches!(phases.get(&p.op), Some(Phase::Active) | Some(Phase::Releasing)),
                        None => coils_on.contains(&p.op),
                    };
                    actuated == p.no
                }
                Operator::Breaker | Operator::Overload | Operator::Isolator => {
                    let off = state.tripped.contains(&p.op);
                    if p.main || p.how == Operator::Isolator {
                        !off
                    } else {
                        let actuated = if p.how == Operator::Breaker { !off } else { off };
                        actuated == p.no
                    }
                }
                Operator::Manual => state.actuated.contains(&p.op) == p.no,
            };
            if state.forced.contains(&p.sym) {
                closed = !closed;
            }
            if closed {
                dsu.union(p.a, p.b);
                closed_list.push((p.sym, p.na.clone(), p.nb.clone(), ids[p.a], ids[p.b]));
            }
        }
        let mut live: HashMap<usize, BTreeSet<String>> = HashMap::new();
        for (n, i) in &sources {
            let r = dsu.find(*i);
            live.entry(r).or_default().insert(n.clone());
        }
        // short circuits: sources of different potentials in one group
        let group: HashMap<usize, usize> = ids.iter().enumerate().map(|(i, p)| (*p, dsu.find(i))).collect();
        let mut shorts: Vec<Short> = live
            .iter()
            .filter(|(_, names)| is_short(names))
            .map(|(root, names)| Short {
                group: *root,
                potentials: names.iter().cloned().collect(),
                contacts: closed_list.iter().filter(|c| group.get(&c.3) == Some(root)).map(|c| (c.0, c.1.clone(), c.2.clone())).collect(),
            })
            .collect();
        shorts.sort_by_key(|s| s.group);
        let short_roots: HashSet<usize> = shorts.iter().map(|s| s.group).collect();
        let mut energized: HashSet<kxmodel::PlacementId> = HashSet::new();
        for &s in &syms {
            let kind = pot.kinds.get(&s).map(|k| k.as_str()).unwrap_or("");
            if !is_coil(kind) && !is_load(kind) {
                continue;
            }
            // a coil or load needs its connections on different potentials: a phase on one side, a return (or another
            // phase) on the other. Both on the same group (or in a short circuit) is no voltage across it.
            let mut sides: Vec<(usize, BTreeSet<String>, bool)> = Vec::new();
            for (pg, net, _) in &pot.sym_pins[&s] {
                let Some(i) = pot_of(*pg, *net) else { continue };
                let root = dsu.find(i);
                if short_roots.contains(&root) || sides.iter().any(|x| x.0 == root) {
                    continue;
                }
                if let Some(ns) = live.get(&root) {
                    let ph: BTreeSet<String> = ns.iter().filter(|n| source_side(n) == Some(Side::Phase)).cloned().collect();
                    let ret = ns.iter().any(|n| source_side(n) == Some(Side::Return));
                    sides.push((root, ph, ret));
                }
            }
            let on = sides.iter().enumerate().any(|(a, x)| sides.iter().enumerate().any(|(b, y)| a != b && ((!x.1.is_empty() && y.2) || x.1.iter().any(|p| y.1.iter().any(|q| p != q)))));
            if on {
                energized.insert(s);
            }
        }
        let new_coils: HashSet<kxmodel::PlacementId> = energized.iter().copied().filter(|s| is_coil(pot.kinds.get(s).map(|k| k.as_str()).unwrap_or(""))).collect();
        // time relays follow their coil
        let mut new_phases = phases.clone();
        for (c, kind) in &timer_kinds {
            let on = new_coils.contains(c);
            let cur = phases.get(c).copied().unwrap_or(Phase::Idle);
            let next = match (kind, on) {
                (TimerKind::On, true) => {
                    if cur == Phase::Idle {
                        Phase::Running
                    } else {
                        cur
                    }
                }
                (TimerKind::On, false) => Phase::Idle,
                (TimerKind::Off, true) => Phase::Active,
                (TimerKind::Off, false) => {
                    if cur == Phase::Active {
                        Phase::Releasing
                    } else {
                        cur
                    }
                }
            };
            new_phases.insert(*c, next);
        }
        let done = new_coils == coils_on && new_phases == phases;
        coils_on = new_coils;
        phases = new_phases;
        out = SimResult { group, live, energized, coils_on: coils_on.clone(), timers: phases.clone(), stable: false, closed: closed_list, shorts };
        if done {
            stable = true;
            break;
        }
    }
    out.stable = stable;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_paths() {
        let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(paths(&n(&["13", "14"]), ""), vec![(0, 1, true, false)]);
        assert_eq!(paths(&n(&["21", "22"]), ""), vec![(0, 1, false, false)]);
        assert_eq!(paths(&n(&["1", "2", "3", "4", "5", "6"]), "Hauptkontakt 3-pol."), vec![(0, 1, true, true), (2, 3, true, true), (4, 5, true, true)]);
        assert_eq!(paths(&n(&["95", "96", "97", "98"]), ""), vec![(0, 1, false, false), (2, 3, true, false)]);
        assert_eq!(paths(&n(&["A1", "A2"]), ""), vec![]);
        // the name wins over unusual numbers
        assert_eq!(paths(&n(&["2", "1"]), "Schalter Schliesser"), vec![(0, 1, true, false)]);
        assert_eq!(paths(&n(&["11", "12"]), "Schaltglied NC"), vec![(0, 1, false, false)]);
        assert_eq!(paths(&n(&["15", "18", "16"]), "Umschalter ausschaltverz."), vec![(0, 1, true, false), (0, 2, false, false)]);
        assert_eq!(source_side("L1"), Some(Side::Phase));
        assert_eq!(source_side("N"), Some(Side::Return));
        assert_eq!(source_side("PE"), None);
    }
}
