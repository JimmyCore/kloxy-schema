//! Public control fixtures use the same editable project as the planning replay.
//! No issue or reviewer approval is written.
use kxcore::Workspace;
use kxproject::{
    feedback::{Condition, Delay, Feedback},
    functions::Function,
    Aggregate, DataPoint, Edit, Object, ObjectId, Plant, PointFunction, Project,
};
use serde_json::{json, Value};
fn add(p: &mut Project, o: Object) -> ObjectId {
    p.apply(&Edit::Add(o)).unwrap().new.unwrap()
}
pub(super) fn prepare(w: &mut Workspace, family: &str) -> Value {
    if let Some(link) = w.doc.project.as_mut() {
        configure(&mut link.project, family, Some(link.schematic));
        link.project.save(&link.file).unwrap();
    } else {
        let book = w.doc.kloxy.as_mut().unwrap();
        let mut p = if book.own_objects().is_empty() { Project::new() } else { Project::from_text(book.own_objects()).unwrap() };
        configure(&mut p, family, None);
        book.set_own_objects(p.to_text());
    }
    super::physical::install(w, family);
    super::physical::observe(w, family)
}
fn configure(p: &mut Project, family: &str, schematic: Option<kxproject::Id<kxproject::Schematic>>) {
    let (code, group) = match family {
        "heating" => ("H01", "PU"),
        "ventilation" => ("L30", "TF"),
        "cooling" => ("K01", "TF"),
        _ => unreachable!(),
    };
    let found = p.objects().plants.iter().find(|(_, v)| v.code == code).map(|(id, _)| id);
    let plant = found.unwrap_or_else(|| {
        let ObjectId::Plant(id) = add(p, Object::Plant(Plant { code: code.into(), schematic, ..Default::default() })) else { unreachable!() };
        id
    });
    let tag = format!("{group}001");
    if !p.objects().aggregates.iter().any(|(_, a)| a.plant == plant && a.tag() == tag) {
        add(p, Object::Aggregate(Aggregate { plant, code: group.into(), number: "001".into(), ..Default::default() }));
    }
    let mut point = |function: PointFunction, text: &str| {
        let existing = p.objects().data_points.iter().find(|(_, d)| d.plant == plant && d.aggregate == tag && d.function == function && d.number == 1).map(|(id, _)| id);
        existing.unwrap_or_else(|| {
            let ObjectId::DataPoint(id) = add(p, Object::DataPoint(DataPoint { plant, aggregate: tag.clone(), function, number: 1, io: function.io(), text: text.into(), ..Default::default() }))
            else {
                unreachable!()
            };
            id
        })
    };
    if family == "heating" {
        let feedback = Feedback {
            version: 1,
            command: point(PointFunction::Switch, "Pumpe ein"),
            observed: point(PointFunction::Feedback, "Pumpe läuft"),
            indication: point(PointFunction::Alarm, "Rückmeldung fehlt"),
            source: "H01 / PU001".into(),
            condition: Condition::CommandOn,
            delay: Some(Delay::Seconds(5)),
            unresolved: vec![],
        };
        feedback.validate(p, plant).unwrap();
        let mut updated = p.objects().plants.get(plant).unwrap().clone();
        updated.description.functions.push(Function { key: "run-monitor".into(), text: "Rückmeldung prüfen".into(), point: Some(feedback.observed), feedback: Some(feedback), ..Default::default() });
        p.apply(&Edit::Set(plant.into(), Object::Plant(updated))).unwrap();
    } else {
        point(PointFunction::Measure, if family == "ventilation" { "Zulufttemperatur" } else { "Rücklauftemperatur" });
    }
}
fn records(w: &mut Workspace, family: &str) -> Value {
    let csv = |w: &mut Workspace, name| kxdocs::lists::csv_text(&w.doc.table_data(name).unwrap());
    let materials = csv(w, "stueck").lines().filter(|r| r.starts_with("TEST-")).map(str::to_owned).collect::<Vec<_>>();
    let io = csv(w, "datenpunkte");
    let code = match family {
        "heating" => "H01",
        "ventilation" => "L30",
        "cooling" => "K01",
        _ => unreachable!(),
    };
    let prefix = format!("{code};");
    let points = io.lines().filter(|r| r.starts_with(&prefix)).collect::<Vec<_>>();
    let mut result = json!({"materials":materials,"points":points});
    if family == "ventilation" {
        let list = csv(w, "klemmen");
        result["terminals"] = json!(list.lines().filter(|r| r.contains("102X")).collect::<Vec<_>>());
    }
    if family == "heating" {
        let p = &w.doc.project.as_ref().unwrap().project;
        let (id, plant) = p.objects().plants.iter().find(|(_, v)| v.code == code).unwrap();
        let monitor = plant.description.functions.iter().find(|f| f.key == "run-monitor").unwrap().feedback.as_ref().unwrap();
        monitor.validate(p, id).unwrap();
        let protocol = w.ga_board(id).unwrap().protocol;
        let test = protocol.tests.iter().find(|t| t.id == "fn-run-monitor").unwrap();
        assert!(!test.outdated);
        let actual = monitor.roles().map(|(_, key, _)| p.objects().data_points.get(key).unwrap().key(code));
        let delay = monitor.delay.as_ref().unwrap().milliseconds();
        let onset = [0, 4999, 5000, 5001].into_iter().find(|&ms| monitor.alarm_due(true, false, ms) == Some(true));
        assert_eq!(monitor.alarm_due(true, true, 5001), Some(false));
        assert_eq!(monitor.alarm_due(false, false, 5001), Some(false));
        result["alarm"] = json!({"signals":actual,"test":test.id,"delay":delay,"onset":onset});
    }
    result
}
pub(super) fn check(mut w: Workspace, family: &str, initial: Value) -> Value {
    let path = w.doc.project_path().unwrap().clone();
    assert_eq!(initial, super::physical::observe(&w, family));
    let standalone = w.doc.project.is_none();
    if standalone {
        let result = w.project_create();
        assert!(result.ok, "{}", result.message);
    }

    w.save().unwrap();
    let saved = records(&mut w, family);
    drop(w);
    let mut cold = Workspace::open(&path);
    let reopened = records(&mut cold, family);
    assert_eq!(saved, reopened);
    let after = super::physical::observe(&cold, family);
    assert_eq!(initial, after);
    json!({"input":initial,"reopened":after,"addedProject":standalone,"outputs":reopened})
}
