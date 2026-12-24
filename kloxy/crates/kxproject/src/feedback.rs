//! Typed documentation of the relationship between a command and an observation.
use crate::{DataPoint, Id, IoKind, Plant, PointFunction, Project};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    CommandOn,
    CommandOff,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delay {
    Milliseconds(u32),
    Seconds(u32),
    Minutes(u32),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feedback {
    pub version: u32,
    pub command: Id<DataPoint>,
    pub observed: Id<DataPoint>,
    pub indication: Id<DataPoint>,
    pub condition: Condition,
    pub delay: Option<Delay>,
    pub source: String,
    pub unresolved: Vec<String>,
}

impl Delay {
    pub fn milliseconds(&self) -> u64 {
        match *self {
            Self::Milliseconds(n) => u64::from(n),
            Self::Seconds(n) => u64::from(n) * 1000,
            Self::Minutes(n) => u64::from(n) * 60000,
        }
    }
}
impl Feedback {
    /// Evaluate a validated control case for one continuous mismatch interval.
    /// The caller restarts the interval on every command or feedback change.
    pub fn alarm_due(&self, command: bool, observed: bool, elapsed_ms: u64) -> Option<bool> {
        let delay = self.delay.as_ref()?.milliseconds();
        if self.version != 1 || delay == 0 || !self.unresolved.is_empty() {
            return None;
        }
        let active = command == matches!(self.condition, Condition::CommandOn);
        Some(active && command != observed && elapsed_ms >= delay)
    }
}
impl std::fmt::Display for Delay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Milliseconds(n) => write!(f, "{n} ms"),
            Self::Seconds(n) => write!(f, "{n} s"),
            Self::Minutes(n) => write!(f, "{n} min"),
        }
    }
}

impl Condition {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::CommandOn => "Befehl EIN",
            Self::CommandOff => "Befehl AUS",
        }
    }
}

impl Project {
    pub(crate) fn control_expectation(&self, plant: &Plant, function: &crate::functions::Function, mut text: String) -> Result<String, String> {
        let key = |id| self.objects().data_points.get(id).map(|p| p.key(&plant.code)).ok_or("Funktionssignal fehlt");
        if let Some(fb) = &function.feedback {
            let delay = fb.delay.as_ref().map(ToString::to_string).unwrap_or_else(|| "Wartezeit offen".into());
            text.push_str(&format!(" · {} {} · Rückmeldung {} · Alarm {} · {} · {}", fb.condition.label(), key(fb.command)?, key(fb.observed)?, key(fb.indication)?, delay, fb.source));
            for question in &fb.unresolved {
                text.push_str(&format!(" · Offen – {question}"));
            }
        }
        for clause in &function.clauses {
            let target = clause.signal.map(key).transpose()?.unwrap_or_else(|| "Signal offen".into());
            text.push_str(&format!(" · {} · {} · {}", target, clause.expected, clause.source));
            if !clause.depends_on.is_empty() {
                let inputs = clause.depends_on.iter().copied().map(key).collect::<Result<Vec<_>, _>>()?;
                text.push_str(&format!(" · Abhängig von {}", inputs.join(", ")));
            }
            if let Some(delay) = &clause.delay {
                text.push_str(&format!(" · {delay}"));
            }
        }
        Ok(text)
    }
}

