//! Group templates and their records.

use super::*;

#[test]
fn templates_are_picked_by_symbol_and_old_records_still_read() {
    let general = starter_template();
    let pumps = PrincipleTemplate { name: "Pumpen".into(), applies: vec!["FHP001".into(), "Pumpe".into()], lines: vec!["{aks}".into()], size: 12.0, side: Side::Below };
    let tpls = vec![pumps.clone(), general.clone()];
    // by id prefix and by a word of the name, case does not matter
    assert_eq!(pick_template(&tpls, "FHP001", "Pumpe").unwrap().name, "Pumpen");
    assert_eq!(pick_template(&tpls, "KTM003", "Doppelpumpe").unwrap().name, "Pumpen", "a word of the name");
    assert_eq!(pick_template(&tpls, "FHP002", "Absperrarmatur").unwrap().name, "Prinzip-Symbol", "the general one");
    // without a general template the first one is the fallback; no templates, no pick
    assert_eq!(pick_template(std::slice::from_ref(&pumps), "FHP002", "Absperrarmatur").unwrap().name, "Pumpen");
    assert!(pick_template(&[], "X", "Y").is_none());
    // a record written before templates had names reads, and a template without applies/side reads
    let old = r#"{"page":50,"sym":3,"aks":"L01.PU01","at":[3000,6000],"lines":[{"text":"L01.PU01","rel":[100,20],"size":100}]}"#;
    let l: PrincipleLabel = serde_json::from_str(old).unwrap();
    assert_eq!((l.template.as_str(), l.lines[0].prev.as_str()), ("", ""));
    let t: PrincipleTemplate = serde_json::from_str(r#"{"name":"X","lines":["{aks}"],"size":10.0}"#).unwrap();
    assert_eq!((t.applies.len(), t.side), (0, Side::Right));
    // the name is stored only when there is one
    assert!(!serde_json::to_string(&l).unwrap().contains("template"));
}

#[test]
fn the_company_profile_keeps_the_group_templates() {
    use crate::standard::company::CompanyProfile;
    let dir = std::env::temp_dir().join(format!("kxsdk-ptpl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // nothing saved: no templates of its own, the starter one applies
    assert!(CompanyProfile::load(&dir).is_none() || CompanyProfile::load(&dir).unwrap().princ_templates.is_none());
    let cp = CompanyProfile {
        princ_templates: Some(vec![PrincipleTemplate { name: "Pumpen".into(), applies: vec!["FHP001".into()], lines: vec!["{aks}".into(), "{aggregat.name}".into()], size: 12.0, side: Side::Below }]),
        ..Default::default()
    };
    cp.save(&dir).unwrap();
    let back = CompanyProfile::load(&dir).unwrap();
    assert_eq!(back.princ_templates, cp.princ_templates);
    // a profile written before the templates existed reads with `None`
    let old = CompanyProfile { princ_templates: None, ..Default::default() };
    old.save(&dir).unwrap();
    let text = std::fs::read_to_string(dir.join(crate::standard::company::FILE)).unwrap();
    assert!(!text.contains("princ_templates"), "not written when there is none");
    assert!(CompanyProfile::load(&dir).unwrap().princ_templates.is_none());
    let _ = std::fs::remove_dir_all(dir);
}
