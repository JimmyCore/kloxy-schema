//! Separate the validity of an observation from the completeness of its engineering evidence.
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Default, serde::Serialize)]
struct Facts<'a> {
    roles: Vec<&'a str>,
    links: Vec<[&'a str; 2]>,
    open: Vec<&'a str>,
    protected: Vec<&'a str>,
    outputs: Vec<&'a str>,
    complete_net: bool,
    delay_ms: Option<u64>,
    alarm_onset_ms: Option<u64>,
}

impl Facts<'_> {
    fn compare(&self, goal: &Value) -> Value {
        let mut missing = Vec::new();
        let mut failures = Vec::new();
        for (field, values) in [("roles", &self.roles), ("open", &self.open), ("protected", &self.protected), ("outputs", &self.outputs)] {
            for item in goal[field].as_array().unwrap() {
                if !values.contains(&item.as_str().unwrap()) {
                    missing.push(format!("{field}: {item}"));
                }
            }
        }
        let mut unique = BTreeSet::new();
        for &[from, to] in &self.links {
            if !unique.insert((from, to)) {
                failures.push(format!("duplicate: {from} -> {to}"));
            }
            if self.open.contains(&from) || self.open.contains(&to) {
                failures.push(format!("open: {from} -> {to}"));
            }
        }
        for field in ["required", "forbidden"] {
            for pair in goal[field].as_array().unwrap() {
                let (from, to) = (pair[0].as_str().unwrap(), pair[1].as_str().unwrap());
                let present = unique.contains(&(from, to));
                let path = format!("{field}: {from} -> {to}");
                if field == "required" {
                    if present && self.links.iter().any(|edge| edge[1] == to && edge[0] != from) {
                        failures.push(format!("ambiguous input: {to}"));
                    } else if !present {
                        if self.complete_net || self.links.iter().any(|edge| edge[1] == to || edge[0] == from) {
                            failures.push(path)
                        } else {
                            missing.push(path)
                        }
                    }
                } else if present || unique.contains(&(to, from)) {
                    failures.push(path)
                } else if !self.complete_net {
                    missing.push(path)
                }
            }
        }
        if goal["roles"].as_array().unwrap().iter().any(|v| v == "H01.alarm") {
            match (self.delay_ms, self.alarm_onset_ms) {
                (Some(0), _) => failures.push("alarm delay".into()),
                (Some(delay), Some(onset)) if delay != onset => failures.push("alarm onset".into()),
                (Some(_), Some(_)) => (),
                _ => missing.push("alarm delay or onset".into()),
            }
        }
        let status = if !failures.is_empty() {
            "failed"
        } else if !missing.is_empty() {
            "partial"
        } else {
            "passed"
        };
        json!({"status":status,"observed":self,"missing":missing,"failures":failures})
    }
}

