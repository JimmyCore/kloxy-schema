//! Offener KI-Vorschlag: eine offene Transaktion und das Tor vor dem Übernehmen (neue Befunde).
//!
//! Was der Vorschlag neu gezeichnet, gelöscht und geändert hat, sagen die Operationen der Transaktion
//! (`kxewf::session::Tx::changes`); kein Werkzeug zählt dafür selbst mit.
//!
//! Der Vorschlag liegt neben der Arbeit des Nutzers: Je Werkzeug der KI hält er die Änderung
//! (`Proposal::ai`, aufgezeichnet um jedes Werkzeug herum). Was der Nutzer dazwischen tut, gehört nicht dazu: Verwerfen
//! nimmt nur die Änderungen der KI zurück, das Grün und die Zahlen zeigen nur ihre.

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
    /// die Änderungen der KI, je Werkzeug eine, älteste zuerst (ohne das, was der Nutzer dazwischen tat)
    pub ai: Vec<Delta>,
    /// der Stand nach dem letzten Werkzeug der KI: weicht der Stand davon ab, hat der Nutzer seither gearbeitet
    pub last: Option<Snapshot>,
    /// der Nutzer hat zwischen zwei Werkzeugen der KI gearbeitet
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
    /// Ein Vorschlag ab dem Stand von `s` (Ausgangsbefunde des Tors dazu).
    pub fn new(session_id: u64, agent: String, page: i64, s: &mut Session, std: Option<&crate::standard::drawing::Standard>, libs: &[Library]) -> Proposal {
        let (base_findings, base_standard) = gate_snapshot(s, std, libs);
        Proposal { session_id, agent, page, tx: s.begin(), base_findings, base_standard, copied: Vec::new(), ai: Vec::new(), last: None, user_worked: false }
    }

    /// Ein Werkzeug der KI ist gelaufen (`tx` ab seinem Beginn): was es tat, gehört zum Vorschlag. War der Stand zu seinem
    /// Beginn nicht mehr der nach dem letzten Werkzeug der KI, hat der Nutzer dazwischen gearbeitet.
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

    /// Hat der Nutzer neben dem Vorschlag gearbeitet (zwischen den Werkzeugen der KI oder seit dem letzten)?
    pub fn user_worked(&self, s: &Session) -> bool {
        self.user_worked || self.last.as_ref().is_some_and(|l| !s.unchanged_since(l))
    }

    /// Befunde des Stands ohne die KI: die Änderungen der KI kurz zurückgenommen (neueste zuerst, was der Nutzer daneben
    /// tat, bleibt), geprüft, dann genau der jetzige Stand wieder.
    fn findings_without_ai(&self, s: &mut Session, std: Option<&crate::standard::drawing::Standard>, libs: &[Library]) -> (HashSet<String>, HashMap<String, usize>) {
        let now = s.snapshot();
        for d in self.ai.iter().rev() {
            d.revert(s);
        }
        let base = gate_snapshot(s, std, libs);
        s.restore_exact(now);
        base
    }

    /// Was die KI angefasst hat, je Blatt.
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

    /// Was die KI auf `page` neu gesetzt hat und noch da ist (grün zeichnen); Neues des Nutzers gehört nicht dazu.
    pub fn new_ids(&self, s: &Session, page: i64) -> Vec<ElementId> {
        let from = self.new_from(s, page);
        let mine = self.touched();
        let Some(set) = mine.get(&page) else { return Vec::new() };
        s.doc(page).map(|d| d.ids().into_iter().map(ElementId::from_u32).filter(|i| *i >= from && set.contains(i)).collect()).unwrap_or_default()
    }

    /// Befunde, die der Vorschlag gebracht hat; solange es welche gibt, ist Übernehmen gesperrt. Verglichen wird mit dem
    /// Stand ohne die KI: zu Beginn, oder, wenn der Nutzer daneben gearbeitet hat, der jetzige Stand ohne die Änderungen
    /// der KI (Befunde aus seiner Arbeit zählen nicht). Konsistenz- und Verbindungsbefunde zählen nach Text,
    /// Abweichungen vom Standard nach Zahl je Regel und Blatt (ein paar von vielen behoben zählt nicht als neu).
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

    /// Verwerfen: nimmt die Änderungen der KI zurück, neueste zuerst; was der Nutzer daneben tat, bleibt. Liefert, wie
    /// viele Stücke der Nutzer nach der KI selbst geändert hat (sie bleiben, wie er sie hinterliess).
    pub fn discard(self, s: &mut Session) -> usize {
        let kept = self.ai.iter().rev().map(|d| d.revert(s)).sum();
        // was wieder wie zu Beginn ist, ist nicht zu speichern
        self.tx.settle(s);
        kept
    }

    /// Ein Vorschlag, den das laufende Werkzeug eben angelegt hat, ganz zurück auf den Stand davor (der Nutzer kann
    /// seither nichts getan haben).
    pub fn rollback_fresh(self, s: &mut Session) {
        self.tx.rollback(s);
    }
}
