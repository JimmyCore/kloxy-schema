//! Open AI proposal: the record of the AI's changes on either store and the gate before accepting (new findings).
//!
//! What the proposal drew, deleted and changed is told by the operations of the record (`kxmodel::ledger::Ledger`); no
//! tool counts it by itself.
//!
//! The proposal lies next to the user's work: per AI tool it holds the change (recorded around every tool). What the
//! user does in between does not belong to it: discarding takes back only the AI's changes, the green and the numbers
//! show only its own.

use super::find_symbol;
use crate::standard::drawing::StdFinding;
use kxewf::library::Library;
use kxewf::session::Session;
use kxkxp::store::Project;
use kxmodel::edit::{History, Schematic};
use kxmodel::ledger::Ledger;
use kxmodel::op::{Change, Count};
use kxmodel::ElementId;
use std::collections::{HashMap, HashSet};

/// What the checks before accepting find: consistency and connection findings (text) and, when a company standard
/// exists, the number of deviations per rule and sheet with an example of each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gate {
    /// consistency and connection findings
    pub findings: HashSet<String>,
    /// deviations of the company standard: "Regel Blatt n" → number of offending objects
    pub standard: HashMap<String, usize>,
    /// an example text per "Regel Blatt n"
    pub examples: HashMap<String, String>,
}

impl Gate {
    /// The gate from what the checks found: consistency texts, connection findings (errors and warnings count) and, when
    /// a company standard exists, its deviations.
    pub fn collect(consistency: Vec<String>, connections: Vec<kxmodel::connections::Finding>, standard: Option<Vec<StdFinding>>) -> Gate {
        let mut findings: HashSet<String> = consistency.into_iter().collect();
        for x in connections.into_iter().filter(|x| x.severity != kxmodel::connections::Severity::Info) {
            findings.insert(format!("Verbindung Blatt {}: {}", x.page, x.text));
        }
        let (mut n, mut examples) = (HashMap::new(), HashMap::new());
        for f in standard.into_iter().flatten() {
            let key = format!("{} Blatt {}", f.rule.name(), f.page);
            *n.entry(key.clone()).or_default() += f.objs.len().max(1);
            examples.entry(key).or_insert(f.text);
        }
        Gate { findings, standard: n, examples }
    }

    /// The gate of an EWF project: consistency, connections and, with a standard, its deviations.
    pub fn of_session(s: &mut Session, std: Option<&crate::standard::drawing::Standard>, libs: &[Library]) -> Gate {
        let find = |id: &str| find_symbol(libs, id);
        Gate::collect(s.check(), s.check_connections().unwrap_or_default(), std.map(|st| crate::standard::drawing::check_with(st, s, &find)))
    }
}

/// The record of the proposal on one of the stores.
pub enum Keep {
    Ewf(Box<Ledger<Session>>),
    Kloxy(Box<Ledger<Project>>),
}

/// A store the proposal can lie on: it picks its record out of the proposal.
pub trait Keeps: History + Schematic + Sized + 'static {
    fn ledger(p: &Proposal) -> Option<&Ledger<Self>>;
    fn ledger_mut(p: &mut Proposal) -> Option<&mut Ledger<Self>>;
    fn into_ledger(p: Proposal) -> Option<Ledger<Self>>;
    fn keep(l: Ledger<Self>) -> Keep;
}

impl Keeps for Session {
    fn ledger(p: &Proposal) -> Option<&Ledger<Session>> {
        match &p.keep {
            Keep::Ewf(l) => Some(l),
            Keep::Kloxy(_) => None,
        }
    }

    fn ledger_mut(p: &mut Proposal) -> Option<&mut Ledger<Session>> {
        match &mut p.keep {
            Keep::Ewf(l) => Some(l),
            Keep::Kloxy(_) => None,
        }
    }

    fn into_ledger(p: Proposal) -> Option<Ledger<Session>> {
        match p.keep {
            Keep::Ewf(l) => Some(*l),
            Keep::Kloxy(_) => None,
        }
    }

    fn keep(l: Ledger<Session>) -> Keep {
        Keep::Ewf(Box::new(l))
    }
}

impl Keeps for Project {
    fn ledger(p: &Proposal) -> Option<&Ledger<Project>> {
        match &p.keep {
            Keep::Kloxy(l) => Some(l),
            Keep::Ewf(_) => None,
        }
    }

    fn ledger_mut(p: &mut Proposal) -> Option<&mut Ledger<Project>> {
        match &mut p.keep {
            Keep::Kloxy(l) => Some(l),
            Keep::Ewf(_) => None,
        }
    }

