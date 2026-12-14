//! Carrying out the fixes of findings.

use super::findings::StdFix;
use kxewf::library::SymbolFile;
use kxewf::session::designation::Profile;
use kxewf::session::Session;
use kxmodel::edit::{Edit, Schematic, Wires};
use kxmodel::ElementId;
use std::collections::BTreeMap;

/// Carries out fixes: first all looks, then the moves per page (wires go along, laid around the other nets, see
/// [`crate::wiring::follow`]), last the code letters. Returns the number of changed objects, devices and tags.
pub fn apply_fixes(s: &mut Session, fixes: &[StdFix], auto_dots: bool) -> std::io::Result<usize> {
    apply_fixes_with(s, fixes, auto_dots, &|_| None).map(|r| r.0)
}

/// Like [`apply_fixes`], and also swaps symbols (after the moves, before the
/// code letters). Returns (changes, messages of refused swaps).
pub fn apply_fixes_with(s: &mut Session, fixes: &[StdFix], auto_dots: bool, find: &dyn Fn(&str) -> Option<SymbolFile>) -> std::io::Result<(usize, Vec<String>)> {
    let mut n = apply_geometry(s, fixes, auto_dots);
    let mut errors = Vec::new();
    for f in fixes {
        if let StdFix::SymbolStyle { page, map } = f {
            let (k, e) = crate::symbols::style::apply_page(s, *page, map, find);
            n += k;
            errors.extend(e);
        }
    }
    if let Some(id) = fixes.iter().find_map(|f| if let StdFix::TagProfile(p) = f { Some(p.clone()) } else { None }) {
        n += s.apply_designation_profile(Profile::from_id(&id))?;
    }
    Ok((n, errors))
}

/// Looks first, then moves.
fn apply_geometry(s: &mut Session, fixes: &[StdFix], auto_dots: bool) -> usize {
    // wires that follow a moved device are laid by the router of the session or, without one, around the other nets
    let plugged = s.router.is_none();
    if plugged {
        s.router = Some(std::sync::Arc::new(crate::wiring::follow::Routing));
    }
    let n = apply_looks_and_moves(s, fixes, auto_dots);
    if plugged {
        s.router = None;
    }
    n
}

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
