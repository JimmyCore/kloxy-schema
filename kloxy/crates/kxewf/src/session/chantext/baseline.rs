//! Keeping channel texts linked across edits.

use super::types::{ChanFinding, ChanKind, ChanReport};
use std::collections::{HashMap, HashSet};

/// Keeping channel texts linked: what was already there is left alone, what an edit
/// brought is repaired at once.
///
/// Taken after loading, after every automatic repair and after undo/redo. A later run is compared
/// with it: a finding that was there before (an old copy error in a schema from EWF) stays a
/// finding for the person to decide. A finding the last edit caused is repaired automatically, unless
/// the edit was typing the channel text itself:
///
/// * a box copied and wired to another sensor (new Sym) → text follows the sensor;
/// * a box rewired, or the AKS of the sensor changed (text unchanged) → text follows;
/// * a new box wired to a sensor with AKS, no text yet → text is set;
/// * someone typed a text into the box (text differs from the baseline) → never overwritten.
#[derive(Clone, Debug, Default)]
pub struct ChanBaseline {
    seen: HashSet<(i64, ChanKind, Option<String>, Option<String>)>,
    tokens: HashMap<kxmodel::PlacementId, Option<String>>,
    devices: HashMap<kxmodel::PlacementId, String>,
}

impl ChanBaseline {
    pub fn new(r: &ChanReport) -> ChanBaseline {
        ChanBaseline { seen: r.findings.iter().map(Self::key).collect(), tokens: r.tokens.clone(), devices: r.devices.clone() }
    }

    fn key(f: &ChanFinding) -> (i64, ChanKind, Option<String>, Option<String>) {
        (f.page, f.kind.clone(), f.token.as_ref().map(|t| t.to_ascii_uppercase()), f.device.as_ref().map(|t| t.to_ascii_uppercase()))
    }

    /// AKS renamed at a device since the baseline: `(old, new)`. Left out when the old AKS still
    /// belongs to another device (then a text naming it cannot be told apart).
    pub fn renames(&self, r: &ChanReport) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for (sym, old) in &self.devices {
            let Some(new) = r.devices.get(sym) else { continue };
            if new.eq_ignore_ascii_case(old) || r.devices.values().any(|v| v.eq_ignore_ascii_case(old)) {
                continue;
            }
            if !out.iter().any(|(o, _)| o.eq_ignore_ascii_case(old)) {
                out.push((old.clone(), new.clone()));
            }
        }
        out.sort();
        out
    }

    /// Indices of the findings to repair automatically.
    pub fn auto(&self, r: &ChanReport) -> Vec<usize> {
        (0..r.findings.len())
            .filter(|i| {
                let f = &r.findings[*i];
                let followable = matches!(f.kind, ChanKind::WrongDevice | ChanKind::Duplicate | ChanKind::Missing);
                // a box of the baseline whose text changed: typed by hand
                let typed = self.tokens.get(&f.sym).is_some_and(|old| old.as_ref().map(|t| t.to_ascii_uppercase()) != f.token.as_ref().map(|t| t.to_ascii_uppercase()));
                followable && f.fix.is_some() && !typed && !self.seen.contains(&Self::key(f))
            })
            .collect()
    }
}
