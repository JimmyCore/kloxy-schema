//! Abgleich Prinzip ↔ Stromlauf ↔ Katalog: Befunde für die Oberfläche und der Befehl `pr.reconcile`. Gehört zu
//! `principle.rs`; alle öffentlichen Namen gibt `principle` weiter aus.

use crate::base::args::{bare, get, parse_args};
use crate::commands::CommandOut;
use crate::plant::io::patterns;
use crate::out::out;
use crate::plant::principle::*;
use crate::workspace::Workspace;
use mscatalog::Catalog;
use msproject::plant::{self, plant_key, PlantModel};
use msproject::reconcile::{self, Finding, Kind, Severity};
use msproject::rename;
use serde::Serialize;
use std::path::Path;

// ------------------------------------------------------------------ Abgleich

/// Eine Handlung zu einem Befund: Beschriftung und das `arg`, das an `pr.reconcile` geht.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ReconAction {
    pub label: String,
    pub arg: String,
    pub primary: bool,
}

/// Ein Befund des Abgleichs für die Oberfläche (Liste nach Anlage und Aggregat, unten die Handlungen).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ReconFinding {
    pub anl: String,
    /// `PU001`
    pub tag: String,
    /// Aggregat im Modell (`None` bei Titeln, die das Modell nicht kennt)
    pub aggregate: Option<u32>,
    /// "warnung" oder "hinweis"
    pub severity: &'static str,
    /// kurzes Wort: „Ansicht fehlt“, „Name abweichend“ …
    pub kind: &'static str,
    pub text: String,
    /// Blätter, auf denen der Befund steht (Titel im Schema)
    pub pages: Vec<i64>,
    pub actions: Vec<ReconAction>,
}

struct Run {
    findings: Vec<Finding>,
    props: Vec<plant::Proposal>,
    cat: Option<Catalog>,
}

fn run_reconcile(w: &mut Workspace, katalog: Option<&str>) -> Option<Run> {
    let pats = patterns(w);
    let plant = w.kp.as_ref().map(|k| k.plant.clone()).unwrap_or_default();
    let (_, cat) = open_catalog(katalog);
    let cat = (!cat.types.is_empty()).then_some(cat);
    let s = w.session.as_mut()?;
    s.project()?;
    let points = s.potentials().ok().map(|p| s.data_points_with(&p, &pats)).unwrap_or_default();
    let wired = reconcile::wired_from(&points);
    let findings = reconcile::reconcile(s, &plant, cat.as_ref(), Some(&wired));
    let props = plant::scan(s, &plant, cat.as_ref());
    Some(Run { findings, props, cat })
}

fn act(label: impl Into<String>, arg: impl Into<String>, primary: bool) -> ReconAction {
    ReconAction { label: label.into(), arg: arg.into(), primary }
}

fn kind_pages(k: &Kind) -> Vec<i64> {
    match k {
        Kind::UnknownTitle { pages } | Kind::NameDiffers { pages, .. } => pages.clone(),
        _ => vec![],
    }
}

