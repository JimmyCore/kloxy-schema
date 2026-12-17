//! Reconciliation principle ↔ circuit diagram ↔ catalog: findings with their actions, and the actions themselves as
//! steps on the plant model.

use super::{Step, Touch};
use kxcatalog::repository::{AggregateHistory, AggregateTypes};
use kxmodel::datapoints::DataPoint;
use kxsdk::api::plant::aggregates::{self, PlantCatalog, PlantModel};
use kxsdk::api::plant::reconcile::{self, Finding, Kind, Severity};
use kxsdk::api::plant::rename;
use kxsdk::api::sync::SyncStore;
use serde::Serialize;

/// An action for a finding: label and the `arg` that goes to `pr.reconcile`.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ReconAction {
    pub label: String,
    pub arg: String,
    pub primary: bool,
}

/// A finding of the reconciliation for the UI (list by plant and unit, the actions below).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ReconFinding {
    pub anl: String,
    /// `PU001`
    pub tag: String,
    /// unit in the model (`None` for titles the model does not know)
    pub aggregate: Option<u32>,
    /// "warnung" or "hinweis"
    pub severity: &'static str,
    /// short word: "Ansicht fehlt", "Name abweichend" …
    pub kind: &'static str,
    pub text: String,
    /// pages the finding is on (titles in the schematic)
    pub pages: Vec<i64>,
    pub actions: Vec<ReconAction>,
}

/// One reconciliation run: findings, proposals from the column titles and the catalog (if not empty).
pub struct Run {
    pub findings: Vec<Finding>,
    pub props: Vec<aggregates::Proposal>,
    pub cat: Option<Box<dyn AggregateHistory>>,
}

/// Compares model, catalog, schematic and the data points the project has wired (`points`, formed with the
/// controllers). Changes nothing.
pub fn run<S: SyncStore + ?Sized>(s: &S, plant: &PlantModel, cat: impl AggregateHistory + 'static, points: &[DataPoint]) -> Run {
    let cat = (!cat.types().is_empty()).then(|| Box::new(cat) as Box<dyn AggregateHistory>);
    let wired = reconcile::wired_from(points);
    let findings = reconcile::reconcile(s, plant, cat.as_deref(), Some(&wired));
    let props = aggregates::scan(s, plant, cat.as_deref().map(|c| c as &dyn AggregateTypes));
    Run { findings, props, cat }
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

/// UI word for a severity.
pub fn severity_word(s: Severity) -> &'static str {
    if s == Severity::Warning {
        "warnung"
    } else {
        "hinweis"
    }
}

/// All findings of a run with the actions for each.
pub fn findings(run: &Run, plant: &PlantModel) -> Vec<ReconFinding> {
    run.findings.iter().map(|f| finding(f, &run.findings, plant, &run.props, run.cat.as_deref().map(|c| c as &dyn AggregateTypes))).collect()
}

/// One finding with its actions.
pub fn finding(f: &Finding, all: &[Finding], plant: &PlantModel, props: &[aggregates::Proposal], cat: Option<&dyn AggregateTypes>) -> ReconFinding {
    let agg = f.aggregate.and_then(|id| plant.get(id));
    let code = f.tag.get(..2).unwrap_or("");
    let mut actions: Vec<ReconAction> = Vec::new();
    let follow = |a: &kxsdk::api::plant::aggregates::Aggregate, p: &aggregates::Proposal| {
        format!("aktion=nachfuehren;id={};nummer={};name={}", a.id, p.num, if p.name.is_empty() { a.name.clone() } else { p.name.clone() })
    };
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
    ReconFinding { anl: f.anl.clone(), tag: f.tag.clone(), aggregate: f.aggregate, severity: severity_word(f.severity), kind: f.label(), text: f.text.clone(), pages: kind_pages(&f.kind), actions }
}

fn some_cat(cat: &dyn AggregateTypes) -> Option<&dyn AggregateTypes> {
    (!cat.types().is_empty()).then_some(cat)
}