fn drawing<'a>(key: &str, v: &'a Value) -> Option<Facts<'a>> {
    let family = key.split('/').next()?;
    let evidence = &v["handoff"];
    if evidence["addedProject"] != !key.contains("/native/") {
        return None;
    }
    let g = &evidence["reopened"];
    if g != &evidence["input"] || !g.is_object() {
        return None;
    }
    let outputs = &evidence["outputs"];
    let rows = outputs["materials"].as_array()?;
    let mut facts = Facts { complete_net: true, ..Default::default() };
    let devices = g["devices"].as_object()?;
    for role in g["roles"].as_array()? {
        let role = role.as_str()?;
        let device = devices.get(role)?;
        let tag = device[1].as_str()?;
        let article = format!("TEST-{role}");
        if tag.is_empty()
            || device[3] != article
            || device[0].as_u64().is_none()
            || device[2].as_array()?.len() != 2
            || facts.roles.contains(&role)
            || rows.iter().filter_map(Value::as_str).filter(|line| line.starts_with(&format!("{article};1;")) && line.ends_with(tag)).count() != 1
        {
            return None;
        }
        facts.roles.push(role);
    }
    if devices.len() != facts.roles.len() || rows.len() != facts.roles.len() {
        return None;
    }
    for path in g["links"].as_array()? {
        if path.as_array()?.len() != 2 {
            return None;
        }
        facts.links.push([path[0].as_str()?, path[1].as_str()?]);
    }
    for pin in g["open"].as_array()? {
        facts.open.push(pin.as_str()?);
    }
    let mut seen = BTreeSet::new();
    for pin in facts.links.iter().flatten().chain(&facts.open) {
        let (role, contact) = pin.rsplit_once('.')?;
        if contact.is_empty() || !devices.contains_key(role) || !seen.insert(pin) {
            return None;
        }
    }
    if facts.links.len() != if family == "heating" { 4 } else { 3 } {
        return None;
    }
    let points = outputs["points"].as_array()?;
    let point = |prefix: &str| points.iter().filter_map(Value::as_str).filter(|line| line.starts_with(prefix)).count() == 1;
    match family {
        "ventilation" => {
            let tag = v["moved"]["terminal"].as_str()?;
            if !point("L30;;TF001;X01;")
                || !outputs["terminals"].as_array()?.iter().filter_map(Value::as_str).any(|s| s.split(';').next().is_some_and(|t| !tag.is_empty() && t.ends_with(tag)))
                || v["moved"]["at"] == v["moved"]["before"]
            {
                return None;
            }
            facts.protected.push("moved terminal");
            facts.outputs = vec!["terminals", "io"];
        }
        "cooling" => {
            if !point("K01;;TF001;X01;") || !devices.contains_key("K01.supply") {
                return None;
            }
            facts.protected.push("shared inlet");
            facts.outputs = vec!["materials", "points"];
        }
        "heating" => {
            let alarm = &outputs["alarm"];
            if alarm["signals"] != json!(["H01.PU001.S01", "H01.PU001.R01", "H01.PU001.A01"])
                || alarm["test"] != "fn-run-monitor"
                || !["S01", "R01", "A01"].iter().all(|key| point(&format!("H01;;PU001;{key};")))
                || !devices.contains_key("H01.protection")
            {
                return None;
            }
            facts.delay_ms = alarm["delay"].as_u64();
            facts.alarm_onset_ms = alarm["onset"].as_u64();
            if facts.delay_ms != Some(5000) {
                return None;
            }
            facts.outputs = vec!["io", "tests", "alarm"];
            facts.protected.push("manual protection");
        }
        _ => return None,
    }
    Some(facts)
}
fn held_transfer(facts: &Facts<'_>, goal: &Value) -> Value {
    // A refusal must have a specific open end and no downstream assignment.
    // The unchanged manifest is retained alongside this negative control.
    if goal["goal"] != "hold missing destination"
        || goal["required"] != json!([["H01.pump.feedback", "A1.X1.1"], ["A1.X1.1", "A2.X1.1"], ["A2.X1.1", "A2.station.DI1"]])
        || goal["forbidden"] != json!([["A2.X1.1", "A1.station.DI1"]])
        || facts.links.len() != 2
        || !facts.outputs.is_empty()
        || !facts.protected.is_empty()
    {
        return json!({"status":"failed","failures":["invalid refusal scope"]});
    }
    let held = &goal["required"][2];
    let control = json!({"roles":goal["roles"],"open":goal["open"],"outputs":[],"protected":[],
 "required":[goal["required"][0],goal["required"][1]],"forbidden":[goal["forbidden"][0],held]});
    let mut result = facts.compare(&control);
    result["outcome"] = json!("refused");
    result["withheld"] = json!({"connection":held,"outputs":goal["outputs"],"protected":goal["protected"]});
    result
}
pub(super) fn assess(key: &str, domain: &str, v: &Value, goal: &Value) -> Value {
    let mut facts = Facts::default();
    match domain {
        "transferDestination" => {
            if let Some(reason) = super::transfer::failure(key, v, goal) {
                return json!({"status":"failed","failures":[reason]});
            }
            facts.open.push("A2.X1.spare");
            facts.roles = vec!["H01.pump", "A1.X1", "A2.X1", "A1.station", "A2.station"];
            for edge in v["reopened"]["links"].as_array().unwrap() {
                facts.links.push([edge[0].as_str().unwrap(), edge[1].as_str().unwrap()]);
            }
            facts.complete_net = true;
            if key.contains("/partial/") {
                return held_transfer(&facts, goal);
            }
            facts.protected.push("field correction");
            facts.outputs = vec!["io", "ede", "functions", "tests", "revisions", "pdf", "materials", "cabinet", "cables", "terminals", "registers"];
        }
        "roomSchedule" => {
            facts.roles = vec!["school.rooms", "school.excluded", "school.zone"];
            facts.complete_net = true;
            facts.links = vec![["school.rooms.cooling", "school.zone.cooling"], ["school.rooms.heating", "school.zone.heating"], ["school.rooms.co2", "school.zone.ventilation"]];
            facts.open.push("school.excluded.coolingSpare");
            facts.protected.push("excluded room GUID");
            facts.outputs = vec!["rooms", "quantities"];
        }
        _ => {
            let Some(drawn) = drawing(key, v) else {
                return json!({"status":"failed","failures":["invalid handover"]});
            };
            facts = drawn;
        }
    }
    facts.compare(goal)
}