fn recon_finding(f: &Finding, all: &[Finding], plant: &PlantModel, props: &[plant::Proposal], cat: Option<&Catalog>) -> ReconFinding {
    let agg = f.aggregate.and_then(|id| plant.get(id));
    let code = f.tag.get(..2).unwrap_or("");
    let mut actions: Vec<ReconAction> = Vec::new();
    let follow = |a: &msproject::plant::Aggregate, p: &plant::Proposal| format!("aktion=nachfuehren;id={};nummer={};name={}", a.id, p.num, if p.name.is_empty() { a.name.clone() } else { p.name.clone() });
    match &f.kind {
        Kind::ViewMissing => {
            if let Some(a) = agg {
                for p in props.iter().filter(|p| p.anl == f.anl && p.code == code).take(3) {
                    actions.push(act(format!("Ist {}{} {}", p.code, p.num, p.name).trim().to_string(), follow(a, p), true));
                }
                actions.push(act("Aus dem Modell entfernen", format!("aktion=entfernen;id={}", a.id), false));
            }
        }
        Kind::UnknownTitle { .. } => {
            actions.push(act("Ins Modell übernehmen", format!("aktion=uebernehmen;anlage={};tag={}", f.anl, f.tag), true));
            if let Some(p) = props.iter().find(|p| p.anl == f.anl && format!("{}{}", p.code, p.num) == f.tag) {
                let lost = all.iter().filter(|x| x.kind == Kind::ViewMissing && x.anl == f.anl).filter_map(|x| x.aggregate.and_then(|id| plant.get(id)));
                for a in lost.filter(|a| a.code == code).take(2) {
                    actions.push(act(format!("Ist {} {} (umnummeriert)", a.tag(), a.name), follow(a, p), false));
                }
            }
        }
        Kind::NameDiffers { schema, .. } => {
            if let Some(a) = agg {
                actions.push(act("Ins Modell übernehmen", format!("aktion=nachfuehren;id={};name={schema}", a.id), true));
                actions.push(act("Schema zurücksetzen", format!("aktion=zuruecksetzen;id={}", a.id), false));
            }
        }
        Kind::CatalogNewer { .. } => {
            if let Some(a) = agg {
                actions.push(act("Als gesehen markieren", format!("aktion=gesehen;id={}", a.id), true));
            }
        }
        Kind::Unlinked => {
            if let (Some(a), Some(t)) = (agg, cat.and_then(|c| c.type_for_code(code))) {
                actions.push(act(format!("Mit „{} {}“ verknüpfen", t.code, t.name), format!("aktion=verknuepfen;id={};typ={}", a.id, t.meta.id), true));
            }
        }
        Kind::ParamInvalid { key, .. } => {
            if let Some(a) = agg {
                actions.push(act("Wert entfernen", format!("aktion=parameter_entfernen;id={};key={key}", a.id), false));
            }
        }
        _ => {}
    }
    ReconFinding {
        anl: f.anl.clone(),
        tag: f.tag.clone(),
        aggregate: f.aggregate,
        severity: if f.severity == Severity::Warning { "warnung" } else { "hinweis" },
        kind: f.label(),
        text: f.text.clone(),
        pages: kind_pages(&f.kind),
        actions,
    }
}

/// Alle Befunde des Abgleichs Modell ↔ Katalog ↔ Schema ↔ verdrahtete Datenpunkte, mit den Handlungen zu jedem. Ohne
/// Katalog (leerer Ordner) fallen die Katalogbefunde weg. Ändert nichts. Die Datenpunkte werden mit den Steuergeräten
/// des Projekts gebildet (`io::patterns`).
pub fn reconcile_findings(w: &mut Workspace, katalog: Option<&Path>) -> Vec<ReconFinding> {
    let plant = w.kp.as_ref().map(|k| k.plant.clone()).unwrap_or_default();
    let Some(run) = run_reconcile(w, katalog.map(|p| p.to_str().unwrap_or(""))) else { return vec![] };
    run.findings.iter().map(|f| recon_finding(f, &run.findings, &plant, &run.props, run.cat.as_ref())).collect()
}

/// Dieselben Befunde als Zeilen der Befundtabelle (`Workspace::problems` kennt nur die Befunde ohne Katalog und
/// ohne verdrahtete Datenpunkte; diese Liste ersetzt dort den Teil „Abgleich“).
pub fn reconcile_problems(w: &mut Workspace, katalog: Option<&Path>) -> Vec<crate::plant::project::Problem> {
    let Some(run) = run_reconcile(w, katalog.map(|p| p.to_str().unwrap_or(""))) else { return vec![] };
    run.findings.iter().map(|f| crate::plant::project::Problem { source: "Abgleich", severity: if f.severity == Severity::Warning { "warnung" } else { "hinweis" }, page: 0, objs: vec![], at: None, text: f.text.clone() }).collect()
}

