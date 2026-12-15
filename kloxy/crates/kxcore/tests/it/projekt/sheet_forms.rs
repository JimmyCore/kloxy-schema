//! The form and document kind class of each type of sheet, from the company standard: a new terminal plan takes the
//! terminal plan form without asking, its document the class the company gives terminal plans.

use kxcore::Workspace;
use kxmodel::form::SheetType;
use kxsdk::standard::company::{CompanyProfile, SheetTypeRule};
use kxsdk::standard::forms::{bytes, Division, FormSpec, TitleStyle};

/// The path grid of the form of sheet `page`: first path and count, on either store.
fn grid(w: &mut Workspace, page: i64) -> (i64, i64) {
    let id = w.doc.sheet_id(page).expect("the sheet");
    let f = w.doc.book().expect("a book").form(id).expect("its form");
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

    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    assert_eq!(w.doc.form_for(SheetType::TerminalPlan), Some(form));
    // a kloxy schematic numbers its table sheets itself
    let terminals = w.list_add_sheet("klemmen", Some(112), None, None).expect("a terminal plan").page;
    let contents = w.list_add_sheet("inhalt", Some(110), None, None).expect("a table of contents").page;
    assert_eq!(grid(&mut w, terminals), (0, 10), "the terminal plan form");
    assert_eq!(grid(&mut w, contents), (1, 8), "the standard form");

    // the documents of the sheets take the class of their type
    assert!(w.project_create().ok);
    let r = w.documents_sync();
    assert!(r.ok, "{}", r.message);
    let dcc = |n: &str| w.documents().documents.iter().find(|d| d.number == n).map(|d| d.dcc.clone());
    assert_eq!(dcc(&terminals.to_string()).as_deref(), Some("EMA"));
    assert_eq!(dcc(&contents.to_string()).as_deref(), Some("BAB"));
}

/// Three sheets drawn on a form with ten paths: the preview says which devices change their path before, the change
/// does it on either store, and one undo takes all three back.
#[test]
fn sheets_drawn_on_another_form_change_their_paths_as_one_undo_step_on_both_stores() {
    let ten = FormSpec { title: TitleStyle::Block, division: Division::Ten };
    let ((ewf_preview, ewf_places), (k_preview, k_places)) = crate::ki::both::on_both("set-form", |mut w| {
        let dir = kxtest::Temp::new("set-form");
        let form = dir.path().join(ten.file_name());
        std::fs::write(&form, bytes(ten)).unwrap();
        let form = form.to_string_lossy().to_string();
        let places = |w: &Workspace| w.doc.devices().placements().iter().filter(|p| (101..=103).contains(&p.page)).map(|p| p.location.clone()).collect::<Vec<_>>();
        let before = places(&w);
        let preview = w.page_form_preview(&[101, 102, 103], &form).expect("a preview");
        let moved: usize = preview.sheets.iter().map(|s| s.moved.len()).sum();
        assert!(moved > 0, "devices change their path: {:?}", preview.sheets);
        assert_eq!(places(&w), before, "the preview changes nothing");
        let r = w.page_set_form(&[101, 102, 103], &form).expect("set");
        assert_eq!(r.message, "3 Blätter auf Formular «kloxy.ai A3 Block 0-9.ewp».");
        assert_eq!([grid(&mut w, 101), grid(&mut w, 102), grid(&mut w, 103)], [(0, 10); 3]);
        let after = places(&w);
        let changed = before.iter().zip(&after).filter(|(a, b)| a != b).count();
        assert_eq!(changed, moved, "the devices the preview named moved, no others");
        assert!(w.undo());
        assert_eq!(places(&w), before, "one undo takes all three sheets back");
        assert_ne!(grid(&mut w, 101), (0, 10));
        (preview.sheets, after)
    });
    assert_eq!(ewf_preview, k_preview, "the same preview on both stores");
    assert_eq!(ewf_places, k_places, "the same places on both stores");
}
