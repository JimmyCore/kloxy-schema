//! CH input mutations are isolated from the immutable training report.
use super::{
    school::{apply, school_ifc, snapshot},
    Workspace,
};
use serde_json::json;
#[test]
fn reviewed_room_sets_require_unique_bound_rooms_and_a_serving_zone() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("room-review");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    for preset in ["r01-ch", "r01-compact"] {
        let mut w = kxcore::jobs::open_training_copy(temp.path(), preset, preset).unwrap();
        let path = temp.path().join(preset).join("Project.kxs");
        let file = temp.path().join("school.ifc");
        std::fs::write(&file, school_ifc(24, false)).unwrap();
        let import = w.project_import_ifc(&file);
        assert!(import.ok, "{}", import.message);
        let snapshot = snapshot(&mut w);
        let mut actions = vec![];
        for id in ["R01", "R01.07"] {
            if snapshot["items"][id]["fields"]["cooling"]["status"] == "proposed" {
                actions.push(json!({"op":"review","id":id,"key":"cooling","choice":{"accept":0}}));
            }
        }
        for n in 1..=24 {
            let id = format!("R01.{n:02}");
            if n != 7 {
                actions.push(json!({"op":"add","id":id,"name":id,"kind":"room","parent":"R01","source":{"document":"School","version":"1","author":"Test","location":id}}));
            }
            actions.push(json!({"op":"match","id":id,"guid":format!("0Room{n:017}")}));
        }
        apply(&mut w, actions).unwrap();
        let zone = w.doc.project.as_ref().unwrap().project.objects().spaces.iter().find(|(_, s)| s.kind == kxproject::SpaceKind::Zone).map(|(id, _)| kxproject::ObjectId::Space(id)).unwrap();
        for assigned in [false, true, false] {
            let zones = if assigned { vec![zone] } else { vec![] };
            if assigned || !w.doc.project.as_ref().unwrap().project.planning().items()["R01"].zones.is_empty() {
                apply(&mut w, vec![json!({"op":"serve","id":"R01","plants":[],"zones":zones})]).unwrap();
            }
            w.save().unwrap();
            drop(w);
            w = Workspace::open(&path);
            let revision = format!("{}/{}", w.doc.project_revision(), w.doc.gen);
            let inspection = kxcore::ai::evidence::functions::inspect(&mut w, preset, &revision).unwrap();
            let checks = inspection["checks"].as_array().unwrap();
            let status = |id: &str| checks.iter().find(|c| c["object"] == id && c["field"] == "function.evidence").unwrap()["status"].clone();
            assert_eq!(status("roomIdentities"), "verified");
            assert_eq!(status("zoneAllocation"), if assigned { "verified" } else { "unverified" });
            assert_eq!(inspection["engineeringRelease"], false);
        }
    }
}

#[test]
fn pump_power_is_not_reviewed_until_confirmed_in_the_saved_plan() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("power-review");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    for preset in ["h01-ch", "h01-compact"] {
        let mut w = kxcore::jobs::open_training_copy(temp.path(), preset, preset).unwrap();
        for (action, expected) in [
            (
                json!({"op":"set","id":"H01.PU001","key":"power","status":"proposed","evidence":{"source":{"document":"Schedule","version":"1","author":"Test","location":"1"},"value":750,"unit":"W"}}),
                "unverified",
            ),
            (json!({"op":"review","id":"H01.PU001","key":"power","choice":{"accept":0}}), "verified"),
        ] {
            apply(&mut w, vec![action]).unwrap();
            w.save().unwrap();
            drop(w);
            w = Workspace::open(&temp.path().join(preset).join("Project.kxs"));
            let revision = format!("{}/{}", w.doc.project_revision(), w.doc.gen);
            let report = kxcore::ai::evidence::functions::inspect(&mut w, preset, &revision).unwrap();
            let check = report["checks"].as_array().unwrap().iter().find(|r| r["object"] == "pumpRating").unwrap();
            assert_eq!(check["status"], expected, "{check}");
            assert_eq!(report["engineeringRelease"], false);
        }
    }
}
