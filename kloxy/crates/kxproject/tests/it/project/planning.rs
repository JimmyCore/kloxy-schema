use super::{
    derive::{catalog, options},
    fixture::{add, sample, space},
};
use kxproject::planning::{Value, *};
use kxproject::{Delta, Object, ObjectId, Project, Space, SpaceKind};
fn source() -> Source {
    Source { document: "Brief".into(), version: "1".into(), location: "1".into(), author: "Test".into() }
}
fn draft(id: &str, kind: Kind, parent: Option<&str>) -> Action {
    Action::Add { id: id.into(), kind, name: id.into(), parent: parent.map(String::from), quantity: (kind == Kind::RoomType).then_some(24), source: source() }
}
fn set(id: &str, key: Property, status: Status, value: Option<Value>) -> Action {
    let unit = if key == Property::Power && value.is_some() { "kW" } else { "" };
    Action::Set { id: id.into(), key, status, evidence: Evidence { value, unit: unit.into(), source: source() }, reason: "test".into() }
}
fn batch(p: &mut Project, actions: Vec<Action>) -> Result<Delta, String> {
    p.plan_batch(&Request { revision: p.planning_revision(), actions, target: Target::Brief }, Authority::Planner, "Reviewer", None, &catalog(), &Default::default())
}
#[test]
fn school_schedule_keeps_exceptions_and_counts_only_unique_bindings() {
    let mut s = sample();
    let p = &mut s.p;
    let floor = add(p, Object::Space(Space { kind: SpaceKind::Floor, parent: Some(s.building), code: "E1".into(), ..Default::default() }), space);
    batch(p, vec![draft("K", Kind::RoomType, None), set("K", Property::Cooling, Status::Confirmed, Some(Value::Flag(true)))]).unwrap();
    assert_eq!(p.planning_snapshot(Target::Brief).counts["K"].remaining, 24);
    let mut actions = vec![];
    for n in 0..24 {
        let id = format!("R{n}");
        let guid = format!("G{n}");
        let r = add(p, Object::Space(Space { kind: SpaceKind::Room, parent: Some(floor), code: id.clone(), ifc_guid: guid.clone(), ..Default::default() }), space);
        actions.push(draft(&id, Kind::Room, Some("K")));
        actions.push(Action::Match { id, room: (n < 20).then_some(ObjectId::Space(r)), guid: (n >= 20).then_some(guid) });
        if n == 19 {
            batch(p, std::mem::take(&mut actions)).unwrap();
            assert_eq!(p.planning_snapshot(Target::Brief).counts["K"].remaining, 4);
        }
    }
    batch(p, actions.clone()).unwrap();
    assert!(batch(p, actions).unwrap().is_empty());
    batch(p, vec![set("R0", Property::Cooling, Status::Excluded, None)]).unwrap();
    let before = p.clone();
    let delta = batch(p, vec![set("K", Property::Cooling, Status::Confirmed, Some(Value::Flag(false)))]).unwrap();
    let diff = before.planning_preview(p, Target::Electrical);
    assert_eq!(diff.impact.affected.iter().filter(|x| x.starts_with('R')).count(), 23);
    assert!(diff.impact.preserved.contains("R0"));
    assert_eq!(diff.snapshot.readiness.questions.iter().filter(|q| q.key == Some(Property::Heating)).count(), 1);
    let cold = Project::from_text(&p.to_text()).unwrap();
    assert_eq!(serde_json::to_value(&diff).unwrap(), serde_json::to_value(before.planning_preview(&cold, Target::Electrical)).unwrap());
    p.revert(&delta).unwrap();
    assert_eq!(*p, before);
    p.reapply(&delta).unwrap();
    assert_eq!(*p, cold);
    batch(p, vec![Action::Count { id: "K".into(), quantity: 22, source: source() }]).unwrap();
    assert_eq!(p.planning_snapshot(Target::Brief).counts["K"].excess, 2);
}
fn pump() -> Vec<Action> {
    vec![
        draft("H", Kind::Plant, None),
        draft("P", Kind::Pump, Some("H")),
        set("H", Property::Medium, Status::Confirmed, Some(Value::Text("Water".into()))),
        set("P", Property::Communication, Status::Default, Some(Value::Text("wired".into()))),
    ]
}
#[test]
fn proposals_conflicts_rejection_stale_and_atomicity() {
    let mut p = Project::new();
    let legacy = p.to_text();
    let stale = Request { revision: p.planning_revision(), actions: pump(), target: Target::Brief };
    batch(&mut p, pump()).unwrap();
    assert!(p.plan_batch(&stale, Authority::Planner, "A", None, &catalog(), &Default::default()).is_err());
    let review = |choice| Action::Review { id: "P".into(), key: Property::Communication, choice };
    let status = |p: &Project| p.planning().effective("P", Property::Communication).unwrap().1.status;
    assert_eq!(status(&Project::from_text(&p.to_text()).unwrap()), Status::Default);
    batch(&mut p, vec![review(Choice::Accept(0))]).unwrap();
    let suggestion = set("P", Property::Communication, Status::Proposed, Some(Value::Text("bus".into())));
    batch(&mut p, vec![suggestion.clone()]).unwrap();
    assert_eq!(status(&p), Status::Conflict);
    batch(&mut p, vec![review(Choice::Reject(1))]).unwrap();
    assert!(batch(&mut p, vec![suggestion]).unwrap().is_empty());
    assert_eq!(status(&p), Status::Confirmed);
    let old = p.clone();
    assert!(batch(&mut p, vec![review(Choice::Reopen), set("P", Property::Power, Status::Confirmed, Some(Value::Number(-1.0)))]).unwrap_err().contains("Power"));
    assert_eq!(p, old);
    assert!(p.planning_snapshot(Target::Principle).readiness.questions.iter().all(|q| !q.blocker));
    assert!(p.planning_snapshot(Target::Hardware).readiness.questions.iter().any(|q| q.key == Some(Property::Power) && q.blocker));
    batch(&mut p, vec![set("P", Property::Power, Status::Confirmed, Some(Value::Number(0.0)))]).unwrap();
    assert_eq!(Project::from_text(&p.to_text()).unwrap(), p);
    assert!(Project::from_text(&legacy).unwrap().planning().empty());
}
#[test]
fn promotion_requires_review_and_reuses_the_same_points() {
    let mut p = Project::new();
    batch(&mut p, pump()).unwrap();
    let make =
        Action::Promote { id: "H".into(), code: "H01".into(), plant_type: "plant.heating-mixed".into(), options: options(&[("pump", "wired"), ("drive", "direkt")]), tags: options(&[("P", "PU001")]) };
    assert!(batch(&mut p, vec![make.clone()]).is_err());
    batch(&mut p, vec![set("P", Property::Power, Status::Confirmed, Some(Value::Number(1.5))), Action::Review { id: "P".into(), key: Property::Communication, choice: Choice::Accept(0) }]).unwrap();
    let old = p.clone();
    let delta = batch(&mut p, vec![make.clone()]).unwrap();
    let (plant, _) = p.objects().plants.iter().next().unwrap();
    assert_eq!(p.generation_requirements(plant).unwrap().len(), 2);
    assert!(batch(&mut p, vec![make]).unwrap().is_empty());
    p.revert(&delta).unwrap();
    assert_eq!(p.planning(), old.planning());
    assert_eq!(p.objects().data_points.iter().count(), 0);
    p.reapply(&delta).unwrap();
    assert_eq!(p.objects().data_points.iter().count(), 6);
}

