//! Compare observed public cases separately from the untouched training inputs.
use super::super::reference_jobs::required_cases;
use super::{neighbour, rating, school};
use serde_json::{json, Value};

fn binding(key: &str, candidate: &str, result: &Value) -> String {
    kxdocs::versions::digest(&serde_json::to_vec(&json!([key, candidate, result])).unwrap())
}

fn scope(key: &str) -> Option<&'static str> {
    match key.split('/').collect::<Vec<_>>().as_slice() {
        ["rooms", _, _, _] => Some("roomSchedule"),
        ["heating", "partial" | "unseen", _, _] => Some("pumpRating"),
        ["heating", "conflict", _, _] => Some("neighbourBinding"),
        _ => None,
    }
}

pub(super) fn collect(candidate: &str) -> Value {
    let _settings = kxcore::settings::SettingsHere::enter();
    let mut rows = json!({});
    for key in required_cases() {
        let Some(domain) = scope(&key) else { continue };
        let parts = key.split('/').collect::<Vec<_>>();
        let [family, variant, format, client] = parts.as_slice() else { unreachable!() };
        let result = match *family {
            "rooms" => school::replay(format, client, variant),
            "heating" if *variant == "conflict" => neighbour::replay(format, client),
            "heating" => rating::replay(format, client, variant),
            _ => unreachable!(),
        };
        rows[&key] = json!({"candidate":candidate,"case":key,"scope":domain,"observation":result,"binding":binding(&key,candidate,&result)});
    }
    rows
}

pub(super) fn consistent(rows: &Value, pending: &Value, candidate: &str) -> bool {
    let Some(observed) = rows.as_object() else { return false };
    let required = required_cases();
    let remaining = required.iter().filter(|key| scope(key).is_none()).collect::<Vec<_>>();
    if *pending != json!(remaining) || observed.is_empty() || required.len() != remaining.len() + observed.len() {
        return false;
    }
    observed.iter().all(|(key, row)| {
        let Some(domain) = scope(key) else { return false };
        if !required.contains(key) || row["case"] != *key || row["scope"] != domain || row["candidate"] != candidate {
            return false;
        }
        let v = &row["observation"];
        row["binding"] == binding(key, candidate, v)
            && v["saved"] == v["reopened"]
            && match domain {
                "roomSchedule" => school::consistent(key, v),
                "neighbourBinding" => neighbour::consistent(v),
                "pumpRating" => rating::consistent(key, v),
                _ => false,
            }
    })
}
