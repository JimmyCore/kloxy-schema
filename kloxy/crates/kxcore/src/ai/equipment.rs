//! Bound optional evidence independently of the required equipment summary.
use crate::docs::trace::{Evidence, Trace};
use crate::workspace::Workspace;
use kxagents::answer::{Answer, Boundary, BoundaryKind, Ref};
use kxproject::ObjectId;
use serde_json::{json, Value};

impl Workspace {
    pub fn equipment_context(&self, source: ObjectId, cursor: Option<&str>) -> Result<Value, String> {
        let mut answer = self.equipment_answer(source, cursor)?;
        let mut item = answer.items.pop().ok_or("Aggregat fehlt.")?;
        item["revision"] = json!(answer.revision);
        Ok(item)
    }

    pub(crate) fn equipment_answer(&self, source: ObjectId, cursor: Option<&str>) -> Result<Answer<Value>, String> {
        let trace = self.equipment_trace(source)?;
        let pages = trace.pages.iter().copied().collect::<Vec<_>>();
        let revision = self.doc.revision_of(&pages);
        let model = self.doc.objects_project().ok_or("Projekt fehlt.")?;
        let Some(ObjectId::Plant(plant)) = ObjectId::from_code(&trace.plant) else { return Err("Anlage fehlt.".into()) };
        let aggregate = match trace.candidates.as_slice() {
            [one] => ObjectId::from_code(one),
            _ => None,
        };
        let planning = if trace.gaps.contains("schematic") { None } else { model.planning_context(plant, Some(aggregate.unwrap_or(source))) };
        let state = serde_json::to_string(&(source.code(), &revision, self.doc.settings_revision(), &trace, &planning)).map_err(|e| e.to_string())?;
        let stamp = kxsdk::api::plant::regenerate::fnv_hex(&state);
        let mut answer = Answer::new(revision);
        answer.open.extend(trace.gaps.iter().map(|gap| Boundary { at: Ref::Object(source), what: gap.clone(), kind: BoundaryKind::Missing }));
        let mut item = project(&trace, &stamp, cursor, 16)?;
        if let Some(scope) = planning {
            if let Some(reason) = &scope.blocked {
                answer.open.push(Boundary { at: Ref::Object(source), what: reason.clone(), kind: BoundaryKind::Missing });
            }
            item["planning"] = json!(scope);
        }
        if let Some(link) = self.doc.project.as_ref() {
            item["schematic"] = json!(ObjectId::from(link.schematic).code());
        }
        answer.items.push(item);
        Ok(answer)
    }
}

fn project(trace: &Trace, stamp: &str, cursor: Option<&str>, limit: usize) -> Result<Value, String> {
    let (points, details): (Vec<_>, Vec<_>) = trace.facts.iter().partition(|fact| matches!(fact, Evidence::Point { .. }));
    let start = match cursor {
        None => 0,
        Some(token) => token
            .split_once(':')
            .filter(|(s, _)| *s == stamp)
            .and_then(|(_, n)| n.parse::<usize>().ok())
            .filter(|&n| n > 0 && n < details.len() && n.is_multiple_of(limit))
            .ok_or("Veraltete oder ungültige Fortsetzung. Anlage neu lesen.")?,
    };
    let end = (start + limit).min(details.len());
    let next = (end < details.len()).then(|| format!("{stamp}:{end}"));
    Ok(json!({"version":1,"plant":trace.plant,"aggregate":trace.tag,"candidates":trace.candidates,"gaps":trace.gaps,"pages":trace.pages,
        "points":points,"details":&details[start..end],"truncated":next.is_some(),"next":next}))
}

#[test]
fn continuation_retains_gaps_and_rejects_other_sources() {
    let trace = Trace {
        plant: "plant:1".into(),
        tag: "PU001".into(),
        candidates: vec!["aggregate:1".into()],
        gaps: ["binding".into()].into(),
        pages: [2].into(),
        facts: (1..=3).map(|pin| Evidence::Pin { page: 2, device: 1, placement: 2, pin, name: String::new(), peers: vec![], connected: false }).collect(),
    };
    let first = project(&trace, "a", None, 2).unwrap();
    assert_eq!(first["truncated"], true);
    let token = first["next"].as_str();
    assert!(project(&trace, "b", token, 2).is_err());
    let last = project(&trace, "a", token, 2).unwrap();
    assert_eq!(last["details"][0]["pin"], 3);
    assert_eq!(last["gaps"], first["gaps"]);
    assert_eq!(last["truncated"], false);
}