    fn into_ledger(p: Proposal) -> Option<Ledger<Project>> {
        match p.keep {
            Keep::Kloxy(l) => Some(*l),
            Keep::Ewf(_) => None,
        }
    }

    fn keep(l: Ledger<Project>) -> Keep {
        Keep::Kloxy(Box::new(l))
    }
}

/// Open AI proposal: the record since its first drawing tool.
pub struct Proposal {
    pub session_id: u64,
    pub agent: String,
    /// sheet the agent works on (follows new and copied pages)
    pub page: i64,
    /// the findings at the start
    pub base: Gate,
    /// pages copied in this proposal, old → new: what the original had is not new on the copy
    pub copied: Vec<(i64, i64)>,
    /// the rail sets of the company: a break at one of their potentials on a new sheet has no counterpart yet
    pub rails: Vec<crate::wiring::kits::RailSet>,
    keep: Keep,
}

/// The gate before accepting of an EWF project: consistency findings, connection findings (errors and warnings) and,
/// when a company standard exists, the number of deviations per rule and sheet.
pub fn gate_snapshot(s: &mut Session, std: Option<&crate::standard::drawing::Standard>, libs: &[Library]) -> (HashSet<String>, HashMap<String, usize>) {
    let g = Gate::of_session(s, std, libs);
    (g.findings, g.standard)
}

impl Proposal {
    /// A proposal from the state of `s`; `base` holds the findings of the gate at the start.
    pub fn new<S: Keeps>(session_id: u64, agent: String, page: i64, s: &S, base: Gate) -> Proposal {
        Proposal { session_id, agent, page, base, copied: Vec::new(), rails: crate::wiring::kits::default_rail_sets(), keep: S::keep(Ledger::new(s)) }
    }

    /// An AI tool ran (`from` is the state at its start): what it did belongs to the proposal. If the state at its start
    /// was no longer the one after the AI's last tool, the user worked in between.
    pub fn record<S: Keeps>(&mut self, from: &S::Mark, s: &S) {
        if let Some(l) = S::ledger_mut(self) {
            l.record(from, s);
        }
    }

    /// Did the user work next to the proposal (between the AI tools or since the last one)?
    pub fn user_worked<S: Keeps>(&self, s: &S) -> bool {
        S::ledger(self).is_some_and(|l| l.user_worked(s))
    }

    /// The changes of the AI tools, oldest first.
    pub fn steps<S: Keeps>(&self) -> &[S::Step] {
        S::ledger(self).map(|l| l.steps()).unwrap_or_default()
    }

    /// The changes of the AI tools, oldest first, handed on (accepting).
    pub fn into_steps<S: Keeps>(self) -> Vec<S::Step> {
        S::into_ledger(self).map(|l| l.into_steps()).unwrap_or_default()
    }

    /// Did the sheet exist when the proposal began?
    pub fn had_page(&self, page: i64) -> bool {
        match &self.keep {
            Keep::Ewf(l) => l.had_page(page),
            Keep::Kloxy(l) => l.had_page(page),
        }
    }

    /// The numbers of the sheets when the proposal began.
    pub fn base_pages(&self) -> Vec<i64> {
        match &self.keep {
            Keep::Ewf(l) => l.base_pages(),
            Keep::Kloxy(l) => l.base_pages(),
        }
    }

    /// What the AI changed so far, as operations (what the user did next to it is not part of it).
    pub fn changes<S: Keeps>(&self, s: &S) -> Vec<Change> {
        S::ledger(self).map(|l| l.changes(s)).unwrap_or_default()
    }

    /// New, deleted and changed elements (a device counts once), new or deleted pages.
    pub fn count<S: Keeps>(&self, s: &S) -> Count {
        S::ledger(self).map(|l| l.count(s)).unwrap_or_default()
    }

    /// From this id on, everything on `page` is new (on a new page: everything).
    pub fn new_from<S: Keeps>(&self, s: &S, page: i64) -> ElementId {
        S::ledger(self).map(|l| l.new_from(s, page)).unwrap_or(ElementId::from_u32(0))
    }

    /// [`new_from`](Self::new_from) for the sheet the proposal works on, on whichever store is open.
    pub fn new_from_in(&self, session: Option<&Session>, kloxy: Option<&Project>) -> ElementId {
        match (session, kloxy) {
            (Some(s), _) => self.new_from(s, self.page),
            (None, Some(k)) => self.new_from(k, self.page),
            (None, None) => ElementId::from_u32(0),
        }
    }

    /// The elements the AI's tools touched: sheet and id, by sheet and then id.
    pub fn touched<S: Keeps>(&self) -> Vec<(i64, ElementId)> {
        let mut v: Vec<(i64, ElementId)> = S::ledger(self).map(|l| l.touched().into_iter().flat_map(|(page, ids)| ids.into_iter().map(move |id| (page, id))).collect()).unwrap_or_default();
        v.sort();
        v
    }

