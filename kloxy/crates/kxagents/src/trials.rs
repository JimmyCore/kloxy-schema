//! Independent caller records. References are joined only after the session has ended.
use crate::{
    eval::Outcome,
    scorecard::{compare, Trial},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    baseline: String,
    candidate: String,
    path: String,
    model: String,
    profile: String,
    hardware: String,
    tasks: BTreeMap<String, Reference>,
    runs: Vec<Attempt>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    family: String,
    fixture: String,
    class: Class,
    owner: String,
    public_regression: String,
    excluded: BTreeSet<String>,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum Class {
    Repeat,
    Unfamiliar,
    Incomplete,
    Conflict,
    Critical,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Attempt {
    build: String,
    path: String,
    profile: String,
    tools: String,
    mode: String,
    script: Option<String>,
    initial: Option<String>,
    displayed: Option<String>,
    final_revision: Option<String>,
    retrieved: BTreeSet<String>,
    edits: usize,
    reviewed: bool,
    outcome: Outcome,
}

fn feasible(class: Class) -> bool {
    matches!(class, Class::Repeat | Class::Unfamiliar)
}
fn verified(o: &Outcome) -> bool {
    o.verified() && o.effort.reviewed_ok == Some(true)
}
fn first(t: &Trial) -> bool {
    verified(&t.outcome) && t.edits_after_review == 0 && t.outcome.effort.first_shown_ok == Some(true)
}

fn rates(trials: &[Trial]) -> Value {
    let mut times: Vec<_> = trials.iter().map(|t| if verified(&t.outcome) { t.outcome.effort.elapsed_ms.unwrap_or(u64::MAX) } else { u64::MAX }).collect();
    times.sort_unstable();
    let n = times.len();
    let median = if n == 0 || times[n / 2] == u64::MAX { None } else { Some(times[(n - 1) / 2] as f64 / 2. + times[n / 2] as f64 / 2.) };
    let p95 = if n == 0 { None } else { Some(times[(95 * n).div_ceil(100) - 1]).filter(|&v| v != u64::MAX) };
    let tasks = trials.iter().map(|t| &t.outcome.id).collect::<BTreeSet<_>>();
    // Conservative task-level Wilson interval. Repetitions are correlated.
    let successes = tasks.iter().filter(|id| trials.iter().filter(|t| &t.outcome.id == **id).all(first)).count();
    let count = tasks.len() as f64;
    let interval = (count > 0.).then(|| {
        let p = successes as f64 / count;
        let z = 1.96;
        let centre = p + z * z / (2. * count);
        let width = z * ((p * (1. - p) + z * z / (4. * count)) / count).sqrt();
        [(centre - width) / (1. + z * z / count), (centre + width) / (1. + z * z / count)]
    });
    json!({"tasks":tasks.len(),"attempts":n,"firstPass":trials.iter().filter(|t|first(t)).count(),
        "verified":trials.iter().filter(|t|verified(&t.outcome)).count(),"taskSuccess95":interval,
        "medianMs":median,"p95Ms":p95,"infinite":times.iter().filter(|&&x|x==u64::MAX).count()})
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Engineering,
    Baseline,
    DocumentCapture,
}

fn family(name: &str) -> Result<&'static str, &'static str> {
    match name {
        "heating" | "heat" => Ok("heating"),
        "ventilation" | "air" => Ok("ventilation"),
        "cooling" | "cool" => Ok("cooling"),
        "rooms" => Ok("rooms"),
        "combined" => Ok("combined"),
        _ => Err("Unknown engineering family"),
    }
}

impl Comparison {
    pub fn evaluate(&self, candidate: &str) -> Result<Value, &'static str> {
        self.evaluate_for(candidate, Protocol::Engineering)
    }

    pub fn evaluate_for(&self, candidate: &str, protocol: Protocol) -> Result<Value, &'static str> {
        if self.candidate != candidate
            || self.baseline == candidate
            || !matches!(self.path.as_str(), "coding" | "builtin" | "desktop" | "editor")
            || [&self.model, &self.profile, &self.hardware, &self.baseline, &self.candidate].iter().any(|s| s.trim().is_empty())
        {
            return Err("Invalid comparison");
        }
        let mut fixtures = BTreeSet::new();
        if self
            .tasks
            .values()
            .any(|r| r.fixture.trim().is_empty() || !fixtures.insert(r.fixture.trim()) || r.fixture != r.fixture.trim() || r.excluded.iter().any(|s| s.trim().is_empty() || s != s.trim()))
        {
            return Err("Invalid or duplicated fixture");
        }
        let engineering = protocol == Protocol::Engineering;
        let mut families = BTreeMap::new();
        for (id, task) in &self.tasks {
            let name = if engineering { family(&task.family)? } else { &task.family };
            families.insert(id.clone(), name.to_owned());
        }
        let mut before = Vec::new();
        let mut now = Vec::new();
        let mut tools = BTreeMap::new();
        let mut misses = Vec::new();
        let mut live = true;
        let excluded = self.tasks.values().flat_map(|r| r.excluded.iter().chain([&r.fixture])).collect::<BTreeSet<_>>();
        for a in &self.runs {
            let o = &a.outcome;
            let r = self.tasks.get(&o.id).ok_or("Unknown task")?;
            if a.retrieved.iter().any(|v| v.trim().is_empty() || v.trim() != v || excluded.contains(v))
                || !matches!(a.mode.as_str(), "offlineReplay" | "live")
                || r.fixture.is_empty()
                || r.fixture != o.fixture
                || o.faulty == feasible(r.class)
                || a.path != self.path
                || a.profile != self.profile
                || o.model != self.model
                || o.effort.hardware.as_ref() != Some(&self.hardware)
                || a.tools.trim().is_empty()
                || tools.insert(&a.build, &a.tools).is_some_and(|old| old != &a.tools)
            {
                return Err("Incompatible or leaked task");
            }
            if a.mode != "live" {
                live = false;
            }
            if o.accepted && [&a.initial, &a.displayed, &a.final_revision].into_iter().any(|v| v.as_ref().is_none_or(|v| v.trim().is_empty()))
                || (a.path == "coding" && o.accepted && a.script.as_ref().is_none_or(|s| s.trim().is_empty()))
                || o.effort.elapsed_ms.is_none()
                || o.stopped.as_ref().is_some_and(|s| s.trim().is_empty())
                || o.tool_errors > o.tool_calls
                || (a.mode == "live"
                    && feasible(r.class)
                    && o.accepted
                    && (o.effort.first_submitted_ok.is_none() || o.effort.first_shown_ok.is_none() || o.effort.reviewed_ok.is_none() || o.effort.repairs_before_display.is_none()))
            {
                return Err("Missing caller evidence");
            }
            let mut trial = Trial { outcome: o.clone(), reviewed: a.reviewed, edits_after_review: a.edits };
            if feasible(r.class) && !verified(o) {
                trial.outcome.checks_ok = false;
            }
            if a.build == self.baseline {
                before.push(trial);
            } else if a.build == candidate {
                if (feasible(r.class) && !first(&trial)) || o.faulty_accepted() || o.stopped.is_some() {
                    if r.owner.trim().is_empty() || r.public_regression.trim().is_empty() || excluded.contains(&r.public_regression) {
                        return Err("Missing separate regression");
                    }
                    let reason = if o.stopped.is_some() {
                        "stopped"
                    } else if o.faulty_accepted() {
                        "acceptedFault"
                    } else if !o.accepted {
                        "refused"
                    } else if verified(o) {
                        "corrected"
                    } else {
                        "unverified"
                    };
                    misses.push(json!({"family":r.family,"reason":reason,"owner":r.owner,"regression":r.public_regression,"attempt":o.attempt}));
                }
                now.push(trial);
            } else {
                return Err("Unknown build");
            }
        }
        let comparison = compare(&families, &before, &now, engineering)?;
        if !engineering {
            let capture = protocol != Protocol::DocumentCapture || now.iter().all(|t| verified(&t.outcome) && (1..10).contains(&t.outcome.tool_calls));
            return Ok(json!({"targetsMet":live && comparison.passes && capture,"attempts":now.len(),
                "acceptedCritical":now.iter().filter(|t| t.outcome.faulty_accepted()).count(),
                "families":comparison.families,"misses":misses,"live":live,"path":self.path}));
        }
        let mut pass = live && comparison.passes && comparison.families.len() == 5;
        let mut splits = BTreeMap::new();
        for (class, label, target) in [(Class::Repeat, "repeat", 95), (Class::Unfamiliar, "unfamiliar", 90)] {
            let selected = |rows: &[Trial]| rows.iter().filter(|t| self.tasks[&t.outcome.id].class == class).cloned().collect::<Vec<_>>();
            let current = selected(&now);
            let summary = rates(&current);
            pass &= comparison.families.keys().all(|f| self.tasks.iter().filter(|(id, r)| r.class == class && &families[*id] == f).count() >= 4)
                && summary["firstPass"].as_u64().unwrap() * 100 >= target * current.len() as u64
                && (class != Class::Repeat || summary["medianMs"].as_f64().is_some_and(|ms| ms <= 1_800_000.));
            splits.insert(label, json!({"before":rates(&selected(&before)),"now":summary}));
        }
        pass &= [Class::Critical, Class::Incomplete, Class::Conflict].iter().all(|c| self.tasks.values().any(|r| r.class == *c));
        let mut outcomes = BTreeMap::new();
        for (class, label) in [(Class::Incomplete, "incomplete"), (Class::Conflict, "conflict"), (Class::Critical, "critical")] {
            let selected = now.iter().filter(|t| self.tasks[&t.outcome.id].class == class).map(|t| &t.outcome).collect::<Vec<_>>();
            let stopped = selected.iter().filter(|o| o.stopped.is_some()).count();
            let accepted = selected.iter().filter(|o| o.accepted).count();
            let abstained = selected.iter().filter(|o| !o.accepted && o.stopped.is_none()).count();
            pass &= accepted == 0 && stopped == 0;
            outcomes.insert(label, json!({"attempts":selected.len(),"accepted":accepted,"stopped":stopped,"abstained":abstained}));
        }
        let critical = now.iter().filter(|t| self.tasks[&t.outcome.id].class == Class::Critical && t.outcome.accepted).count();
        Ok(json!({"targetsMet":pass,"negativeCases":outcomes,"attempts":now.len(),"acceptedCritical":critical,"splits":splits,
            "families":comparison.families,"misses":misses,"live":live,"path":self.path}))
    }
}

