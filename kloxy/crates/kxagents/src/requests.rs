//! What a task was asked to place, item by item, and what became of each item.
//!
//! An item has a key that comes from the request (an explicit key, else what and for what, counted when the same is
//! asked more than once), never from where it landed. So a batch that ran out of room can be sent again as it was: what
//! is placed is skipped, only the rest is drawn, and a replay adds nothing. An item counts as placed only when everything
//! it consists of stands; an item that is pending or failed blocks automatic acceptance, unless it was dropped. A
//! dropped item keeps what it was, so dropping can be taken back.

use serde::{Deserialize, Serialize};

/// What became of a requested item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ItemState {
    /// not drawn yet; `reason` says why (no room), empty when it was not tried
    Pending { reason: String },
    /// drawn completely: the sheet and the handles of everything it drew
    Placed { page: i64, ids: Vec<u64> },
    /// tried and taken back whole
    Failed { reason: String },
    /// no longer wanted: not drawn, does not block; `was` is the state it is restored to
    Dropped { by: String, was: Box<ItemState> },
}

/// One requested item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Requested {
    pub key: String,
    /// what was asked for (`Pumpe 3~`)
    pub what: String,
    /// for what (`Vorlaufpumpe`), empty when not said
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    pub state: ItemState,
    /// what proves that the placed device is what was asked for (`Pt1000: Artikel X`)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<String>,
}

impl Requested {
    pub fn is_placed(&self) -> bool {
        matches!(self.state, ItemState::Placed { .. })
    }

    pub fn is_dropped(&self) -> bool {
        matches!(self.state, ItemState::Dropped { .. })
    }

    /// Pending or failed: still to be placed.
    pub fn is_open(&self) -> bool {
        matches!(self.state, ItemState::Pending { .. } | ItemState::Failed { .. })
    }

    /// How a person names the item: what, for what and, for one of several alike, its number.
    pub fn name(&self) -> String {
        let n = self.key.rsplit_once('#').map(|(_, n)| n).filter(|n| *n != "1" && n.chars().all(|c| c.is_ascii_digit()));
        let mut s = self.what.clone();
        if !self.label.is_empty() {
            s.push_str(&format!(" ({})", self.label));
        }
        if let Some(n) = n {
            s.push_str(&format!(" #{n}"));
        }
        s
    }

    /// One line for the check gate while the item is not placed.
    pub fn open_line(&self) -> Option<String> {
        let reason = match &self.state {
            ItemState::Placed { .. } | ItemState::Dropped { .. } => return None,
            ItemState::Pending { reason } if reason.is_empty() => "noch nicht versucht".to_string(),
            ItemState::Pending { reason } | ItemState::Failed { reason } => reason.clone(),
        };
        Some(format!("Angefragt, nicht gesetzt: {}: {reason}", self.name()))
    }
}

/// The requested items of a task, in the order they were first asked for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Requests {
    pub items: Vec<Requested>,
}

impl Requests {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, key: &str) -> Option<&Requested> {
        self.items.iter().find(|i| i.key == key)
    }

    /// Notes an item of a request: a new key starts pending, a known one keeps its state.
    pub fn ask(&mut self, key: &str, what: &str, label: &str) {
        if self.get(key).is_none() {
            self.items.push(Requested { key: key.into(), what: what.into(), label: label.into(), state: ItemState::Pending { reason: String::new() }, evidence: Vec::new() });
        }
    }

    pub fn set(&mut self, key: &str, state: ItemState) {
        if let Some(i) = self.items.iter_mut().find(|i| i.key == key) {
            i.state = state;
        }
    }

    /// Notes what proves the item `key` (replaces what was noted before).
    pub fn cite(&mut self, key: &str, evidence: Vec<String>) {
        if let Some(i) = self.items.iter_mut().find(|i| i.key == key) {
            i.evidence = evidence;
        }
    }

    /// The evidence of the placed items, each as `name: evidence`.
    pub fn citations(&self) -> Vec<String> {
        self.items.iter().filter(|i| i.is_placed() && !i.evidence.is_empty()).map(|i| format!("{}: {}", i.name(), i.evidence.join(", "))).collect()
    }

    /// Items still to be placed (pending or failed).
    pub fn open(&self) -> impl Iterator<Item = &Requested> {
        self.items.iter().filter(|i| i.is_open())
    }

    /// Drops the open items with these keys, all open ones without keys; `by` says who. A placed item is in the schematic
    /// and is deleted there, not dropped. Gives the names of what was dropped.
    pub fn drop_open(&mut self, keys: &[String], by: &str) -> Result<Vec<String>, String> {
        let picked = self.pick(keys, Requested::is_open, "ist nicht offen")?;
        Ok(picked
            .into_iter()
            .map(|n| {
                let i = &mut self.items[n];
                let was = std::mem::replace(&mut i.state, ItemState::Pending { reason: String::new() });
                i.state = ItemState::Dropped { by: by.into(), was: Box::new(was) };
                i.name()
            })
            .collect())
    }

    /// Takes dropping back for the items with these keys, all dropped ones without keys: each is as it was before.
    pub fn restore(&mut self, keys: &[String]) -> Result<Vec<String>, String> {
        let picked = self.pick(keys, Requested::is_dropped, "ist nicht gestrichen")?;
        Ok(picked
            .into_iter()
            .map(|n| {
                let i = &mut self.items[n];
                if let ItemState::Dropped { was, .. } = std::mem::replace(&mut i.state, ItemState::Pending { reason: String::new() }) {
                    i.state = *was;
                }
                i.name()
            })
            .collect())
    }

    /// The places of the items with these keys (each must pass `fits`), or of all that pass without keys.
    fn pick(&self, keys: &[String], fits: fn(&Requested) -> bool, not: &str) -> Result<Vec<usize>, String> {
        if keys.is_empty() {
            return Ok((0..self.items.len()).filter(|n| fits(&self.items[*n])).collect());
        }
        let mut at = keys
            .iter()
            .map(|k| {
                let n = self.items.iter().position(|i| i.key == *k).ok_or_else(|| format!("Den Schlüssel „{k}“ gibt es in diesem Auftrag nicht."))?;
                if fits(&self.items[n]) {
                    Ok(n)
                } else {
                    Err(format!("{} {not}.", self.items[n].name()))
                }
            })
            .collect::<Result<Vec<usize>, String>>()?;
        at.sort_unstable();
        at.dedup();
        Ok(at)
    }

    pub fn placed(&self) -> usize {
        self.items.iter().filter(|i| i.is_placed()).count()
    }

    /// A placed item none of whose elements is still there (discarded, undone, deleted) is pending again.
    pub fn forget_gone(&mut self, there: impl Fn(i64, u64) -> bool) {
        for i in &mut self.items {
            if let ItemState::Placed { page, ids } = &i.state {
                if !ids.iter().any(|id| there(*page, *id)) {
                    i.state = ItemState::Pending { reason: "nicht mehr im Schema".into() };
                }
            }
        }
    }
}

