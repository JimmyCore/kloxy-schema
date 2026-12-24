//! Read both ends of every cabinet cable independently of the PLC assignment.
use super::{approve, command, Workspace};
use kxproject::{Cabinet, CableEnd, FieldCable, Location, LocationKind, LocationLevel, Object, ObjectId, Project};
use serde_json::{json, Value};

fn add(project: &mut Project, object: Object) -> ObjectId {
    project.apply(&kxproject::Edit::Add(object)).unwrap().new.unwrap()
}
fn cabinet(p: &mut Project, name: &str) -> ObjectId {
    let ObjectId::Location(location) = add(p, Object::Location(Location { code: name.into(), level: LocationLevel::Place, kind: LocationKind::Cabinet, ..Default::default() })) else { unreachable!() };
    add(p, Object::Cabinet(Cabinet { location, name: name.into(), ..Default::default() }))
}
fn install(w: &mut Workspace, variant: &str) {
    let link = w.doc.project.as_mut().unwrap();
    let p = &mut link.project;
    let (a, b) = if variant == "unseen" {
        let b = cabinet(p, "A2");
        (cabinet(p, "A1"), b)
    } else {
        (cabinet(p, "A1"), cabinet(p, "A2"))
    };
    let pump = p.objects().aggregates.iter().find(|(_, x)| x.tag() == "PU001" && p.objects().plants.get(x.plant).unwrap().code == "H01").unwrap().0;
    let end = |object, terminal: &str| CableEnd { object: Some(object), terminal: terminal.into() };
    let mut cable = |number: &str, from, to| add(p, Object::FieldCable(FieldCable { number: number.into(), from, to, ..Default::default() }));
    cable("W101", end(pump.into(), "feedback"), end(a, "X1.1"));
    cable("W102", end(a, "X1.1"), end(b, "X1.1"));
    if variant != "partial" {
        cable("W103", end(b, "X1.1"), end(b, "station.DI1"));
    }
    let ObjectId::BusSegment(segment) =
        add(p, Object::BusSegment(kxproject::BusSegment { name: "A2 Modbus".into(), kind: kxproject::BusKind::ModbusRtu, terminated_first: true, terminated_last: true, ..Default::default() }))
    else {
        unreachable!()
    };
    add(p, Object::BusDevice(kxproject::BusDevice { name: "A2 PU002".into(), segment: Some(segment), position: 1, address: "7".into(), profile: "prof.pump".into(), ..Default::default() }));
    p.save(&link.file).unwrap();
}
fn wires(w: &Workspace) -> Value {
    let p = w.doc.project.as_ref().unwrap().project.objects();
    let pin = |end: &CableEnd| {
        let owner = match end.object.unwrap() {
            ObjectId::Cabinet(id) => p.cabinets.get(id).unwrap().name.clone(),
            ObjectId::Aggregate(id) => {
                let x = p.aggregates.get(id).unwrap();
                assert_eq!(x.tag(), "PU001");
                format!("{}.pump", p.plants.get(x.plant).unwrap().code)
            }
            _ => panic!("unexpected cable end"),
        };
        format!("{owner}.{}", end.terminal)
    };
    let mut edges = std::collections::BTreeMap::new();
    for (_, c) in p.field_cables.iter() {
        assert!(edges.insert(&c.number, [pin(&c.from), pin(&c.to)]).is_none());
    }
    json!(edges.into_values().collect::<Vec<_>>())
}

fn issue(w: &mut Workspace, plant: kxproject::Id<kxproject::Plant>, file: &std::path::Path, label: &str) -> Value {
    use kxproject::commissioning::{ResultRow, State};
    let before = w.ga_board(plant).unwrap().protocol;
    let mut after = before.clone();
    for t in &mut after.tests {
        if t.result.state == State::Open {
            t.result = ResultRow { state: State::Passed, actual: label.into(), tester: "Fixture".into(), date: "2026-12-18".into(), note: String::new() };
        }
    }
    let result = w.ga_save(before, after);
    assert!(result.ok, "{}", result.message);
    w.ga_export(plant, "built", file).unwrap();
    let bytes = std::fs::read(file).unwrap();
    let archive = kxcatalog::zip::Archive::open(&bytes, "zip").unwrap();
    let protocol = archive.text("pruefprotokoll.json").unwrap().unwrap();
    let meta: Value = serde_json::from_str(&archive.text("Ausgabe.json").unwrap().unwrap()).unwrap();
    let export: Value = serde_json::from_str(&protocol).unwrap();
    assert_eq!(meta["protocol_digest"], kxdocs::versions::digest(protocol.as_bytes()));
    assert_eq!(export, json!(w.ga_board(plant).unwrap().protocol));
    for name in ["Datenpunkte.csv", "EDE.csv", "anlage.json"] {
        assert!(!archive.text(name).unwrap().unwrap().is_empty());
    }
    json!({"digest":meta["protocol_digest"],"archive":kxdocs::versions::digest(&bytes),"code":meta["code"]})
}

