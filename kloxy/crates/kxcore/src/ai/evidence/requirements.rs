//! Machine-readable handover for unresolved native checks. Requirements are never observations.
use serde_json::{json, Value};

fn function(preset: &str, key: &str) -> Value {
    let plants = match preset.split_once('-').map(|p| p.0) {
        Some("combined") => vec!["H02".to_string(), "L02".to_string()],
        Some(code) => vec![code.to_ascii_uppercase()],
        None => vec![],
    };
    match key {
        "pumpRating" => json!({"kind":"planning","role":"H01.PU001","property":"power","status":"confirmed","positive":true,"units":["W","kW"]}),
        "busAddress" => json!({"kind":"bus","role":"H02.PU001","points":["H02.PU001.S01","H02.PU001.R01"],"requires":["segment","station","distinctRegisters"]}),
        "roomIdentities" | "zoneAllocation" => json!({"kind":"roomSchedule","role":"R01","distinctRooms":24,"coolingException":"R01.07","requireServingZone":key=="zoneAllocation"}),
        _ => {
            let mut tests = Vec::new();
            for plant in plants {
                let signal = match key {
                    "operatingModes" if plant == "R01" => "CO001.X01",
                    "operatingModes" | "setpoint" => "TF001.X01",
                    "stageOrder" => "",
                    "bypassFeedback" => "KL003.R01",
                    "demandSource" | "valveAuthority" => "RV001.Y01",
                    _ => return Value::Null,
                };
                let mut test = json!({"id":format!("fn-{plant}-{key}"),"function":format!("{plant}-{key}"),"plant":plant});
                if !signal.is_empty() {
                    test["point"] = json!(format!("{plant}.{signal}"));
                }
                match key {
                    "stageOrder" => test["orderedCommandsRequiredFor"] = json!(["L01.KL003.Y01", "L01.VE001.S01", "L01.VE002.S01"]),
                    "bypassFeedback" => test["dependsOn"] = json!(["L01.KL003.Y01"]),
                    "demandSource" => test["requiresSeparateDemand"] = json!(true),
                    "setpoint" | "valveAuthority" => test["requiresBounds"] = json!(true),
                    _ => {}
                }
                tests.push(test);
            }
            json!({"kind":"commissioning","tests":tests,"requires":["source","expected","actual","tester","date","currentPassedResult"]})
        }
    }
}

pub(super) fn requirement(field: &str, object: &str, preset: &str, role: Option<&Value>) -> Option<Value> {
    Some(match field {
        "function.evidence" => function(preset, object),
        "normative.clause" => json!({"kind":"independentClause","jurisdiction":"CH","requires":["edition","amendment","clause","scope","object","method","severity","positive","negative","review"]}),
        "article.variant" | "signal.range" => {
            let row = role?;
            let points = row["signals"].as_object()?.keys().collect::<Vec<_>>();
            let mut item = if field == "article.variant" {
                json!({"kind":"catalogue","requires":["releasedVersion","order","market","revision","reviewedFacts","electricalPins","linkedPrinciple"]})
            } else {
                json!({"kind":"actuation","property":"actuation","supported":["0-10V","2-10V"],"commandPin":"Y"})
            };
            item["device"] = row["device"].clone();
            item["points"] = json!(points);
            item
        }
        _ => return None,
    })
}
