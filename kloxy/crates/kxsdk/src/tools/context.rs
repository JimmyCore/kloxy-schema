//! Project-scoped planning reads. Hosts provide the revision and visibility policy.
//! No catalogue access, file paths or write authority are accepted from a caller.
use super::engineering::JobError;
use kxproject::{
    planning::{Kind, Property, Status, Target},
    Project,
};
use serde::{Deserialize, Serialize};

pub const QUERY: &str = "kx.context.query";

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Query {
    Overview {
        #[serde(default)]
        offset: usize,
    },
    Assembly {
        key: String,
        #[serde(default)]
        offset: usize,
    },
    Resolve {
        key: String,
    },
    Search {
        text: String,
        #[serde(default)]
        offset: usize,
    },
    Evidence {
        key: String,
        property: Property,
        #[serde(default)]
        offset: usize,
    },
    Explain {
        key: String,
    },
    Trace {
        key: String,
    },
    Intake {
        target: Target,
        key: Option<String>,
        #[serde(default)]
        required: Vec<Kind>,
        #[serde(default)]
        offset: usize,
    },
    Readiness {
        #[serde(default = "electrical")]
        target: Target,
        #[serde(default)]
        offset: usize,
    },
    Impact {
        #[serde(default)]
        offset: usize,
    },
}

fn electrical() -> Target {
    Target::Electrical
}

