//! What a release writes into the schematic (index, change sheet, clouds, change rows of the title block), on a kloxy
//! project and on its EWF original.

use kxcore::{exec, Workspace};
use kxdocs::revisions::RevSettings;
use kxmodel::edit::Edit;

fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    (ewf, k, p)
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

/// What a sheet shows of a release: title, texts, kind of the drawn shapes (EWF keeps the points of a cloud on a coarser grid, see
/// `boxes`) and free fields of the form, all rounded.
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

/// The boxes around the shapes of a sheet.
fn boxes(w: &Workspace, num: i64) -> Vec<[f64; 4]> {
    let m = w.doc.model(num).expect("sheet");
    m.shapes
        .iter()
        .map(|s| {
            let xs = s.points.iter().map(|p| p[0]);
            let ys = s.points.iter().map(|p| p[1]);
            [xs.clone().fold(f64::MAX, f64::min), ys.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max), ys.fold(f64::MIN, f64::max)]
        })
        .collect()
}

/// The clouds of a sheet are the same on both stores, down to the grid EWF keeps points on.
fn same_clouds(a: &Workspace, b: &Workspace, num: i64) {
    let (x, y) = (boxes(a, num), boxes(b, num));
    assert_eq!(x.len(), y.len(), "sheet {num}");
    for (p, q) in x.iter().zip(&y) {
        assert!(p.iter().zip(q).all(|(u, v)| (u - v).abs() < 4.0), "sheet {num}: {p:?} / {q:?}");
    }
}

fn released(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let (mut ewf, mut k, p) = pair(tag);
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    for w in [&mut ewf, &mut k] {
        w.rev_start().expect("started");
        w.doc.rev_settings_set(RevSettings { clouds: true, author: "AW".into(), ..RevSettings::default() }).expect("settings");
        w.doc.rev_new("Test", Some("2026-01-05"), Some("AW")).expect("a new revision");
        change(w);
        w.doc.rev_refresh().expect("changes recorded");
        let o = w.rev_release().expect("released");
        assert!(o.message.contains("freigegeben"), "{}", o.message);
    }
    (ewf, k, p)
}

#[test]
fn a_release_writes_index_change_sheet_clouds_and_title_rows_as_on_the_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (ewf, k, _p) = released("kxs-release");
    let pages = ewf.doc.page_nums();
    assert_eq!(k.doc.page_nums(), pages);
    let sheet = k.doc.revisions().settings.sheet_page.expect("a change sheet");
    assert!(pages.contains(&sheet));
    for n in pages {
        assert_eq!(marks(&k, n), marks(&ewf, n), "sheet {n}");
        same_clouds(&k, &ewf, n);
    }
    // the change sheet lists the revision, the changed sheet carries its index, a cloud and a row in the title block
    let on_sheet = marks(&k, sheet);
    assert!(on_sheet.1.iter().any(|t| t.0 == "Test"), "{:?}", on_sheet.1);
    let (_, texts, shapes, fields) = marks(&k, 102);
    assert!(shapes.iter().any(|s| s == "Poly"), "a cloud: {shapes:?}");
    assert!(fields.iter().any(|f| f.1.starts_with("A – ")), "a title block row: {fields:?}");
    assert!(texts.iter().any(|t| t.0 == "Änderung"));
    assert_eq!(k.doc.model(102).map(|m| m.header.number.clone()), ewf.doc.model(102).map(|m| m.header.number.clone()));
}

#[test]
fn the_rows_of_the_title_block_are_written_again_on_a_kloxy_schematic_as_on_the_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = released("kxs-release-rows");
    // a reworded revision gives other rows and a new change sheet, in one undo step
    for w in [&mut ewf, &mut k] {
        let id = w.doc.revisions().revisions.last().map(|r| r.id.clone()).expect("a revision");
        w.doc.rev_edit(&id, kxdocs::revisions::RevEdit { title: Some("Neu gefasst".into()), ..Default::default() }).expect("edited");
    }
    let sheet = k.doc.revisions().settings.sheet_page.unwrap();
    for n in [sheet, 102] {
        assert_eq!(marks(&k, n), marks(&ewf, n), "sheet {n}");
        same_clouds(&k, &ewf, n);
    }
    assert!(marks(&k, 102).3.iter().any(|f| f.1.contains("Neu gefasst")));
    let before = marks(&k, 102);
    let r = k.doc.rev_write_fields(false).expect("rows written");
    assert!(r.message.contains("Schriftfeld"), "{}", r.message);
    assert_eq!(marks(&k, 102), before, "the same rows again");
    assert!(exec(&mut k, "edit.undo").ok);
}
