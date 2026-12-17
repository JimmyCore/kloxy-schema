//! Checks before a structure change and what the dialogs show.

use kxkxp::store::Project;
use kxmodel::edit::{Book, HeadData, Store};
use kxplant::structure::{self as st, PagePatch, PageProps, PageRow, PageSource, PlaceLevel, PlantLevel, PlantNew};
use kxsdk::api::project::sheetkind::SheetKind;
use kxsdk::api::project::sidecar::KProject;

/// The sample project opened on its twin: its kloxy store.
fn open(tag: &str) -> (kxtest::Projekt, Project) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let w = kxcore::Workspace::open(p.path());
    let s = w.doc.kloxy.unwrap_or_else(|| panic!("the sample opens: {:?}", w.doc.error));
    (p, s)
}

/// The sheets of the book with their heads.
fn rows(s: &Project) -> Vec<PageRow> {
    Book::sheets(s)
        .into_iter()
        .map(|info| {
            let head = s.sheet_of(info.number).and_then(|id| s.head(id)).unwrap_or_default();
            PageRow { head: HeadData { created: String::new(), ..head }, info }
        })
        .collect()
}

/// The properties of page `num` as the dialog shows them.
fn props(s: &Project, num: i64) -> PageProps {
    let row = rows(s).into_iter().find(|r| r.num() == num).unwrap();
    let header = s.sheet_of(num).and_then(|id| Store::sheet(s, id)).unwrap().header.clone();
    st::page_props(&PageSource { row: &row, header: &header, shown: "elektro", choice: SheetKind::Auto, plant_names: &Default::default(), is_project: true })
}

#[test]
fn codes_lose_their_lead_and_reject_separators() {
    assert_eq!(st::code(" =H12 ", '='), "H12");
    assert_eq!(st::code("+SGK01", '+'), "SGK01");
    assert!(st::code_ok("LC31.D2"));
    assert!(!st::code_ok("H 12"));
    assert!(!st::code_ok("H|1"));
    assert!(!st::code_ok(""));
    assert_eq!(st::one_line(" a\nb\tc "), "a b c");
}

#[test]
fn a_new_plant_needs_codes_titles_a_number_and_a_form() {
    let t = kxtest::Temp::new("plant-structure-new");
    let form = t.path().join("Formular.ewp");
    std::fs::write(&form, b"x").unwrap();
    let ok = PlantNew { anl: "=H12".into(), ort: "+SGK01".into(), name: " Heizgruppe\nNord ".into(), first: 100, titles: vec!["Prinzip".into(), " ".into()], form: form.display().to_string() };
    let p = st::check_plant_new(&ok).unwrap();
    assert_eq!((p.anl.as_str(), p.ort.as_str(), p.name.as_str()), ("H12", "SGK01", "Heizgruppe Nord"));
    assert_eq!(p.titles, ["Prinzip"]);
    assert!(st::check_plant_new(&PlantNew { anl: "H 12".into(), ..ok.clone() }).unwrap_err().contains("Anlage"));
    assert!(st::check_plant_new(&PlantNew { ort: "S G".into(), ..ok.clone() }).unwrap_err().contains("Ort"));
    assert!(st::check_plant_new(&PlantNew { titles: vec![], ..ok.clone() }).is_err());
    assert!(st::check_plant_new(&PlantNew { first: 0, ..ok.clone() }).is_err());
    assert!(st::check_plant_new(&PlantNew { form: t.path().join("fehlt.ewp").display().to_string(), ..ok }).unwrap_err().contains("Formular"));
}

#[test]
fn levels_are_checked_and_empty_values_remove_the_entry() {
    let plant = PlantLevel { anl: "H12".into(), name: "Heizgruppe".into(), function: "0100".into() };
    let place = PlaceLevel { ort: "SGK01".into(), parent: "B1".into() };
    assert!(st::check_levels(std::slice::from_ref(&plant), std::slice::from_ref(&place)).is_ok());
    assert!(st::check_levels(&[PlantLevel { name: "a;b".into(), ..plant.clone() }], &[]).is_err());
    assert!(st::check_levels(&[], &[PlaceLevel { ort: "S G".into(), parent: String::new() }]).is_err());
    let mut kp = KProject::default();
    assert!(st::set_levels(&mut kp, std::slice::from_ref(&plant), std::slice::from_ref(&place)));
    assert!(!st::set_levels(&mut kp, std::slice::from_ref(&plant), std::slice::from_ref(&place)), "the same again changes nothing");
    assert_eq!(kp.anlagen["H12"], "Heizgruppe");
    assert!(st::set_levels(&mut kp, &[PlantLevel { name: " ".into(), ..plant }], &[]));
    assert!(!kp.anlagen.contains_key("H12"));
}

