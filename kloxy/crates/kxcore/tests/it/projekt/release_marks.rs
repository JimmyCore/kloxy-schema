//! What a release writes into the schematic (index, change sheet, clouds, change rows of the title block), on a kloxy
//! project and on its EWF original.

use kxcore::{exec, Workspace};
use kxdocs::revisions::RevSettings;
use kxmodel::edit::Edit;

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    (super::kxs_of(p.path()), p)
}

/// A new text on sheet 102.
fn change(w: &mut Workspace) {
    w.doc
        .edit(102, |s| {
            let sheet = s.open_sheet(102).expect("sheet 102");
            s.apply(&Edit::AddText { sheet, at: [120.0, 60.0], text: "Änderung".into(), size: 9.0 }).map(|_| ())
        })
        .expect("a new text");
}

/// What a sheet shows of a release: title, texts, kind of the drawn shapes and free fields of the form, all rounded.
type Marks = (String, Vec<(String, [i64; 2], i64, bool)>, Vec<String>, Vec<([i64; 4], String)>);

fn round(p: [f64; 2]) -> [i64; 2] {
    [p[0].round() as i64, p[1].round() as i64]
}

fn marks(w: &Workspace, num: i64) -> Marks {
    let m = w.doc.model(num).expect("sheet");
    let title = w.info().pages.into_iter().find(|p| p.num == num).map(|p| p.title).unwrap_or_default();
    let mut texts: Vec<_> = m.texts.iter().map(|t| (t.text.clone(), round(t.at), t.size.round() as i64, t.bold)).collect();
    texts.sort();
    let mut shapes: Vec<_> = m.shapes.iter().map(|s| format!("{:?}", s.kind)).collect();
    shapes.sort();
    let fields = kxmodel::form::free_fields(&m).into_iter().map(|f| (f.rect.map(|x| x.round() as i64), f.text)).collect();
    (title, texts, shapes, fields)
}

fn released(tag: &str) -> (Workspace, kxtest::Projekt) {
    let (mut k, p) = open(tag);
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let w = &mut k;
    w.rev_start().expect("started");
    w.doc.rev_settings_set(RevSettings { clouds: true, author: "AW".into(), ..RevSettings::default() }).expect("settings");
    w.doc.rev_new("Test", Some("2026-01-05"), Some("AW")).expect("a new revision");
    change(w);
    w.doc.rev_refresh().expect("changes recorded");
    let o = w.rev_release().expect("released");
    assert!(o.message.contains("freigegeben"), "{}", o.message);
    (k, p)
}

#[test]
fn a_release_writes_index_change_sheet_clouds_and_title_rows() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (k, _p) = released("kxs-release");
    let pages = k.doc.page_nums();
    let sheet = k.doc.revisions().settings.sheet_page.expect("a change sheet");
    assert!(pages.contains(&sheet));
    // the change sheet lists the revision, the changed sheet carries its index, a cloud and a row in the title block
    let on_sheet = marks(&k, sheet);
    assert!(on_sheet.1.iter().any(|t| t.0 == "Test"), "{:?}", on_sheet.1);
    let (_, texts, shapes, fields) = marks(&k, 102);
    assert!(shapes.iter().any(|s| s == "Poly"), "a cloud: {shapes:?}");
    assert!(fields.iter().any(|f| f.1.starts_with("A – ")), "a title block row: {fields:?}");
    assert!(texts.iter().any(|t| t.0 == "Änderung"));
}

#[test]
fn the_rows_of_the_title_block_are_written_again_on_a_kloxy_schematic() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = released("kxs-release-rows");
    // a reworded revision gives other rows and a new change sheet, in one undo step
    let w = &mut k;
    let id = w.doc.revisions().revisions.last().map(|r| r.id.clone()).expect("a revision");
    w.doc.rev_edit(&id, kxdocs::revisions::RevEdit { title: Some("Neu gefasst".into()), ..Default::default() }).expect("edited");
    assert!(marks(&k, 102).3.iter().any(|f| f.1.contains("Neu gefasst")));
    let before = marks(&k, 102);
    let r = k.doc.rev_write_fields(false).expect("rows written");
    assert!(r.message.contains("Schriftfeld"), "{}", r.message);
    assert_eq!(marks(&k, 102), before, "the same rows again");
    assert!(exec(&mut k, "edit.undo").ok);
}
