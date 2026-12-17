//! The settings of the company and of the project through the registry: the old files of the company are read and kept,
//! the project's own settings survive saving, and the readers follow the registry.

use kxcore::settings::{self, Cx, Origin, Scope, SettingsHere};
use kxcore::{projdata::CompanyDirHere, Workspace};
use serde_json::json;

const OLD_PROFILE: &str =
    r#"{"version":1,"attributes":[{"label":"Firma","value":"Muster AG","target":"None"}],"logo_lines":["Muster","Haustechnik"],"logo_size":30.0,"form":"Formulare/A3.ewp","auto_apply":true}"#;
const OLD_STANDARD: &str = r#"{"version":4,"check_tags":true,"wire_width":2.0,"grid":5.0,"tag_profile":"81346-2009","folders":["Unterlagen","Pläne"],"symbol_roles":{"motor":"FE001"}}"#;

fn company_with_old_files(tag: &str) -> kxtest::Temp {
    let dir = kxtest::Temp::new(tag);
    std::fs::write(dir.path().join(kxsdk::api::files::COMPANY_FILE), OLD_PROFILE).unwrap();
    std::fs::create_dir_all(dir.path().join("Standard")).unwrap();
    std::fs::write(dir.path().join("Standard/standard.json"), OLD_STANDARD).unwrap();
    dir
}

#[test]
fn the_old_company_files_are_read_through_the_registry_and_a_write_keeps_the_rest_of_the_file() {
    let _here = SettingsHere::enter();
    let dir = company_with_old_files("registry-old-files");
    let _company = CompanyDirHere::enter(dir.path());
    let cx = Cx::program();
    let r = settings::COMPANY_LOGO_LINES.resolve(&cx);
    assert_eq!((r.value, r.origin), (vec!["Muster".to_string(), "Haustechnik".into()], Origin::Company));
    assert_eq!(settings::COMPANY_LOGO_SIZE.resolve(&cx).value, 30.0);
    assert!(settings::COMPANY_AUTO_APPLY.resolve(&cx).value);
    assert_eq!(settings::COMPANY_ATTRIBUTES.resolve(&cx).value[0].value, "Muster AG");
    assert_eq!(settings::SHEETS_FORM.value(), std::path::PathBuf::from("Formulare/A3.ewp"));
    assert_eq!((settings::STANDARD_WIRE_WIDTH.value(), settings::STANDARD_PIN_GRID.value()), (2.0, 5.0));
    assert_eq!(settings::STANDARD_TAG_PROFILE.value(), "81346-2009");
    assert!(settings::CHECKS_TAGS.value() && settings::CHECKS_TEXTS.value(), "what the file leaves out is the default");
    assert_eq!(settings::CHECKS_TEXTS.resolve(&cx).origin, Origin::Company, "the standard file exists, so its (default) values are the company's");
    assert_eq!(settings::STANDARD_SYMBOL_ROLES.value().get("motor").map(String::as_str), Some("FE001"));
    assert_eq!(settings::STANDARD_FOLDERS.value(), vec!["Unterlagen".to_string(), "Pläne".into()]);
    // every write is a new version (a profile write too, as a standard file exists); nothing else of either file is lost
    settings::STANDARD_WIRE_WIDTH.set_company(dir.path(), Some(1.5), "Strichstärke").unwrap();
    settings::COMPANY_LOGO_SIZE.set_company(dir.path(), Some(20.0), "").unwrap();
    let std = settings::company::standard_in(dir.path()).unwrap();
    assert_eq!((std.version, std.wire_width, std.grid, std.tag_profile.as_str()), (6, 1.5, 5.0, "81346-2009"));
    assert_eq!(std.folders, ["Unterlagen", "Pläne"]);
    let profile = settings::company::profile_in(dir.path()).unwrap();
    assert_eq!((profile.logo_size, profile.logo_lines.len(), profile.attributes[0].value.as_str()), (20.0, 2, "Muster AG"));
    // taking a value away gives the program's default back
    settings::STANDARD_WIRE_WIDTH.set_company(dir.path(), None, "").unwrap();
    assert_eq!(settings::STANDARD_WIRE_WIDTH.value(), 1.0);
}

#[test]
fn a_company_without_files_has_the_defaults_and_the_company_setting_of_an_own_key_is_kept() {
    let _here = SettingsHere::enter();
    let dir = kxtest::Temp::new("registry-own-key");
    let _company = CompanyDirHere::enter(dir.path());
    let r = settings::PLC_SPARE_CHANNELS.resolve(&Cx::program());
    assert_eq!((r.value, r.origin), (0, Origin::Default));
    assert_eq!(settings::SHEETS_FORM.resolve(&Cx::program()).origin, Origin::Default);
    settings::PLC_SPARE_CHANNELS.set_company(dir.path(), Some(2), "Freie Kanäle").unwrap();
    let r = settings::PLC_SPARE_CHANNELS.resolve(&Cx::program());
    assert_eq!((r.value, r.origin), (2, Origin::Company));
    assert_eq!(settings::company::standard_in(dir.path()).unwrap().values.get("plc.spare_channels"), Some(&json!(2)));
}

