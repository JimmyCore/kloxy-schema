//! Command arguments of the inspector: numbers, objects from the UI and the selection signature.

use crate::base::args::get;
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxmodel::ElementId;
use std::collections::BTreeSet;

pub(super) fn num(v: &str) -> Option<f64> {
    crate::base::num::parse_f64(v)
}

/// Number for a key: if it is missing (or empty), `Ok(None)`; if something is there that is no finite number (text,
/// `nan`, `inf`), an error with a message, so that a half command never runs with the rest of the values.
pub(super) fn opt_num(a: &[(String, String)], keys: &[&str], what: &str) -> Result<Option<f64>, String> {
    match get(a, keys).map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => crate::base::num::parse_f64_for(what, v).map(Some),
    }
}

const STALE: &str = "Auswahl hat sich geändert";

/// Object from an argument of the UI: the same number it got with the drawing (the id).
pub(crate) fn obj_of(v: &str) -> Option<ElementId> {
    v.trim().parse::<u64>().ok().and_then(kxewf::model::from_handle)
}

/// Checks the selection signature (`seite=S`, with `with_ids` also `obj=1,2,3`) against the current selection.
/// `Some(answer)` = refused; if the signature is missing, nothing is checked.
pub(crate) fn stale(w: &Workspace, a: &[(String, String)], with_ids: bool) -> Option<CommandOut> {
    if let Some(v) = get(a, &["seite", "blatt", "page"]) {
        if v.trim().parse::<i64>().ok() != Some(w.view.sel_page()) {
            return Some(out(w, false, STALE, vec![]));
        }
    }
    if with_ids {
        if let Some(v) = get(a, &["obj"]) {
            let want: Option<BTreeSet<ElementId>> = v.split(',').map(obj_of).collect();
            let have: BTreeSet<ElementId> = w.sel_ids().into_iter().collect();
            if want.as_ref() != Some(&have) {
                return Some(out(w, false, STALE, vec![]));
            }
        }
    }
    None
}