#[test]
fn physical_controls_distinguish_missing_from_wrong() {
    let jobs = super::super::reference_jobs::expectations();
    let mut heating = Facts {
        roles: vec!["H01.pump", "H01.contact", "H01.coil", "H01.plc", "H01.alarm", "H01.neighbour"],
        links: vec![["H01.contact.14", "H01.coil.A1"], ["H01.pump.feedback", "H01.plc.DI1"], ["H01.plc.DO1", "H01.contact.13"], ["H01.plc.fault", "H01.alarm.input"]],
        open: vec!["H01.pump.spare"],
        protected: vec!["manual protection"],
        outputs: vec!["io", "alarm", "tests"],
        complete_net: true,
        delay_ms: Some(5000),
        alarm_onset_ms: Some(5000),
    };
    let heat = |f: &Facts| f.compare(&jobs["heating/normal"])["status"].clone();
    assert_eq!(heat(&heating), "passed");
    heating.delay_ms = None;
    assert_eq!(heat(&heating), "partial");
    heating.delay_ms = Some(0);
    assert_eq!(heat(&heating), "failed");
    heating.delay_ms = Some(5000);
    heating.alarm_onset_ms = Some(4999);
    assert_eq!(heat(&heating), "failed");
    heating.alarm_onset_ms = Some(5000);
    heating.links.push(["H01.plc.DO1", "H01.plc.DI1"]);
    assert_eq!(heat(&heating), "failed");
    heating.links.pop();
    for wrong in ["H01.plc.DO1", "H01.neighbour.feedback"] {
        heating.links[1][0] = wrong;
        assert_eq!(heat(&heating), "failed");
    }
    heating.links[1][0] = "H01.pump.feedback";
    heating.links.push(["H01.pump.spare", "H01.coil.A2"]);
    assert_eq!(heat(&heating), "failed");
    heating.links.pop();
    heating.roles.pop();
    assert_eq!(heat(&heating), "partial");

    let mut air = Facts {
        roles: vec!["L30.fan", "L30.damper", "L30.supply", "L30.return", "L30.plc"],
        links: vec![["L30.fan.out", "L30.damper.in"], ["L30.damper.out", "L30.supply.sensor"], ["L30.supply.value", "L30.plc.AI1"]],
        protected: vec!["moved terminal"],
        outputs: vec!["io", "terminals"],
        open: vec!["L30.return.spare"],
        complete_net: true,
        ..Default::default()
    };
    assert_eq!(air.compare(&jobs["ventilation/normal"])["status"], "passed");
    air.links[2][0] = "L30.return.value";
    assert_eq!(air.compare(&jobs["ventilation/normal"])["status"], "failed");
    let mut water = Facts {
        roles: vec!["K01.mixer", "K01.supply", "K01.return", "K02.return", "K01.sensor"],
        links: vec![["K01.supply.out", "K01.mixer.A"], ["K01.return.out", "K01.mixer.B"], ["K01.return.sensor", "K01.sensor.in"]],
        protected: vec!["shared inlet"],
        outputs: vec!["materials", "points"],
        open: vec!["K01.mixer.service"],
        complete_net: true,
        ..Default::default()
    };
    assert_eq!(water.compare(&jobs["cooling/normal"])["status"], "passed");
    water.links[1][0] = "K02.return.out";
    assert_eq!(water.compare(&jobs["cooling/normal"])["status"], "failed");
}