#[test]
fn the_project_keeps_its_own_settings_over_saving_and_follows_the_company_otherwise() {
    let _here = SettingsHere::enter();
    let dir = kxtest::Temp::new("registry-project-own");
    let _company = CompanyDirHere::enter(dir.path());
    settings::PLC_SPARE_CHANNELS.set_company(dir.path(), Some(2), "").unwrap();
    let sample = kxtest::Projekt::mehrzweckhalle("registry-project");
    let mut w = Workspace::open(sample.path());
    let reserve = |w: &Workspace| {
        let r = settings::PLC_SPARE_CHANNELS.resolve(&w.settings_cx());
        (r.value, r.origin)
    };
    assert_eq!(reserve(&w), (2, Origin::Company), "the project follows the company");
    assert!(w.setting_set("plc.spare_channels", Scope::Project, Some(json!(3)), "").ok);
    assert_eq!(reserve(&w), (3, Origin::Project));
    assert!(w.setting_set("plc.set_config", Scope::Project, Some(json!(false)), "").ok);
    w.save().unwrap();
    let again = Workspace::open(sample.path());
    assert_eq!(reserve(&again), (3, Origin::Project), "the sidecar holds it");
    assert!(!settings::PLC_SET_CONFIG.value_in(&again.doc));
    // taking the value away: the company's applies again
    let mut w = again;
    assert!(w.setting_set("plc.spare_channels", Scope::Project, None, "").ok);
    assert_eq!(reserve(&w), (2, Origin::Company));
}

#[test]
fn the_tag_rule_and_the_revision_settings_are_the_project_values_the_commands_set() {
    let _here = SettingsHere::enter();
    let sample = kxtest::Projekt::mehrzweckhalle("registry-tags");
    let _company = CompanyDirHere::enter(sample.firma());
    let mut w = Workspace::open(sample.path());
    let rule = |w: &Workspace| settings::TAGS_RULE.value_in(&w.doc);
    let before = rule(&w);
    let want = if before == "pfad" { "nummer" } else { "pfad" };
    let out = w.setting_set("tags.rule", Scope::Project, Some(json!(want)), "");
    assert!(out.ok, "{}", out.message);
    assert_eq!(rule(&w), want, "the setting reads what the command wrote");
    assert_eq!(w.doc.tag_rule_on(), want == "pfad");
    // the pattern follows the same way, and a wrong choice is refused with nothing changed
    assert!(!w.setting_set("tags.rule", Scope::Project, Some(json!("irgendwie")), "").ok);
    assert_eq!(rule(&w), want);
    // the revisions have no store until they are started: the value is the default and a write says so
    let r = settings::REVISIONS_SCHEME.resolve(&w.settings_cx());
    assert_eq!((r.value.as_str(), r.origin), ("letters", Origin::Default));
    let refused = w.setting_set("revisions.scheme", Scope::Project, Some(json!("numbers")), "");
    assert!(!refused.ok, "{}", refused.message);
    w.save().unwrap();
    assert!(w.rev_start().is_ok());
    assert!(w.setting_set("revisions.scheme", Scope::Project, Some(json!("numbers")), "").ok);
    assert_eq!(w.doc.revisions().settings.scheme, "numbers");
    assert_eq!(settings::REVISIONS_SCHEME.value_in(&w.doc), "numbers");
}

