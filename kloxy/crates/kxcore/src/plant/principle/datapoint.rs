//! Data points at the symbol (`pr.datapoint`) and the `x`/`y` place arguments.

use super::catalog::open_catalog;
use super::{page_arg, plant_edit, xy, P};
use crate::base::args::{bare, get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxewf::session::chantext::{parse_aks, AksRule};
use kxplant::principle::{dirty, Touch};
use kxsdk::principle::marks;
use std::path::Path;

pub(crate) fn xy_pair(args: &[(String, String)]) -> Result<Option<P>, String> {
    let (x, y) = (get(args, &["x"]), get(args, &["y"]));
    match (x, y) {
        (None, None) => xy(args, &["stelle", "at", "pos"]),
        (Some(x), Some(y)) => match (crate::base::num::parse_f64(x), crate::base::num::parse_f64(y)) {
            (Some(x), Some(y)) => Ok(Some([x, y])),
            _ => Err(format!("Stelle x={x};y={y} verstehe ich nicht (Zahlen in Punkten).")),
        },
        _ => Err("Stelle: x und y angeben.".into()),
    }
}

/// Required data points (short code, text) of the unit with this AKS, from the catalog type and the unit's parameters.
pub fn datapoint_targets(w: &Workspace, aks: &str, katalog: Option<&Path>) -> Vec<(String, String)> {
    let (_, cat) = open_catalog(katalog.map(|p| p.to_str().unwrap_or("")));
    w.doc.kp.as_ref().map(|k| marks::wanted(&k.plant, &cat, aks)).unwrap_or_default()
}

/// `pr.datapoint` (data point): shows the required data points of a unit as small circles with short code (`B01`, `S01` …)
/// below its principle symbol, or hides them. The circles follow the symbol and the unit (`dpmarks`, noted in the
/// model). One undo step for the schematic.
///
/// `arg`: `aktion=zeigen|ausblenden|umschalten` (default `umschalten`); the symbol from the selection on the selection's page
/// or `blatt=24;symbol=<symbol number>`; `aks=<AKS>` (else the one of the symbol's text group), `katalog=<folder>`.
/// The symbol needs a text group with AKS (or `aks=`) and the unit a catalog type with data points.
pub fn datapoint(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let act = get(&args, &["aktion", "action"]).or_else(|| bare(&args)).unwrap_or("umschalten").to_lowercase();
    if !matches!(act.as_str(), "zeigen" | "ausblenden" | "umschalten") {
        return out(w, false, format!("Unbekannte Aktion „{act}“ (zeigen, ausblenden, umschalten)."), vec![]);
    }
    let page = match page_arg(w, &args) {
        Ok(p) => p.unwrap_or(w.view.sel_page()),
        Err(e) => return out(w, false, e, vec![]),
    };
    let sym = match get(&args, &["symbol", "sym"]).map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => match s.parse::<kxmodel::PlacementId>() {
            Ok(n) => Some(n),
            Err(_) => return out(w, false, format!("Symbolnummer „{s}“ ist keine Zahl."), vec![]),
        },
        None => w.sel_ids().into_iter().find_map(|i| w.doc.session.as_ref().and_then(|s| s.placement_of_object(page, i))),
    };
    let Some(sym) = sym else { return out(w, false, "Zuerst ein Symbol im Prinzipschema wählen.", vec![]) };
    if w.doc.ensure_kp().is_none() {
        return out(w, false, "Das braucht ein geöffnetes Schema.", vec![]);
    }
    let plant = &w.doc.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant;
    let shown = plant.dp_marks.iter().any(|d| d.page == page && d.sym == sym);
    let aks = get(&args, &["aks"])
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(str::to_string)
        .or_else(|| plant.princ_labels.iter().find(|l| l.page == page && l.sym == sym).map(|l| l.aks.clone()).filter(|a| !a.is_empty()));
    let hide = act == "ausblenden" || (act == "umschalten" && shown);
    if hide {
        if !shown {
            return out(w, true, "Am Symbol stehen keine Datenpunkte.", vec![]);
        }
        return plant_edit(w, move |s, m| {
            let Some(i) = m.dp_marks.iter().position(|d| d.page == page && d.sym == sym) else { return Err("Keine Datenpunkte am Symbol.".into()) };
            let old = m.dp_marks.remove(i);
            let n = marks::remove(s, &old);
            Ok((format!("Datenpunkte {} ausgeblendet ({n} Objekte).", old.aks), Touch::Pages(vec![page])))
        });
    }
    if shown {
        return out(w, true, "Die Datenpunkte stehen schon am Symbol.", vec![]);
    }
    let Some(aks) = aks else { return out(w, false, "Das Symbol hat noch keine Beschriftung mit AKS (Aggregat zuweisen) – oder aks=… angeben.", vec![]) };
    let (_, cat) = open_catalog(get(&args, &["katalog", "dir"]));
    let want = marks::wanted(&w.doc.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant, &cat, &aks);
    if want.is_empty() {
        return out(w, false, format!("Zu {aks} gibt es keine Soll-Datenpunkte: das Aggregat braucht einen Katalogtyp mit Datenpunkten."), vec![]);
    }
    plant_edit(w, move |s, m| {
        let mk = marks::create(s, page, sym, &aks, &want).map_err(dirty)?;
        let n = mk.codes.len();
        m.dp_marks.push(mk);
        Ok((format!("Datenpunkte {aks} angezeigt ({n} Kreise). Sie folgen dem Symbol und dem Aggregat."), Touch::Pages(vec![page])))
    })
}

/// AKS parts of a text like `H12.PU001` (help for UIs): levels, or empty if it is no AKS.
pub fn aks_levels(aks: &str) -> Vec<String> {
    parse_aks(aks, &AksRule::default()).map(|a| a.levels).unwrap_or_default()
}
