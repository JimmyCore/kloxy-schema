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
    /// Fail closed when a required evaluator has no result, even on both sides of the comparison.
    pub unavailable: Vec<String>,
    pub connections: HashMap<(kxmodel::norm::RuleId, i64, Option<kxmodel::ElementId>), String>,
    pub deviations: HashMap<(crate::standard::drawing::StdRule, i64, Option<kxmodel::ElementId>), String>,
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
        let mut ids = HashMap::new();
        let mut deviations = HashMap::new();
        for x in connections.into_iter().filter(|x| x.severity != kxmodel::connections::Severity::Info) {
            let text = format!("Verbindung Blatt {}: {}", x.page, x.text);
            for object in x.objs.iter().copied().map(Some).chain(x.objs.is_empty().then_some(None)) {
                ids.insert((x.rule, x.page, object), text.clone());
            }
            findings.insert(text);
        }
        let (mut n, mut examples) = (HashMap::new(), HashMap::new());
        for f in standard.into_iter().flatten() {
            let key = format!("{} Blatt {}", f.rule.name(), f.page);
            for object in f.objs.iter().copied().map(Some).chain(f.objs.is_empty().then_some(None)) {
                deviations.insert((f.rule, f.page, object), f.text.clone());
            }
            *n.entry(key.clone()).or_default() += f.objs.len().max(1);
            examples.entry(key).or_insert(f.text);
        }
        Gate { findings, standard: n, examples, connections: ids, deviations, unavailable: Vec::new() }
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

/// Minimum authority to recheck before applying an edit. Never retain script bodies or arbitrary arguments.
#[derive(Debug, PartialEq)]
pub struct EditAuthority {
    pub task: u64,
    pub agent: u64,
    pub parent: Option<u64>,
    pub area: Option<[f64; 4]>,
    pub tool: String,
    pub command: Option<String>,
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
    /// Scoped planning baseline captured before drawing, including an unplanned plant.
    pub planning: std::collections::BTreeMap<String, (kxproject::Id<kxproject::Plant>, Option<String>)>,
    pub required_parts: std::collections::BTreeMap<String, Vec<(crate::plant::generate::Origin, String)>>,
    pub expectations: Vec<ExpectedDevice>,
    pub point_edits: Vec<kxproject::points::Change>,
    pub authorities: Vec<EditAuthority>,
    /// Project settings require a manual decision, including changes from delegated tasks and scripts.
    pub settings: std::collections::BTreeMap<String, crate::settings::Proposal>,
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
        Proposal {
            session_id,
            agent,
            person: String::new(),
            page,
            base,
            planning: Default::default(),
            required_parts: Default::default(),
            expectations: Vec::new(),
            point_edits: Vec::new(),
            authorities: Vec::new(),
            settings: Default::default(),
            copied: Vec::new(),
            rails: crate::wiring::kits::default_rail_sets(),
            keep: Ledger::new(s),
            authors: Vec::new(),
        }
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
        now.append_differences(base, with_standard, &mut out, |text| rail_on_new_page(text) || from_copy(text));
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

impl Gate {
    fn append_differences(&self, base: &Self, with_standard: bool, out: &mut Vec<String>, except: impl Fn(&str) -> bool) {
        let now = self;
        out.extend(now.unavailable.iter().cloned());
        out.extend(base.unavailable.iter().map(|s| format!("Ausgangszustand · {s}")));
        for (identity, text) in &now.connections {
            if !base.connections.contains_key(identity) && !except(text) {
                out.push(text.clone());
            }
        }
        out.sort();
        out.dedup();
        if with_standard {
            let mut replaced = Vec::new();
            for ((rule, page, id), text) in &now.deviations {
                let key = format!("{} Blatt {}", rule.name(), page);
                if !base.deviations.contains_key(&(*rule, *page, *id)) && now.standard.get(&key) <= base.standard.get(&key) {
                    replaced.push(format!("Standard {key} · neues betroffenes Objekt {id:?} · {text}"));
                }
            }
            replaced.sort();
            out.extend(replaced);
            let mut keys: Vec<&String> = now.standard.keys().collect();
            keys.sort();
            for k in keys {
                let (n, b) = (now.standard[k], base.standard.get(k).copied().unwrap_or(0));
                if n > b {
                    out.push(format!("Standard {k}: {n} statt {b} Abweichungen, z. B. {}", now.examples.get(k).cloned().unwrap_or_default()));
                }
            }
        }
    }
}

#[cfg(test)]
mod engineering_identity_tests {
    use super::*;
    use crate::standard::drawing::StdRule;

