use super::*;

#[test]
fn heating_examples_preserve_unknown_power_and_reject_protected_edits() {
    let [plant, pump] = plant_contracts();
    assert_eq!(plant["id"], "kx.plant.ensure");
    assert_eq!(pump["id"], "kx.plant.pump");
    for entry in [&plant, &pump] {
        assert_eq!(entry["version"], 1);
        assert_eq!(entry["callers"], json!(["internal"]));
        for field in ["input", "result", "error"] {
            assert!(entry[field].is_object());
        }
    }
    let group = EnsurePlant::decode(1, plant["example"].clone()).unwrap();
    assert_eq!(group.label, "H01");
    let request = EnsurePump::decode(1, pump["example"].clone()).unwrap();
    assert!(matches!(request.power, Power::Unknown {}));
    let mut scope = EditScope { project: "school", revision: "r1", protected: false };
    assert_eq!(scope.check(&request.group), Ok(()));
    scope.protected = true;
    assert_eq!(scope.check(&request.group), Err(JobError::ProtectedEdit {}));
    scope.revision = "r2";
    assert_eq!(scope.check(&request.group), Err(JobError::StaleRevision {}));
    scope.project = "other";
    assert_eq!(scope.check(&request.group), Err(JobError::WrongProject {}));
}

#[test]
fn reject_incompatible_requests_and_unreviewed_fields() {
    let input = plant_contracts()[1]["example"].clone();
    assert_eq!(EnsurePump::decode(2, input.clone()).unwrap_err(), JobError::IncompatibleVersion {});
    for (key, value) in [
        ("key", json!(" ")),
        ("key", json!("a".repeat(MAX_TEXT + 1))),
        ("group", json!({"project":"school","revision":"r1","point":"p1"})),
        ("source", json!({"input":"heating","version":"1","confirmed":true,"path":"x"})),
        ("power", json!({"state":"unknown","value":42})),
        ("power", json!({"state":"known","unit":"W","value":0})),
        ("power", json!({"state":"known","unit":"kW","value":1})),
        ("protected", json!(false)),
    ] {
        let mut bad = input.clone();
        bad[key] = value;
        assert_eq!(EnsurePump::decode(1, bad).unwrap_err(), JobError::InvalidInput {});
    }
    let mut known = input;
    known["power"] = json!({"state":"known","unit":"W","value":50});
    assert!(EnsurePump::decode(1, known).is_ok());
}