    /// What the AI placed new on `page` and is still there (draw green); the user's new things do not belong to it.
    pub fn new_ids<S: Keeps>(&self, s: &S, page: i64) -> Vec<ElementId> {
        S::ledger(self).map(|l| l.new_ids(s, page)).unwrap_or_default()
    }

    /// The AI's changes taken back for a look at the state without them; the state before comes back with
    /// `History::rewind`.
    pub fn take_back_ai<S: Keeps>(&self, s: &mut S) -> Option<S::Mark> {
        S::ledger(self).map(|l| l.take_back(s))
    }

    /// Findings the proposal brought; while there are any, accepting is blocked. `now` is the gate of the state now,
    /// `without_ai` the one of the state without the AI when the user worked next to it (else the one at the start counts:
    /// findings from the user's work do not count). `new_pages` are the pages that did not exist at the start.
    /// Consistency and connection findings count by text, deviations from the standard by number per rule and page
    /// (fixing a few of many does not count as new).
    pub fn findings(&self, now: &Gate, without_ai: Option<&Gate>, new_pages: &[i64], with_standard: bool) -> Vec<String> {
        let base = without_ai.unwrap_or(&self.base);
        // Netzschienen auf einem Blatt, das der Vorschlag neu anlegt: ihre Unterbrechungsstellen haben noch kein Gegenstück
        // (das Folgeblatt fehlt), das sperrt nicht. Auf bestehenden Blättern schon.
        let rail_on_new_page = |f: &str| {
            new_pages.iter().any(|n| {
                f.strip_prefix(&format!("Verbindung Blatt {n}: Unterbrechungsstelle "))
                    .and_then(|r| r.strip_suffix(" ohne Gegenstück"))
                    .is_some_and(|pot| crate::wiring::kits::is_rail_potential(&self.rails, pot))
            })
        };
        // eine Kopie bringt die Befunde ihres Originals mit; ihre Verweise (SPS-Kanäle, Signale) werden erst neu zugeordnet
        let from_copy = |f: &str| {
            self.copied.iter().any(|(o, n)| {
                f.strip_prefix(&format!("Verbindung Blatt {n}: "))
                    .is_some_and(|rest| base.findings.contains(&format!("Verbindung Blatt {o}: {rest}")) || (rest.starts_with("Unterbrechungsstelle ") && rest.ends_with(" ohne Gegenstück")))
            })
        };
        let mut out: Vec<String> = now.findings.iter().filter(|f| !base.findings.contains(*f) && !rail_on_new_page(f) && !from_copy(f)).cloned().collect();
        out.sort();
        if with_standard {
            let mut keys: Vec<&String> = now.standard.keys().collect();
            keys.sort();
            for k in keys {
                let (n, b) = (now.standard[k], base.standard.get(k).copied().unwrap_or(0));
                if n > b {
                    out.push(format!("Standard {k}: {n} statt {b} Abweichungen, z. B. {}", now.examples.get(k).cloned().unwrap_or_default()));
                }
            }
        }
        out
    }

    /// [`findings`](Self::findings) for an EWF project: the gate of the state now, and when the user worked next to the
    /// proposal the one of the current state without the AI's changes (briefly taken back, then exactly the current state
    /// again).
    pub fn new_findings(&self, s: &mut Session, std: Option<&crate::standard::drawing::Standard>, libs: &[Library]) -> Vec<String> {
        let without = if self.user_worked(s) {
            let now = self.take_back_ai(s);
            let base = Gate::of_session(s, std, libs);
            if let Some(now) = now {
                s.rewind(now);
            }
            Some(base)
        } else {
            None
        };
        let now = Gate::of_session(s, std, libs);
        let new_pages: Vec<i64> = s.page_list().into_iter().map(|p| p.0).filter(|n| !self.had_page(*n)).collect();
        self.findings(&now, without.as_ref(), &new_pages, std.is_some())
    }

    /// Discard: takes back the AI's changes, newest first; what the user did next to them stays. Returns how many pieces
    /// the user changed after the AI (they stay as the user left them).
    pub fn discard<S: Keeps>(self, s: &mut S) -> usize {
        S::into_ledger(self).map(|l| l.discard(s)).unwrap_or(0)
    }

    /// A proposal the running tool just created, all the way back to the state before (the user cannot have done anything
    /// since).
    pub fn rollback_fresh<S: Keeps>(self, s: &mut S) {
        if let Some(l) = S::into_ledger(self) {
            l.rollback(s);
        }
    }
}