    #[test]
    fn replacing_a_violation_at_equal_count_and_a_missing_evaluator_block() {
        let gate = |id| Gate::collect(vec![], vec![], Some(vec![StdFinding { page: 104, rule: StdRule::Grid, objs: vec![ElementId::from_u32(id)], text: "Raster".into(), at: None, fix: None }]));
        let base = gate(1);
        let mut reasons = Vec::new();
        gate(1).append_differences(&base, true, &mut reasons, |_| false);
        assert!(reasons.is_empty());
        gate(2).append_differences(&base, true, &mut reasons, |_| false);
        assert_eq!(reasons.len(), 1);
        let mut missing = gate(1);
        missing.unavailable.push("Prüfung fehlt".into());
        reasons.clear();
        missing.append_differences(&base, true, &mut reasons, |_| false);
        assert_eq!(reasons, ["Prüfung fehlt"]);
    }
}

/// Exact named endpoints keep a swapped destination visible even when both nets have the same size.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, schemars::JsonSchema, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub page: i64,
    pub tag: String,
    pub pin: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, schemars::JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ExpectedDevice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub article: Option<String>,
    pub source: String,
    pub page: i64,
    pub tag: String,
    pub symbol: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub at: Option<[f64; 2]>,
    /// Complete destination list for each specified pin, including the empty list.
    #[serde(default)]
    pub links: std::collections::BTreeMap<String, Vec<Endpoint>>,
    #[serde(default)]
    pub forbidden: std::collections::BTreeMap<String, Vec<Endpoint>>,
    /// Data point to assigned module and channel.
    #[serde(default)]
    pub assignments: std::collections::BTreeMap<String, String>,
}
impl ExpectedDevice {
    /// Validate the requested contract before making a drawing change. An empty destination list
    /// explicitly requires an open pin, while an omitted pin imposes no constraint.
    pub fn validate(&self) -> Result<(), String> {
        if self.source.trim().is_empty()
            || self.tag.trim().is_empty()
            || self.symbol.trim().is_empty()
            || self.article.as_ref().is_some_and(|v| v.trim().is_empty())
            || self.label.as_ref().is_some_and(|v| v.trim().is_empty())
            || self.at.is_some_and(|v| v.iter().any(|x| !x.is_finite()))
            || self.assignments.iter().any(|(k, v)| k.trim().is_empty() || v.trim().is_empty())
        {
            return Err("Quelle, Kennzeichen, Symbol und Vorgaben vollständig angeben.".into());
        }
        for (pin, ends) in self.links.iter().chain(&self.forbidden) {
            let mut seen = std::collections::BTreeSet::new();
            if pin.trim().is_empty() || ends.iter().any(|e| e.tag.trim().is_empty() || e.pin.trim().is_empty() || !seen.insert(e)) {
                return Err(format!("{} · Anschluss {pin} oder Ziel fehlt oder ist doppelt.", self.tag));
            }
        }
        for (pin, ends) in &self.forbidden {
            if ends.is_empty() || self.links.get(pin).is_some_and(|required| ends.iter().any(|e| required.contains(e))) {
                return Err(format!("{} · Verbindungsverbot an {pin} ist leer oder widersprüchlich.", self.tag));
            }
        }
        Ok(())
    }

