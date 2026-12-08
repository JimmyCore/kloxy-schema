//! Company branding: logo and macros.

mod common;
use common::*;
use msformat::session::{Session, TextLogo};

#[test]
fn logo_and_macro() {
    let Some((base, dir)) = setup("brand") else { return };
    let mut s = Session::open(&dir).unwrap();
    assert_eq!(s.logo_id().as_deref(), Some("EIA001"));
    assert_eq!(s.text_logo().unwrap().lines, vec!["Firma AG".to_string()]);
    assert!(s.set_text_logo(&TextLogo { lines: vec!["Muster Elektro AG".into(), "Zürich".into()], size: 20.0, bold: true }));
    // macro: the motor group of page 11 + a line
    s.ensure_loaded(11).unwrap();
    let doc = s.doc(11).unwrap();
    let (gs, _) = doc.groups().into_iter().find(|(a, b)| doc.objects[*a..=*b].iter().any(|o| o.text().as_deref() == Some("-M1"))).unwrap();
    let mpath = base.join("Motor.ewd");
    assert!(s.save_macro(11, &[eid(&s, 11, gs)], &mpath).unwrap() > 3);
    let clip = Session::macro_clipboard(&mpath).unwrap();
    let n0 = s.project().unwrap().symbols().count();
    s.paste(12, &clip, 0.0, -200.0).unwrap();
    assert_eq!(s.project().unwrap().symbols().count(), n0 + 1, "macro device registered");
    s.save().unwrap();
    let p = verify(&dir, 0);
    let s2 = Session::open(&dir).unwrap();
    assert_eq!(s2.text_logo().unwrap().lines, vec!["Muster Elektro AG".to_string(), "Zürich".to_string()]);
    // macro file is a valid document that round-trips
    let d = std::fs::read(&mpath).unwrap();
    assert_eq!(msformat::doc::Doc::parse(&d).unwrap().to_bytes(), d);
    let _ = p;
}

#[test]
fn image_logo() {
    let Some((_base, dir)) = setup("brandimg") else { return };
    // 40x20 test image: red left half, blue right half, transparent corner
    let mut rgba = Vec::new();
    for y in 0..20u32 {
        for x in 0..40u32 {
            let a = if x < 3 && y < 3 { 0 } else { 255 };
            rgba.extend_from_slice(&if x < 20 { [200, 0, 0, a] } else { [0, 0, 200, a] });
        }
    }
    let png = msformat::image::encode_png(&msformat::image::Raster { w: 40, h: 20, rgba });
    let mut s = Session::open(&dir).unwrap();
    let n = s.set_image_logo(&png).unwrap();
    assert!(n > 0, "pages with logo");
    assert_eq!(s.set_image_logo(&png).unwrap(), 0, "idempotent");
    s.save().unwrap();
    verify(&dir, 0);
    let mut s2 = Session::open(&dir).unwrap();
    let first = s2.page_list()[0].0;
    s2.ensure_loaded(first).unwrap();
    let doc = s2.doc(first).unwrap();
    let pict = doc.objects.iter().find(|o| o.raw_kind() == "Pict_lck").expect("picture logo");
    let e = pict.raw_int("ext").unwrap();
    let pdf = doc.ext(e).unwrap().get("data").unwrap().payload.clone().unwrap();
    let r = msformat::image::pdf_raster(&pdf).expect("decodable");
    assert!(r.w > 0 && r.h > 0);
    assert!(msformat::image::pdf_subject(&pdf).unwrap().ends_with("EIA001"));
    assert!(!doc.objects.iter().any(|o| o.raw_kind() == "Logo_lck"));
    // back to the text logo
    assert_eq!(s2.remove_image_logo().unwrap(), n);
    s2.save().unwrap();
    verify(&dir, 0);
    let s3 = Session::open(&dir).unwrap();
    assert_eq!(s3.logo_id().as_deref(), Some("EIA001"));
    assert_eq!(s3.text_logo().unwrap().lines, vec!["Firma AG".to_string()]);
}

/// Kennung des Objekts an Platz `i` (die Tests zählen Plätze).
fn eid(s: &msformat::session::Session, page: i64, i: usize) -> kxmodel::ElementId {
    kxmodel::ElementId::from_u32(s.doc(page).unwrap().ids()[i])
}