#[test]
fn ifc_renumbering_two_zones_and_service_transfer_are_reversible() {
    use kxproject::ifc::{import, IfcSpace, IfcStructure};
    let mut s = sample();
    let p = &mut s.p;
    let part = |guid: &str, kind, parent: Option<&str>| IfcSpace {
        guid: guid.into(),
        kind,
        code: guid.into(),
        name: guid.into(),
        usage: String::new(),
        address: Default::default(),
        register_id: String::new(),
        area_m2: None,
        height_m: None,
        parent: parent.map(String::from),
    };
    let mut model = IfcStructure {
        spaces: vec![
            part("B", SpaceKind::Building, None),
            part("F", SpaceKind::Floor, Some("B")),
            part("Z", SpaceKind::Zone, Some("B")),
            part("Z2", SpaceKind::Zone, Some("B")),
            part("R", SpaceKind::Room, Some("F")),
        ],
        notes: vec![],
    };
    import(p, &model).unwrap();
    let zones = p.objects().spaces.iter().filter(|(_, x)| x.kind == SpaceKind::Zone).map(|(s, _)| ObjectId::Space(s)).collect();
    let old = p.clone();
    let delta = batch(
        p,
        vec![
            draft("H", Kind::Plant, None),
            Action::Bind { id: "H".into(), object: s.plant.into() },
            draft("T", Kind::RoomType, None),
            draft("R", Kind::Room, Some("T")),
            Action::Match { id: "R".into(), guid: Some("R".into()), room: None },
            Action::Serve { id: "R".into(), plants: ["H".to_string()].into(), zones },
        ],
    )
    .unwrap();
    assert_eq!(p.objects().plants.get(s.plant).unwrap().serves.len(), 3);
    p.revert(&delta).unwrap();
    assert_eq!(p, &old);
    p.reapply(&delta).unwrap();
    model.spaces.last_mut().unwrap().code = "219".into();
    import(p, &model).unwrap();
    let snap = p.planning_snapshot(Target::Brief);
    assert_eq!(snap.counts["T"].assigned, 1);
    assert!(snap.names["R"].contains("219"));
    let duplicate = vec![draft("extra", Kind::Room, Some("T")), Action::Match { id: "extra".into(), guid: Some("R".into()), room: None }];
    assert!(batch(p, duplicate).is_err());
    assert!(!p.planning().items().contains_key("extra"));
}
#[test]
fn explicit_unknown_survives_defaults_and_deferral() {
    let mut p = Project::new();
    let mut initial = pump();
    initial.pop();
    initial.push(set("P", Property::Communication, Status::Open, None));
    batch(&mut p, initial).unwrap();
    assert!(batch(&mut p, vec![pump().pop().unwrap()]).unwrap().is_empty());
    let review = |choice| Action::Review { id: "P".into(), key: Property::Communication, choice };
    batch(&mut p, vec![review(Choice::Defer)]).unwrap();
    let mut p = Project::from_text(&p.to_text()).unwrap();
    assert!(p.planning_snapshot(Target::Electrical).readiness.questions.iter().any(|q| q.deferred && q.blocker && q.choices.len() == 2));
    batch(&mut p, vec![review(Choice::Reopen)]).unwrap();
    assert!(!p.planning().effective("P", Property::Communication).unwrap().1.deferred);
    assert!(Project::from_text(&p.to_text().replacen("\"format\": 2", "\"format\": 1", 1)).is_err());
}

