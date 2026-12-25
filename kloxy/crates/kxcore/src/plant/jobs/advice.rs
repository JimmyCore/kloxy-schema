//! Shared read-only decisions for the workspace and revision-bound native sessions.
mod design;
mod guard;
pub(crate) use guard::Guard;
mod pump;

use kxproject::{
    planning::{Kind, Property, Source, Status, Target},
    Project,
};
use kxsdk::api::tools::context::{self, Query, Scope};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Request {
    key: Option<String>,
    targets: BTreeSet<Target>,
    #[serde(default)]
    required: Vec<Kind>,
    #[serde(default)]
    incomplete: bool,
    #[serde(default)]
    deferred: BTreeSet<String>,
    delegated: Option<String>,
    pump: Option<pump::Comparison>,
    design: Option<design::Check>,
}

#[derive(Serialize)]
struct Decision {
    key: String,
    object: String,
    kind: &'static str,
    action: String,
    targets: BTreeSet<Target>,
    evidence: Value,
    affected: Vec<String>,
    deferred: bool,
    #[serde(skip)]
    priority: u8,
}

fn token(input: impl Serialize) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    serde_json::to_string(&input).expect("serializable planning evidence").hash(&mut h);
    format!("{:016x}", h.finish())
}

pub(crate) fn advise(p: &Project, request: Request) -> Result<Value, String> {
    let Request { key, targets, required, incomplete, deferred, delegated, pump, design } = request;
    if targets.is_empty() || deferred.len() > 100 {
        return Err("Planungsziele und zurückgestellte Fragen prüfen.".into());
    }
    let revision = p.planning_revision();
    if incomplete {
        return Ok(json!({"revision":revision,"state":"incomplete","next":null,"available":[],"verified":false}));
    }
    let plan = p.planning();
    let mut decisions = BTreeMap::new();
    let mut available = Vec::new();
    let mut outputs = BTreeMap::new();
    let mut screening = Value::Null;
    let mut preflight = Value::Null;
    let mut add = |kind: &'static str, object: &str, action: &str, evidence: Value, target: Target, priority: u8, affected: Vec<String>, held: bool| {
        let id = token((&key, object, kind, &evidence, &affected));
        let d = decisions.entry(id.clone()).or_insert_with(|| Decision {
            kind,
            deferred: held,
            key: id,
            object: object.into(),
            action: action.into(),
            evidence,
            targets: BTreeSet::new(),
            priority,
            affected,
        });
        d.targets.insert(target);
    };
    for &target in &targets {
        let query = Query::Intake { key: key.clone(), target, required: required.clone(), offset: 0 };
        let view = context::query(p, &revision, query, |_| true, None).map_err(|_| "Anlage oder Rollen prüfen.")?;
        let intake = view.intake.ok_or("Planungsumfang fehlt.")?;
        let Some(root) = key.as_deref() else {
            let action = match intake.scope {
                Scope::NoPlan => "Was soll versorgt werden und welchen Plan benötigen Sie?",
                _ => "Welche Anlage oder welchen Raumtyp möchten Sie bearbeiten?",
            };
            add("scope", "scope", action, json!({"scope":intake.scope}), target, 0, vec![], false);
            outputs.insert(target, json!(intake));
            continue;
        };
        if !intake.missing_roles.is_empty() {
            add("inventory", root, "Fehlende Rollen zuerst mit dem Zeichnungsbestand abgleichen.", json!({"missing":intake.missing_roles}), target, 1, vec![root.to_owned()], false);
        }
        let include = |id: &str| id == root || plan.items()[id].parent.as_deref() == Some(root);
        let report = p.scoped_readiness(target, include);
        for q in report.questions.into_iter().filter(|q| q.blocker) {
            let field = q.key.and_then(|k| plan.items()[&q.id].fields.get(&k));
            let conflict = field.is_some_and(|f| f.status == Status::Conflict);
            if !conflict && plan.items()[&q.id].binding.is_none() && delegated.as_ref() == Some(&q.id) && matches!(q.key, None | Some(Property::Power)) {
                continue;
            }
            let priority = if conflict {
                0
            } else if q.key == Some(Property::Medium) {
                1
            } else if q.key.is_some() {
                3
            } else {
                4
            };
            let kind = if q.key.is_some() {
                "field"
            } else if q.affected.as_slice() == std::slice::from_ref(&q.id) {
                "assignment"
            } else if plan.items()[&q.id].kind == Kind::RoomType {
                "quantity"
            } else {
                "release"
            };
            add(kind, &q.id, &q.action, json!({"property":q.key,"source":q.source,"field":field,"choices":q.choices}), target, priority, q.affected, q.deferred);
        }
        if !intake.planning_blocked && target != Target::Workshop {
            available.push(target);
        }
        outputs.insert(target, json!(intake));
    }
    if let Some(id) = delegated.as_deref() {
        let item = plan.items().get(id).filter(|x| x.kind == Kind::Pump && key.is_some() && x.parent == key).ok_or("Pumpe ausserhalb der Anlage.")?;
        screening = pump::compare(p, id, item, pump)?;
        for &target in targets.iter().filter(|t| **t >= Target::Hardware) {
            if let Some(action) = screening["action"].as_str() {
                add("equipment", id, action, screening.clone(), target, 2, vec![id.into()], false);
                available.retain(|t| *t != target);
            }
        }
    } else if pump.is_some() {
        return Err("Pumpenzuordnung fehlt.".into());
    }
    if let Some(check) = design {
        let root = key.as_deref().ok_or("Anlage wählen.")?;
        preflight = check.evaluate(p, root)?;
        if preflight["matches"] != true {
            for &target in targets.iter().filter(|t| **t >= Target::Principle) {
                let action = if preflight["findings"] == json!([]) { "Vorgeschlagene Verbindungen mit dem Funktionsprofil vergleichen." } else { "Funktionspfade vor dem Zeichnen korrigieren." };
                add("paths", root, action, json!({"basis":preflight["basis"],"findings":preflight["findings"]}), target, 1, vec![root.into()], false);
                available.retain(|t| *t != target);
            }
        }
    }
    let mut pending: Vec<_> = decisions.into_values().collect();
    for d in &mut pending {
        d.key = token((&d.key, &d.targets));
        d.deferred |= deferred.contains(&d.key);
    }
    pending.sort_by_key(|d| (d.deferred, d.priority, std::cmp::Reverse(d.targets.len()), std::cmp::Reverse(d.affected.len())));
    let next = pending.iter().find(|d| !d.deferred);
    Ok(json!({"revision":revision,"state":if next.is_some() {"resolve"} else if pending.is_empty() {"assess"} else {"deferred"},
        "next":next,"pending":pending,"available":available,"outputs":outputs,"delegated":delegated,
        "screening":screening,"preflight":preflight,"verified":false}))
}

fn cited(source: &Source) -> bool {
    [&source.document, &source.version, &source.location, &source.author].iter().all(|s| !s.trim().is_empty() && s.len() <= 512)
}
