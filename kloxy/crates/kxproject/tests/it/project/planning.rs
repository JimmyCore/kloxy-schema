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
    let scoped = p.scoped_readiness(Target::Electrical, |id| matches!(id, "K" | "R1"));
    let heating = scoped.questions.iter().find(|q| q.id == "K" && q.key == Some(Property::Heating)).unwrap();
    assert_eq!(heating.affected, ["R1"]);
    assert!(scoped.questions.iter().all(|q| q.affected.iter().all(|id| id == "K" || id == "R1")));
    let profile = || rooms::Profile { source: source(), reviewed_by: "test".into(), equipment: [("fan".into(), 1)].into(), points: 3, minutes: Some(5), cost_cents: None };
    let q = rooms::Comparison { room_type: "K".into(), service: Property::Cooling, individual: profile(), shared: profile() };
    let report = p.planning().compare_rooms(&q).unwrap();
    assert_eq!(report["assigned"], 24);
    assert_eq!(report["individual"]["points"], 69);
    assert_eq!(report["excluded"], serde_json::json!(["R0"]));
    assert!(report["shared"].is_null());
    let zone = add(p, Object::Space(Space { kind: SpaceKind::Zone, parent: Some(s.building), code: "Z".into(), ..Default::default() }), space);
    batch(p, (0..24).map(|n| Action::Serve { id: format!("R{n}"), plants: Default::default(), zones: [ObjectId::Space(zone)].into() }).collect()).unwrap();
    let shared = p.planning().compare_rooms(&q).unwrap();
    assert_eq!(shared["shared"]["groups"], 1);
    assert_eq!(shared["delta_minutes"], -110);
    assert!(shared["delta_cents"].is_null());
    assert_eq!(p.objects().aggregates.iter().count(), 0);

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
    batch(p, vec![set("R", Property::Cooling, Status::Excluded, None)]).unwrap();
    let renamed = || Action::Add { id: "R".into(), kind: Kind::Room, name: "219".into(), parent: Some("T".into()), quantity: None, source: Source { version: "2".into(), ..source() } };
    assert!(batch(p, vec![renamed()]).is_err());
    model.spaces.last_mut().unwrap().code = "219".into();
    import(p, &model).unwrap();
    let snap = p.planning_snapshot(Target::Brief);
    assert_eq!(snap.counts["T"].assigned, 1);
    assert!(snap.names["R"].contains("219"));
    let before = p.clone();
    let delta = batch(p, vec![renamed()]).unwrap();
    assert!(batch(p, vec![renamed()]).unwrap().is_empty());
    let cold = Project::from_text(&p.to_text()).unwrap();
    assert_eq!(cold.planning().items()["R"].name, "219");
    assert_eq!(cold.planning().effective("R", Property::Cooling).unwrap().1.status, Status::Excluded);
    p.revert(&delta).unwrap();
    assert_eq!(*p, before);
    p.reapply(&delta).unwrap();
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
        set("V", Property::Actuation, Status::Confirmed, Some(Value::Text("2–10 V".into()))),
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
    assert!(promote(&mut p, &cat, "wired").is_err());
    assert_eq!(p, original);
    cat.types.iter_mut().find(|x| x.code == "MV").unwrap().datapoints[0].signal = "2-10V".into();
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
    let installed = selection::PumpSearch {
        item: "P".into(),
        reviewed_by: "Reviewer".into(),
        medium: Evidence { value: Some(Value::Text("Water".into())), unit: String::new(), source: source() },
        inputs: Default::default(),
        variants: vec![],
    };
    assert!(p.planning().pump_candidates(&installed).unwrap_err().contains("Bestehende Pumpe"));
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

#[test]
fn reviewed_selection_tracks_watts_and_conflicting_versions() {
    let mut p = Project::new();
    batch(&mut p, pump()).unwrap();
    let evidence = |n, u: &str| Evidence { value: Some(Value::Number(n)), unit: u.into(), source: source() };
    let action = |n| Action::Set { id: "P".into(), key: Property::Power, status: Status::Confirmed, evidence: evidence(n, "W"), reason: "Test".into() };
    batch(&mut p, vec![action(1000.)]).unwrap();
    let row = || selection::Row {
        purpose: selection::Purpose::Protection,
        source: source(),
        reviewed_by: "test".into(),
        article: "mock".into(),
        alternatives: vec![],
        unchecked: vec![],
        limits: [("power".into(), kxcatalog::equipment::Range { unit: "kW".into(), min: 0.5, max: 1. }), ("voltage".into(), kxcatalog::equipment::Range { unit: "V".into(), min: 400., max: 400. })]
            .into(),
    };
    let mut q =
        selection::Lookup { item: "P".into(), reviewed_by: "test".into(), purpose: selection::Purpose::Protection, inputs: [("voltage".into(), evidence(400., "V"))].into(), rows: vec![row()] };
    let p = Project::from_text(&p.to_text()).unwrap();
    let result = p.planning().lookup_equipment(&q).unwrap();
    assert_eq!(result["inputs"]["power"]["unit"], "W");
    assert_eq!(result["matches"][0]["article"], "mock");
    assert_eq!(result["safety_approved"], false);
    q.rows.push(row());
    assert!(p.planning().lookup_equipment(&q).unwrap()["issue"].is_string());
    q.rows.truncate(1);
    q.rows[0].limits.get_mut("power").unwrap().max = 0.99;
    assert_eq!(p.planning().lookup_equipment(&q).unwrap()["matches"], serde_json::json!([]));
    q.purpose = selection::Purpose::Cable;
    assert!(p.planning().lookup_equipment(&q).is_err());
}

