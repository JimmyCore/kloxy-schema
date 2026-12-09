//! Open AI proposal: an open transaction and the gate before accepting (new findings).
//!
//! What the proposal drew, deleted and changed is told by the operations of the transaction
//! (`kxewf::session::Tx::changes`); no tool counts it by itself.
//!
//! The proposal lies next to the user's work: per AI tool it holds the change
//! (`Proposal::ai`, recorded around every tool). What the user does in between does not belong to it: discarding
//! takes back only the AI's changes, the green and the numbers show only its own.

use super::find_symbol;
use kxewf::library::Library;
use kxewf::session::{Delta, Session, Snapshot, Tx};
use kxmodel::op::{self, Change, Count};
use kxmodel::ElementId;
use std::collections::{HashMap, HashSet};

/// Open AI proposal: the transaction since its first drawing tool.
pub struct Proposal {
    pub session_id: u64,
    pub agent: String,
    /// sheet the agent works on (follows new and copied pages)
    pub page: i64,
    /// the open transaction: state before the proposal, changes since
    pub tx: Tx,
    /// consistency and connection findings at the start (text)
    pub base_findings: HashSet<String>,
    /// findings of the company standard at the start: "Regel Blatt n" → number of offending objects
    pub base_standard: HashMap<String, usize>,
    /// pages copied in this proposal, old → new: what the original had is not new on the copy
    pub copied: Vec<(i64, i64)>,
    /// the AI's changes, one per tool, oldest first (without what the user did in between)
    pub ai: Vec<Delta>,
    /// the state after the AI's last tool: if the state differs from it, the user has worked since
    pub last: Option<Snapshot>,
    /// the user worked between two AI tools
    pub user_worked: bool,
}

/// The gate before accepting (plan A2): consistency findings, connection findings (errors and warnings)
/// and, when a company standard exists, the number of deviations per rule and sheet.
pub fn gate_snapshot(s: &mut Session, std: Option<&crate::standard::drawing::Standard>, libs: &[Library]) -> (HashSet<String>, HashMap<String, usize>) {
    let mut set: HashSet<String> = s.check().into_iter().collect();
    if let Ok(f) = s.check_connections() {
        for x in f.into_iter().filter(|x| x.severity != kxewf::session::nets::Severity::Info) {
            set.insert(format!("Verbindung Blatt {}: {}", x.page, x.text));
        }
    }
    let counts = std.map(|st| standard_counts(s, st, libs).0).unwrap_or_default();
    (set, counts)
}

/// Deviations of the standard per "rule sheet": (offending objects, an example text).
fn standard_counts(s: &Session, std: &crate::standard::drawing::Standard, libs: &[Library]) -> (HashMap<String, usize>, HashMap<String, String>) {
    let find = |id: &str| find_symbol(libs, id);
    let (mut n, mut ex) = (HashMap::new(), HashMap::new());
    for f in crate::standard::drawing::check_with(std, s, &find) {
        let key = format!("{} Blatt {}", f.rule.name(), f.page);
        *n.entry(key.clone()).or_default() += f.objs.len().max(1);
        ex.entry(key).or_insert(f.text);
    }
    (n, ex)
}

impl Proposal {
    /// A proposal from the state of `s` (with the starting findings of the gate).
    pub fn new(session_id: u64, agent: String, page: i64, s: &mut Session, std: Option<&crate::standard::drawing::Standard>, libs: &[Library]) -> Proposal {
        let (base_findings, base_standard) = gate_snapshot(s, std, libs);
        Proposal { session_id, agent, page, tx: s.begin(), base_findings, base_standard, copied: Vec::new(), ai: Vec::new(), last: None, user_worked: false }
    }

    /// An AI tool ran (`tx` from its start): what it did belongs to the proposal. If the state at its
    /// start was no longer the one after the AI's last tool, the user worked in between.
    pub fn record(&mut self, tx: &Tx, s: &Session) {
        if self.last.as_ref().is_some_and(|l| !l.same_as(tx.start())) {
            self.user_worked = true;
        }
        let d = tx.delta(s);
        if !d.is_empty() {
            self.ai.push(d);
        }
        self.last = Some(s.snapshot());
    }

    /// Did the user work next to the proposal (between the AI tools or since the last one)?
    pub fn user_worked(&self, s: &Session) -> bool {
        self.user_worked || self.last.as_ref().is_some_and(|l| !s.unchanged_since(l))
    }

    /// Findings of the state without the AI: the AI's changes briefly taken back (newest first, what the user did next to them
    /// stays), checked, then exactly the current state again.
    fn findings_without_ai(&self, s: &mut Session, std: Option<&crate::standard::drawing::Standard>, libs: &[Library]) -> (HashSet<String>, HashMap<String, usize>) {
        let now = s.snapshot();
        for d in self.ai.iter().rev() {
            d.revert(s);
        }
        let base = gate_snapshot(s, std, libs);
        s.restore_exact(now);
        base
    }

    /// What the AI touched, per page.
    fn touched(&self) -> HashMap<i64, HashSet<ElementId>> {
        let mut m: HashMap<i64, HashSet<ElementId>> = HashMap::new();
        for (page, id) in self.ai.iter().flat_map(|d| d.touched()) {
            m.entry(page).or_default().insert(id);
        }
        m
    }

