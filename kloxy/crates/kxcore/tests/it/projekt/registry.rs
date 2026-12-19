//! The settings registry: definitions, layers, resolver, levels, and the writes of every layer.

use kxcore::settings::{self, Cx, Level, Origin, Scope, SettingsHere, ALL};
use kxcore::{projdata::CompanyDirHere, Workspace};
use kxmodel::placing::TerminalInsert;
use serde_json::json;

#[test]
fn every_definition_is_consistent_and_the_user_defaults_match_the_settings_file() {
    let defaults = settings::Settings::default();
    let mut keys = std::collections::HashSet::new();
    for d in ALL {
        let m = d.meta();
        assert!(keys.insert(m.key), "{} is defined twice", m.key);
        assert!(!m.label.is_empty() && !m.scopes.is_empty(), "{}", m.key);
        let user = d.has_scope(Scope::User);
        assert_eq!(user, m.scopes == [Scope::User], "{}: a setting of the user has no other layer", m.key);
        assert!(!(user && m.lockable), "{}: a person's own setting cannot be locked", m.key);
        if user {
            assert_eq!(d.user_json(&defaults), Some(d.default_json()), "{}: the default is not that of the file", m.key);
            assert!(m.key.split_once('.').is_some(), "{}: the key of a user setting is its path in the file", m.key);
        }
        // the default is a value the kind allows
        assert!(d.kind().check(m.label, &d.default_json()).is_ok(), "{}", m.key);
    }
}

#[test]
fn basic_settings_are_few_and_search_finds_the_others() {
    let basic: Vec<_> = settings::definitions(Some(Level::Basis)).iter().map(|d| d.meta().key).collect();
    assert!(basic.contains(&"sheet.grid") && basic.contains(&"paths.company_dir"), "{basic:?}");
    assert!(!basic.contains(&"sheet.crosshair"));
    assert!(basic.len() * 4 < settings::definitions(None).len() + 8, "most settings are for experts: {basic:?}");
    // search ignores the level: a synonym of an expert setting finds it
    assert!(settings::search("Zeiger").iter().any(|d| d.meta().key == "sheet.crosshair" && d.meta().level == Level::Experte));
    assert!(settings::search("fangtoleranz").iter().any(|d| d.meta().key == "sheet.snap_radius_px"));
    // state kept for the program is neither listed nor found
    assert!(settings::definitions(None).iter().all(|d| d.meta().shown) && settings::search("Favoriten").is_empty());
}

#[test]
fn the_user_layer_checks_values_against_the_definition_and_saves_nothing_when_one_is_wrong() {
    let _here = SettingsHere::enter();
    assert!(settings::apply_patch(&json!({ "sheet": { "grid": 25.0, "grid_style": "kreuze" } })).is_ok());
    assert_eq!(settings::SHEET_GRID.value(), 25.0);
    for bad in [json!({ "sheet": { "grid": 0.1 } }), json!({ "sheet": { "grid": 5.0, "grid_style": "wellen" } }), json!({ "sheet": { "unbekannt": 1 } }), json!({ "ui": { "theme_mode": 7 } })] {
        let err = settings::apply_patch(&bad).unwrap_err();
        assert!(!err.is_empty());
        assert_eq!((settings::SHEET_GRID.value(), settings::SHEET_GRID_STYLE.value()), (25.0, "kreuze".to_string()), "{bad}: nothing changed");
    }
    let r = settings::SHEET_GRID.resolve(&Cx::program());
    assert_eq!((r.value, r.origin, r.locked), (25.0, Origin::User, false));
    assert_eq!(settings::SHEET_PIN_SNAP.resolve(&Cx::program()).origin, Origin::Default);
    assert!(settings::SHEET_SNAP_RADIUS.set(3.0).is_err() && settings::SHEET_SNAP_RADIUS.set(8.0).is_ok());
}

#[test]
fn the_company_layer_comes_from_the_standard_with_its_lock_and_the_old_file_is_taken_over() {
    let _here = SettingsHere::enter();
    let dir = kxtest::Temp::new("registry-company");
    let _company = CompanyDirHere::enter(dir.path());
    let numbering = || settings::NUMBERING_TERMINAL_INSERT.resolve(&Cx::program());
    assert_eq!((numbering().value, numbering().origin), (TerminalInsert::Next, Origin::Default));
    // an old standard file with the single lock switch of the first version
    let folder = dir.path().join("Standard");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("standard.json"), r#"{"version":2,"terminal_insert":"between","terminal_insert_locked":true}"#).unwrap();
    let r = numbering();
    assert_eq!((r.value, r.origin, r.locked), (TerminalInsert::Between, Origin::Company, true));
    let before = std::fs::read(folder.join("standard.json")).unwrap();
    for _ in 0..2 {
        let again = numbering();
        assert_eq!((again.value, again.origin, again.locked), (r.value, r.origin, r.locked));
        assert_eq!(std::fs::read(folder.join("standard.json")).unwrap(), before);
    }
    // writing a value keeps the lock and makes a new version of the file
    settings::NUMBERING_TERMINAL_INSERT.set_company(dir.path(), Some(TerminalInsert::Next), "Nummern").unwrap();
    let r = numbering();
    assert_eq!((r.value, r.locked), (TerminalInsert::Next, true));
    let std = settings::company::standard_in(dir.path()).unwrap();
    assert_eq!((std.version, std.log.last().map(|l| l.note.as_str())), (3, Some("Nummern")));
    // freeing the lock, then taking the value away: the program's default applies again
    settings::find("numbering.terminal_insert").unwrap().lock_company(dir.path(), false, "frei").unwrap();
    settings::NUMBERING_TERMINAL_INSERT.set_company(dir.path(), None, "ohne").unwrap();
    let r = numbering();
    assert_eq!((r.value, r.origin, r.locked), (TerminalInsert::Next, Origin::Default, false));
    assert!(settings::SHEET_GRID.set_company(dir.path(), Some(5.0), "").is_err(), "a setting of the user has no company layer");
}

