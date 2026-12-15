//! Project data, settings, company profile and translation tables on the session and folders.

use kxdocs::project::{self as pd, RuleSwitch};
use kxewf::draw::{Color, Item, Prim};
use kxewf::session::Session;
use kxsdk::project::sidecar::{Attribute, KProject, Target};

fn open(tag: &str) -> (kxtest::Projekt, Session) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    (p, s)
}

fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[test]
fn project_data_reads_defaults_and_finds_attributes_by_short_name() {
    let (p, s) = open("kxdocs-project-data");
    let d = pd::project_data(Some(&s), None, Some(p.path()), 0);
    assert!(d.is_project);
    let sidecar = d.sidecar.clone().expect("a sidecar path for a project");
    assert!(sidecar.ends_with(".kx.json"));
    assert_eq!(d.saved, std::path::Path::new(&sidecar).is_file());
    assert!(!d.attributes.is_empty());
    assert_eq!(d.target_texts.len(), d.attributes.len());
    assert_eq!(d.header_names.len(), 3);
    assert!(pd::find_attr(&d.attributes, "nummer").is_some(), "{:?}", d.attributes.iter().map(|a| &a.label).collect::<Vec<_>>());
    assert!(pd::find_attr(&d.attributes, "gibtsnicht").is_none());
    assert!(!pd::project_data(None, None, None, 0).is_project);
    // the sidecar wins over the defaults
    let kp = KProject { attributes: vec![Attribute { label: "Kunde".into(), value: "Halle".into(), target: Target::None }], ..Default::default() };
    let d = pd::project_data(Some(&s), Some(&kp), Some(p.path()), 0);
    assert_eq!(pd::attribute_list(&d.attributes), "Kunde = Halle");
}

#[test]
fn targets_in_the_project_header_need_a_project_and_one_of_three_texts() {
    let a = |t: Target| vec![Attribute { label: "X".into(), value: String::new(), target: t }];
    assert!(pd::check_targets(true, &a(Target::Header(2))).is_ok());
    assert!(pd::check_targets(true, &a(Target::Header(3))).unwrap_err().contains("nur drei"));
    assert!(pd::check_targets(false, &a(Target::Header(0))).unwrap_err().contains("nur in einem Schema, nicht im Einzelblatt"));
    assert!(pd::check_targets(false, &a(Target::None)).is_ok());
}

#[test]
fn settings_are_checked_as_a_whole_and_applied_to_header_and_sidecar() {
    let (_p, mut s) = open("kxdocs-project-settings");
    let now = pd::settings(Some(&s), None);
    assert!(now.is_project);
    assert_eq!(now.option_words.len(), pd::OPTION_WORDS.len());
    assert!(pd::settings_summary(&now).starts_with("Einstellungen: Norm"));
    assert!(pd::plan_settings(&pairs(&[("blattzahl", "0")])).is_err());
    assert!(pd::plan_settings(&pairs(&[("kennzeichen", "abc_def")])).is_err());
    assert!(pd::plan_settings(&pairs(&[("optionen", "snap quer")])).is_err());
    assert!(pd::plan_settings(&pairs(&[("index", "vielleicht")])).is_err());
    assert!(pd::plan_settings(&pairs(&[("gibtsnicht", "1")])).is_err());
    let plan = pd::plan_settings(&pairs(&[("optionen", "grid, snap"), ("blattzahl", "77"), ("profil", "81346-2009"), ("leisten", "aufteilen"), ("muster", "")])).unwrap();
    assert_eq!(plan.header, vec![("option", "snap grid".to_string()), ("pages", "77".to_string())], "options in EWF order");
    assert_eq!(plan.switches, vec![(RuleSwitch::SplitStrips, true)]);
    assert!(plan.header_differs(s.project().unwrap()));
    assert!(plan.profile_differs(&s, None));
    assert!(plan.rule_differs(None));
    assert!(!plan.sets_format());
    let mut kp = KProject::default();
    plan.apply_rule(&mut kp);
    assert!(kp.tag_split_strips);
    assert!(!plan.rule_differs(Some(&kp)));
    plan.apply_header(s.project_mut().unwrap());
    assert!(!plan.header_differs(s.project().unwrap()));
    let after = pd::settings(Some(&s), Some(&kp));
    assert_eq!(after.max_pages, 77);
    assert!(after.tag_split_strips);
    assert_eq!(plan.names(), vec!["option = snap grid".to_string(), "pages = 77".to_string()]);
}

#[test]
fn company_profile_and_logo_live_in_the_company_folder() {
    let t = kxtest::Temp::new("kxdocs-project-company");
    let dir = t.join("Firma");
    let (cp, exists) = pd::load_company(&dir);
    assert!(!exists);
    pd::save_company(&cp, &dir).unwrap();
    assert!(pd::load_company(&dir).1);
    assert!(pd::company_summary(&cp, &dir).contains("Logo: das des Schemas"));
    let not_png = t.join("kein.png");
    std::fs::write(&not_png, b"kein Bild").unwrap();
    assert!(pd::set_logo(&not_png, &dir).unwrap_err().starts_with("Bild kann nicht gelesen werden"));
    assert!(pd::load_company(&dir).0.logo_image.is_none());
}

fn text(t: &str) -> Item {
    Item {
        obj: None,
        prim: Prim::Text {
            origin: [0.0, 0.0],
            w: 10.0,
            h: 3.0,
            text: t.into(),
            size: 3.0,
            just: 0,
            bold: false,
            italic: false,
            line: 1.0,
            rotate: 0.0,
            color: Color::BLACK,
            font: "Helvetica".into(),
            kern: 0.0,
        },
    }
}

#[test]
fn translation_tables_are_found_by_short_name_language_or_path() {
    let t = kxtest::Temp::new("kxdocs-project-translate");
    let firm = t.join("Firma");
    std::fs::create_dir_all(&firm).unwrap();
    std::fs::write(firm.join("Texte_en.txt"), "Englisch\n\n*Datum\n>Date\n\n*Blatt\n>Page\n").unwrap();
    std::fs::write(firm.join("Notiz.txt"), "keine Tabelle").unwrap();
    let roots = pd::table_roots(&firm, None);
    assert_eq!(roots, vec![firm.clone()]);
    let tables = pd::tables_in(&roots);
    assert_eq!(tables.len(), 1);
    assert_eq!((tables[0].id.as_str(), tables[0].language.as_str(), tables[0].entries), ("en", "Englisch", 2));
    for q in ["en", "englisch", "Texte_en.txt"] {
        assert_eq!(pd::find_table(q, None, &tables).unwrap().0.id, "en", "{q}");
    }
    assert!(pd::find_table("fr", None, &tables).unwrap_err().contains("Vorhanden: en (Englisch)"));
    let (_, table) = pd::find_table("x", Some(&firm.join("Texte_en.txt")), &[]).unwrap();
    let out = pd::translated_items(&[text("Datum"), text("Anlage")], &table);
    let texts: Vec<&str> = out.iter().filter_map(|i| if let Prim::Text { text, .. } = &i.prim { Some(text.as_str()) } else { None }).collect();
    assert_eq!(texts, ["Date", "Anlage"]);
    let r = pd::TransResult::new(3, (0..8).map(|i| i.to_string()).collect());
    assert_eq!((r.replaced, r.unknown, r.unknown_sample.len()), (3, 8, 5));
}