/// Counts cover the permitted graph before pagination. A partial read cannot clear the project.
#[derive(Debug, Serialize)]
pub struct Coverage {
    pub target: Target,
    pub visible: usize,
    pub partial: bool,
    pub blockers: usize,
    pub deferred: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    NoPlan,
    Select,
    Selected,
    Incomplete,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Intake {
    pub scope: Scope,
    pub missing_roles: Vec<Kind>,
    pub planning_blocked: bool,
    pub generation: Generation,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Generation {
    NotRequested,
    RequiresPreview,
    Unsupported,
}

#[derive(Debug, Serialize)]
pub struct Context {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intake: Option<Intake>,
    pub revision: String,
    pub staged: bool,
    pub items: Vec<Entry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coverage: Option<Coverage>,
    pub next: Option<usize>,
    /// None when there is no staged change to inspect.
    pub affected: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Vec<Citation>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Relation {
    Selected,
    Alternative,
    Corroboration,
    Rejected,
}

#[derive(Debug, Serialize)]
pub struct Citation {
    pub relation: Relation,
    #[serde(flatten)]
    pub evidence: kxproject::planning::Evidence,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub kind: kxproject::planning::Kind,
    pub parent: Option<String>,
    pub fields: Vec<Field>,
    pub points: Vec<Point>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub endpoints: Vec<Endpoint>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub products: Vec<Product>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<String>,
    pub gaps: Vec<String>,
    pub pages: Vec<i64>,
    pub questions: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blockers: Vec<Blocker>,
}

#[derive(Debug, Serialize)]
pub struct Product {
    pub placement: i64,
    pub article: String,
    pub version: u32,
    pub variant: serde_json::Value,
    pub sources: usize,
}

#[derive(Debug, Serialize)]
pub struct Endpoint {
    pub page: i64,
    pub placement: i64,
    pub pin: u32,
    pub name: String,
    pub process: bool,
    pub connected: bool,
    pub peers: Vec<u32>,
    pub media: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Blocker {
    pub property: Option<Property>,
    pub action: String,
    pub deferred: bool,
    pub affected: usize,
    pub source: kxproject::planning::Source,
}

#[derive(Debug, Serialize)]
pub struct Field {
    pub property: Property,
    pub owner: Option<String>,
    pub status: Status,
    pub value: Option<kxproject::planning::Value>,
    pub unit: String,
    pub source: Option<kxproject::planning::Source>,
    pub alternatives: usize,
}

#[derive(Debug, Serialize)]
pub struct Point {
    pub id: u32,
    pub key: String,
    pub signal: String,
    pub function: String,
    pub channels: Vec<String>,
}

const PAGE: usize = 32;

pub fn query(project: &Project, revision: &str, request: Query, visible: impl Fn(&str) -> bool, affected: Option<&[String]>) -> Result<Context, JobError> {
    let staged = affected.is_some();
    let plan = project.planning();
    let invalid = || JobError::InvalidInput {};
    let exact = match &request {
        Query::Evidence { key, .. } | Query::Resolve { key } | Query::Explain { key } | Query::Trace { key } => plan.items().get_key_value(key),
        _ => None,
    };
    let mut entries = if let Some((id, item)) = exact {
        if !visible(id) {
            return Err(invalid());
        }
        vec![(id, item)]
    } else {
        plan.items().iter().filter(|(id, _)| visible(id)).collect::<Vec<_>>()
    };
    let text = |s: &str| if s.trim().is_empty() || s.len() > 256 { Err(invalid()) } else { Ok(s.trim().to_lowercase()) };
    let trace = matches!(&request, Query::Trace { .. });
    let mut evidence = None;
    let mut evidence_next = None;
    let mut details = false;
    let mut readiness = None;
    let mut intake = None;
    let mut partial = entries.len() != plan.items().len();
    let mut changes = None;
    let offset = match request {
        Query::Overview { offset } => offset,
        Query::Assembly { key, offset } => {
            if !entries.iter().any(|(id, item)| **id == key && item.kind == kxproject::planning::Kind::Plant) {
                return Err(invalid());
            }
            entries.retain(|(id, item)| **id == key || item.parent.as_ref() == Some(&key));
            details = true;
            offset
        }
        Query::Search { text: q, offset } => {
            let q = text(&q)?;
            entries.retain(|(id, item)| id.to_lowercase().contains(&q) || item.name.to_lowercase().contains(&q));
            offset
        }
        Query::Intake { target, key, required, offset } => {
            if required.len() > 100 || required.iter().any(|kind| matches!(kind, Kind::Plant | Kind::RoomType)) {
                return Err(invalid());
            }
            let mut missing_roles = Vec::new();
            let scope = if let Some(key) = key {
                text(&key)?;
                let root = plan.items().get(&key).filter(|item| visible(&key) && matches!(item.kind, Kind::Plant | Kind::RoomType)).ok_or_else(invalid)?;
                let includes = |id: &str| id == key || plan.items().get(id).is_some_and(|item| item.parent.as_ref() == Some(&key));
                entries.retain(|(id, _)| includes(id));
                partial = plan.items().keys().any(|id| includes(id) && !visible(id));
                if partial {
                    Scope::Incomplete
                } else {
                    // Each occurrence consumes one distinct child. A role says nothing about its article.
                    let mut available: Vec<_> = entries.iter().filter(|(_, item)| item.parent.is_some()).map(|(_, item)| item.kind).collect();
                    for kind in required {
                        if (kind == Kind::Room) != (root.kind == Kind::RoomType) {
                            return Err(invalid());
                        }
                        if let Some(i) = available.iter().position(|k| *k == kind) {
                            available.swap_remove(i);
                        } else {
                            missing_roles.push(kind);
                        }
                    }
                    Scope::Selected
                }
            } else {
                entries.retain(|(_, item)| matches!(item.kind, Kind::Plant | Kind::RoomType));
                if partial {
                    Scope::Incomplete
                } else if entries.is_empty() {
                    Scope::NoPlan
                } else {
                    Scope::Select
                }
            };
            let selected = matches!(scope, Scope::Selected);
            let ids: std::collections::BTreeSet<_> = entries.iter().map(|(id, _)| id.as_str()).collect();
            let report = project.scoped_readiness(target, |id| selected && ids.contains(id));
            let planning_blocked = !selected || !missing_roles.is_empty() || report.questions.iter().any(|q| q.blocker);
            // Planning evidence cannot establish support for a specific drawing assembly.
            let generation = match target {
                Target::Brief | Target::Hardware => Generation::NotRequested,
                Target::Principle | Target::Electrical => Generation::RequiresPreview,
                Target::Workshop => Generation::Unsupported,
            };
            intake = Some(Intake { scope, missing_roles, planning_blocked, generation });
            readiness = Some(report);
            details = selected;
            offset
        }
        Query::Readiness { offset, target } => {
            readiness = Some(project.scoped_readiness(target, &visible));
            details = true;
            offset
        }
        Query::Impact { offset } => {
            let ids = affected.ok_or_else(invalid)?;
            let mut scoped: Vec<_> = ids.iter().filter(|id| visible(id)).cloned().collect();
            scoped.sort();
            scoped.dedup();
            if offset > scoped.len() {
                return Err(invalid());
            }
            let page: Vec<_> = scoped.iter().skip(offset).take(PAGE).cloned().collect();
            entries.retain(|(id, _)| page.contains(id));
            changes = Some((page, scoped.len(), offset));
            0
        }
        Query::Evidence { key, property, offset } => {
            text(&key)?;
            if exact.is_none() {
                return Err(invalid());
            }
            let (_, decision) = plan.effective(&key, property).filter(|(owner, _)| visible(owner)).ok_or_else(invalid)?;
            let count = 1 + decision.alternatives.len() + decision.corroborations.len() + decision.rejected.len();
            if offset >= count {
                return Err(invalid());
            }
            evidence = Some(
                std::iter::once((Relation::Selected, &decision.selected))
                    .chain(decision.alternatives.iter().map(|e| (Relation::Alternative, e)))
                    .chain(decision.corroborations.iter().map(|e| (Relation::Corroboration, e)))
                    .chain(decision.rejected.iter().map(|e| (Relation::Rejected, e)))
                    .skip(offset)
                    .take(PAGE)
                    .map(|(relation, e)| Citation { relation, evidence: e.clone() })
                    .collect(),
            );
            evidence_next = (offset + PAGE < count).then_some(offset + PAGE);
            details = true;
            0
        }
        Query::Resolve { key } | Query::Explain { key } | Query::Trace { key } => {
            let q = text(&key)?;
            if entries.iter().any(|(id, _)| **id == key) {
                entries.retain(|(id, _)| **id == key);
            } else {
                entries.retain(|(id, item)| id.to_lowercase() == q || item.name.to_lowercase() == q || id.rsplit('.').next().is_some_and(|tag| tag.to_lowercase() == q));
            }
            if entries.len() != 1 {
                return Err(invalid());
            }
            details = true;
            0
        }
    };
    if offset > entries.len() {
        return Err(invalid());
    }
    let next = (offset + PAGE < entries.len()).then_some(offset + PAGE);
    let coverage = readiness.as_ref().map(|r| Coverage {
        target: r.target,
        visible: entries.len(),
        partial,
        blockers: r.questions.iter().filter(|q| q.blocker).count(),
        deferred: r.questions.iter().filter(|q| q.blocker && q.deferred).count(),
    });
    let mut items = Vec::new();
    for (id, item) in entries.into_iter().skip(offset).take(PAGE) {
        let mut fields = Vec::new();
        let mut points = Vec::new();
        if details {
            for &property in item.kind.keys() {
                let selected = plan.effective(id, property).filter(|(owner, _)| visible(owner));
                fields.push(Field {
                    property,
                    owner: selected.map(|(owner, _)| owner.to_owned()),
                    status: selected.map_or(Status::Open, |(_, d)| d.status),
                    value: selected.and_then(|(_, d)| d.selected.value.clone()),
                    unit: selected.map(|(_, d)| d.selected.unit.clone()).unwrap_or_default(),
                    source: selected.map(|(_, d)| d.selected.source.clone()),
                    alternatives: selected.map_or(0, |(_, d)| d.alternatives.len()),
                });
            }
            if trace {
                let device = item.binding.and_then(|id| match id {
                    kxproject::ObjectId::Aggregate(a) => project.objects().aggregates.get(a),
                    _ => None,
                });
                for (pid, p) in project.objects().data_points.iter() {
                    if !device.is_some_and(|a| a.plant == p.plant && a.tag() == p.aggregate.trim()) {
                        continue;
                    }
                    let Some(plant) = project.objects().plants.get(p.plant) else { continue };
                    if item.parent.as_ref().is_some_and(|owner| visible(owner)) {
                        points.push(Point { id: pid.as_u32(), key: p.key(&plant.code), signal: p.signal.clone(), function: p.code(), channels: vec![] });
                    }
                }
            }
        }
        let mut questions = Vec::new();
        let mut blockers = Vec::new();
        for question in readiness.iter().flat_map(|r| &r.questions).filter(|q| q.id == *id && q.blocker) {
            if !questions.contains(&question.action) {
                questions.push(question.action.clone());
            }
            blockers.push(Blocker { property: question.key, action: question.action.clone(), deferred: question.deferred, source: question.source.clone(), affected: question.affected.len() });
        }
        items.push(Entry {
            id: id.clone(),
            name: item.name.clone(),
            kind: item.kind,
            parent: item.parent.clone().filter(|p| visible(p)),
            fields,
            points,
            endpoints: vec![],
            products: vec![],
            functions: vec![],
            gaps: vec![],
            pages: vec![],
            questions,
            blockers,
        });
    }
    let (affected, next) = match changes {
        Some((ids, total, start)) => {
            let end = start + ids.len();
            (Some(ids), (end < total).then_some(end))
        }
        None => (None, next),
    };
    Ok(Context { intake, coverage, staged, revision: revision.into(), items, next: evidence_next.or(next), affected, evidence })
}
