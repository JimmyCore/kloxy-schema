//! Exercise the public school schedule through both planning entry points.
use kxcore::Workspace;
use serde_json::{json, Value};

pub(super) fn snapshot(w: &mut Workspace) -> Value {
    w.planning(json!({"revision":"","actions":[]}), None).unwrap()["snapshot"].take()
}

pub(super) fn apply(w: &mut Workspace, actions: Vec<Value>) -> Result<Value, String> {
    let input = json!({"revision":snapshot(w)["revision"],"actions":actions});
    let view = w.planning(input.clone(), None)?;
    w.planning(input, Some(view["token"].as_str().unwrap().to_owned()))?;
    Ok(view["snapshot"].clone())
}

fn schedule(w: &mut Workspace, client: &str, count: usize) -> (Value, Value) {
    let mut rows = vec![json!({"id":"K","kind":"room_type","name":"Klasse","quantity":24,"key":"cooling","value":true})];
    for n in 1..=count {
        let id = format!("R{n:02}");
        let mut row = json!({"id":id,"name":id,"parent":"K","kind":"room"});
        if n == 7 {
            row["key"] = json!("cooling");
            row["value"] = json!(false);
        }
        rows.push(row);
    }
    let mut actions = Vec::new();
    for (i, row) in rows.iter_mut().enumerate() {
        let source = json!({"document":"Schule","version":"1","location":i.to_string(),"author":"Test"});
        let mut add = json!({"op":"add","source":source});
        for key in ["id", "name", "kind", "parent", "quantity"] {
            add[key] = row[key].clone();
        }
        actions.push(add);
        if let Some(value) = row.get("value") {
            actions.push(json!({"op":"set","id":row["id"],"key":"cooling","status":"proposed","reason":"","evidence":{"source":source,"value":value}}));
        }
        row.as_object_mut().unwrap().extend(source.as_object().unwrap().clone());
        row["input"] = json!("room_schedule");
    }
    let initial = snapshot(w);
    let request = if client == "agent" {
        super::matrix::planning(w, rows, &initial, snapshot)
    } else {
        let request = json!({"method":"Workspace::planning","actions":actions});
        let predicted = apply(w, actions).unwrap();
        assert_eq!(predicted["items"], snapshot(w)["items"]);
        request
    };
    let shown = snapshot(w);
    assert_eq!(shown["items"].as_object().unwrap().len(), count + 1);
    assert_eq!(shown["items"]["R07"]["fields"]["cooling"]["selected"]["value"], false);
    (request, shown)
}

