//! Offener KI-Vorschlag: eine offene Transaktion (Etappe E2.3) und das Tor vor dem Übernehmen (neue Befunde).
//!
//! Was der Vorschlag neu gezeichnet, gelöscht und geändert hat, sagen die Operationen der Transaktion
//! (`msformat::session::Tx::changes`); kein Werkzeug zählt dafür selbst mit.

use super::find_symbol;
use kxmodel::op::{self, Change, Count};
use kxmodel::ElementId;
use msformat::library::Library;
use msformat::session::{Session, Tx};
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
}

/// The gate before accepting (plan A2): consistency findings, connection findings (errors and warnings)
/// and, when a company standard exists, the number of deviations per rule and sheet.
pub fn gate_snapshot(s: &mut Session, std: Option<&crate::standard::Standard>, libs: &[Library]) -> (HashSet<String>, HashMap<String, usize>) {
    let mut set: HashSet<String> = s.check().into_iter().collect();
    if let Ok(f) = s.check_connections() {
        for x in f.into_iter().filter(|x| x.severity != msformat::session::nets::Severity::Info) {
            set.insert(format!("Verbindung Blatt {}: {}", x.page, x.text));
        }
    }
    let counts = std.map(|st| standard_counts(s, st, libs).0).unwrap_or_default();
    (set, counts)
}

/// Deviations of the standard per "rule sheet": (offending objects, an example text).
fn standard_counts(s: &Session, std: &crate::standard::Standard, libs: &[Library]) -> (HashMap<String, usize>, HashMap<String, String>) {
    let find = |id: &str| find_symbol(libs, id);
    let (mut n, mut ex) = (HashMap::new(), HashMap::new());
    for f in crate::standard::check_with(std, s, &find) {
        let key = format!("{} Blatt {}", f.rule.name(), f.page);
        *n.entry(key.clone()).or_default() += f.objs.len().max(1);
        ex.entry(key).or_insert(f.text);
    }
    (n, ex)
}

impl Proposal {
    /// Everything the proposal changed so far, as operations.
    pub fn changes(&self, s: &Session) -> Vec<Change> {
        self.tx.changes(s)
    }

    /// New, deleted and changed elements (a device counts once), new or deleted pages.
    pub fn count(&self, s: &Session) -> Count {
        op::count(&self.changes(s))
    }

    /// From this id on, everything on `page` is new (on a new page: everything).
    pub fn new_from(&self, s: &Session, page: i64) -> ElementId {
        self.tx.new_from(s, page)
    }

    /// Findings that did not exist before the proposal; accepting is blocked while there are some.
    /// Consistency and connection findings count by text, standard deviations by number per rule and sheet
    /// (fixing a few of many does not count as new).
    pub fn new_findings(&self, s: &mut Session, std: Option<&crate::standard::Standard>, libs: &[Library]) -> Vec<String> {
        let (set, _) = gate_snapshot(s, None, libs);
        // Netzschienen auf einem Blatt, das der Vorschlag neu anlegt: ihre Unterbrechungsstellen haben noch kein Gegenstück
        // (das Folgeblatt fehlt), das sperrt nicht. Auf bestehenden Blättern schon.
        let new_pages: Vec<i64> = s.page_list().into_iter().map(|p| p.0).filter(|n| !self.tx.had_page(*n)).collect();
        let rail_on_new_page = |f: &str| {
            new_pages.iter().any(|n| {
                f.strip_prefix(&format!("Verbindung Blatt {n}: Unterbrechungsstelle "))
                    .and_then(|r| r.strip_suffix(" ohne Gegenstück"))
                    .is_some_and(|pot| crate::kits::RAIL_SETS.iter().any(|(_, ps)| ps.contains(&pot.trim())))
            })
        };
        // eine Kopie bringt die Befunde ihres Originals mit; ihre Verweise (SPS-Kanäle, Signale) werden erst neu zugeordnet
        let from_copy = |f: &str| {
            self.copied.iter().any(|(o, n)| {
                f.strip_prefix(&format!("Verbindung Blatt {n}: "))
                    .is_some_and(|rest| self.base_findings.contains(&format!("Verbindung Blatt {o}: {rest}")) || (rest.starts_with("Unterbrechungsstelle ") && rest.ends_with(" ohne Gegenstück")))
            })
        };
        let mut out: Vec<String> = set.into_iter().filter(|f| !self.base_findings.contains(f) && !rail_on_new_page(f) && !from_copy(f)).collect();
        out.sort();
        if let Some(st) = std {
            let (now, ex) = standard_counts(s, st, libs);
            let mut keys: Vec<&String> = now.keys().collect();
            keys.sort();
            for k in keys {
                let (n, b) = (now[k], self.base_standard.get(k).copied().unwrap_or(0));
                if n > b {
                    out.push(format!("Standard {k}: {n} statt {b} Abweichungen, z. B. {}", ex.get(k).cloned().unwrap_or_default()));
                }
            }
        }
        out
    }

    /// Throws the proposal away: the document is exactly as it was before.
    pub fn restore(self, s: &mut Session) {
        self.tx.rollback(s);
    }
}