#[test]
fn renamed_fan_keeps_its_reviewed_interface_across_replacement() {
    use kxcatalog::{equipment::*, Status as ReleasedStatus};
    use serde_json::json;
    let mut c = catalog();
    let typ = &mut c.types[0];
    typ.code = "VX".into();
    typ.meta.status = ReleasedStatus::Released;
    typ.params.iter_mut().find(|v| v.key == "power_kw").unwrap().unit = "kW".into();
    let pins: std::collections::BTreeMap<_, _> = typ.datapoints.iter().map(|v| (v.key.clone(), v.key.clone())).collect();
    for p in &mut c.products {
        p.meta.status = ReleasedStatus::Released;
        p.connection = Some(kxcatalog::Connection { terminals: pins.keys().map(|k| kxcatalog::Terminal { name: k.clone(), function: String::new() }).collect(), ..Default::default() });
    }
    c.typicals.push(serde_json::from_value(json!({"id":"fan","version":1,"name":"Fan","status":"released","binds":[{"aggregate_type":"aggr.pu","variant":"a"}],"parts":[]})).unwrap());
    let a = &mut c.plant_types[0].aggregates[0];
    assert!(serde_json::to_value(&*a).unwrap().get("interface").is_none());
    a.code = "VX".into();
    a.interface = Some(Box::new(Interface {
        role: Role::Fan,
        type_version: 1,
        typical: "fan".into(),
        typical_version: 1,
        variant: "a".into(),
        article_version: 1,
        example: "L30".into(),
        reviewed_by: "test".into(),
        pins,
        ports: vec![],
        ranges: [("power_kw".into(), Range { min: 1., max: 2., unit: "kW".into() })].into(),
    }));
    let mut p = Project::new();
    batch(
        &mut p,
        vec![
            draft("L", Kind::Plant, None),
            draft("F", Kind::Fan, Some("L")),
            set("L", Property::Medium, Status::Confirmed, Some(Value::Text("Air".into()))),
            set("F", Property::Communication, Status::Confirmed, Some(Value::Text("wired".into()))),
            set("F", Property::Power, Status::Confirmed, Some(Value::Number(1.5))),
        ],
    )
    .unwrap();
    let promote = |p: &mut Project, c: &kxcatalog::Catalog| {
        let make = Action::Promote {
            id: "L".into(),
            code: "L30".into(),
            plant_type: "plant.heating-mixed".into(),
            options: options(&[("pump", "wired"), ("drive", "direkt")]),
            tags: options(&[("F", "VX001")]),
        };
        p.plan_batch(&Request { revision: p.planning_revision(), actions: vec![make], target: Target::Brief }, Authority::Planner, "Reviewer", None, c, &Default::default())
    };
    let validate = |c: &kxcatalog::Catalog| {
        let a = &c.plant_types[0].aggregates[0];
        c.check_interface(a, a.interface.as_ref().unwrap())
    };
    validate(&c).unwrap();
    c.typicals.push(c.typicals.last().unwrap().clone());
    assert!(validate(&c).is_err());
    c.typicals.pop();
    for product in &mut c.products {
        let pins = &mut product.connection.as_mut().unwrap().terminals;
        pins.push(pins[0].clone());
    }
    assert!(validate(&c).is_err());
    for product in &mut c.products {
        product.connection.as_mut().unwrap().terminals.pop();
    }
    let mut fresh = p.clone();
    promote(&mut p, &c).unwrap();
    let id = p.objects().aggregates.iter().find(|(_, a)| a.code == "VX").unwrap().0;
    let object = ObjectId::Aggregate(id);
    assert!(p.typical_coverage(&c.typicals).iter().any(|x| x.aggregate == object && x.typical.is_some()));
    c.typicals[0].meta.version += 1;
    assert!(p.fill_typical(&c, &c.typicals[0], object, &Default::default()).is_err());
    assert!(!p.typical_coverage(&c.typicals).iter().any(|x| x.aggregate == object && x.typical.is_some()));
    assert!(promote(&mut fresh, &c).is_err());
    let mut reopened = Project::from_text(&p.to_text()).unwrap();
    assert!(promote(&mut reopened, &c).unwrap().is_empty());
    let a = reopened.objects().aggregates.iter().find(|(_, a)| a.code == "VX").unwrap().1;
    assert_eq!(a.interface.as_ref().unwrap().typical_version, 1);
}