impl Feedback {
    pub fn roles(&self) -> [(&'static str, Id<DataPoint>, PointFunction); 3] {
        [("command", self.command, PointFunction::Switch), ("observed", self.observed, PointFunction::Feedback), ("indication", self.indication, PointFunction::Alarm)]
    }

    pub fn validate(&self, project: &Project, plant: Id<Plant>) -> Result<(), String> {
        if self.version != 1 {
            return Err("Unbekannte Version der Rückmeldeüberwachung.".into());
        }
        if self.source.trim().is_empty() || self.unresolved.iter().any(|s| s.trim().is_empty()) {
            return Err("Quelle oder offene Frage fehlt.".into());
        }
        match self.delay {
            Some(Delay::Seconds(0) | Delay::Minutes(0) | Delay::Milliseconds(0)) => return Err("Die Wartezeit muss positiv sein.".into()),
            None if self.unresolved.is_empty() => return Err("Wartezeit oder offene Frage angeben.".into()),
            _ => {}
        }
        let mut aggregate = None;
        for (role, id, kind) in self.roles() {
            let point = project.objects().data_points.get(id).ok_or("Datenpunkt fehlt.")?;
            let tag = point.aggregate.trim();
            if point.plant != plant || point.function != kind || (point.io != IoKind::Bus && point.io != kind.io()) || tag.is_empty() || aggregate.is_some_and(|a| a != tag) {
                return Err(format!("Datenpunkt {} passt nicht zu {role}.", id.as_u32()));
            }
            aggregate = Some(tag);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Requirement {
    Enable,
    Interlock,
    State,
    Setpoint,
    Alarm,
    Dependency,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clause {
    pub kind: Requirement,
    pub source: String,
    pub expected: String,
    pub signal: Option<Id<DataPoint>>,
    pub depends_on: Vec<Id<DataPoint>>,
    pub delay: Option<Delay>,
}
impl Clause {
    pub fn points(&self) -> impl Iterator<Item = Id<DataPoint>> + '_ {
        self.signal.into_iter().chain(self.depends_on.iter().copied())
    }
}
impl Project {
    pub fn functional_evidence(&self) -> Vec<serde_json::Value> {
        let mut report = vec![];
        for (id, plant) in self.objects().plants.iter() {
            for f in &plant.description.functions {
                let mut gaps = vec![];
                let mut points = std::collections::BTreeSet::new();
                points.extend(f.point);
                if let Some(fb) = &f.feedback {
                    points.extend(fb.roles().map(|(_, p, _)| p));
                    gaps.extend(fb.unresolved.clone());
                }
                for (index, c) in f.clauses.iter().enumerate() {
                    points.extend(c.points());
                    if c.kind == Requirement::Unsupported {
                        gaps.push(format!("Nicht unterstützt: {}", c.expected))
                    }
                    if c.source.trim().is_empty() || c.expected.trim().is_empty() || c.signal.is_none() {
                        gaps.push(format!("Quelle, Ziel oder Signal fehlt: {}", index + 1))
                    }
                    if matches!(c.kind, Requirement::Enable | Requirement::Interlock | Requirement::Dependency) && c.depends_on.is_empty() {
                        gaps.push("Abhängiges Signal fehlt".into())
                    }
                    if c.signal.is_some_and(|s| c.depends_on.contains(&s))
                        || f.clauses[..index].iter().any(|b| b.kind == c.kind && b.signal == c.signal && b.depends_on == c.depends_on && (b.expected != c.expected || b.delay != c.delay))
                    {
                        gaps.push(format!("Widerspruch: {}", index + 1))
                    }
                }
                if f.min.zip(f.max).is_some_and(|(lo, hi)| lo > hi) {
                    gaps.push("Sollwertgrenzen widersprüchlich".into())
                }
                if points.is_empty() {
                    gaps.push("Nur Text, Signalbezug fehlt".into())
                }
                let count = points.len();
                let evidence: Vec<_> = points.into_iter().filter_map(|p| self.objects().data_points.get(p).filter(|d| d.plant == id).map(|d| (p, d.key(&plant.code)))).collect();
                if evidence.len() < count {
                    gaps.push("Signal fehlt oder gehört zu einer anderen Anlage".into())
                }
                report.push(serde_json::json!({"plant":plant.code,"function":f,"signals":evidence,"gaps":gaps,"test":format!("fn-{}",f.key),"controller_tested":false}));
            }
        }
        report
    }
}
#[test]
fn feedback_survives_copy_undo_and_file_round_trip() {
    use crate::{functions::Function, Aggregate, DataPoint, Edit, Object, ObjectId};
    let mut p = Project::new();
    let mut add = |obj| p.apply(&Edit::Add(obj)).unwrap().new.unwrap();
    let ObjectId::Plant(plant) = add(Object::Plant(Plant { code: "H01".into(), ..Default::default() })) else { panic!() };
    add(Object::Aggregate(Aggregate { plant, code: "PU".into(), number: "001".into(), ..Default::default() }));
    let mut point = |function: PointFunction| {
        let ObjectId::DataPoint(id) = add(Object::DataPoint(DataPoint { plant, aggregate: "PU001".into(), function, number: 1, io: function.io(), ..Default::default() })) else { panic!() };
        id
    };
    let feedback = Feedback {
        version: 1,
        command: point(PointFunction::Switch),
        observed: point(PointFunction::Feedback),
        indication: point(PointFunction::Alarm),
        source: "brief".into(),
        condition: Condition::CommandOn,
        delay: Some(Delay::Seconds(30)),
        unresolved: vec![],
    };
    let mut changed = p.objects().plants.get(plant).unwrap().clone();
    changed.description.functions.push(Function {
        key: "pump".into(),
        clauses: vec![Clause { kind: Requirement::Enable, source: "Brief".into(), expected: "on".into(), signal: Some(feedback.command), depends_on: vec![feedback.observed], delay: None }],
        feedback: Some(feedback.clone()),
        ..Default::default()
    });
    let delta = p.apply(&Edit::Set(plant.into(), Object::Plant(changed))).unwrap().delta;
    let old = p.protocol(plant).unwrap();
    let (aggregate, original) = p.objects().aggregates.iter().next().map(|(id, a)| (id, a.clone())).unwrap();
    let mut replacement = original.clone();
    replacement.article = "Replacement".into();
    let mut bus = original.clone();
    bus.connection = crate::Connection::Bus;
    for device in [replacement, bus] {
        let edit = p.apply(&Edit::Set(aggregate.into(), Object::Aggregate(device))).unwrap().delta;
        let changed = Project::from_text(&p.to_text()).unwrap().protocol(plant).unwrap();
        assert_ne!(old.tests.iter().find(|t| t.id == "fn-pump").unwrap().definition, changed.tests.iter().find(|t| t.id == "fn-pump").unwrap().definition);
        p.revert(&edit).unwrap();
        assert_eq!(old.tests, p.protocol(plant).unwrap().tests);
    }
    let expected = &old.tests.iter().find(|t| t.id == "fn-pump").unwrap().expected;
    for field in ["30 s", "Befehl EIN", "Brief", "Abhängig von"] {
        assert!(expected.contains(field), "{expected}");
    }
    let mut prior = p.objects().plants.get(plant).unwrap().clone();
    let mut previous = old.tests.iter().find(|t| t.id == "fn-pump").unwrap().clone();
    previous.expected.clear();
    previous.result.state = crate::commissioning::State::Passed;
    prior.commissioning.insert(previous.id.clone(), previous);
    let legacy = p.apply(&Edit::Set(plant.into(), Object::Plant(prior))).unwrap().delta;
    let check = p.protocol(plant).unwrap();
    let stale = check.tests.iter().find(|t| t.id == "fn-pump").unwrap();
    assert!(stale.outdated);
    assert_eq!(stale.result.state, crate::commissioning::State::Open);
    p.revert(&legacy).unwrap();
    let mut updated = p.objects().plants.get(plant).unwrap().clone();
    updated.description.functions[0].feedback.as_mut().unwrap().delay = Some(Delay::Seconds(45));
    let delay = p.apply(&Edit::Set(plant.into(), Object::Plant(updated))).unwrap().delta;
    let new = p.protocol(plant).unwrap();
    let revised = &new.tests.iter().find(|t| t.id == "fn-pump").unwrap().expected;
    assert_eq!(*revised, expected.replace("30 s", "45 s"));
    assert_eq!(old.tests.iter().zip(&new.tests).filter(|(a, b)| a.definition != b.definition).map(|(_, b)| b.id.as_str()).collect::<Vec<_>>(), ["fn-pump"]);
    assert_eq!(p.functional_evidence()[0]["controller_tested"], false);
    p.revert(&delay).unwrap();
    let mut reopened = Project::from_text(&p.to_text()).unwrap();
    let (other, _) = reopened.copy_plant(plant, "H02", "").unwrap();
    let copied = reopened.objects().plants.get(other).unwrap().description.functions[0].feedback.as_ref().unwrap();
    copied.validate(&reopened, other).unwrap();
    assert_ne!(copied.observed, feedback.observed);
    let mut invalid = feedback.clone();
    invalid.observed = feedback.command;
    assert!(invalid.validate(&p, plant).is_err());
    invalid = feedback.clone();
    invalid.version = 2;
    assert!(invalid.validate(&p, plant).is_err());
    let mut observed = p.objects().data_points.get(feedback.observed).unwrap().clone();
    observed.number = 2;
    p.apply(&Edit::Set(feedback.observed.into(), Object::DataPoint(observed))).unwrap();
    feedback.validate(&p, plant).unwrap();
    p.revert(&delta).unwrap();
    assert!(p.objects().plants.get(plant).unwrap().description.functions.is_empty());
}