/// The keys of the items of one request, in its order: the explicit key, else what and for what, numbered from 1 among
/// alike items. The same request gives the same keys; an explicit key may appear only once.
pub fn keys(items: &[(&str, &str, &str)]) -> Result<Vec<String>, String> {
    let norm = |s: &str| s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: Vec<String> = Vec::new();
    let mut seen: Vec<(String, usize)> = Vec::new();
    for (what, label, key) in items {
        let k = match key.trim() {
            "" => {
                let base = if label.trim().is_empty() { norm(what) } else { format!("{} / {}", norm(what), norm(label)) };
                let n = match seen.iter_mut().find(|s| s.0 == base) {
                    Some(s) => {
                        s.1 += 1;
                        s.1
                    }
                    None => {
                        seen.push((base.clone(), 1));
                        1
                    }
                };
                format!("{base}#{n}")
            }
            k => {
                if out.iter().any(|o| o == k) {
                    return Err(format!("Der Schlüssel „{k}“ steht zweimal in der Anfrage."));
                }
                k.to_string()
            }
        };
        out.push(k);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alike_items_are_counted_and_explicit_keys_are_kept() {
        let k = keys(&[("Pumpe 3~", "", ""), ("Pumpe  3~", "", ""), ("Fühler PT1000", "Vorlauf", ""), ("Fühler PT1000", "Rücklauf", ""), ("Ventil", "", "Y1")]).unwrap();
        assert_eq!(k, ["pumpe 3~#1", "pumpe 3~#2", "fühler pt1000 / vorlauf#1", "fühler pt1000 / rücklauf#1", "Y1"]);
        assert!(keys(&[("a", "", "K"), ("b", "", "K")]).unwrap_err().contains("zweimal"));
    }

    #[test]
    fn a_known_key_keeps_its_state_and_gone_elements_make_it_pending() {
        let mut r = Requests::default();
        r.ask("p#1", "Pumpe 3~", "");
        r.set("p#1", ItemState::Placed { page: 106, ids: vec![5, 6] });
        r.ask("p#1", "Pumpe 3~", "");
        r.ask("p#2", "Pumpe 3~", "");
        assert_eq!((r.placed(), r.open().count()), (1, 1));
        assert_eq!(r.get("p#2").and_then(Requested::open_line).as_deref(), Some("Angefragt, nicht gesetzt: Pumpe 3~ #2: noch nicht versucht"));
        r.forget_gone(|page, id| page == 106 && id == 6);
        assert_eq!(r.placed(), 1, "one element left: still placed");
        r.forget_gone(|_, _| false);
        assert_eq!(r.placed(), 0);
    }

    #[test]
    fn dropped_items_do_not_block_and_come_back_as_they_were() {
        let mut r = Requests::default();
        for k in ["p#1", "p#2", "p#3"] {
            r.ask(k, "Pumpe 3~", "");
        }
        r.set("p#1", ItemState::Placed { page: 106, ids: vec![5] });
        r.set("p#2", ItemState::Pending { reason: "kein Platz mehr auf Blatt 106".into() });
        assert!(r.drop_open(&["p#1".into()], "Nutzer").unwrap_err().contains("nicht offen"), "a placed item is not dropped");
        assert!(r.drop_open(&["x".into()], "Nutzer").unwrap_err().contains("gibt es"));
        assert_eq!(r.drop_open(&[], "Nutzer").unwrap(), ["Pumpe 3~ #2", "Pumpe 3~ #3"]);
        assert_eq!((r.placed(), r.open().count()), (1, 0));
        assert!(r.items.iter().all(|i| i.open_line().is_none()));
        // the ledger is kept in the task file, with what proves a placed item
        r.cite("p#1", vec!["Pt1000: Artikel X".into()]);
        assert_eq!(r.citations(), ["Pumpe 3~: Pt1000: Artikel X"]);
        let back: Requests = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(back, r);
        assert_eq!(r.restore(&["p#2".into()]).unwrap(), ["Pumpe 3~ #2"]);
        assert_eq!(r.get("p#2").unwrap().state, ItemState::Pending { reason: "kein Platz mehr auf Blatt 106".into() });
        assert!(r.restore(&["p#2".into()]).unwrap_err().contains("nicht gestrichen"));
        assert_eq!(r.open().count(), 1);
    }
}