#[test]
fn page_props_and_a_patch_list_only_real_changes() {
    let (_p, mut s) = open("plant-structure-props");
    let num = Book::sheets(&s)[0].number;
    let cur = props(&s, num);
    assert_eq!(cur.num, num);
    let same = st::plan_props(&cur, &PagePatch { title: Some(cur.title.clone()), ..Default::default() }).unwrap();
    assert!(same.is_empty());
    assert!(st::plan_props(&cur, &PagePatch { title: Some("  ".into()), ..Default::default() }).is_err());
    assert!(st::plan_props(&cur, &PagePatch { idx: Some("x".repeat(13)), ..Default::default() }).is_err());
    let c = st::plan_props(&cur, &PagePatch { title: Some("Neuer Titel".into()), idx: Some("b".into()), ..Default::default() }).unwrap();
    st::apply_props(&mut s, num, &c).unwrap();
    let after = props(&s, num);
    assert_eq!((after.title.as_str(), after.idx.as_str()), ("Neuer Titel", "b"));
}

#[test]
fn structure_info_suggests_a_free_plant_and_block() {
    let (_p, s) = open("plant-structure-info");
    let rows = rows(&s);
    let info = st::structure_info(Some(&rows), true, &Default::default(), vec![], String::new());
    assert!(!info.groups.iter().any(|g| g.anl == info.suggest_anl));
    assert!(info.suggest_first > info.last_page);
    assert_eq!(info.suggest_first % 100, 0);
    let none = st::structure_info(None, false, &Default::default(), vec![], String::new());
    assert_eq!(none.suggest_anl, "H01");
    let change = st::check_plant_change(&rows, info.first_page, info.last_page, Some("H77"), None).unwrap();
    assert_eq!(change.anl.as_deref(), Some("H77"));
    assert!(!change.targets.is_empty());
    assert!(st::check_plant_change(&rows, 5, 1, Some("H1"), None).is_err());
    assert!(st::check_plant_change(&rows, 1, 5, None, None).is_err());
}

#[test]
fn page_kind_page_numbers_and_template_paths() {
    assert_eq!(st::parse_kind("Prinzipschema").unwrap(), SheetKind::Principle);
    assert_eq!(st::parse_kind("stromlauf").unwrap(), SheetKind::Electrical);
    assert!(st::parse_kind("bunt").is_err());
    let mut kp = KProject::default();
    kp.table_pages.insert("geraete".into(), vec![3, 4]);
    assert!(st::pages_follow(&mut kp, 3, Some(9)));
    assert_eq!(kp.table_pages["geraete"], [9, 4]);
    assert!(st::pages_follow(&mut kp, 4, None));
    assert!(!st::pages_follow(&mut kp, 4, None));
    let mark = |page| kxmodel::DpMarks { page, sym: kxmodel::PlacementId::default(), aks: "X".into(), at: [0, 0], codes: vec![], frame: [0; 4] };
    let mut plant = kxmodel::PlantModel { dp_marks: vec![mark(3), mark(4)], ..Default::default() };
    assert!(st::plant_pages_follow(&mut plant, 3, Some(9)));
    assert_eq!(plant.dp_marks.iter().map(|m| m.page).collect::<Vec<_>>(), [9, 4]);
    assert!(st::plant_pages_follow(&mut plant, 4, None));
    assert!(!st::plant_pages_follow(&mut plant, 4, None));
    assert_eq!(plant.dp_marks.len(), 1);
    assert_eq!(st::template_target(std::path::Path::new("a/blatt")), std::path::PathBuf::from("a/blatt.ewd"));
    assert_eq!(st::template_target(std::path::Path::new("a/b.EWD")), std::path::PathBuf::from("a/b.EWD"));
    let t = kxtest::Temp::new("plant-structure-forms");
    std::fs::write(t.path().join("b.ewp"), b"").unwrap();
    std::fs::write(t.path().join("a.ewd"), b"").unwrap();
    std::fs::write(t.path().join("c.txt"), b"").unwrap();
    let names: Vec<String> = st::forms_in(Some(t.path())).into_iter().map(|f| f.name).collect();
    assert_eq!(names, ["a.ewd", "b.ewp"]);
}
