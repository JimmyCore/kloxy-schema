//! Opt-in, project-local development examples. No task text, tags or project identifiers are stored.
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Review {
    Accepted,
    Reviewed,
}

/// A scoped channel reassignment, with revision numbers from the proposal and manual edit.
pub struct Correction<'a> {
    pub start: &'a str,
    pub requested: &'a str,
    pub proposed: &'a str,
    pub manual_from: &'a str,
    pub manual_to: &'a str,
    pub saved: &'a str,
    pub revisions: [u64; 3],
    pub review: Review,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Example {
    pub version: u8,
    pub revisions: [u64; 3],
    /// Local aliases in order of first use, scoped to this single point.
    channels: [usize; 6],
}

impl Correction<'_> {
    pub fn reviewed(&self) -> Option<Example> {
        if self.review != Review::Reviewed || !self.revisions.windows(2).all(|p| p[0] < p[1]) {
            return None;
        }
        let raw = [self.start, self.requested, self.proposed, self.manual_from, self.manual_to, self.saved];
        if raw.iter().any(|v| v.trim().is_empty()) {
            return None;
        }
        let channels = raw.map(|v| raw.iter().position(|x| *x == v).unwrap());
        let example = Example { version: 1, revisions: self.revisions, channels };
        if example.replay() != (false, true) {
            return None;
        }
        Some(example)
    }
}

impl Example {
    pub fn aliases(&self) -> [usize; 6] {
        self.channels
    }
    pub fn replay(&self) -> (bool, bool) {
        let [_, wanted, proposal, from, to, saved] = self.channels;
        (proposal == wanted, proposal == from && to == saved && saved == wanted)
    }
}

/// Own one store per open project. Nothing survives closing the project.
#[derive(Default)]
pub struct Examples {
    pub enabled: bool,
    entries: BTreeMap<u64, Example>,
}

impl Examples {
    pub fn capture(&mut self, id: u64, c: Correction<'_>) -> bool {
        if !self.enabled || self.entries.contains_key(&id) {
            return false;
        }
        let Some(example) = c.reviewed() else { return false };
        self.entries.insert(id, example);
        true
    }
    pub fn development(&self, id: u64) -> Option<&Example> {
        self.entries.get(&id)
    }
    pub fn delete(&mut self, id: u64) -> bool {
        self.entries.remove(&id).is_some()
    }
}

#[test]
fn reviewed_channel_replay_stays_local() {
    let correction =
        |review| Correction { start: "client/0", requested: "client/1", proposed: "client/2", manual_from: "client/2", manual_to: "client/1", saved: "client/1", revisions: [4, 5, 7], review };
    let mut a = Examples::default();
    assert!(!a.capture(1, correction(Review::Reviewed)));
    a.enabled = true;
    assert!(!a.capture(1, correction(Review::Accepted)));
    assert!(a.capture(1, correction(Review::Reviewed)));
    let ex = a.development(1).unwrap();
    assert_eq!(ex.replay(), (false, true));
    assert!(!format!("{ex:?}").contains("client"));
    assert!(Examples::default().development(1).is_none());
    assert!(a.delete(1));
    assert!(a.development(1).is_none());
}
