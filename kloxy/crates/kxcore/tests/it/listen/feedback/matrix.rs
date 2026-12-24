//! Compare observed public cases separately from the untouched training inputs.
use super::super::reference_jobs::{expectations, required_cases};
use super::{branches, neighbour, rating, school, transfer};
use serde_json::{json, Value};

pub(super) fn planning(w: &mut kxcore::Workspace, rows: Vec<Value>, before: &Value, snapshot: fn(&mut kxcore::Workspace) -> Value) -> Value {
    let id = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == id).unwrap().ctx_page = 102;
    let method = "engineering_planning";
    let mut input = json!({"revision":before["revision"],"rows":rows});
    let preview = w.ai_tool(id, method, &input).unwrap().0;
    let items = preview["items"].as_array().unwrap();
    assert!(rows.iter().all(|r| items.iter().any(|v| v["id"] == r["id"])));
    if rows[0]["input"] == "room_schedule" {
        assert_eq!(preview["total"], rows.len());
    }
    assert_eq!(&snapshot(w), before);
    input["token"] = preview["token"].clone();
    w.ai_tool(id, method, &input).unwrap();
    assert!(w.proposal_open());
    w.accept_proposal().unwrap();
    json!({"method":method,"rows":rows})
}

fn binding(key: &str, candidate: &str, result: &Value) -> String {
    kxdocs::versions::digest(&serde_json::to_vec(&json!([key, candidate, result])).unwrap())
}

fn scope(key: &str) -> Option<&'static str> {
    match key.split('/').collect::<Vec<_>>().as_slice() {
        ["ventilation" | "cooling", _, _, _] => Some("branchDecisions"),
        ["combined", _, _, _] => Some("transferDestination"),
        ["heating", "normal", _, _] => Some("feedbackInput"),
        ["rooms", _, _, _] => Some("roomSchedule"),
        ["heating", "partial" | "unseen", _, _] => Some("pumpRating"),
        ["heating", "conflict", _, _] => Some("neighbourBinding"),
        _ => None,
    }
}

pub(super) fn collect(candidate: &str) -> Value {
    let _settings = kxcore::settings::SettingsHere::enter();
    let expected = expectations();
    let mut rows = json!({});
    for key in required_cases() {
        let domain = scope(&key).expect("No comparison for required case");
        let parts = key.split('/').collect::<Vec<_>>();
        let [family, variant, format, client] = parts.as_slice() else { unreachable!() };
        let mut result = match *family {
            "ventilation" | "cooling" => branches::replay(family, variant, format, client),
            "combined" => transfer::replay(format, client, variant),
            "heating" if *variant == "normal" => neighbour::replay(format, client, "normal"),
            "rooms" => school::replay(format, client, variant),
            "heating" if *variant == "conflict" => neighbour::replay(format, client, "neighbour"),
            "heating" => rating::replay(format, client, variant),
            _ => unreachable!(),
        };
        let goal = &expected[&format!("{family}/{variant}")];
        result["entry"] = entry(&key, domain);
        let assessment = assessment(&key, domain, &result, goal);
        rows[&key] = json!({"assessment":assessment,"expected":goal,"candidate":candidate,"case":key,"scope":domain,"observation":result,"binding":binding(&key,candidate,&result)});
    }
    rows
}

fn entry(key: &str, domain: &str) -> Value {
    let parts: Vec<_> = key.split('/').collect();
    let agent = parts[3] == "agent";
    let method = match (domain, agent) {
        ("branchDecisions" | "roomSchedule", true) => "engineering_planning",
        ("branchDecisions" | "roomSchedule", false) => "Workspace::planning",
        ("pumpRating", true) => "engineering_generate",
        ("pumpRating", false) if parts[1] == "unseen" => "Workspace::engineering_regenerate",
        ("pumpRating", false) => "Workspace::engineering_generate",
        (_, true) => "engineering_review",
        (_, false) => "Workspace::reviewed_evidence",
    };
    json!({"family":parts[0],"variant":parts[1],"storage":parts[2],"caller":parts[3],"method":method})
}