fn id_arg(args: &[(String, String)]) -> Result<u32, String> {
    let s = get(args, &["id"]).ok_or("Welches Aggregat? (id=…)")?;
    s.trim().parse().map_err(|_| format!("Aggregat-Nummer „{s}“ ist keine Zahl."))
}

/// `pr.reconcile` (Abgleich Prinzip ↔ Stromlauf): ohne `aktion` (oder `aktion=pruefen`) wird verglichen und das Ergebnis als
/// Meldung gegeben (Warnungen, Hinweise, die ersten Befunde); geändert wird nichts. Die Liste mit Handlungen liefert
/// `reconcile_findings` (jede Handlung trägt ihr `arg`). Handlungen, jede ein Schritt (Modell, bei `zuruecksetzen` auch Schema):
/// * `aktion=uebernehmen;anlage=H12;tag=PU005` – Spaltentitel ins Modell übernehmen; `aktion=alle_uebernehmen`
/// * `aktion=nachfuehren;id=3[;nummer=005][;name=…]` – das Modell folgt dem Schema (umnummeriert, umbenannt)
/// * `aktion=zuruecksetzen;id=3` – die Spaltentitel im Schema auf Nummer und Name des Modells zurücksetzen
/// * `aktion=entfernen;id=3` – Aggregat aus dem Modell (die Nummer bleibt gesperrt)
/// * `aktion=gesehen;id=3` – Katalogstand als gesehen; `aktion=verknuepfen;id=3;typ=aggr.pu`; `aktion=parameter_entfernen;id=3;key=drive`
///
/// Jede Handlung kennt `katalog=<Ordner>`.
pub fn reconcile(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if w.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
        return out(w, false, "Der Abgleich braucht ein Projekt mit Blättern (Projektschema).", vec![]);
    }
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).or_else(|| bare(&args)).unwrap_or("pruefen").to_lowercase();
    let katalog = get(&args, &["katalog", "dir"]).map(str::to_string);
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
            plant_edit(w, move |s, m| {
                let cat = (!cat.types.is_empty()).then_some(&cat);
                let Some(p) = plant::scan(s, m, cat).into_iter().find(|p| p.anl == anl && format!("{}{}", p.code, p.num) == tag) else { return Err(format!("{tag} steht in keinem Spaltentitel der Anlage ={anl} (oder ist schon im Modell).").into()) };
                if plant::adopt(m, cat, std::slice::from_ref(&p)) == 1 {
                    Ok((format!("{tag} {} ins Anlagenmodell übernommen.", p.name), Touch::Nothing))
                } else {
                    Err(format!("{tag} ist schon im Modell.").into())
                }
            })
        }
        "alle_uebernehmen" | "alle_übernehmen" => {
            let (_, cat) = open_catalog(katalog.as_deref());
            plant_edit(w, move |s, m| {
                let cat = (!cat.types.is_empty()).then_some(&cat);
                let props = plant::scan(s, m, cat);
                let n = plant::adopt(m, cat, &props);
                if n == 0 {
                    return Err("Keine neuen Aggregate in den Spaltentiteln gefunden.".into());
                }
                Ok((format!("{n} Aggregate ins Anlagenmodell übernommen."), Touch::Nothing))
            })
        }
        "nachfuehren" | "nachführen" => {
            let id = match id_arg(&args) {
                Ok(i) => i,
                Err(e) => return out(w, false, e, vec![]),
            };
            let num = get(&args, &["nummer", "num"]).map(str::to_string);
            let name = get(&args, &["name"]).map(str::to_string);
            plant_edit(w, move |_, m| {
                let a = m.get(id).ok_or("Das Aggregat gibt es nicht mehr.")?;
                let (old, name) = (a.tag(), name.unwrap_or_else(|| a.name.clone()));
                rename::follow_schema(m, id, num.as_deref(), &name).map_err(|e| e.to_string())?;
                let a = m.get(id).expect("noch da");
                Ok((format!("Modell nachgeführt: {old} → {} {}.", a.tag(), a.name), Touch::Nothing))
            })
        }
        "zuruecksetzen" | "zurücksetzen" => {
            let id = match id_arg(&args) {
                Ok(i) => i,
                Err(e) => return out(w, false, e, vec![]),
            };
            plant_edit(w, move |s, m| {
                let p = match rename::plan_reset_titles(s, m, id) {
                    Ok(p) => p,
                    Err(rename::RenameError::NothingToDo) => return Ok(("Die Spaltentitel stimmen schon.".into(), Touch::Nothing)),
                    Err(e) => return Err(e.to_string().into()),
                };
                let n = rename::apply_rename(s, m, &p);
                Ok((format!("{n} Spaltentitel auf „{} {}“ zurückgesetzt.", p.new_tag(), p.new_name), Touch::All))
            })
        }
        "entfernen" => {
            let id = match id_arg(&args) {
                Ok(i) => i,
                Err(e) => return out(w, false, e, vec![]),
            };
            plant_edit(w, move |_, m| match m.remove(id) {
                Some(a) => Ok((format!("{} {} aus dem Anlagenmodell entfernt (die Nummer bleibt gesperrt).", a.tag(), a.name), Touch::Nothing)),
                None => Err("Das Aggregat gibt es nicht mehr.".into()),
            })
        }
        "gesehen" => {
            let id = match id_arg(&args) {
                Ok(i) => i,
                Err(e) => return out(w, false, e, vec![]),
            };
            let (_, cat) = open_catalog(katalog.as_deref());
            plant_edit(w, move |_, m| {
                m.get(id).ok_or("Das Aggregat gibt es nicht mehr.")?;
                m.mark_seen(id, &cat);
                Ok(("Katalogstand als gesehen markiert.".into(), Touch::Nothing))
            })
        }
        "verknuepfen" | "verknüpfen" => {
            let id = match id_arg(&args) {
                Ok(i) => i,
                Err(e) => return out(w, false, e, vec![]),
            };
            let typ = get(&args, &["typ", "type"]).unwrap_or("").trim().to_string();
            let (_, cat) = open_catalog(katalog.as_deref());
            let Some(t) = cat.aggregate_type(&typ) else { return out(w, false, format!("Den Katalogtyp „{typ}“ gibt es nicht."), vec![]) };
            let version = t.meta.version;
            plant_edit(w, move |_, m| {
                let a = m.get_mut(id).ok_or("Das Aggregat gibt es nicht mehr.")?;
                a.type_id = typ.clone();
                a.type_seen = version;
                Ok((format!("{} ist jetzt mit dem Katalogtyp „{typ}“ verknüpft.", a.tag()), Touch::Nothing))
            })
        }
        "parameter_entfernen" => {
            let id = match id_arg(&args) {
                Ok(i) => i,
                Err(e) => return out(w, false, e, vec![]),
            };
            let key = get(&args, &["key", "schluessel", "schlüssel"]).unwrap_or("").trim().to_string();
            plant_edit(w, move |_, m| {
                let a = m.get_mut(id).ok_or("Das Aggregat gibt es nicht mehr.")?;
                if a.params.remove(&key).is_none() {
                    return Err(format!("{}: Parameter „{key}“ gibt es nicht.", a.tag()).into());
                }
                Ok((format!("{}: Parameter „{key}“ entfernt.", a.tag()), Touch::Nothing))
            })
        }
        other => out(w, false, format!("Unbekannte Aktion „{other}“ (pruefen, uebernehmen, alle_uebernehmen, nachfuehren, zuruecksetzen, entfernen, gesehen, verknuepfen, parameter_entfernen)."), vec![]),
    }
}