#[test]
fn heating_group_rejects_unverified_signals_and_compares_bus_to_wired() {
    let mut p = Project::new();
    let mut actions = pump();
    actions.extend([
        draft("V", Kind::Valve, Some("H")),
        set("V", Property::Actuation, Status::Confirmed, Some(Value::Text("0-10V".into()))),
        set("P", Property::Power, Status::Confirmed, Some(Value::Number(2.2))),
        Action::Review { id: "P".into(), key: Property::Communication, choice: Choice::Accept(0) },
    ]);
    batch(&mut p, actions).unwrap();
    let mut cat = catalog();
    let promote = |p: &mut Project, cat: &kxcatalog::Catalog, mode: &str| {
        let action = Action::Promote {
            id: "H".into(),
            code: "H01".into(),
            plant_type: "plant.heating-mixed".into(),
            options: options(&[("pump", mode), ("drive", "fu")]),
            tags: options(&[("P", "PU001"), ("V", "MV001")]),
        };
        p.plan_batch(&Request { revision: p.planning_revision(), target: Target::Hardware, actions: vec![action] }, Authority::Planner, "Test", None, cat, &Default::default())
    };
    let original = p.clone();
    assert!(promote(&mut p, &cat, "wired").is_err());
    assert_eq!(p, original);
    cat.types.iter_mut().find(|x| x.code == "MV").unwrap().datapoints[0].signal = "0-10V".into();
    let mut wired = p.clone();
    promote(&mut wired, &cat, "wired").unwrap();
    assert!(wired.objects().data_points.iter().all(|(_, x)| x.io != kxproject::IoKind::Bus));
    assert!(promote(&mut p, &cat, "bus").is_err());
    batch(
        &mut p,
        vec![set("P", Property::Communication, Status::Proposed, Some(Value::Text("bus".into()))), Action::Review { id: "P".into(), key: Property::Communication, choice: Choice::Accept(1) }],
    )
    .unwrap();
    promote(&mut p, &cat, "bus").unwrap();
    assert!(p.objects().data_points.iter().any(|(_, x)| x.io == kxproject::IoKind::Bus));
    let (plant, _) = p.objects().plants.iter().next().unwrap();
    assert_eq!(p.generation_requirements(plant).unwrap().len(), 3);
    let pump = p.planning().items()["P"].binding.unwrap();
    let approved = p.planning_context(plant, Some(pump)).unwrap();
    assert_eq!(approved.facts.keys().copied().collect::<Vec<_>>(), ["H", "P"]);
    assert!(approved.questions.is_empty() && approved.revision.is_some() && approved.blocked.is_none());
    let before = p.clone();
    let mut changed = source();
    changed.version = "2".into();
    batch(
        &mut p,
        vec![Action::Set {
            id: "P".into(),
            key: Property::Communication,
            status: Status::Proposed,
            evidence: Evidence { value: Some(Value::Text("wired".into())), unit: String::new(), source: changed },
            reason: String::new(),
        }],
    )
    .unwrap();
    assert!(p.generation_requirements(plant).is_err());
    let conflict = p.planning_context(plant, Some(pump)).unwrap();
    assert!(conflict.revision.is_none() && conflict.blocked.is_some());
    assert!(conflict.questions.iter().any(|q| q.id == "P" && q.blocker && q.key == Some(Property::Communication)));
    assert_eq!(before.planning_preview(&p, Target::Electrical).impact.affected.into_iter().collect::<Vec<_>>(), ["P"]);
}
#[test]
fn undo_preserves_unrelated_changes_and_refuses_stale_rows() {
    let mut p = Project::new();
    batch(&mut p, pump()).unwrap();
    let edit = batch(&mut p, vec![set("P", Property::Power, Status::Confirmed, Some(Value::Number(1.5)))]).unwrap();
    batch(&mut p, vec![draft("K", Kind::RoomType, None)]).unwrap();
    p.revert(&edit).unwrap();
    assert!(p.planning().items().contains_key("K"));
    p.reapply(&edit).unwrap();
    batch(&mut p, vec![set("P", Property::Power, Status::Confirmed, Some(Value::Number(2.5)))]).unwrap();
    let before = p.clone();
    assert!(p.revert(&edit).is_err());
    assert_eq!(p, before);
}

