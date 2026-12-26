//! Only use current, point-bound records from the saved project.
use crate::Workspace;
use kxproject::{
    commissioning::State,
    feedback::Requirement,
    functions::{Function, Kind},
    planning::{Property, Status, Value as Fact},
    ObjectId, Project,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn rooms(p: &Project, zones: bool) -> Option<Value> {
    let plan = p.planning();
    let count = plan.items().get("R01")?.quantity?;
    if count != 24 {
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    for (key, item) in plan.items().iter().filter(|(_, v)| v.parent.as_deref() == Some("R01")) {
        let ObjectId::Space(space) = item.binding? else { return None };
        let room = p.objects().spaces.get(space)?;
        let guid = room.ifc_guid.trim();
        let (_, d) = plan.effective(key, Property::Cooling)?;
        if item.kind != kxproject::planning::Kind::Room
            || room.kind != kxproject::SpaceKind::Room
            || guid.is_empty()
            || !seen.insert(guid)
            || d.deferred
            || !d.alternatives.is_empty()
            || !matches!(
                (d.status, &d.selected.value, key == "R01.07"),
                (Status::Confirmed, Some(Fact::Flag(true)), false) | (Status::Confirmed, Some(Fact::Flag(false)), true) | (Status::Excluded, _, true)
            )
        {
            return None;
        }
        let served = if item.zones.is_empty() { &plan.items().get("R01")?.zones } else { &item.zones };
        if zones && (served.len() != 1 || served.iter().any(|z| !matches!(z,ObjectId::Space(id) if p.objects().spaces.get(*id).is_some_and(|s|s.kind==kxproject::SpaceKind::Zone)))) {
            return None;
        }
        rows.push(json!({"room":key,"space":space,"guid":guid,"zones":served}));
    }
    (rows.len() == 24 && rows.iter().any(|v| v["room"] == "R01.07")).then(|| json!(rows))
}

fn bounded(f: &Function) -> bool {
    let (Some(lo), Some(hi), Ok(value)) = (f.min, f.max, f.value.trim().parse::<f64>()) else { return false };
    lo.is_finite() && hi.is_finite() && value.is_finite() && lo < hi && (lo..=hi).contains(&value)
}

fn reviewed(w: &Workspace, p: &Project, code: &str, key: &str) -> Option<Value> {
    let mut plants = p.objects().plants.iter().filter(|(_, plant)| plant.code == code);
    let (id, plant) = plants.next()?;
    if plants.next().is_some() {
        return None;
    }
    let name = format!("{code}-{key}");
    let mut candidates = plant.description.functions.iter().filter(|f| f.key == name);
    let f = candidates.next()?;
    if candidates.next().is_some() || f.clauses.len() != 1 {
        return None;
    }
    let protocol = p.protocol_with_connections(id, &w.ga_connections(id)).ok()?;
    let test = protocol.tests.iter().find(|t| t.id == format!("fn-{name}"))?;
    if test.outdated || test.result.state != State::Passed || [&test.result.actual, &test.result.tester, &test.result.date].iter().any(|s| s.trim().is_empty()) {
        return None;
    }
    let resolve = |point| p.objects().data_points.get(point).filter(|d| d.plant == id).map(|d| d.key(code));
    let signal = resolve(f.point?)?;
    let measured = format!("{code}.{}.X01", if code == "R01" { "CO001" } else { "TF001" });
    let mut deps = BTreeSet::new();
    for clause in &f.clauses {
        if clause.signal != f.point || clause.source.trim().is_empty() || clause.expected.trim().is_empty() || clause.kind == Requirement::Unsupported {
            return None;
        }
        for &input in &clause.depends_on {
            if Some(input) == f.point {
                return None;
            }
            if !deps.insert(resolve(input)?) {
                return None;
            }
        }
    }
    let dependency = || f.clauses.iter().all(|c| c.kind == Requirement::Dependency && !c.depends_on.is_empty());
    let explicit = !f.value.trim().is_empty() && f.clauses.iter().all(|c| c.expected.trim() == f.value.trim());
    let exact_value = explicit && test.result.actual.trim() == f.value.trim();
    let ok = match key {
        "setpoint" => signal == measured && f.kind == Kind::Setpoint && exact_value && deps.is_empty() && bounded(f) && f.clauses.iter().all(|c| c.kind == Requirement::Setpoint),
        "operatingModes" => {
            f.kind == Kind::Mode && f.clauses.iter().all(|c| c.kind == Requirement::State) && explicit && test.result.actual.trim() == f.value.trim() && deps.is_empty() && signal == measured
        }
        "stageOrder" => {
            let stages = f.value.split_whitespace().collect::<Vec<_>>();
            let expected = BTreeSet::from(["L01.KL003.Y01", "L01.VE001.S01", "L01.VE002.S01"]);
            f.kind == Kind::Interlock
                && dependency()
                && explicit
                && stages.len() == 3
                && stages.iter().copied().collect::<BTreeSet<_>>() == expected
                && stages[2] == signal
                && deps.iter().map(String::as_str).collect::<BTreeSet<_>>() == BTreeSet::from([stages[0], stages[1]])
                && test.result.actual.trim() == f.value.trim()
        }
        "bypassFeedback" => signal == "L01.KL003.R01" && f.kind == Kind::Interlock && exact_value && dependency() && deps.len() == 1 && deps.contains("L01.KL003.Y01"),
        "demandSource" => {
            signal == "K01.RV001.Y01"
                && f.kind == Kind::Loop
                && exact_value
                && dependency()
                && deps.len() == 1
                && deps.contains(f.value.trim())
                && !matches!(f.value.trim(), "K01.TF001.X01" | "K01.TF002.X01")
        }
        "valveAuthority" => {
            signal == "K01.RV001.Y01"
                && f.kind == Kind::Setpoint
                && bounded(f)
                && exact_value
                && deps.is_empty()
                && f.min? >= 0.
                && f.max? <= 1.
                && f.value.parse::<f64>().ok()? > 0.
                && f.clauses.iter().all(|c| c.kind == Requirement::Setpoint)
        }
        _ => false,
    };
    ok.then(|| json!({"function":name,"signal":signal,"value":f.value,"dependencies":deps,"test":test.id,"sources":f.clauses.iter().map(|c|&c.source).collect::<Vec<_>>() }))
}

pub(super) fn resolve(w: &Workspace, p: &Project, kind: &str, key: &str) -> Option<Value> {
    match key {
        "roomIdentities" | "zoneAllocation" => rooms(p, key == "zoneAllocation"),
        "operatingModes" if kind == "combined" => Some(json!([reviewed(w, p, "H02", key)?, reviewed(w, p, "L02", key)?])),
        _ => reviewed(w, p, &kind.to_ascii_uppercase(), key),
    }
}

#[test]
fn setpoint_needs_explicit_finite_bounds() {
    let mut f = Function { min: Some(4.), max: Some(16.), value: "12".into(), ..Default::default() };
    assert!(bounded(&f));
    for value in ["", "NaN", "1", "17", "12 C"] {
        f.value = value.into();
        assert!(!bounded(&f));
    }
    f.value = "12".into();
    f.max = None;
    assert!(!bounded(&f));
}

#[test]
fn control_claims_follow_saved_signal_and_current_commissioning_result() {
    use kxproject::{commissioning::ResultRow, feedback::Clause, Edit, Object};
    let _settings = crate::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("saved-control-review");
    let _company = crate::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    for preset in super::training::PRESETS.iter().copied() {
        for wrong in [false, true] {
            let name = format!("{preset}-{wrong}");
            let base = crate::jobs::open_training_copy(temp.path(), &name, preset).unwrap();
            let original = base.doc.project.as_ref().unwrap().project.clone();
            drop(base);
            let dir = temp.path().join(name);
            let kind = preset.split_once('-').unwrap().0;
            let evidence = || {
                let cold = Workspace::open(&dir.join("Project.kxs"));
                resolve(&cold, &cold.doc.project.as_ref().unwrap().project, kind, "operatingModes")
            };
            assert!(evidence().is_none());
            let mut project = original.clone();
            for (id, plant) in original.objects().plants.iter() {
                let code = &plant.code;
                let signal = if code == "R01" { "CO001" } else { "TF001" };
                let key = format!("{code}.{signal}.X01");
                let point = original.objects().data_points.iter().find(|(_, p)| p.plant == id && (p.key(code) == key) != wrong).map(|(p, _)| p);
                if point.is_none() && wrong {
                    continue;
                }
                let point = Some(point.unwrap());
                let mut updated = plant.clone();
                updated.description.functions.push(Function {
                    key: format!("{code}-operatingModes"),
                    kind: Kind::Mode,
                    point,
                    text: "Testbetrieb".into(),
                    value: "Auto".into(),
                    clauses: vec![Clause { kind: Requirement::State, source: "Fixture".into(), expected: "Auto".into(), signal: point, depends_on: vec![], delay: None }],
                    ..Default::default()
                });
                project.apply(&Edit::Set(id.into(), Object::Plant(updated))).unwrap();
            }
            project.save(&dir.join("Project.kxp")).unwrap();
            assert!(evidence().is_none());
            let mut w = Workspace::open(&dir.join("Project.kxs"));
            for (id, _) in project.objects().plants.iter() {
                let before = w.ga_board(id).unwrap().protocol;
                let mut after = before.clone();
                for t in &mut after.tests {
                    if t.id.ends_with("-operatingModes") {
                        t.result = ResultRow { state: State::Passed, actual: "Auto".into(), tester: "Fixture".into(), date: "2026-12-18".into(), note: String::new() };
                    }
                }
                if before != after {
                    let out = w.ga_save(before, after);
                    assert!(out.ok, "{}", out.message);
                }
            }
            let link = w.doc.project.as_ref().unwrap();
            link.project.save(&link.file).unwrap();
            drop(w);
            assert_eq!(evidence().is_some(), !wrong, "{preset}");
        }
    }
}

#[cfg(test)]
mod tests;
