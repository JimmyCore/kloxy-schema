//! Reconciliation principle ↔ circuit diagram ↔ catalog: findings for the UI and the command `pr.reconcile`. The
//! findings and actions are in `kxplant::principle::recon`; here the workspace wiring.

use crate::base::args::{bare, get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::io::patterns;
use crate::plant::principle::{open_catalog, plant_edit};
use crate::workspace::Workspace;
use kxplant::principle::recon::{self as rc, ReconFinding};
use kxsdk::plant::aggregates::plant_key;
use std::path::Path;

fn run(w: &mut Workspace, katalog: Option<&Path>) -> Option<rc::Run> {
    let pats = patterns(w);
    let plant = w.doc.plant_model().cloned().unwrap_or_default();
    let (_, cat) = open_catalog(katalog.map(|p| p.to_str().unwrap_or("")));
    let points = w.doc.data_points(&pats).ok()?;
    Some(rc::run(w.doc.store()?, &plant, cat, &points))
}

/// All findings of the reconciliation model ↔ catalog ↔ schematic ↔ wired data points, with the actions for each.
/// Without a catalog (empty folder) the catalog findings are left out. Changes nothing. The data points are formed with
/// the controllers of the project (`io::patterns`).
pub fn reconcile_findings(w: &mut Workspace, katalog: Option<&Path>) -> Vec<ReconFinding> {
    let plant = w.doc.plant_model().cloned().unwrap_or_default();
    run(w, katalog).map(|r| rc::findings(&r, &plant)).unwrap_or_default()
}

/// The same findings as rows of the findings table (`Workspace::problems` knows only the findings without catalog
/// and without wired data points; this list replaces the part "Abgleich" there).
pub fn reconcile_problems(w: &mut Workspace, katalog: Option<&Path>) -> Vec<kxplant::lists::Problem> {
    let Some(r) = run(w, katalog) else { return vec![] };
    r.findings.iter().map(|f| kxplant::lists::Problem { source: "Abgleich", severity: rc::severity_word(f.severity), page: 0, objs: vec![], at: None, text: f.text.clone() }).collect()
}

fn id_arg(args: &[(String, String)]) -> Result<u32, String> {
    let s = get(args, &["id"]).ok_or("Welches Aggregat? (id=…)")?;
    s.trim().parse().map_err(|_| format!("Aggregat-Nummer „{s}“ ist keine Zahl."))
}

/// `pr.reconcile` (reconciliation principle ↔ circuit diagram): without `aktion` (or `aktion=pruefen`) it compares and
/// gives the result as a message (warnings, hints, the first findings); nothing changes. The list with actions comes
/// from `reconcile_findings` (each action carries its `arg`). Actions, each one step (model, with `zuruecksetzen` also
/// the schematic):
/// * `aktion=uebernehmen;anlage=H12;tag=PU005` – adopt a column title into the model; `aktion=alle_uebernehmen`
/// * `aktion=nachfuehren;id=3[;nummer=005][;name=…]` – the model follows the schematic (renumbered, renamed)
/// * `aktion=zuruecksetzen;id=3` – reset the column titles in the schematic to number and name of the model
/// * `aktion=entfernen;id=3` – remove a unit from the model (its number stays taken)
/// * `aktion=gesehen;id=3` – catalog version seen; `aktion=verknuepfen;id=3;typ=aggr.pu`; `aktion=parameter_entfernen;id=3;key=drive`
///
/// Every action takes `katalog=<folder>`.
pub fn reconcile(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if w.doc.session.as_ref().is_some_and(|s| s.project().is_none()) {
        return out(w, false, "Der Abgleich braucht ein Projekt mit Blättern (Projektschema).", vec![]);
    }
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).or_else(|| bare(&args)).unwrap_or("pruefen").to_lowercase();
    let katalog = get(&args, &["katalog", "dir"]).map(str::to_string);
    let id = || id_arg(&args);
    match action.as_str() {
        "pruefen" | "prüfen" | "" => {
            let list = reconcile_findings(w, katalog.as_deref().map(Path::new));
            let warn = list.iter().filter(|f| f.severity == "warnung").count();
            let info = list.len() - warn;
            if list.is_empty() {
                return out(w, true, "Abgleich: Modell, Katalog und Schema stimmen überein.", vec![]);
            }
            let first: Vec<String> = list.iter().take(3).map(|f| f.text.clone()).collect();
            out(w, true, format!("Abgleich: {warn} Warnungen, {info} Hinweise: {}", first.join("; ")), vec![])
        }
        "uebernehmen" | "übernehmen" => {
            let (anl, tag) = (get(&args, &["anlage", "anl"]).map(plant_key).unwrap_or_default(), get(&args, &["tag"]).unwrap_or("").trim().to_string());
            let (_, cat) = open_catalog(katalog.as_deref());
            plant_edit(w, move |s, m| rc::adopt(s, m, &cat, &anl, &tag))
        }
        "alle_uebernehmen" | "alle_übernehmen" => {
            let (_, cat) = open_catalog(katalog.as_deref());
            plant_edit(w, move |s, m| rc::adopt_all(s, m, &cat))
        }
        "nachfuehren" | "nachführen" => match id() {
            Ok(id) => {
                let num = get(&args, &["nummer", "num"]).map(str::to_string);
                let name = get(&args, &["name"]).map(str::to_string);
                plant_edit(w, move |_, m| rc::follow(m, id, num.as_deref(), name.as_deref()))
            }
            Err(e) => out(w, false, e, vec![]),
        },
        "zuruecksetzen" | "zurücksetzen" => match id() {
            Ok(id) => plant_edit(w, move |s, m| rc::reset_titles(s, m, id)),
            Err(e) => out(w, false, e, vec![]),
        },
        "entfernen" => match id() {
            Ok(id) => plant_edit(w, move |_, m| rc::remove(m, id)),
            Err(e) => out(w, false, e, vec![]),
        },
        "gesehen" => match id() {
            Ok(id) => {
                let (_, cat) = open_catalog(katalog.as_deref());
                plant_edit(w, move |_, m| rc::mark_seen(m, id, &cat))
            }
            Err(e) => out(w, false, e, vec![]),
        },
        "verknuepfen" | "verknüpfen" => match id() {
            Ok(id) => {
                let typ = get(&args, &["typ", "type"]).unwrap_or("").trim().to_string();
                let (_, cat) = open_catalog(katalog.as_deref());
                if cat.aggregate_type(&typ).is_none() {
                    return out(w, false, format!("Den Katalogtyp „{typ}“ gibt es nicht."), vec![]);
                }
                plant_edit(w, move |_, m| rc::link(m, id, &cat, &typ))
            }
            Err(e) => out(w, false, e, vec![]),
        },
        "parameter_entfernen" => match id() {
            Ok(id) => {
                let key = get(&args, &["key", "schluessel", "schlüssel"]).unwrap_or("").trim().to_string();
                plant_edit(w, move |_, m| rc::remove_param(m, id, &key))
            }
            Err(e) => out(w, false, e, vec![]),
        },
        other => {
            out(w, false, format!("Unbekannte Aktion „{other}“ (pruefen, uebernehmen, alle_uebernehmen, nachfuehren, zuruecksetzen, entfernen, gesehen, verknuepfen, parameter_entfernen)."), vec![])
        }
    }
}