fn request_matches(key: &str, domain: &str, v: &Value) -> bool {
    let request = &v["request"];
    let method = &v["entry"]["method"];
    match domain {
        "transferDestination" | "feedbackInput" | "neighbourBinding" => {
            let transfer = domain == "transferDestination";
            let (station, address) = if transfer { (2, "-991D1 E1") } else { (1, "-990D1 E2") };
            request == &json!({"source":"H01/PU001","key":"H01.PU001.R01","station":station,"slot":0,"address":address})
                && ["first", "repaired", "saved", "reopened"].iter().all(|&stage| {
                    let finding = if transfer { &v[stage]["finding"] } else { &v[stage] };
                    &finding["method"] == method
                })
        }
        "pumpRating" => request == &json!({"method":method,"code":"H30","power":if key.contains("/partial/"){Value::Null}else{json!(2)}}),
        "roomSchedule" | "branchDecisions" => {
            let agent = key.ends_with("/agent");
            let Some(list) = request[if agent { "rows" } else { "actions" }].as_array() else { return false };
            if &request["method"] != method {
                return false;
            }
            let values = |id: &str, field: &str| list.iter().filter(|v| v["id"] == id && v["key"] == field).map(|r| if agent { &r["value"] } else { &r["evidence"]["value"] }).collect::<Vec<_>>();
            let partial = key.contains("/partial/");
            let objects: Vec<_> = list.iter().filter(|v| v["kind"].is_string()).map(|v| v["id"].as_str().unwrap_or_default()).collect();
            if domain == "roomSchedule" {
                let count = if partial { 20 } else { 24 };
                return objects.len() == count + 1
                    && objects[0] == "K"
                    && (1..=count).all(|n| objects[n] == format!("R{n:02}"))
                    && json!(values("K", "cooling")) == json!([true])
                    && json!(values("R07", "cooling")) == json!([false]);
            }
            let (ids, field, item, ok, bad) =
                if key.starts_with("ventilation/") { (vec!["L30", "TF001"], "medium", "L30", "Zuluft", "Abluft") } else { (vec!["K01", "Y001", "TF001"], "actuation", "Y001", "2-10V", "0-10V") };
            objects == ids
                && json!(values(item, field))
                    == if partial {
                        json!([])
                    } else if key.contains("/conflict/") {
                        json!([ok, bad])
                    } else {
                        json!([ok])
                    }
        }
        _ => false,
    }
}

fn assessment(key: &str, domain: &str, v: &Value, goal: &Value) -> Value {
    let valid = v["first"].is_object() || domain == "roomSchedule" && v["first"].is_string();
    let stages = valid && v["saved"] == v["reopened"] && v["saved"] == v["repaired"] && !v["saved"].is_null();
    let observed = match domain {
        "branchDecisions" => branches::consistent(key, v),
        "transferDestination" => true,
        "feedbackInput" | "neighbourBinding" => neighbour::consistent(key, v),
        "roomSchedule" => school::consistent(key, v),
        "pumpRating" => rating::consistent(key, v),
        _ => false,
    };
    if !observed || !stages || !request_matches(key, domain, v) || v["entry"] != entry(key, domain) {
        return json!({"status":"failed","failures":["entry, inputs or lifecycle"]});
    }
    super::score::assess(key, domain, v, goal)
}

pub(super) fn counts(rows: &Value, candidate: &str) -> Value {
    let required = required_cases();
    let expected = expectations();
    let mut totals = json!({"passed":0,"partial":0,"failed":0,"unrun":0});
    for key in required {
        let status = if let Some(row) = rows.get(&key) {
            let domain = scope(&key).unwrap();
            let pair = key.split('/').take(2).collect::<Vec<_>>().join("/");
            let goal = &expected[&pair];
            let v = &row["observation"];
            let actual = assessment(&key, domain, v, goal);
            if row["case"] != key || row["candidate"] != candidate || row["scope"] != domain || row["expected"] != *goal || row["binding"] != binding(&key, candidate, v) || row["assessment"] != actual
            {
                "failed"
            } else {
                match actual["status"].as_str() {
                    Some("passed") => "passed",
                    Some("partial") => "partial",
                    _ => "failed",
                }
            }
        } else {
            "unrun"
        };
        totals[status] = json!(totals[status].as_u64().unwrap() + 1);
    }
    totals
}

pub(super) fn consistent(rows: &Value, pending: &Value, candidate: &str, summary: &Value) -> bool {
    if pending != &json!([]) || rows.as_object().is_none_or(|r| r.len() != 120) {
        return false;
    }
    let actual = counts(rows, candidate);
    actual == *summary && actual["failed"] == 0 && actual["unrun"] == 0
}

