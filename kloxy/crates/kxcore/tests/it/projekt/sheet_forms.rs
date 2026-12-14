//! The form and document kind class of each type of sheet, from the company standard: a new terminal plan takes the
//! terminal plan form without asking, its document the class the company gives terminal plans.

use kxcore::Workspace;
use kxmodel::edit::Book;
use kxmodel::form::SheetType;
use kxsdk::standard::company::{CompanyProfile, SheetTypeRule};
use kxsdk::standard::forms::{bytes, Division, FormSpec, TitleStyle};

/// The path grid of the form of sheet `page`: first path and count.
fn grid(w: &mut Workspace, page: i64) -> (i64, i64) {
    let s = w.doc.session.as_mut().expect("an EWF project");
    let id = s.open_sheet(page).expect("the sheet");
    let f = s.form(id).expect("its form");
    (f.zones.first, f.zones.count)
}

#[test]
fn a_new_terminal_plan_takes_the_form_and_class_the_company_gives_terminal_plans() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-sheet-forms");
    let firma = p.firma();
    let _company = kxcore::projdata::CompanyDirHere::enter(&firma);
    let ten = FormSpec { title: TitleStyle::Block, division: Division::Ten };
    let form = firma.join(ten.file_name());
    std::fs::write(&form, bytes(ten)).unwrap();
    let mut profile = CompanyProfile::load(&firma).unwrap_or_default();
    profile.sheet_types = vec![SheetTypeRule { sheet: SheetType::TerminalPlan, form: Some(form.clone()), dcc: "EMA".into() }];
    profile.save(&firma).unwrap();
    assert_eq!(profile.dcc_for(SheetType::Contents), "BAB", "a type without a rule keeps its usual class");

    let mut w = Workspace::open_ewf(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    assert_eq!(w.doc.form_for(SheetType::TerminalPlan), Some(form));
    w.list_add_sheet("klemmen", Some(112), None, None).expect("a terminal plan");
    w.list_add_sheet("inhalt", Some(110), None, None).expect("a table of contents");
    assert_eq!(grid(&mut w, 112), (0, 10), "the terminal plan form");
    assert_eq!(grid(&mut w, 110), (1, 8), "the standard form");

    // the documents of the sheets take the class of their type
    assert!(w.project_create().ok);
    let r = w.documents_sync();
    assert!(r.ok, "{}", r.message);
    let dcc = |n: &str| w.documents().documents.iter().find(|d| d.number == n).map(|d| d.dcc.clone());
    assert_eq!(dcc("112").as_deref(), Some("EMA"));
    assert_eq!(dcc("110").as_deref(), Some("BAB"));
}