pub(super) fn school_ifc(count: usize, renumber: bool) -> String {
    let sample = include_str!("../../../../../kxproject/tests/it/project/mehrzweckhalle.ifc");
    let mut text = sample.split_once("#70=").expect("IFC fixture header").0.to_owned();
    for line in sample.lines().filter(|l| ["#10=", "#11=", "#12=", "#20=", "#50=", "#51="].iter().any(|prefix| l.starts_with(prefix))) {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("#52=IFCRELAGGREGATES('0Rel0000000000000000003',$,$,$,#12,(#20));\n");
    let mut ids = Vec::new();
    for n in 1..=count {
        let id = format!("#{}", 100 + n);
        let number = if renumber && n == 7 { 77 } else { n };
        text.push_str(&format!("{id}=IFCSPACE('0Room{n:017}',$,'R{number:02}',$,'Schule',$,$,'Klasse',.ELEMENT.,.INTERNAL.,$);\n"));
        ids.push(id);
    }
    text.push_str("#40=IFCZONE('0Zone000000000000000Z1',$,'Z1',$,'Klassen','Schule');\n");
    text.push_str(&format!("#60=IFCRELASSIGNSTOGROUP('0Rel0000000000000000008',$,$,$,({}),$,#40);\n", ids.join(",")));
    text.push_str(&format!("#53=IFCRELAGGREGATES('0Rel0000000000000000004',$,$,$,#20,({}));\nENDSEC;\nEND-ISO-10303-21;\n", ids.join(",")));
    text
}

fn excluded(w: &Workspace) -> Value {
    let project = &w.doc.project.as_ref().unwrap().project;
    let Some(kxproject::ObjectId::Space(id)) = project.planning().items()["R07"].binding else { panic!("unbound exclusion") };
    let space = project.objects().spaces.get(id).unwrap();
    json!({"guid":space.ifc_guid,"code":space.code,"cooling":project.planning().effective("R07",kxproject::planning::Property::Cooling).unwrap().1.selected.value})
}

pub(super) fn replay(format: &str, client: &str, variant: &str) -> Value {
    let p = kxtest::Projekt::mehrzweckhalle("school-matrix");
    let _company = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let path = if format == "linked" {
        p.path().to_owned()
    } else {
        let file = p.dir().join("school.kxs");
        kxadapter::ewf::convert_project(p.path(), &file).unwrap();
        file
    };
    let mut w = Workspace::open(&path);
    if format != "standalone" {
        let created = w.project_create();
        assert!(created.ok, "{}", created.message);
    }
    let count = if variant == "partial" { 20 } else { 24 };
    let (request, first) = schedule(&mut w, client, count);
    let file = p.dir().join("school.ifc");
    let import = |w: &mut Workspace, renumber| {
        std::fs::write(&file, school_ifc(count, renumber)).unwrap();
        let result = w.project_import_ifc(&file);
        assert!(result.ok, "{}", result.message);
    };
    if format == "standalone" {
        std::fs::write(&file, school_ifc(count, false)).unwrap();
        assert!(!w.project_import_ifc(&file).ok);
        assert_eq!(snapshot(&mut w), first);
        w.save().unwrap();
        drop(w);
        w = Workspace::open(&path);
        assert!(w.doc.project.is_none());
        assert_eq!(snapshot(&mut w)["items"], first["items"]);
        let created = w.project_create();
        assert!(created.ok, "{}", created.message);
        assert_eq!(snapshot(&mut w)["items"], first["items"]);
    }
    import(&mut w, false);
    let bind = |n: usize, guid: usize| json!({"op":"match","id":format!("R{n:02}"),"guid":format!("0Room{guid:017}")});
    let before = snapshot(&mut w);
    if variant == "conflict" {
        assert!(apply(&mut w, vec![bind(1, 1), bind(2, 1)]).is_err());
        assert_eq!(snapshot(&mut w), before);
    }
    let confirm = |id: &str| json!({"op":"review","id":id,"key":"cooling","choice":{"accept":0}});
    let mut initial = vec![confirm("K"), confirm("R07")];
    initial.extend((1..=20).map(|n| bind(n, n)));
    let partial = apply(&mut w, initial).unwrap();
    assert_eq!(partial["counts"]["K"]["remaining"], 4);
    let reviewed = if count == 20 { partial } else { apply(&mut w, (21..=count).map(|n| bind(n, n)).collect()).unwrap() };
    assert_eq!(reviewed["counts"]["K"]["assigned"], count);
    assert_eq!(reviewed["counts"]["K"]["remaining"], 24 - count);
    let original = excluded(&w);
    if variant == "unseen" {
        import(&mut w, true);
        assert!(w.project_structure().spaces.iter().any(|s| s.code == "R77"));
        assert_eq!(snapshot(&mut w)["items"], reviewed["items"]);
    }
    let zone =
        w.doc.project.as_ref().unwrap().project.objects().spaces.iter().find(|(_, s)| s.kind == kxproject::SpaceKind::Zone && s.code == "Z1").map(|(id, _)| kxproject::ObjectId::Space(id)).unwrap();
    let mut actions = vec![json!({"op":"serve","id":"K","plants":[],"zones":[zone]})];
    for (key, value) in [("heating", json!(true)), ("ventilation", json!(true)), ("sensor", json!("CO2"))] {
        actions.push(json!({"op":"set","id":"K","key":key,"status":"proposed","evidence":{"value":value,"source":{"document":"Schule","version":"1","location":key,"author":"Test"}}}));
        actions.push(json!({"op":"review","id":"K","key":key,"choice":{"accept":0}}));
    }
    apply(&mut w, actions).unwrap();
    let repaired = snapshot(&mut w);
    w.save().unwrap();
    let assigned = excluded(&w);
    let saved = snapshot(&mut w);
    drop(w);
    let mut reopened = Workspace::open(&path);
    assert!(reopened.doc.project.is_some());
    assert_eq!(reopened.doc.twin.is_some(), format == "linked");
    let cold = snapshot(&mut reopened);
    assert_eq!(cold, saved);
    let profile = json!({"source":{"document":"CH","version":"1","author":"Test","location":"1"},"reviewed_by":"Test","equipment":{"valve":1},"points":1});
    let study = json!({"kind":"rooms","data":{"room_type":"K","service":"cooling","individual":profile,"shared":profile}});
    let result = reopened.planning(json!({"study":study}), None).unwrap();
    let comparison = &result["study"];
    assert_eq!(comparison["assigned"], count);
    assert_eq!(comparison["excluded"], json!(["R07"]));
    assert_eq!(comparison["individual"]["groups"], count - 1);
    assert_eq!(comparison["rooms"].as_array().unwrap().len(), count - 1);
    let mut services = json!({});
    for key in ["cooling", "heating", "sensor", "ventilation"] {
        let mut input = study.clone();
        input["data"]["service"] = json!(key);
        let output = reopened.planning(json!({"study":input}), None).unwrap();
        let actual = &output["study"];
        assert_eq!(actual["zones"].as_object().unwrap().len(), 1);
        assert_eq!(actual["zones"][zone.code()], actual["rooms"]);
        assert_eq!(actual["individual"]["groups"], actual["rooms"].as_array().unwrap().len());
        services[key] = actual["zones"][zone.code()].clone();
    }
    let project = &reopened.doc.project.as_ref().unwrap().project;
    let kxproject::ObjectId::Space(id) = zone else { unreachable!() };
    let space = project.objects().spaces.get(id).unwrap();
    services["zone"] = json!(space.ifc_guid);
    services["sensorType"] = cold["items"]["K"]["fields"]["sensor"]["selected"]["value"].clone();
    let digest = |v: &Value| kxdocs::versions::digest(&serde_json::to_vec(v).unwrap());
    json!({"services":services,"request":request,"original":original,"assigned":assigned,"cold":excluded(&reopened),"first":digest(&first),"repaired":digest(&repaired),"reviewed":digest(&reviewed),"saved":digest(&saved),"reopened":digest(&cold),"counts":cold["counts"]["K"],"cooling":comparison["rooms"],"excluded":comparison["excluded"],"handoff":format=="standalone"})
}

pub(super) fn consistent(key: &str, v: &Value) -> bool {
    let n = if key.contains("/partial/") { 20 } else { 24 };
    let cooled = (1..=n).filter(|&i| i != 7).map(|i| format!("R{i:02}")).collect::<Vec<_>>();
    let mut room = json!({"guid":format!("0Room{:017}",7),"code":"R07","cooling":false});
    if v["original"] != room {
        return false;
    }
    if key.contains("/unseen/") {
        room["code"] = json!("R77");
    }
    let all = (1..=n).map(|i| format!("R{i:02}")).collect::<Vec<_>>();
    v["services"] == json!({"zone":"0Zone000000000000000Z1","cooling":cooled,"heating":all,"sensor":all,"ventilation":all,"sensorType":"CO2"})
        && v["assigned"] == room
        && v["cold"] == room
        && v["counts"] == json!({"planned":24,"assigned":n,"remaining":24-n,"excess":0})
        && v["handoff"] == key.contains("/standalone/")
        && v["cooling"] == json!(cooled)
        && v["excluded"] == json!(["R07"])
        && v["first"] != v["reviewed"]
        && v["saved"] == v["reopened"]
        && ["first", "reviewed", "saved"].iter().all(|k| v[*k].as_str().is_some_and(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())))
}