#[test]
fn the_norm_checks_read_their_tables_from_the_settings() {
    let _here = SettingsHere::enter();
    let dir = kxtest::Temp::new("registry-norm");
    let _company = CompanyDirHere::enter(dir.path());
    let sample = kxtest::Projekt::mehrzweckhalle("registry-norm");
    let mut w = Workspace::open(sample.path());
    // the defaults give the same tables the norm rules start with
    assert_eq!(w.doc.conductor_colours(), kxmodel::norm_rules::ConductorColours::default());
    assert_eq!(w.doc.document_profile(), kxmodel::norm_rules::DocumentProfile::default());
    // a company that wants brown for the neutral conductor and a table of contents first
    settings::NORM_CONDUCTOR_COLOURS.set_company(dir.path(), Some(vec![settings::ColourRule { potential: "N".into(), colour: "BN".into() }]), "Farben").unwrap();
    settings::NORM_DOCUMENT_ORDER.set_company(dir.path(), Some(vec![vec!["contents".into()], vec!["cover".into()]]), "Reihenfolge").unwrap();
    let table = w.doc.conductor_colours();
    assert_eq!(table.expected_for_name("N"), Some(kxmodel::CoreColor::Brown));
    assert_eq!(table.expected_for_name("L1"), None, "a table says nothing about what it does not list");
    let profile = w.doc.document_profile();
    assert_eq!(profile.order.len(), 2);
    assert_eq!(profile.order[0], [kxmodel::norm_rules::DocKind::Contents]);
    // the project's own table replaces the company's
    assert!(w.setting_set("norm.cover_words", Scope::Project, Some(json!(["umschlag"])), "").ok);
    assert_eq!(w.doc.document_profile().cover_words, ["umschlag"]);
    // the fields of the title block a company asks for
    assert_eq!(w.doc.document_profile().title_block.len(), 9);
    settings::NORM_TITLE_BLOCK_FIELDS.set_company(dir.path(), Some(vec!["title".into(), "revision".into(), "unknown".into()]), "Schriftfeld").unwrap();
    assert_eq!(w.doc.document_profile().title_block, [kxmodel::form::required::TitleField::Title, kxmodel::form::required::TitleField::Revision]);
}

#[test]
fn the_rail_sets_come_from_the_settings_and_the_net_command_takes_a_set_by_name() {
    let _here = SettingsHere::enter();
    let dir = kxtest::Temp::new("registry-rails");
    let _company = CompanyDirHere::enter(dir.path());
    let names = || kxcore::insert::rail_sets().into_iter().map(|s| s.name).collect::<Vec<_>>();
    assert_eq!(names()[0], "3L + N + PE", "the sets of a company that set none");
    let own = vec![kxsdk::api::wiring::kits::RailSet { name: "48 V DC".into(), potentials: vec!["L+".into(), "M".into()] }];
    settings::ELECTRICAL_RAIL_SETS.set_company(dir.path(), Some(own), "Netze").unwrap();
    assert_eq!(names(), ["48 V DC"]);
    let sample = kxtest::Projekt::mehrzweckhalle("registry-rails");
    let mut w = Workspace::open(sample.path());
    // the command knows the company's set and not the old ones
    let out = kxcore::insert::insert_net(&mut w, Some("3L + N + PE"));
    assert!(!out.ok && out.message.contains("48 V DC"), "{}", out.message);
}

#[test]
fn the_aks_rule_and_the_signal_kinds_are_settings_and_an_opened_project_follows_them() {
    let _here = SettingsHere::enter();
    let dir = kxtest::Temp::new("registry-aks");
    let _company = CompanyDirHere::enter(dir.path());
    assert_eq!(settings::CHANNELS_AKS.value().rule(), kxmodel::chantext::AksRule::default());
    assert_eq!(settings::CATALOG_SIGNAL_KINDS.value()[0], "0–10 V");
    let own = settings::AksSetting {
        separator: "_".into(),
        codes: vec![
            settings::AksCode { code: "XM".into(), class: "AI".into() },
            settings::AksCode { code: "".into(), class: "DI".into() },
            settings::AksCode { code: "YY".into(), class: "??".into() },
        ],
    };
    settings::CHANNELS_AKS.set_company(dir.path(), Some(own), "AKS").unwrap();
    let rule = settings::CHANNELS_AKS.value().rule();
    assert_eq!((rule.sep, rule.codes.len()), ('_', 1), "an empty code and an unknown channel type say nothing");
    let sample = kxtest::Projekt::mehrzweckhalle("registry-aks");
    let texts = |rule_is_own: bool| {
        let mut w = Workspace::open(sample.path());
        assert!(w.doc.kloxy.is_some(), "{:?}", w.doc.error);
        assert_eq!(settings::CHANNELS_AKS.value().rule().sep == '_', rule_is_own);
        w.doc.chan_report().expect("the channel report").devices.len()
    };
    let own_texts = texts(true);
    settings::CHANNELS_AKS.set_company(dir.path(), None, "").unwrap();
    let default_texts = texts(false);
    assert!(default_texts > 0, "the sample has devices with an AKS");
    assert!(own_texts < default_texts, "the project reads channel texts by the rule of the company: {own_texts} against {default_texts}");
    settings::CATALOG_SIGNAL_KINDS.set_company(dir.path(), Some(vec!["Pt100".into()]), "").unwrap();
    assert_eq!(settings::CATALOG_SIGNAL_KINDS.value(), ["Pt100"]);
}