/// Adopts the column title `tag` of plant `anl` into the model.
pub fn adopt<S: SyncStore + ?Sized>(s: &S, m: &mut PlantModel, cat: &dyn AggregateTypes, anl: &str, tag: &str) -> Step {
    let cat = some_cat(cat);
    let Some(p) = aggregates::scan(s, m, cat).into_iter().find(|p| p.anl == anl && format!("{}{}", p.code, p.num) == tag) else {
        return Err(format!("{tag} steht in keinem Spaltentitel der Anlage ={anl} (oder ist schon im Modell).").into());
    };
    if aggregates::adopt(m, cat, std::slice::from_ref(&p)) == 1 {
        Ok((format!("{tag} {} ins Anlagenmodell übernommen.", p.name), Touch::Nothing))
    } else {
        Err(format!("{tag} ist schon im Modell.").into())
    }
}

/// Adopts all new column titles into the model.
pub fn adopt_all<S: SyncStore + ?Sized>(s: &S, m: &mut PlantModel, cat: &dyn AggregateTypes) -> Step {
    let cat = some_cat(cat);
    let props = aggregates::scan(s, m, cat);
    let n = aggregates::adopt(m, cat, &props);
    if n == 0 {
        return Err("Keine neuen Aggregate in den Spaltentiteln gefunden.".into());
    }
    Ok((format!("{n} Aggregate ins Anlagenmodell übernommen."), Touch::Nothing))
}

/// The model follows the schematic (renumbered, renamed).
pub fn follow(m: &mut PlantModel, id: u32, num: Option<&str>, name: Option<&str>) -> Step {
    let a = m.get(id).ok_or("Das Aggregat gibt es nicht mehr.")?;
    let (old, name) = (a.tag(), name.map(str::to_string).unwrap_or_else(|| a.name.clone()));
    rename::follow_schema(m, id, num, &name).map_err(|e| e.to_string())?;
    let a = m.get(id).expect("follow_schema keeps the unit");
    Ok((format!("Modell nachgeführt: {old} → {} {}.", a.tag(), a.name), Touch::Nothing))
}

/// Resets the column titles in the schematic to number and name of the model.
pub fn reset_titles<S: SyncStore + ?Sized>(s: &mut S, m: &mut PlantModel, id: u32) -> Step {
    let p = match rename::plan_reset_titles(s, m, id) {
        Ok(p) => p,
        Err(rename::RenameError::NothingToDo) => return Ok(("Die Spaltentitel stimmen schon.".into(), Touch::Nothing)),
        Err(e) => return Err(e.to_string().into()),
    };
    let n = rename::apply_rename(s, m, &p);
    Ok((format!("{n} Spaltentitel auf „{} {}“ zurückgesetzt.", p.new_tag(), p.new_name), Touch::All))
}

/// Removes a unit from the model (its number stays taken).
pub fn remove(m: &mut PlantModel, id: u32) -> Step {
    match m.remove(id) {
        Some(a) => Ok((format!("{} {} aus dem Anlagenmodell entfernt (die Nummer bleibt gesperrt).", a.tag(), a.name), Touch::Nothing)),
        None => Err("Das Aggregat gibt es nicht mehr.".into()),
    }
}

/// Marks the catalog version of a unit as seen.
pub fn mark_seen(m: &mut PlantModel, id: u32, cat: &dyn AggregateTypes) -> Step {
    m.get(id).ok_or("Das Aggregat gibt es nicht mehr.")?;
    m.mark_seen(id, cat);
    Ok(("Katalogstand als gesehen markiert.".into(), Touch::Nothing))
}

/// Links a unit with a catalog type.
pub fn link(m: &mut PlantModel, id: u32, cat: &dyn AggregateTypes, typ: &str) -> Step {
    let t = cat.aggregate_type(typ).ok_or_else(|| format!("Den Katalogtyp „{typ}“ gibt es nicht."))?;
    let version = t.meta.version;
    let a = m.get_mut(id).ok_or("Das Aggregat gibt es nicht mehr.")?;
    a.type_id = typ.to_string();
    a.type_seen = version;
    Ok((format!("{} ist jetzt mit dem Katalogtyp „{typ}“ verknüpft.", a.tag()), Touch::Nothing))
}

/// Removes a parameter value of a unit.
pub fn remove_param(m: &mut PlantModel, id: u32, key: &str) -> Step {
    let a = m.get_mut(id).ok_or("Das Aggregat gibt es nicht mehr.")?;
    if a.params.remove(key).is_none() {
        return Err(format!("{}: Parameter „{key}“ gibt es nicht.", a.tag()).into());
    }
    Ok((format!("{}: Parameter „{key}“ entfernt.", a.tag()), Touch::Nothing))
}
