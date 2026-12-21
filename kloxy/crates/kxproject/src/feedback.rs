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
    changed.description.functions.push(Function { key: "pump".into(), feedback: Some(feedback.clone()), ..Default::default() });
    let delta = p.apply(&Edit::Set(plant.into(), Object::Plant(changed))).unwrap().delta;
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
