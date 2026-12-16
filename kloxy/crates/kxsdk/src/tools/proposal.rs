//! Open AI proposal: the record of the AI's changes on either store and the gate before accepting (new findings).
//!
//! What the proposal drew, deleted and changed is told by the operations of the record (`kxmodel::ledger::Ledger`); no
//! tool counts it by itself.
//!
//! The proposal lies next to the user's work: per AI tool it holds the change (recorded around every tool). What the
//! user does in between does not belong to it: discarding takes back only the AI's changes, the green and the numbers
//! show only its own.

use crate::standard::drawing::StdFinding;
use kxkxp::store::Project;
use kxmodel::edit::History;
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
}

/// Who made one change of a proposal. The proposal belongs to one task (its owner); a subtask writing into it stays
/// the author of its own changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Author {
    /// the task whose tool ran: the owner itself or one of its subtasks
    pub task: u64,
    /// the agent of that task
    pub agent: String,
    /// the tool the model called; a script or a command with everything it ran inside is one change
    pub tool: String,
}

/// Open AI proposal: the record since its first drawing tool.
pub struct Proposal {
    /// the task that owns the proposal (a subtask writes into the proposal of its lead)
    pub session_id: u64,
    pub agent: String,
    /// the person signed in when the proposal began, who accepts or discards it
    pub person: String,
    /// sheet the agent works on (follows new and copied pages)
    pub page: i64,
    /// the findings at the start
    pub base: Gate,
    /// pages copied in this proposal, old → new: what the original had is not new on the copy
    pub copied: Vec<(i64, i64)>,
    /// the rail sets of the company: a break at one of their potentials on a new sheet has no counterpart yet
    pub rails: Vec<crate::wiring::kits::RailSet>,
    keep: Ledger<Project>,
    /// the author of every step of `keep`, in the same order
    authors: Vec<Author>,
}

impl Proposal {
    /// A proposal from the state of `s`; `base` holds the findings of the gate at the start.
    pub fn new(session_id: u64, agent: String, page: i64, s: &Project, base: Gate) -> Proposal {
        Proposal { session_id, agent, person: String::new(), page, base, copied: Vec::new(), rails: crate::wiring::kits::default_rail_sets(), keep: Ledger::new(s), authors: Vec::new() }
    }

    /// An AI tool of `by` ran (`from` is the state at its start): what it did belongs to the proposal, under its author.
    /// If the state at its start was no longer the one after the AI's last tool, the user worked in between.
    pub fn record(&mut self, from: &<Project as History>::Mark, s: &Project, by: Author) {
        if self.keep.record(from, s) {
            self.authors.push(by);
        }
    }

    /// The author of every change, oldest first (one per [`steps`](Self::steps)).
    pub fn authors(&self) -> &[Author] {
        &self.authors
    }

    /// Who last changed the element `id` on `page`; `None` when no AI tool touched it.
    pub fn author_of(&self, page: i64, id: ElementId) -> Option<&Author> {
        self.keep.steps().iter().zip(&self.authors).rev().find(|(step, _)| kxmodel::edit::Undo::touched(*step).contains(&(page, id))).map(|(_, a)| a)
    }

    /// Did the user work next to the proposal (between the AI tools or since the last one)?
    pub fn user_worked(&self, s: &Project) -> bool {
        self.keep.user_worked(s)
    }

    /// The changes of the AI tools, oldest first.
    pub fn steps(&self) -> &[<Project as History>::Step] {
        self.keep.steps()
    }

    /// The changes of the AI tools, oldest first, handed on (accepting).
    pub fn into_steps(self) -> Vec<<Project as History>::Step> {
        self.keep.into_steps()
    }

    /// Did the sheet exist when the proposal began?
    pub fn had_page(&self, page: i64) -> bool {
        self.keep.had_page(page)
    }

    /// The numbers of the sheets when the proposal began.
    pub fn base_pages(&self) -> Vec<i64> {
        self.keep.base_pages()
    }

    /// What the AI changed so far, as operations (what the user did next to it is not part of it).
    pub fn changes(&self, s: &Project) -> Vec<Change> {
        self.keep.changes(s)
    }

    /// New, deleted and changed elements (a device counts once), new or deleted pages.
    pub fn count(&self, s: &Project) -> Count {
        self.keep.count(s)
    }

    /// From this id on, everything on `page` is new (on a new page: everything).
    pub fn new_from(&self, s: &Project, page: i64) -> ElementId {
        self.keep.new_from(s, page)
    }

    /// [`new_from`](Self::new_from) for the sheet the proposal works on.
    pub fn new_from_in(&self, kloxy: Option<&Project>) -> ElementId {
        kloxy.map(|k| self.new_from(k, self.page)).unwrap_or(ElementId::from_u32(0))
    }

    /// The elements the AI's tools touched: sheet and id, by sheet and then id.
    pub fn touched(&self) -> Vec<(i64, ElementId)> {
        let mut v: Vec<(i64, ElementId)> = self.keep.touched().into_iter().flat_map(|(page, ids)| ids.into_iter().map(move |id| (page, id))).collect();
        v.sort();
        v
    }

    /// What the AI placed new on `page` and is still there (draw green); the user's new things do not belong to it.
    pub fn new_ids(&self, s: &Project, page: i64) -> Vec<ElementId> {
        self.keep.new_ids(s, page)
    }

    /// The AI's changes taken back for a look at the state without them; the state before comes back with
    /// `History::rewind`.
    pub fn take_back_ai(&self, s: &mut Project) -> Option<<Project as History>::Mark> {
        Some(self.keep.take_back(s))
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

    /// Discard: takes back the AI's changes, newest first; what the user did next to them stays. Returns how many pieces
    /// the user changed after the AI (they stay as the user left them).
    pub fn discard(self, s: &mut Project) -> usize {
        self.keep.discard(s)
    }

    /// A proposal the running tool just created, all the way back to the state before (the user cannot have done anything
    /// since).
    pub fn rollback_fresh(self, s: &mut Project) {
        self.keep.rollback(s);
    }
}
