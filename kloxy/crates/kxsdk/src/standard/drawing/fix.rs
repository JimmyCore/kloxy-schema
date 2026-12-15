//! Carrying out the fixes of findings.

use super::findings::StdFix;
use kxmodel::edit::{Edit, Schematic, Wires};
use kxmodel::ElementId;
use std::collections::BTreeMap;

/// Carries out the looks and moves of `fixes` on any store; what needs more than the model (swapping symbols, tag
/// letters) is left to [`apply_fixes_with`]. Returns the number of changed objects and devices.
pub fn apply_looks_and_moves<S: Schematic + ?Sized>(s: &mut S, fixes: &[StdFix], auto_dots: bool) -> usize {
    let mut n = 0;
    for f in fixes {
        if let StdFix::Styles { page, changes } = f {
            let Some(m) = s.open_sheet(*page).and_then(|id| s.sheet(id)) else { continue };
            for (i, look) in changes {
                if m.has(*i) && crate::ops::apply(s, *page, |sheet| Edit::Restyle { sheet, ids: vec![*i], look: look.clone() }).is_ok() {
                    n += 1;
                }
            }
        }
    }
    let mut by_page: BTreeMap<i64, Vec<(ElementId, [f64; 2])>> = BTreeMap::new();
    for f in fixes {
        if let StdFix::Moves { page, moves } = f {
            by_page.entry(*page).or_default().extend(moves.iter().copied());
        }
    }
    for (page, moves) in by_page {
        let Some(m) = s.open_sheet(page).and_then(|id| s.sheet(id)) else { continue };
        let grid = Some(m.header.grid).filter(|g| *g > 0.0).unwrap_or(10.0);
        for (dev, d) in moves {
            if !m.has(dev) {
                continue;
            }
            // the device goes as a whole, its wires follow
            if crate::ops::apply(s, page, |sheet| Edit::Move { sheet, ids: vec![dev], by: d, wires: Wires::FollowOn { grid, dots: auto_dots } }).is_ok() {
                n += 1;
            }
        }
    }
    n
}