#[test]
fn the_form_and_the_document_class_per_sheet_type_are_two_tables_over_one_list_of_the_profile() {
    let _here = SettingsHere::enter();
    let dir = kxtest::Temp::new("registry-sheet-types");
    std::fs::write(
        dir.path().join(kxsdk::api::files::COMPANY_FILE),
        r#"{"version":1,"sheet_types":[{"sheet":"cover","form":"Formulare/Deckblatt.ewp","dcc":"&BAA"},{"sheet":"circuit","dcc":"&EFX"}]}"#,
    )
    .unwrap();
    let _company = CompanyDirHere::enter(dir.path());
    let forms = settings::SHEETS_TYPE_FORMS.value();
    assert_eq!(forms.len(), 1);
    assert_eq!(forms.get("cover"), Some(&std::path::PathBuf::from("Formulare/Deckblatt.ewp")));
    let dccs = settings::SHEETS_TYPE_DCCS.value();
    assert_eq!((dccs.get("cover").map(String::as_str), dccs.get("circuit").map(String::as_str)), (Some("&BAA"), Some("&EFX")));
    let sample = kxtest::Projekt::mehrzweckhalle("registry-sheet-types");
    let w = Workspace::open(sample.path());
    use kxmodel::form::SheetType;
    assert_eq!(settings::dcc_of(&w.doc, SheetType::Circuit), "&EFX");
    assert_eq!(settings::dcc_of(&w.doc, SheetType::Contents), SheetType::Contents.usual_dcc(), "a type without a code takes the usual one");
    // taking the forms away leaves the codes; setting a form leaves the rest of the profile
    settings::SHEETS_TYPE_FORMS.set_company(dir.path(), None, "").unwrap();
    let profile = settings::company::profile_in(dir.path()).unwrap();
    assert_eq!(profile.sheet_types.len(), 2);
    assert!(profile.sheet_types.iter().all(|r| r.form.is_none()));
    let mut own = std::collections::BTreeMap::new();
    own.insert("circuit".to_string(), std::path::PathBuf::from("Formulare/Strom.ewp"));
    settings::SHEETS_TYPE_FORMS.set_company(dir.path(), Some(own), "").unwrap();
    let profile = settings::company::profile_in(dir.path()).unwrap();
    assert_eq!(profile.form_for(SheetType::Circuit), Some(&std::path::PathBuf::from("Formulare/Strom.ewp")));
    assert_eq!(profile.dcc_for(SheetType::Circuit), "&EFX", "the code of the same rule stays");
    assert_eq!(profile.dcc_for(SheetType::Cover), "&BAA");
}

#[test]
fn a_company_default_decides_the_settings_a_new_revision_management_starts_with() {
    let _here = SettingsHere::enter();
    let dir = kxtest::Temp::new("registry-revisions");
    let _company = CompanyDirHere::enter(dir.path());
    let sample = kxtest::Projekt::mehrzweckhalle("registry-revisions");
    let mut w = Workspace::open(sample.path());
    assert_eq!(w.doc.revisions().settings, kxdocs::revisions::RevSettings::default(), "before it starts: the program's");
    settings::REVISIONS_SCHEME.set_company(dir.path(), Some("numbers".into()), "Index").unwrap();
    settings::REVISIONS_CLOUDS.set_company(dir.path(), Some(true), "Wolken").unwrap();
    assert_eq!(w.doc.revisions().settings.scheme, "numbers", "the dialog shows what it will start with");
    let started = w.rev_start();
    assert!(started.is_ok(), "{started:?}");
    let now = w.doc.revisions().settings;
    assert_eq!((now.scheme.as_str(), now.clouds), ("numbers", true));
    // from then on the project's own value decides
    assert!(w.setting_set("revisions.clouds", Scope::Project, Some(json!(false)), "").ok);
    assert!(!w.doc.revisions().settings.clouds);
}

#[test]
fn a_settings_thread_has_a_company_folder_of_its_own_that_a_user_setting_keeps() {
    let _here = SettingsHere::enter();
    let own = kxcore::projdata::company_dir();
    assert_ne!(own, kxsdk::api::standard::company::default_dir(), "not the folder every thread of the profile shares");
    settings::update(&json!({ "sheet": { "grid": 5.0 } })).unwrap();
    assert_eq!(kxcore::projdata::company_dir(), own, "an update that names no folder leaves it");
    let sample = kxtest::Projekt::mehrzweckhalle("registry-own-folder");
    let mut w = Workspace::open(sample.path());
    assert!(w.setting_set("sheet.grid", Scope::User, Some(json!(12.5)), "").ok);
    assert_eq!(kxcore::projdata::company_dir(), own, "a user setting of the registry leaves it too");
    let seen = std::thread::spawn(kxcore::projdata::company_dir).join().unwrap();
    assert_ne!(seen, own, "another thread does not see it");
}
