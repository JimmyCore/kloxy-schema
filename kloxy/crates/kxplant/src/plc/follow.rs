//! The PLC data kept in the project file follows the symbols it belongs to.

use kxmodel::PlacementId;
use kxplc::PlcProject;
use std::collections::HashMap;

/// After saving renumbered the symbols: stations and cards point to their symbol again. Returns whether something
/// changed.
pub fn renumber(proj: &mut PlcProject, map: &HashMap<PlacementId, PlacementId>) -> bool {
    let mut changed = false;
    let mut remap = |v: &mut Option<PlacementId>| {
        if let Some(old) = *v {
            let new = map.get(&old).copied();
            if new != Some(old) {
                *v = new;
                changed = true;
            }
        }
    };
    for st in proj.stations.iter_mut() {
        remap(&mut st.sym);
        for p in st.modules.iter_mut() {
            remap(&mut p.sym);
        }
    }
    changed
}