    /// What the AI changed so far, as operations (what the user did next to it is not part of it). An element counts
    /// as the AI's when it or, for a device, one of its parts was touched by an AI tool.
    pub fn changes(&self, s: &Session) -> Vec<Change> {
        let mine = self.touched();
        let none = HashSet::new();
        self.tx
            .changes(s)
            .into_iter()
            .filter_map(|c| match c {
                Change::Page { page, ops } => {
                    let set = mine.get(&page).unwrap_or(&none);
                    let now = s.model(page);
                    let part_of = |id: ElementId| now.as_ref().and_then(|m| m.devices.iter().find(|d| d.id == id)).is_some_and(|d| d.members.iter().any(|x| set.contains(x)));
                    let ops: Vec<op::Op> = ops.into_iter().filter(|o| set.contains(&o.id) || part_of(o.id)).collect();
                    (!ops.is_empty()).then_some(Change::Page { page, ops })
                }
                other => Some(other),
            })
            .collect()
    }

    /// New, deleted and changed elements (a device counts once), new or deleted pages.
    pub fn count(&self, s: &Session) -> Count {
        op::count(&self.changes(s))
    }

    /// From this id on, everything on `page` is new (on a new page: everything).
    pub fn new_from(&self, s: &Session, page: i64) -> ElementId {
        self.tx.new_from(s, page)
    }

    /// What the AI placed new on `page` and is still there (draw green); the user's new things do not belong to it.
    pub fn new_ids(&self, s: &Session, page: i64) -> Vec<ElementId> {
        let from = self.new_from(s, page);
        let mine = self.touched();
        let Some(set) = mine.get(&page) else { return Vec::new() };
        s.doc(page).map(|d| d.ids().into_iter().map(ElementId::from_u32).filter(|i| *i >= from && set.contains(i)).collect()).unwrap_or_default()
    }

    /// Findings the proposal brought; while there are any, accepting is blocked. The comparison is with the
    /// state without the AI: at the start, or, if the user worked next to it, the current state without the changes
    /// of the AI (findings from the user's work do not count). Consistency and connection findings count by text,
    /// deviations from the standard by number per rule and page (fixing a few of many does not count as new).
    pub fn new_findings(&self, s: &mut Session, std: Option<&crate::standard::drawing::Standard>, libs: &[Library]) -> Vec<String> {
        let own;
        let (base_findings, base_standard) = if self.user_worked(s) {
            own = self.findings_without_ai(s, std, libs);
            (&own.0, &own.1)
        } else {
            (&self.base_findings, &self.base_standard)
        };
        let (set, _) = gate_snapshot(s, None, libs);
        // Netzschienen auf einem Blatt, das der Vorschlag neu anlegt: ihre Unterbrechungsstellen haben noch kein Gegenstück
        // (das Folgeblatt fehlt), das sperrt nicht. Auf bestehenden Blättern schon.
        let new_pages: Vec<i64> = s.page_list().into_iter().map(|p| p.0).filter(|n| !self.tx.had_page(*n)).collect();
        let rail_on_new_page = |f: &str| {
            new_pages.iter().any(|n| {
                f.strip_prefix(&format!("Verbindung Blatt {n}: Unterbrechungsstelle "))
                    .and_then(|r| r.strip_suffix(" ohne Gegenstück"))
                    .is_some_and(|pot| crate::wiring::kits::RAIL_SETS.iter().any(|(_, ps)| ps.contains(&pot.trim())))
            })
        };
        // eine Kopie bringt die Befunde ihres Originals mit; ihre Verweise (SPS-Kanäle, Signale) werden erst neu zugeordnet
        let from_copy = |f: &str| {
            self.copied.iter().any(|(o, n)| {
                f.strip_prefix(&format!("Verbindung Blatt {n}: "))
                    .is_some_and(|rest| base_findings.contains(&format!("Verbindung Blatt {o}: {rest}")) || (rest.starts_with("Unterbrechungsstelle ") && rest.ends_with(" ohne Gegenstück")))
            })
        };
        let mut out: Vec<String> = set.into_iter().filter(|f| !base_findings.contains(f) && !rail_on_new_page(f) && !from_copy(f)).collect();
        out.sort();
        if let Some(st) = std {
            let (now, ex) = standard_counts(s, st, libs);
            let mut keys: Vec<&String> = now.keys().collect();
            keys.sort();
            for k in keys {
                let (n, b) = (now[k], base_standard.get(k).copied().unwrap_or(0));
                if n > b {
                    out.push(format!("Standard {k}: {n} statt {b} Abweichungen, z. B. {}", ex.get(k).cloned().unwrap_or_default()));
                }
            }
        }
        out
    }

    /// Discard: takes back the AI's changes, newest first; what the user did next to them stays. Returns how
    /// many pieces the user changed after the AI (they stay as the user left them).
    pub fn discard(self, s: &mut Session) -> usize {
        let kept = self.ai.iter().rev().map(|d| d.revert(s)).sum();
        // was wieder wie zu Beginn ist, ist nicht zu speichern
        self.tx.settle(s);
        kept
    }

    /// A proposal the running tool just created, all the way back to the state before (the user cannot
    /// have done anything since).
    pub fn rollback_fresh(self, s: &mut Session) {
        self.tx.rollback(s);
    }
}
