//! Scope and source decisions exercised through the two public planning callers.
use kxcore::Workspace;
use serde_json::{json, Value};

fn read(w: &mut Workspace) -> Value {
    w.planning(json!({"revision":"","actions":[],"target":"electrical"}), None).unwrap()["snapshot"].take()
}

fn propose(w: &mut Workspace, client: &str, mut rows: Vec<Value>) -> Value {
    let before = read(w);
    let mut actions = Vec::new();
    for (i, row) in rows.iter_mut().enumerate() {
        let source = json!({"document":"Anlagenliste","author":"Planung","location":format!("{}:{}",row["id"],i+1),"version":"1"});
        if let Some(kind) = row.get("kind") {
            actions.push(json!({"op":"add","id":row["id"],"kind":kind,"parent":row["parent"],"name":row["name"],"source":source}));
        }
        if let Some(key) = row.get("key") {
            actions.push(json!({"op":"set","id":row["id"],"key":key,"status":"proposed","evidence":{"source":source,"value":row["value"]}}));
        }
        row.as_object_mut().unwrap().extend(source.as_object().unwrap().clone());
        row["input"] = "plant_list".into();
    }
    if client == "agent" {
        super::matrix::planning(w, rows, &before, read)
    } else {
        apply(w, &actions);
        json!({"method":"Workspace::planning","actions":actions})
    }
}
fn apply(w: &mut Workspace, actions: &[Value]) {
    let before = read(w);
    let request = json!({"revision":before["revision"],"actions":actions});
    let preview = w.planning(request.clone(), None).unwrap();
    assert_eq!(before, read(w));
    w.planning(request, Some(preview["token"].as_str().unwrap().into())).unwrap();
}

pub(super) fn replay(family: &str, variant: &str, format: &str, client: &str) -> Value {
    let (_sample, mut w, _company) = super::super::engineering_sheets::pump_copy("branch-matrix", false, format == "linked");
    if format == "native" {
        assert!(w.project_create().ok)
    }
    let path = w.doc.project_path().unwrap().clone();
    let air = family == "ventilation";
    let input_graph = super::handoff::prepare(&mut w, family);
    let terminal = if air {
        let sheet = w.doc.model(102).unwrap();
        let t = sheet.devices.iter().find(|t| t.class == kxmodel::Class::Terminal && !t.tag().is_empty()).unwrap();
        crate::projekt::apply_edit(&mut w, 102, |sheet| kxmodel::edit::Edit::Move { sheet, ids: t.members.clone(), by: [0., 10.], wires: kxmodel::edit::Wires::Follow });
        Some((t.id, t.at))
    } else {
        None
    };
    let position = |w: &Workspace| {
        terminal.map(|(id, before)| {
            let sheet = w.doc.model(102).unwrap();
            let t = sheet.devices.iter().find(|t| t.id == id).unwrap();
            assert_ne!(t.at, before);
            json!({"id":id.as_u32(),"terminal":t.tag(),"at":t.at,"before":before})
        })
    };
    let moved = position(&w);
    let (id, medium, part, key, signal) = if air { ("L30", "Zuluft", "TF001", "communication", "wired") } else { ("K01", "Kaltwasser", "Y001", "actuation", "2-10V") };
    let mut plant = json!({"kind":"plant","id":id,"name":id,"key":"medium","value":medium});
    let sensor = |code: &str, name: &str| json!({"id":code,"kind":"sensor","name":name,"parent":id,"key":"communication","value":"wired"});
    let mut device = if air { sensor(part, "Zulufttemperatur") } else { json!({"kind":"valve","id":part,"name":"Mischventil","parent":id,"key":key,"value":signal}) };
    if variant == "partial" {
        let item = if air { &mut plant } else { &mut device };
        item.as_object_mut().unwrap().remove("key");
        item.as_object_mut().unwrap().remove("value");
    }
    let mut rows = vec![plant, device];
    if !air {
        rows.push(sensor("TF001", "Rücklauftemperatur"))
    }
    if variant == "conflict" {
        rows.push(if air { json!({"id":id,"key":"medium","value":"Abluft"}) } else { json!({"id":part,"key":key,"value":"0-10V"}) });
    }
    let request = propose(&mut w, client, rows);
    let first = read(&mut w);
    assert_eq!(input_graph, super::physical::observe(&w, family));
    if variant == "conflict" {
        let (item, field) = if air { (id, "medium") } else { (part, key) };
        assert_eq!(first["items"][item]["fields"][field]["status"], "conflict");
        apply(&mut w, &[json!({"op":"review","id":item,"key":field,"choice":{"accept":0}})]);
    } else if variant == "unseen" {
        let extra = if air { sensor("TF002", "Ablufttemperatur") } else { json!({"kind":"valve","id":"Y002","name":"Zweites Ventil","parent":id,"key":key,"value":"0-10V"}) };
        propose(&mut w, client, vec![extra]);
    }
    let repaired = read(&mut w);
    assert_eq!(input_graph, super::physical::observe(&w, family));
    w.save().unwrap();
    assert_eq!(input_graph, super::physical::observe(&w, family));
    let saved = read(&mut w);
    assert_eq!(position(&w), moved);
    drop(w);
    let mut w = Workspace::open(&path);
    assert_eq!(w.doc.twin.is_some(), format == "linked");
    assert_eq!(w.doc.project.is_some(), format == "native");
    let reopened = read(&mut w);
    assert_eq!(saved, reopened);
    let cold = position(&w);
    json!({"handoff":super::handoff::check(w,family,input_graph),"request":request,"moved":moved,"cold":cold,"first":first,"repaired":repaired,"saved":saved,"reopened":reopened})
}
pub(super) fn consistent(key: &str, v: &Value) -> bool {
    let air = key.starts_with("ventilation/");
    let (id, field, expected) = if air { ("L30", "medium", "Zuluft") } else { ("Y001", "actuation", "2-10V") };
    if air && (!v["moved"]["id"].is_number() || v["cold"] != v["moved"] || v["cold"]["before"] == v["cold"]["at"]) {
        return false;
    }
    let first = &v["first"]["items"];
    let items = &v["saved"]["items"];
    let choice = &items[id]["fields"][field];
    if v["repaired"] != v["saved"] || !items.is_object() || items["TF001"]["name"] != if air { "Zulufttemperatur" } else { "Rücklauftemperatur" } {
        return false;
    }
    if key.contains("/partial/") {
        return choice.is_null() && v["saved"]["readiness"]["questions"].as_array().is_some_and(|qs| qs.iter().any(|q| q["id"] == id && q["key"] == field));
    }
    if choice["selected"]["value"] != expected {
        return false;
    }
    if key.contains("/conflict/") {
        return first[id]["fields"][field]["status"] == "conflict" && choice["status"] == "confirmed";
    }
    if key.contains("/unseen/") {
        let extra = if air { "TF002" } else { "Y002" };
        return first.get(extra).is_none() && items[extra]["parent"] == if air { "L30" } else { "K01" } && first[id] == items[id];
    }
    first == items
}
