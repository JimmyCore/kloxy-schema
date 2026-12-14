//! The settings of the project header on both stores: an EWF project keeps them in the header of `main.ewm`, its kloxy
//! twin in a record of the project file. The dialog, the command and the registry give the same values and take the same
//! edits on both, and the tags follow the numbering kind the same way.

use crate::ki::both::on_both;
use kxcore::settings::{self, Cx, Origin, Scope};
use kxcore::{projdata, Workspace};
use serde_json::json;

/// The settings the dialog shows, without what only the header of an EWF project knows (dates, logo).
fn view(w: &Workspace) -> String {
    let mut s = w.doc.project_settings();
    s.created.clear();
    s.modified.clear();
    s.logo.clear();
    format!("{s:?}")
}

fn run(w: &mut Workspace, arg: &str) {
    let r = projdata::proj_settings(w, Some(arg));
    assert!(r.ok, "{arg}: {}", r.message);
}

#[test]
fn the_dialog_reads_and_writes_the_same_values_on_both_stores() {
    let (ewf, kloxy) = on_both("kopf", |mut w| {
        let mut seen = vec![view(&w)];
        let s = w.doc.project_settings();
        assert!(s.is_project && !s.norm.is_empty() && s.max_pages > 0 && !s.options.is_empty(), "{s:?}");
        assert!(projdata::proj_settings(&mut w, None).message.contains(&s.norm));
        // one step: standard, highest sheet, options, hidden items
        run(&mut w, "norm=IEC 61346;blattzahl=500;optionen=grid snap;hide=x");
        assert!(w.flags().can_undo);
        seen.push(view(&w));
        let s = w.doc.project_settings();
        assert_eq!((s.norm.as_str(), s.max_pages, s.options.clone(), s.hide.as_str()), ("IEC 61346", 500, vec!["snap".to_string(), "grid".into()], "x"));
        // the same again: nothing to change
        let r = projdata::proj_settings(&mut w, Some("norm=IEC 61346"));
        assert!(r.ok && r.changed.is_empty() && r.message.contains("nichts zu ändern"), "{}", r.message);
        // numbering kind and the rule that goes with it
        run(&mut w, "kennzeichen=knn_pre_upr_din");
        assert!(!w.doc.tag_rule_on());
        seen.push(view(&w));
        run(&mut w, "kennzeichen=kbs_pre_upr_din");
        assert!(w.doc.tag_rule_on());
        assert_eq!(w.doc.project_settings().tag_mode, "kbs");
        seen.push(view(&w));
        run(&mut w, "kennzeichen=bks_pre_upr_din;index=neu;leisten=aufteilen;kabel=fortlaufend");
        assert!(w.doc.tag_rule_on());
        seen.push(view(&w));
        // back through the steps
        while w.flags().can_undo {
            assert!(w.undo());
        }
        let back = view(&w);
        assert_eq!(back, seen[0], "everything as it was");
        seen
    });
    for (step, (e, k)) in ewf.iter().zip(&kloxy).enumerate() {
        assert_eq!(e, k, "step {step}");
    }
    assert_eq!(ewf.len(), kloxy.len());
}

#[test]
fn the_registry_sets_the_project_values_on_both_stores() {
    let (ewf, kloxy) = on_both("kopf-reg", |mut w| {
        let before = settings::PROJECT_NORM.resolve(&Cx::of(&w.doc));
        assert_eq!(before.origin, Origin::Project);
        let r = w.setting_set("project.norm", Scope::Project, Some(json!("IEC 61346")), "");
        assert!(r.ok, "{}", r.message);
        let r = w.setting_set("project.max_sheet", Scope::Project, Some(json!(300)), "");
        assert!(r.ok, "{}", r.message);
        let r = w.setting_set("project.view_options", Scope::Project, Some(json!(["grid"])), "");
        assert!(r.ok, "{}", r.message);
        let cx = Cx::of(&w.doc);
        let after = (settings::PROJECT_NORM.resolve(&cx).value, settings::PROJECT_MAX_SHEET.resolve(&cx).value, settings::PROJECT_VIEW_OPTIONS.resolve(&cx).value);
        assert_eq!(after, ("IEC 61346".to_string(), 300, vec!["grid".to_string()]));
        (before.value, after)
    });
    assert_eq!(ewf, kloxy);
}

#[test]
fn a_bad_input_changes_nothing_on_a_kloxy_project() {
    let (_, _) = on_both("kopf-bad", |mut w| {
        let was = view(&w);
        for bad in ["blattzahl=0", "optionen=snap blau", "kennzeichen=xyz_pre", "gibtes=nicht", "norm=Neu;blattzahl=x"] {
            let r = projdata::proj_settings(&mut w, Some(bad));
            assert!(!r.ok, "{bad}: {}", r.message);
        }
        assert_eq!(view(&w), was);
        assert!(!w.flags().can_undo);
    });
}

#[test]
fn the_header_record_of_a_kloxy_project_survives_saving() {
    let _settings = settings::SettingsHere::enter();
    settings::update(&json!({ "sheet": { "work_on_kloxy": true } })).expect("settings");
    let p = kxtest::Projekt::mehrzweckhalle("kopf-save");
    let mut w = Workspace::open(p.path());
    assert!(w.doc.kloxy.is_some());
    run(&mut w, "norm=IEC 61346;blattzahl=300");
    w.save().unwrap();
    let w2 = Workspace::open(p.path());
    let s = w2.doc.project_settings();
    assert_eq!((s.norm.as_str(), s.max_pages), ("IEC 61346", 300));
}