    pub fn differences(
        &self,
        symbol: &str,
        article: &str,
        labels: &[&str],
        at: [f64; 2],
        links: &std::collections::BTreeMap<String, Vec<Endpoint>>,
        channels: &std::collections::BTreeMap<String, String>,
    ) -> Vec<String> {
        let mut out = Vec::new();
        let mut issue = |what: String| out.push(format!("{} · Blatt {} {} · {what}", self.source, self.page, self.tag));
        if self.symbol != symbol {
            issue(format!("Symbol {} erwartet, {symbol} gefunden", self.symbol));
        }
        if let Some(wanted) = &self.article {
            if wanted != article {
                issue(format!("Artikel {wanted} erwartet, {article} gefunden."));
            }
        }
        if let Some(label) = &self.label {
            if !labels.contains(&label.as_str()) {
                issue(format!("Beschriftung «{label}» fehlt"));
            }
        }
        if let Some(want) = self.at {
            if want.iter().zip(at).any(|(a, b)| !a.is_finite() || !b.is_finite() || (a - b).abs() > 0.01) {
                issue(format!("Position {want:?} erwartet, {at:?} gefunden"));
            }
        }
        for (dp, want) in &self.assignments {
            if channels.get(dp) != Some(want) {
                issue(format!("{dp} · {want} erwartet, {:?} gefunden", channels.get(dp)));
            }
        }
        for (pin, want) in &self.links {
            let mut want = want.clone();
            want.sort();
            let mut actual = links.get(pin).cloned();
            if let Some(v) = &mut actual {
                v.sort();
            }
            if actual.as_ref() != Some(&want) {
                issue(format!("Anschluss {pin} · {want:?} erwartet, {actual:?} gefunden"));
            }
        }
        for (pin, banned) in &self.forbidden {
            if links.get(pin).is_none_or(|v| v.iter().any(|e| banned.contains(e))) {
                issue(format!("Anschluss {pin} · verbotene Verbindung oder Anschluss nicht prüfbar"));
            }
        }
        out
    }
}

#[cfg(test)]
mod engineering_contract {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn a_swapped_destination_an_extra_link_a_lost_label_or_a_wrong_assignment_each_block() {
        let dst = |pin: &str| Endpoint { page: 104, tag: "-X1".into(), pin: pin.into() };
        let want = ExpectedDevice {
            article: None,
            page: 104,
            source: "Test".into(),
            tag: "-B1".into(),
            symbol: "PT1000".into(),
            label: Some("Vorlauf".into()),
            at: Some([10., 20.]),
            links: BTreeMap::from([("1".into(), vec![dst("3")]), ("2".into(), vec![dst("4")])]),
            forbidden: BTreeMap::from([("1".into(), vec![dst("4")])]),
            assignments: BTreeMap::from([("T01".into(), "AI1".into())]),
        };
        let valid =
            |links: &BTreeMap<String, Vec<Endpoint>>, label: &str, channel: &str, at| want.differences("PT1000", "", &[label], at, links, &BTreeMap::from([("T01".into(), channel.into())])).is_empty();
        assert!(want.validate().is_ok());
        let mut rated = want.clone();
        rated.article = Some("F1".into());
        for actual in ["F1", "F2", ""] {
            assert_eq!(rated.differences("PT1000", actual, &["Vorlauf"], [10., 20.], &want.links, &want.assignments).is_empty(), actual == "F1");
        }
        let mut invalid = want.clone();
        invalid.forbidden = invalid.links.clone();
        assert!(invalid.validate().is_err());
        invalid.forbidden.clear();
        invalid.links.insert("1".into(), vec![]);
        assert!(invalid.validate().is_ok());
        assert!(invalid.differences("PT1000", "", &["Vorlauf"], [10., 20.], &invalid.links, &invalid.assignments).is_empty());
        invalid.links.insert("1".into(), vec![dst("3"), dst("3")]);
        assert!(invalid.validate().is_err());
        let at = [10., 20.];
        assert!(valid(&want.links, "Vorlauf", "AI1", at));
        assert!(!valid(&want.links, "Vorlauf", "AI1", [f64::NAN, 20.]));
        let mut other_page = want.links.clone();
        other_page.get_mut("1").unwrap()[0].page += 1;
        assert!(!valid(&other_page, "Vorlauf", "AI1", at));
        let mut missing = want.links.clone();
        missing.remove("1");
        assert!(!valid(&missing, "Vorlauf", "AI1", at));
        let mut links = want.links.clone();
        links.insert("1".into(), vec![dst("4")]);
        links.insert("2".into(), vec![dst("3")]);
        assert!(!valid(&links, "Vorlauf", "AI1", at));
        let mut extra = want.links.clone();
        extra.get_mut("1").unwrap().push(dst("8"));
        assert!(!valid(&extra, "Vorlauf", "AI1", at));
        assert!(!valid(&want.links, "", "AI1", at));
        assert!(!valid(&want.links, "Vorlauf", "AI2", at));
        assert!(!valid(&want.links, "Vorlauf", "AI1", [20., 10.]));
    }
}
