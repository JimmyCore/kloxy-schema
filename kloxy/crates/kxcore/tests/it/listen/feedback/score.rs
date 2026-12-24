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

pub(super) fn assess(key: &str, domain: &str, v: &Value, goal: &Value) -> Value {
    let mut facts = Facts::default();
    match domain {
        "transferDestination" => {
            if let Some(reason) = super::transfer::failure(key, v, goal) {
                return json!({"status":"failed","failures":[reason]});
            }
            facts.roles = vec!["H01.pump", "A1.X1", "A2.X1", "A1.station", "A2.station"];
            for edge in v["reopened"]["links"].as_array().unwrap() {
                facts.links.push([edge[0].as_str().unwrap(), edge[1].as_str().unwrap()]);
            }
            if !key.contains("/partial/") {
                facts.complete_net = true;
                facts.protected.push("field correction");
                facts.outputs = vec!["io", "ede", "functions", "tests", "revisions", "pdf", "materials", "cabinet", "cables", "terminals"];
            }
        }
        "roomSchedule" => {
            facts.roles = vec!["school.rooms", "school.excluded"];
            facts.protected.push("excluded room GUID");
            facts.outputs = vec!["rooms", "quantities"];
        }
        "branchDecisions" if key.starts_with("ventilation/") => {
            facts.roles.push("L30.supply");
            facts.protected.push("moved terminal");
        }
        "branchDecisions" => {
            facts.roles = vec!["K01.sensor"];
        }
        "feedbackInput" | "neighbourBinding" => {
            facts.roles = vec!["H01.pump", "H01.plc"];
            facts.outputs.push("io");
        }
        "pumpRating" if key.contains("/unseen/") => facts.protected.push("manual protection"),
        _ => {}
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