#[test]
fn a_standard_that_cannot_be_read_is_never_overwritten_by_a_setting() {
    let _here = SettingsHere::enter();
    let dir = kxtest::Temp::new("registry-broken");
    let folder = dir.path().join("Standard");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("standard.json"), "{").unwrap();
    let err = settings::NUMBERING_TERMINAL_INSERT.set_company(dir.path(), Some(TerminalInsert::Between), "x").unwrap_err();
    assert!(err.contains("nicht lesbar"), "{err}");
    assert_eq!(std::fs::read_to_string(folder.join("standard.json")).unwrap(), "{");
}

#[test]
fn workspace_writes_check_scope_role_and_lock() {
    let _here = SettingsHere::enter();
    let sample = kxtest::Projekt::mehrzweckhalle("registry-write");
    let _company = CompanyDirHere::enter(sample.firma());
    let mut w = Workspace::open(sample.path());
    // the user's layer
    assert!(w.setting_set("sheet.grid", Scope::User, Some(json!(12.5)), "").ok);
    assert!(!w.setting_set("sheet.grid", Scope::User, Some(json!(0.01)), "").ok);
    assert!(!w.setting_set("sheet.grid", Scope::Company, Some(json!(10.0)), "").ok, "not a setting of the company");
    assert!(!w.setting_set("gibt.es.nicht", Scope::User, Some(json!(1)), "").ok);
    // the company's layer: only a standard manager
    let refused = w.setting_set("numbering.terminal_insert", Scope::Company, Some(json!("between")), "x");
    assert!(!refused.ok && refused.message.contains("pflegt"), "{}", refused.message);
    let _who = kxcore::users::SignedInHere::enter(kxcore::users::SignedIn::named("anna", "Anna", &[kxcore::users::Role::Standard]));
    assert!(w.setting_set("numbering.terminal_insert", Scope::Company, Some(json!("between")), "Zwischennummern").ok);
    assert!(w.setting_lock("numbering.terminal_insert", true).ok);
    assert!(!w.setting_lock("sheet.grid", true).ok, "a user setting cannot be locked");
    let view = w.setting_view(None, "klemme");
    let v = view.iter().find(|v| v.meta.key == "numbering.terminal_insert").expect("found by synonym");
    assert_eq!((v.value.clone(), v.origin, v.locked, v.company.clone()), (json!("between"), Origin::Company, true, Some(json!("between"))));
    // a locked value cannot be set in a project
    let refused = w.setting_set("numbering.terminal_insert", Scope::Project, Some(json!("next")), "");
    assert!(!refused.ok && refused.message.contains("Firma"), "{}", refused.message);
}

#[test]
fn every_shown_setting_can_be_drawn_by_the_window() {
    for d in settings::definitions(None) {
        let m = d.meta();
        assert!(!m.label.trim().is_empty() && !m.help.trim().is_empty(), "{}: the window needs a label and a help text", m.key);
        assert!(!m.area.label().is_empty(), "{}", m.key);
        match d.kind() {
            settings::Kind::Choice { options } => assert!(!options.is_empty() && options.iter().all(|o| !o.label.is_empty()), "{}", m.key),
            settings::Kind::Number { min, max, .. } => assert!(min < max, "{}", m.key),
            settings::Kind::Pattern { placeholders } => assert!(placeholders.iter().all(|p| !p.token.is_empty() && !p.sample.is_empty()), "{}: a placeholder needs a sample", m.key),
            settings::Kind::Record { name } => assert!(!name.is_empty(), "{}", m.key),
            _ => {}
        }
    }
}

#[test]
fn the_window_data_carries_area_section_and_every_layer_for_search_and_deviations() {
    let _here = SettingsHere::enter();
    let views = settings::view(&Cx::program(), None, "");
    assert_eq!(views.len(), settings::definitions(None).len(), "the window gets every shown setting; simple mode and search filter on its side");
    let grid = views.iter().find(|v| v.meta.key == "sheet.grid").expect("sheet.grid");
    assert_eq!((grid.area_label, grid.meta.section, grid.area_rank), ("Zeichnen", "Raster und Fang", settings::Area::Drawing.rank()));
    // one order of the pages serves all three roots
    assert!(settings::Area::General.rank() < settings::Area::Tagging.rank() && settings::Area::Tagging.rank() < settings::Area::Display.rank());
    let json = serde_json::to_value(views.iter().find(|v| v.meta.key == "tags.pattern").expect("tags.pattern")).unwrap();
    assert_eq!(json["kind"]["placeholders"][2]["token"], "{pfad}");
    assert_eq!(json["kind"]["placeholders"][2]["sample"], "2");
    assert_eq!((json["area"].as_str(), json["section"].as_str()), (Some("tagging"), Some("")));
    let form = serde_json::to_value(views.iter().find(|v| v.meta.key == "sheets.form").expect("sheets.form")).unwrap();
    assert_eq!(form["kind"], json!({ "type": "path", "folder": false }));
    assert_eq!(serde_json::to_value(views.iter().find(|v| v.meta.key == "paths.company_dir").expect("paths.company_dir")).unwrap()["kind"]["folder"], true);
}
