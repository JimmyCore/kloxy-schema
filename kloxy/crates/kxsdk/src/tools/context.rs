//! Project-scoped planning reads. Hosts provide the revision and visibility policy.
//! No catalogue access, file paths or write authority are accepted from a caller.
use super::engineering::JobError;
use kxproject::{
    planning::{Property, Status, Target},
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
    Explain {
        key: String,
    },
    Trace {
        key: String,
    },
    Readiness {
        #[serde(default)]
        offset: usize,
    },
    Impact {
        #[serde(default)]
        offset: usize,
    },
}

#[derive(Debug, Serialize)]
pub struct Context {
    pub revision: String,
    pub staged: bool,
    pub items: Vec<Entry>,
    pub next: Option<usize>,
    /// None when there is no staged change to inspect.
    pub affected: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub kind: kxproject::planning::Kind,
    pub parent: Option<String>,
    pub fields: Vec<Field>,
    pub points: Vec<Point>,
    pub gaps: Vec<String>,
    pub pages: Vec<i64>,
    pub questions: Vec<String>,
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
    let mut entries = plan.items().iter().filter(|(id, _)| visible(id)).collect::<Vec<_>>();
    let text = |s: &str| if s.trim().is_empty() || s.len() > 256 { Err(invalid()) } else { Ok(s.trim().to_lowercase()) };
    let trace = matches!(&request, Query::Trace { .. });
    let mut details = false;
    let mut readiness = None;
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
        Query::Readiness { offset } => {
            readiness = Some(project.planning_snapshot(Target::Electrical).readiness);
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
        let questions = readiness.iter().flat_map(|r| &r.questions).filter(|q| q.id == *id && q.blocker).map(|q| q.action.clone()).collect();
        items.push(Entry { id: id.clone(), name: item.name.clone(), kind: item.kind, parent: item.parent.clone().filter(|p| visible(p)), fields, points, gaps: vec![], pages: vec![], questions });
    }
    let (affected, next) = match changes {
        Some((ids, total, start)) => {
            let end = start + ids.len();
            (Some(ids), (end < total).then_some(end))
        }
        None => (None, next),
    };
    Ok(Context { staged, revision: revision.into(), items, next, affected })
}
