//! The company logo on a kloxy project and on its EWF original: applied, drawn, undone and saved.

use kxcore::{exec, Workspace};
use kxsdk::standard::company::CompanyProfile;

fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    (ewf, k, p)
}

/// What the logo of the first sheet draws: its texts and pictures (place rounded), sorted.
fn drawn(w: &mut Workspace) -> Vec<String> {
    let num = w.doc.page_nums()[0];
    let mut v: Vec<String> = w
        .doc
        .page_items(num)
        .iter()
        .filter_map(|i| match &i.prim {
            kxmodel::draw::Prim::Text { text, size, bold, origin, .. } => Some(format!("text {text} {size:.1} {bold} {:.0} {:.0}", origin[0], origin[1])),
            kxmodel::draw::Prim::Image { rect, raster } => Some(format!("image {:?} {}x{}", rect.map(|x| x.round() as i64), raster.w, raster.h)),
            _ => None,
        })
        .collect();
    v.sort();
    v
}

/// A profile with the logo, saved in a company folder the test enters.
fn profile(firm: &kxtest::Temp, edit: impl FnOnce(&mut CompanyProfile)) {
    let mut p = CompanyProfile::default();
    edit(&mut p);
    p.save(firm.path()).expect("profile saved");
}

fn apply(w: &mut Workspace) {
    let r = kxcore::exec_arg(w, "proj.company", Some("anwenden"));
    assert!(r.ok, "{}", r.message);
}

#[test]
fn a_text_logo_is_applied_drawn_undone_and_saved_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-logo-text");
    let firm = kxtest::Temp::new("kxs-logo-text-dir");
    let _firm = kxcore::projdata::CompanyDirHere::enter(firm.path());
    profile(&firm, |c| {
        c.logo_lines = vec!["Muster AG".into(), "Haustechnik".into()];
        c.logo_size = 20.0;
    });
    let before = drawn(&mut k);
    for w in [&mut ewf, &mut k] {
        apply(w);
    }
    let after = drawn(&mut k);
    assert_ne!(after, before, "the logo is drawn");
    assert!(after.iter().any(|t| t.starts_with("text Muster AG")), "{after:?}");
    assert_eq!(after, drawn(&mut ewf), "the same logo on both");
    // applied again: nothing to do
    let r = kxcore::exec_arg(&mut k, "proj.company", Some("anwenden"));
    assert!(r.message.contains("schon alles so"), "{}", r.message);
    // one undo step
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(drawn(&mut k), before);
    assert!(exec(&mut k, "edit.redo").ok);
    assert_eq!(drawn(&mut k), after);
    // saved with the schematic
    assert!(exec(&mut k, "file.save").ok);
    let mut again = Workspace::open_ewf(&p.path().with_extension("kxs"));
    assert_eq!(drawn(&mut again), after);
}

#[test]
fn a_picture_logo_is_applied_drawn_and_replaced_by_a_text_logo_as_on_the_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-logo-picture");
    let firm = kxtest::Temp::new("kxs-logo-picture-dir");
    let _firm = kxcore::projdata::CompanyDirHere::enter(firm.path());
    let raster = kxewf::image::Raster { w: 4, h: 2, rgba: (0..8).flat_map(|i| [i * 30, 120, 200, 255]).collect() };
    std::fs::write(firm.path().join("Logo.png"), kxewf::image::encode_png(&raster)).unwrap();
    profile(&firm, |c| c.logo_image = Some("Logo.png".into()));
    let before = drawn(&mut k);
    for w in [&mut ewf, &mut k] {
        apply(w);
    }
    let after = drawn(&mut k);
    assert!(after.iter().any(|t| t.starts_with("image ") && t.ends_with("4x2")), "{after:?}");
    assert_eq!(after, drawn(&mut ewf), "the same picture on both");
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(drawn(&mut k), before);
    assert!(exec(&mut k, "edit.redo").ok);
    assert!(exec(&mut k, "file.save").ok);
    assert_eq!(drawn(&mut Workspace::open_ewf(&p.path().with_extension("kxs"))), after, "saved with the schematic");
    // a text logo takes the place of the picture
    profile(&firm, |c| c.logo_lines = vec!["Muster AG".into()]);
    for w in [&mut ewf, &mut k] {
        apply(w);
    }
    let text = drawn(&mut k);
    assert!(text.iter().any(|t| t.starts_with("text Muster AG")) && !text.iter().any(|t| t.starts_with("image ")), "{text:?}");
    assert_eq!(text, drawn(&mut ewf));
}

#[test]
fn a_picture_logo_replaced_by_no_logo_leaves_no_logo_on_a_kloxy_schematic_as_on_the_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-logo-none");
    let firm = kxtest::Temp::new("kxs-logo-none-dir");
    let _firm = kxcore::projdata::CompanyDirHere::enter(firm.path());
    let raster = kxewf::image::Raster { w: 4, h: 2, rgba: (0..8).flat_map(|i| [i * 30, 120, 200, 255]).collect() };
    std::fs::write(firm.path().join("Logo.png"), kxewf::image::encode_png(&raster)).unwrap();
    profile(&firm, |c| c.logo_image = Some("Logo.png".into()));
    for w in [&mut ewf, &mut k] {
        apply(w);
    }
    let with_picture = drawn(&mut k);
    assert!(with_picture.iter().any(|t| t.starts_with("image ")));
    // a profile without a logo takes the picture away, and the logo with it
    profile(&firm, |_| {});
    for w in [&mut ewf, &mut k] {
        apply(w);
    }
    let none = drawn(&mut k);
    assert!(!none.iter().any(|t| t.starts_with("image ") || t.contains("Firma AG")), "{none:?}");
    assert_eq!(none, drawn(&mut ewf), "the same on both");
    assert!(exec(&mut k, "file.save").ok && exec(&mut ewf, "file.save").ok);
    assert_eq!(drawn(&mut Workspace::open_ewf(&p.path().with_extension("kxs"))), none, "saved with the schematic");
    // one undo step brings the picture back on both
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    assert_eq!(drawn(&mut k), with_picture);
    assert_eq!(drawn(&mut ewf), with_picture);
}