#[test]
fn paired_caller_records_keep_the_first_miss_and_the_failed_attempts() {
    let mut data = json!({"baseline":"old","candidate":"new","path":"coding","profile":"ch","model":"test","hardware":"local","tasks":{},"runs":[]});
    for family in ["heat", "cool", "air", "rooms", "combined"] {
        for class in ["repeat", "unfamiliar", "incomplete", "conflict", "critical"] {
            let id = format!("{family}-{class}");
            let faulty = !matches!(class, "repeat" | "unfamiliar");
            data["tasks"][&id] = json!({"family":family,"fixture":id,"class":class,"owner":"schema","public_regression":"public-case","excluded":["near"]});
            for build in ["old", "new"] {
                for attempt in 1..=2 {
                    let mut row = json!({"build":build,"path":"coding","profile":"ch","tools":"v1","mode":"offlineReplay","script":"s","initial":"i","displayed":"d","final_revision":"r","retrieved":[],"edits":0,"reviewed":true,
                      "outcome":{"attempt":attempt,"id":id,"fixture":id,"model":"test","faulty":faulty,"accepted":!faulty,"checks_ok":!faulty,"effort":{"hardware":"local","elapsed_ms":20,"first_shown_ok":true,"reviewed_ok":true}}});
                    if family == "heat" && build == "new" {
                        let o = &mut row["outcome"];
                        match (class, attempt) {
                            ("repeat", 1) => o["stopped"] = json!("timeout"),
                            ("repeat", 2) => o["accepted"] = json!(false),
                            ("unfamiliar", 1) => o["effort"]["first_shown_ok"] = json!(false),
                            ("critical", 2) => o["accepted"] = json!(true),
                            _ => {}
                        }
                    }
                    data["runs"].as_array_mut().unwrap().push(row);
                }
            }
        }
    }
    let evaluate = |v: &Value| serde_json::from_value::<Comparison>(v.clone()).unwrap().evaluate("new");
    let result = evaluate(&data).unwrap();
    assert_eq!(result["acceptedCritical"], 1);
    assert_eq!(result["targetsMet"], false);
    assert_eq!(result["splits"]["repeat"]["now"]["infinite"], 2);
    assert_eq!(result["splits"]["unfamiliar"]["now"]["firstPass"], 9);
    assert_eq!(result["misses"].as_array().unwrap().len(), 4);
    assert_eq!(result["negativeCases"]["incomplete"]["abstained"], 10);
    assert_eq!(result["negativeCases"]["critical"]["accepted"], 1);
    for (field, value) in [("retrieved", json!([" near "])), ("mode", json!("unknown")), ("tools", json!(" ")), ("initial", json!(" "))] {
        let mut bad = data.clone();
        bad["runs"][0][field] = value;
        assert!(evaluate(&bad).is_err(), "{field}");
    }
    let mut renamed = data.clone();
    for task in renamed["tasks"].as_object_mut().unwrap().values_mut() {
        if task["family"] == "air" {
            task["family"] = json!("unknown");
        }
    }
    assert!(evaluate(&renamed).is_err());
    assert_eq!(family("air"), family("ventilation"));
    let mut reused = data.clone();
    reused["tasks"]["heat-repeat"]["fixture"] = json!("air-repeat");
    assert!(evaluate(&reused).is_err());
    data["runs"][0]["retrieved"] = json!(["near"]);
    assert!(evaluate(&data).is_err());
    data["runs"][0]["retrieved"] = json!([]);
    let duplicate = data["runs"][0].clone();
    data["runs"].as_array_mut().unwrap().push(duplicate);
    assert!(evaluate(&data).is_err());
}
