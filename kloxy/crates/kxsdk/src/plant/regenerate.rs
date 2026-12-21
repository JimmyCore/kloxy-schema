//! Regenerating a plant next to the planner's hand work: for every part the generator drew, the state it left, the
//! state now and the state it would draw today are compared. What only the generator changed is updated, what only the
//! planner changed stays, what both changed stays and is reported, and what the planner deleted stays deleted.
//!
//! The comparison is pure: the caller says for each recorded part whether it is still there and what it looks like now
//! (a fingerprint), and what the generator draws today; this decides.

use kxproject::ObjectId;
use serde::Serialize;

/// What the generator drew once, as the project file keeps it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Recorded {
    pub aggregate: ObjectId,
    pub typical: String,
    pub part: String,
    /// fingerprint of the script step it was drawn from (typical version, texts, article, place)
    pub script: String,
    /// fingerprint of what it looked like when it was drawn
    pub drawn: String,
}

/// What the generator would draw today.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Wanted {
    pub aggregate: ObjectId,
    pub typical: String,
    pub part: String,
    pub script: String,
}

/// What the part is like now.
#[derive(Clone, Debug, PartialEq)]
pub enum Now {
    /// none of its elements is left
    Gone,
    /// its elements are there; the fingerprint says what they look like
    There(String),
}

/// What to do with one part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Do {
    /// not drawn yet: draw it
    Draw,
    /// only the generator's side changed: draw it again in its place
    Redraw,
    /// the model no longer asks for it and nobody touched it: remove it
    Remove,
    /// nothing to do
    Keep,
    /// the planner deleted it: it stays deleted
    StaysDeleted,
    /// the planner changed it and the generator would change nothing: the hand change stays
    KeepHandChange,
    /// both changed it: it stays as it is now and is reported
    Conflict,
    /// the model no longer asks for it, but the planner changed it: it stays and is reported
    KeepAskedAway,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Action {
    pub aggregate: ObjectId,
    pub typical: String,
    pub part: String,
    pub what: Do,
}

/// A fingerprint that stays the same across Rust versions and machines, for what the project file keeps.
pub fn fnv_hex(text: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// What the elements `elements` of a sheet are like now: gone when none is left, else a fingerprint of their devices
/// (place, tag, article, texts) and lines (ends) and of how many are left.
pub fn look(m: &kxmodel::Sheet, elements: &[kxmodel::ElementId]) -> Now {
    let left = elements.iter().filter(|e| m.pos_of(**e).is_some()).count();
    if left == 0 {
        return Now::Gone;
    }
    let mut text = format!("{left}");
    for d in m.devices.iter().filter(|d| elements.contains(&d.id)) {
        text.push_str(&format!("|d {:.2} {:.2} {} {}", d.at[0], d.at[1], d.tag(), d.article));
        for t in &d.texts {
            text.push_str(&format!(" {:?}={}", t.field, t.text));
        }
    }
    for (id, a, b) in m.lines().into_iter().filter(|l| elements.contains(&l.0)) {
        text.push_str(&format!("|l {} {:.2} {:.2} {:.2} {:.2}", id.as_u32(), a[0], a[1], b[0], b[1]));
    }
    for t in m.texts.iter().filter(|t| elements.contains(&t.id)) {
        text.push_str(&format!("|t {} {:?} {} {:?} {} {}", t.id.as_u32(), t.at, t.size, t.text, t.bold, t.font));
    }
    Now::There(fnv_hex(&text))
}

/// Compares `recorded` (what was drawn), `now` (what is there) and `wanted` (what would be drawn). Parts are listed
/// in the order of `wanted`, then the ones the model no longer asks for in the order of `recorded`.
pub fn decide(recorded: &[Recorded], wanted: &[Wanted], now: &dyn Fn(&Recorded) -> Now) -> Vec<Action> {
    let key = |a: ObjectId, t: &str, p: &str| (a, t.to_string(), p.to_string());
    let mut out = Vec::new();
    // A replacement may use a new template id for the same physical role.
    // A deleted or hand-edited predecessor must not acquire a second representation.
    for w in wanted {
        let before = recorded.iter().find(|r| key(r.aggregate, &r.typical, &r.part) == key(w.aggregate, &w.typical, &w.part));
        let what = match before {
            None => {
                let mut action = Do::Draw;
                for old in
                    recorded.iter().filter(|r| r.aggregate == w.aggregate && r.part == w.part && !wanted.iter().any(|p| p.aggregate == r.aggregate && p.typical == r.typical && p.part == r.part))
                {
                    match now(old) {
                        Now::Gone => action = Do::StaysDeleted,
                        Now::There(look) if look != old.drawn => {
                            action = Do::Conflict;
                            break;
                        }
                        _ => {}
                    }
                }
                action
            }
            Some(r) => match now(r) {
                Now::Gone => Do::StaysDeleted,
                Now::There(look) => match (look == r.drawn, r.script == w.script) {
                    (true, true) => Do::Keep,
                    (true, false) => Do::Redraw,
                    (false, true) => Do::KeepHandChange,
                    (false, false) => Do::Conflict,
                },
            },
        };
        out.push(Action { aggregate: w.aggregate, typical: w.typical.clone(), part: w.part.clone(), what });
    }
    for r in recorded.iter().filter(|r| !wanted.iter().any(|w| key(w.aggregate, &w.typical, &w.part) == key(r.aggregate, &r.typical, &r.part))) {
        let what = match now(r) {
            Now::Gone => continue,
            Now::There(look) if look == r.drawn => Do::Remove,
            Now::There(_) => Do::KeepAskedAway,
        };
        out.push(Action { aggregate: r.aggregate, typical: r.typical.clone(), part: r.part.clone(), what });
    }
    out
}

#[cfg(test)]
#[path = "regenerate_tests.rs"]
mod tests;