pub(super) fn replay(format: &str, client: &str, variant: &str) -> Value {
    let partial = variant == "partial";
    let (mut w, sample, _plc) = crate::sps::transfer_station(format == "linked");
    let _firm = kxcore::projdata::CompanyDirHere::enter(sample.firma());
    super::super::engineering_plants::write_catalog(&sample.firma().join("Katalog"));
    w.doc.engineering_plant_make(&super::super::engineering_plants::new_plant("H01", "wired")).unwrap();
    let path = w.doc.project_path().unwrap().clone();
    assert_eq!(w.doc.twin.is_some(), format == "linked");
    if format == "standalone" {
        w.save().unwrap();
        drop(w);
        w = Workspace::open(&path);
        assert!(w.doc.project.is_none());
    }
    let create = w.project_create();
    assert!(create.ok, "{}", create.message);
    install(&mut w, variant);
    super::physical::install(&mut w, "combined");
    let station = kxcore::plc::overview(&w).stations.into_iter().find(|s| s.id == 2).unwrap();
    let module = station.slots.iter().find(|s| s.slot == 0).unwrap().module.as_ref().unwrap();
    let brief = json!({"clauses":[],"plants":["H01"],"binding":{"source":"H01/PU001","key":"H01.PU001.R01","address":format!("{} E1",module.tag),"station":2,"slot":0}});
    let assign = |w: &mut Workspace, n| command(w, "plc.assign", &format!("aktion=zuweisen;station={n};steckplatz=0;kanal=E1;dp=H01.PU001.R01;verschieben=ja"));
    if !partial {
        assign(&mut w, if variant == "conflict" { 1 } else { 2 });
    }
    let task = approve(&mut w, &brief);
    let inspect = |w: &mut Workspace, task| {
        let finding = super::neighbour::finding(w, task, client);
        let p = w.doc.project.as_ref().unwrap().project.objects();
        let order = p.cabinets.iter().filter(|(_, c)| matches!(c.name.as_str(), "A1" | "A2")).map(|(_, c)| &c.name).collect::<Vec<_>>();
        json!({"reserve":super::physical::observe(w,"combined"),"channels":super::workshop::channels(w),"finding":finding,"links":wires(w),"cabinetOrder":order})
    };
    let first = inspect(&mut w, task);
    let blocked = |w: &mut Workspace| {
        let p = &w.doc.project.as_ref().unwrap().project;
        let plant = p.objects().plants.iter().find(|(_, p)| p.code == "H01").unwrap().0;
        let file = sample.dir().join("blocked.zip");
        let before = w.ga_board(plant).unwrap().protocol;
        let reason = w.ga_export(plant, "built", &file).unwrap_err();
        assert!(!file.exists());
        assert_eq!(before, w.ga_board(plant).unwrap().protocol);
        json!({"reason":reason,"written":file.exists(),"protocol":kxdocs::versions::digest(&serde_json::to_vec_pretty(&before).unwrap())})
    };
    let refusal = partial.then(|| blocked(&mut w));
    if variant == "conflict" {
        assign(&mut w, 2);
    }
    let mut prior = Value::Null;
    let mut corrected = Value::Null;
    let mut stale = Value::Null;
    let p = w.doc.project.as_ref().unwrap().project.objects();
    let (point, plant) = p.data_points.iter().find(|(_, x)| x.key("H01") == "H01.PU001.R01").map(|(id, x)| (id, x.plant)).unwrap();
    if !partial {
        let file = sample.dir().join("transfer.zip");
        prior = issue(&mut w, plant, &file, "before");
        w.doc.engineering_cells_set(vec![kxcore::engineering_tables::CellIn { object: point.into(), key: "text".into(), text: "Field correction".into() }]).unwrap();
        let board = w.ga_board(plant).unwrap();
        assert!(board.protocol.tests.iter().any(|t| t.id == format!("dp-{}", point.as_u32()) && t.outdated));
        assert!(w.ga_export(plant, "built", &file).is_err());
        stale = json!(kxdocs::versions::digest(&std::fs::read(&file).unwrap()));
        corrected = issue(&mut w, plant, &file, "corrected");
    }
    let repaired = inspect(&mut w, task);
    w.save().unwrap();
    let saved = inspect(&mut w, task);
    let bundle = if partial { Value::Null } else { super::workshop::export(&mut w, sample.dir()) };
    drop(w);
    let mut w = Workspace::open(&path);
    assert_eq!(w.doc.twin.is_some(), format == "linked");
    let task = approve(&mut w, &brief);
    let reopened = inspect(&mut w, task);
    let cold = if partial { Value::Null } else { super::workshop::export(&mut w, sample.dir()) };
    let protocol = w.ga_board(plant).unwrap().protocol;
    let digest = kxdocs::versions::digest(&serde_json::to_vec_pretty(&protocol).unwrap());
    let cold_refusal = partial.then(|| blocked(&mut w));
    json!({"refusal":refusal,"coldRefusal":cold_refusal,"bundle":bundle,"coldBundle":cold,"request":brief["binding"],"first":first,"repaired":repaired,"saved":saved,"reopened":reopened,"prior":prior,"issue":corrected,"coldProtocol":digest,"stale":stale})
}
pub(super) fn failure(key: &str, v: &Value, goal: &Value) -> Option<String> {
    let partial = key.contains("/partial/");
    let conflict = key.contains("/conflict/");
    let Some(required) = goal["required"].as_array().filter(|r| r.len() == 3) else { return Some("transfer specification".into()) };
    for stage in ["first", "repaired", "saved", "reopened"] {
        if v[stage]["reserve"]["devices"]["A2.X1"][3] != "TEST-A2.X1"
            || v[stage]["reserve"]["open"] != json!(["A2.X1.spare"])
            || v[stage]["reserve"] != v["first"]["reserve"]
            || v[stage]["reserve"]["links"] != json!([])
        {
            return Some(format!("{stage}: A2.X1.spare"));
        }
        let links = &v[stage]["links"];
        let n = if partial { 2 } else { 3 };
        for (i, pair) in required.iter().take(n).enumerate() {
            if links[i] != *pair {
                return Some(format!("{stage}: {} -> {}", pair[0], pair[1]));
            }
        }
        if links.as_array().is_none_or(|l| l.len() != n) {
            return Some(format!("{stage}: cable count"));
        }
        let order = if key.contains("/unseen/") { json!(["A2", "A1"]) } else { json!(["A1", "A2"]) };
        if v[stage]["cabinetOrder"] != order {
            return Some("cabinet identity".into());
        }
        let finding = &v[stage]["finding"];
        let station = if stage == "first" && conflict { 1 } else { 2 };
        for n in [1, 2] {
            if !super::workshop::assigned(&v[stage]["channels"][format!("A{n}.station.DI1")], n, !partial && station == n) {
                return Some(format!("{stage}: A{n}.station.DI1"));
            }
        }
        if !super::neighbour::point(finding, station, if partial { None } else { Some("E1") }, !partial && station == 2) {
            return Some(format!("{stage}: A2.station.DI1"));
        }
    }
    if v["bundle"] != v["coldBundle"]
        || (partial && !v["bundle"].is_null())
        || (!partial
            && (v["bundle"]["registers"] != json!([["run", "30001"], ["start", "40001"]])
                || v["bundle"]["terminals"] != super::workshop::expected_ends()
                || ["schedule", "io", "pdf", "materials"].iter().any(|name| v["bundle"][*name].as_str().is_none_or(|d| d.len() != 32 || !d.bytes().all(|v| v.is_ascii_hexdigit())))))
    {
        return Some("workshop output".into());
    }
    if v["repaired"] != v["saved"] || v["saved"] != v["reopened"] {
        return Some("persistence".into());
    }
    if partial {
        if v["refusal"] != v["coldRefusal"] || v["refusal"]["written"] != false || v["refusal"]["protocol"] != v["coldProtocol"] || v["refusal"]["reason"].as_str().is_none_or(|s| s.trim().is_empty())
        {
            return Some("missing refusal".into());
        }
        if !v["issue"].is_null() || !v["stale"].is_null() || !v["prior"].is_null() || v["first"] != v["saved"] {
            return Some("missing destination".into());
        }
    } else if v["issue"]["code"] != "H01"
        || v["prior"]["code"] != "H01"
        || v["issue"]["digest"] != v["coldProtocol"]
        || v["prior"]["digest"] == v["coldProtocol"]
        || v["stale"] != v["prior"]["archive"]
        || v["issue"]["archive"] == v["stale"]
        || ["issue", "prior"].iter().any(|s| ["digest", "archive"].iter().any(|k| v[*s][*k].as_str().is_none_or(|s| s.len() != 32 || !s.bytes().all(|b| b.is_ascii_hexdigit()))))
    {
        return Some("stale issue".into());
    }
    None
}