#[test]
fn a_brief_needs_neither_a_sheet_nor_an_article() {
    let mut p = Project::new();
    let mut actions = pump();
    actions.pop();
    actions.extend([
        draft("V", Kind::Valve, Some("H")),
        draft("K", Kind::RoomType, None),
        set("K", Property::Sensor, Status::Confirmed, Some(Value::Text("CO₂".into()))),
        set("K", Property::Actuation, Status::Open, None),
    ]);
    for key in [Property::Heating, Property::Cooling, Property::Ventilation] {
        actions.push(set("K", key, Status::Confirmed, Some(Value::Flag(true))));
    }
    batch(&mut p, actions).unwrap();
    let p = Project::from_text(&p.to_text()).unwrap();
    assert_eq!(p.objects(), Project::new().objects());
    let snap = p.planning_snapshot(Target::Principle);
    assert_eq!(snap.counts["K"].remaining, 24);
    assert_eq!(snap.items["K"].fields[&Property::Sensor].selected.value, Some(Value::Text("CO₂".into())));
    assert!(snap.readiness.questions.iter().all(|q| !q.blocker));
    assert!(snap.readiness.questions.iter().any(|q| q.id == "V" && q.key == Some(Property::Actuation)));
    assert!(p.planning_snapshot(Target::Hardware).readiness.questions.iter().any(|q| q.id == "P" && q.blocker));
}