pub(super) fn mutations(rows: &Value, candidate: &str) {
    let mut bad = rows.clone();
    let key = "combined/normal/native/agent";
    let heat = "heating/normal/native/agent";
    let fail = |rows: &Value| {
        let summary = counts(rows, candidate);
        assert_eq!(summary["failed"], 1, "{summary}");
        assert!(!consistent(rows, &json!([]), candidate, &summary));
    };
    bad.as_object_mut().unwrap().remove(key);
    assert_eq!(counts(&bad, candidate)["unrun"], 1);
    bad[key] = rows[heat].clone();
    fail(&bad);
    let goal = &rows[key]["expected"];
    let mut substitute = rows[heat]["observation"].clone();
    substitute["entry"] = rows[key]["observation"]["entry"].clone();
    for fault in ["input", "single", "middle", "station", "issue", "duplicate", "caller", "channel", "bundle", "ends"] {
        let mut altered = rows[key]["observation"].clone();
        match fault {
            "channel" => altered["saved"]["channels"]["A1.station.DI1"]["points"] = json!(["H01.PU001.R01"]),
            "ends" => {
                for name in ["bundle", "coldBundle"] {
                    altered[name]["terminals"][0][2] = json!("X1.2");
                }
            }
            "bundle" => altered["coldBundle"]["io"] = json!("stale"),
            "input" => altered["request"]["station"] = json!(1),
            "single" => altered = substitute.clone(),
            "issue" => altered["issue"] = altered["prior"].clone(),
            "caller" => altered = rows["combined/normal/native/desktop"]["observation"].clone(),
            _ => {
                for stage in ["first", "repaired", "saved", "reopened"] {
                    let links = altered[stage]["links"].as_array_mut().unwrap();
                    match fault {
                        "middle" => links[1][1] = json!("A2.X1.2"),
                        "station" => links[2][1] = json!("A1.station.DI1"),
                        _ => links.push(links[1].clone()),
                    }
                }
            }
        }
        let a = assessment(key, "transferDestination", &altered, goal);
        assert_eq!(a["status"], "failed", "{fault}");
        if fault == "middle" {
            assert!(a["failures"][0].as_str().unwrap().contains("A1.X1.1"));
        }
        bad[key] = rows[key].clone();
        bad[key]["binding"] = json!(binding(key, candidate, &altered));
        bad[key]["observation"] = altered;
        bad[key]["assessment"] = a;
        fail(&bad);
    }
    bad[key] = rows[key].clone();
    let vent = "ventilation/conflict/native/desktop";
    bad[vent]["observation"]["cold"]["at"] = bad[vent]["observation"]["moved"]["before"].clone();
    bad[vent]["binding"] = json!(binding(vent, candidate, &bad[vent]["observation"]));
    fail(&bad);
    bad[vent] = rows[vent].clone();
    let room = "rooms/unseen/linked/agent";
    bad[room]["observation"]["cold"]["cooling"] = json!(true);
    bad[room]["binding"] = json!(binding(room, candidate, &bad[room]["observation"]));
    fail(&bad);
    bad[room] = rows[room].clone();
    for (id, field) in [
        ("combined/partial/linked/desktop", "/coldRefusal/written"),
        ("combined/normal/native/agent", "/bundle/registers/0/1"),
        ("rooms/normal/native/agent", "/services/cooling/0"),
        ("cooling/unseen/linked/desktop", "/handoff/reopened/links/0/0"),
        ("ventilation/normal/standalone/agent", "/handoff/outputs/terminals"),
        ("heating/normal/native/agent", "/handoff/outputs/points"),
    ] {
        let mut obs = rows[id]["observation"].clone();
        *obs.pointer_mut(field).unwrap() = Value::Null;
        assert_eq!(assessment(id, scope(id).unwrap(), &obs, &rows[id]["expected"])["status"], "failed", "{id}");
    }
    for (family, to, wrong) in [("heating", "H01.plc.DI1", "H01.neighbour.feedback"), ("ventilation", "L30.plc.AI1", "L30.return.value"), ("cooling", "K01.mixer.B", "K02.return.out")] {
        let id = format!("{family}/conflict/linked/agent");
        let mut obs = rows[&id]["observation"].clone();
        for stage in ["input", "reopened"] {
            let graph = &mut obs["handoff"][stage];
            let path = graph["links"].as_array_mut().unwrap().iter_mut().find(|link| link[1] == to).unwrap();
            let source = std::mem::replace(&mut path[0], json!(wrong));
            *graph["open"].as_array_mut().unwrap().iter_mut().find(|p| **p == wrong).unwrap() = source;
        }
        assert_eq!(assessment(&id, scope(&id).unwrap(), &obs, &rows[&id]["expected"])["status"], "failed", "{id}");
    }
    bad[heat]["observation"]["handoff"]["outputs"]["alarm"]["onset"] = json!(4999);
    bad[heat]["binding"] = json!(binding(heat, candidate, &bad[heat]["observation"]));
    fail(&bad);
}