#[test]
fn matching_reimport_keeps_review_and_both_citations() {
    let mut p = Project::new();
    batch(&mut p, pump()).unwrap();
    let proposal = |value: &str| Action::Set {
        id: "H".into(),
        key: Property::Medium,
        status: Status::Proposed,
        evidence: Evidence { value: Some(Value::Text(value.into())), unit: String::new(), source: Source { version: "2".into(), ..source() } },
        reason: String::new(),
    };
    batch(&mut p, vec![proposal("Water"), proposal("Water")]).unwrap();
    let mut p = Project::from_text(&p.to_text()).unwrap();
    let d = p.planning().effective("H", Property::Medium).unwrap().1;
    assert_eq!(d.status, Status::Confirmed);
    assert_eq!(d.reviewed_by, "Reviewer");
    assert_eq!(d.selected.source.version, "1");
    assert_eq!(d.corroborations.len(), 1);
    assert_eq!(d.corroborations[0].source.version, "2");
    batch(&mut p, vec![proposal("Air")]).unwrap();
    assert_eq!(p.planning().effective("H", Property::Medium).unwrap().1.status, Status::Conflict);
}

#[test]
fn hydraulic_screening_preserves_unknown_motor_and_exposes_ambiguity() {
    use kxcatalog::equipment::Range;
    use selection::{PumpSearch, PumpVariant, Purpose, Row};
    let mut p = Project::new();
    batch(&mut p, pump()).unwrap();
    let before = p.to_text();
    let evidence = |n, u: &str| Evidence { value: Some(Value::Number(n)), unit: u.into(), source: source() };
    let variant = |article: &str| PumpVariant {
        medium: "Water".into(),
        row: Row {
            purpose: Purpose::Pump,
            article: article.into(),
            source: source(),
            reviewed_by: "Reviewer".into(),
            limits: [
                ("flow".into(), Range { unit: "m³/h".into(), min: 1., max: 3. }),
                ("head".into(), Range { unit: "m".into(), min: 2., max: 8. }),
                ("power".into(), Range { unit: "kW".into(), min: 0.1, max: 1. }),
            ]
            .into(),
            alternatives: vec![],
            unchecked: vec!["temperature".into()],
        },
    };
    let mut q = PumpSearch {
        item: "P".into(),
        reviewed_by: "Reviewer".into(),
        medium: Evidence { value: Some(Value::Text("Water".into())), unit: String::new(), source: source() },
        inputs: [("flow".into(), evidence(3., "m³/h")), ("head".into(), evidence(2., "m"))].into(),
        variants: vec![variant("A")],
    };
    let search = |q: &PumpSearch| p.planning().pump_candidates(q);
    let one = search(&q).unwrap();
    assert_eq!(one["candidates"][0]["row"]["article"], "A");
    assert_eq!(one["candidates"][0]["row"]["source"]["version"], "1");
    assert_eq!(one["unchecked"], serde_json::json!(["pump_curve", "motor_rating", "electrical_interface"]));
    assert!(one["binding"].is_null() && one["inputs"].get("power").is_none());
    assert_eq!(one["safety_approved"], false);
    q.inputs.insert("flow".into(), evidence(3., "m3/h"));
    assert_eq!(search(&q).unwrap()["candidates"], one["candidates"]);
    q.inputs.insert("power".into(), evidence(1., "kW"));
    assert!(search(&q).is_err());
    q.inputs.remove("power");
    q.variants.push(variant("B"));
    let several = search(&q).unwrap();
    assert_eq!(several["candidates"].as_array().unwrap().len(), 2);
    assert!(several["issue"].is_string() && several["binding"].is_null());
    q.inputs.insert("voltage".into(), evidence(230., "V"));
    let none = search(&q).unwrap();
    assert_eq!(none["candidates"], serde_json::json!([]));
    assert_eq!(none["excluded"][0]["fields"][0], "voltage");
    q.variants[0].row.limits.insert("voltage".into(), Range { unit: "V".into(), min: 230., max: 230. });
    assert_eq!(search(&q).unwrap()["candidates"].as_array().unwrap().len(), 1);
    q.medium.value = Some(Value::Text("Glycol".into()));
    assert!(search(&q).is_err());
    q.medium.value = Some(Value::Text("Water".into()));
    q.inputs.insert("head".into(), evidence(2., "V"));
    assert!(search(&q).is_err());
    q.inputs.remove("head");
    assert!(search(&q).is_err());
    q.inputs.insert("head".into(), evidence(2., "m"));
    q.variants[0].row.reviewed_by.clear();
    assert!(search(&q).is_err());
    assert_eq!(before, p.to_text());
}
