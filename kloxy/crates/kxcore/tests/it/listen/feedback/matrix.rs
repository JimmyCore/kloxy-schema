//! Compare observed public cases separately from the untouched training inputs.
use super::super::reference_jobs::{expectations, required_cases};
use super::{branches, neighbour, rating, school};
use serde_json::{json, Value};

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
        let result = match *family {
            "ventilation" | "cooling" => branches::replay(family, variant, format, client),
            "combined" => neighbour::replay(format, client, variant),
            "heating" if *variant == "normal" => neighbour::replay(format, client, "normal"),
            "rooms" => school::replay(format, client, variant),
            "heating" if *variant == "conflict" => neighbour::replay(format, client, "neighbour"),
            "heating" => rating::replay(format, client, variant),
            _ => unreachable!(),
        };
        let goal = &expected[&format!("{family}/{variant}")];
        rows[&key] = json!({"expected":goal,"candidate":candidate,"case":key,"scope":domain,"observation":result,"binding":binding(&key,candidate,&result)});
    }
    rows
}

pub(super) fn consistent(rows: &Value, pending: &Value, candidate: &str) -> bool {
    let Some(observed) = rows.as_object() else { return false };
    let required = required_cases();
    let expected = expectations();
    if *pending != json!([]) || observed.len() != 120 || required.len() != observed.len() {
        return false;
    }
    observed.iter().all(|(key, row)| {
        let Some(domain) = scope(key) else { return false };
        if !required.contains(key) || row["case"] != *key || row["scope"] != domain || row["candidate"] != candidate {
            return false;
        }
        let pair = key.split('/').take(2).collect::<Vec<_>>().join("/");
        if expected.get(&pair) != Some(&row["expected"]) {
            return false;
        }
        let v = &row["observation"];
        row["binding"] == binding(key, candidate, v)
            && v["saved"] == v["reopened"]
            && match domain {
                "branchDecisions" => branches::consistent(key, v),
                "transferDestination" | "feedbackInput" => neighbour::destination(key, v),
                "roomSchedule" => school::consistent(key, v),
                "neighbourBinding" => neighbour::consistent(v),
                "pumpRating" => rating::consistent(key, v),
                _ => false,
            }
    })
}
