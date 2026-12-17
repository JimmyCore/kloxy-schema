//! Company branding: logo and macros.

use crate::common::*;
use kxewf::session::{canonical_png, Logo, Session, TextLogo};

#[test]
fn logo_and_macro() {
    let (base, dir) = setup("brand").expect("Testprojekt oder Bibliothek fehlt");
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
    assert_eq!(kxewf::doc::Doc::parse(&d).unwrap().to_bytes(), d);
    let _ = p;
}

#[test]
fn image_logo() {
    let (_base, dir) = setup("brandimg").expect("Testprojekt oder Bibliothek fehlt");
    // 40x20 test image: red left half, blue right half, transparent corner
    let mut rgba = Vec::new();
    for y in 0..20u32 {
        for x in 0..40u32 {
            let a = if x < 3 && y < 3 { 0 } else { 255 };
            rgba.extend_from_slice(&if x < 20 { [200, 0, 0, a] } else { [0, 0, 200, a] });
        }
    }
    let png = kxewf::image::encode_png(&kxewf::image::Raster { w: 40, h: 20, rgba });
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
    let r = kxewf::image::pdf_raster(&pdf).expect("decodable");
    assert!(r.w > 0 && r.h > 0);
    assert!(kxewf::image::pdf_subject(&pdf).unwrap().ends_with("EIA001"));
    assert!(!doc.objects.iter().any(|o| o.raw_kind() == "Logo_lck"));
    // back to the text logo
    let exts_with_picture = s2.doc(first).unwrap().exts.len();
    assert_eq!(s2.remove_image_logo().unwrap(), n);
    // the picture is gone with its stream, and the logo object names no logo of its own, as a form has it
    let back = s2.doc(first).unwrap();
    assert_eq!(back.exts.len(), exts_with_picture - 1);
    assert!(back.objects.iter().filter(|o| o.raw_kind() == "Logo_lck").all(|o| o.raw_get("sign").is_some_and(|g| g.trim() == "0")));
    s2.save().unwrap();
    verify(&dir, 0);
    let s3 = Session::open(&dir).unwrap();
    assert_eq!(s3.logo_id().as_deref(), Some("EIA001"));
    assert_eq!(s3.text_logo().unwrap().lines, vec!["Firma AG".to_string()]);
}

/// Kennung des Objekts an Platz `i` (die Tests zählen Plätze).
fn eid(s: &kxewf::session::Session, page: i64, i: usize) -> kxmodel::ElementId {
    kxmodel::ElementId::from_u32(s.doc(page).unwrap().ids()[i])
}

/// A 40 x 20 picture, red left and blue right.
fn picture() -> Vec<u8> {
    let rgba = (0..20u32).flat_map(|_| (0..40u32).flat_map(|x| if x < 20 { [200, 0, 0, 255] } else { [0, 0, 200, 255] })).collect();
    kxewf::image::encode_png(&kxewf::image::Raster { w: 40, h: 20, rgba })
}

#[test]
fn the_logo_of_a_project_is_read_set_and_read_again_as_a_text_a_picture_or_a_drawing() {
    let p = kxtest::Projekt::mehrzweckhalle("logo-kinds");
    let mut s = Session::open(p.path()).unwrap();
    // the sample draws its own stream: it is not what a text logo makes
    let Some(Logo::Drawing(own)) = s.logo() else { panic!("a drawing stream: {:?}", s.logo()) };
    assert_eq!(s.text_logo().map(|t| t.lines), Some(vec!["Firma AG".to_string()]));
    assert_eq!(Logo::Drawing(own.clone()).as_text().map(|t| t.lines), Some(vec!["Firma AG".to_string()]));
    assert_eq!(s.set_logo(&Logo::Drawing(own.clone())).unwrap(), 0, "it shows it already");
    // a text logo
    let text = Logo::Text(TextLogo { lines: vec!["Muster AG".into(), "Zürich".into()], size: 20.0, bold: false });
    assert_eq!(s.set_logo(&text).unwrap(), 1);
    assert!(s.logo().is_some_and(|l| l.same(&text)));
    assert_eq!(s.set_logo(&text).unwrap(), 0);
    // a picture on every sheet, the text logo comes back when the picture goes
    let pic = Logo::Picture(canonical_png(&picture()).unwrap());
    assert!(s.set_logo(&pic).unwrap() > 0);
    assert!(s.logo().is_some_and(|l| l.same(&pic)));
    assert_eq!(s.set_logo(&pic).unwrap(), 0);
    s.save().unwrap();
    let mut again = Session::open(p.path()).unwrap();
    assert!(again.logo().is_some_and(|l| l.same(&pic)), "kept by saving");
    assert!(again.set_logo(&Logo::Drawing(own.clone())).unwrap() > 0);
    assert!(again.logo().is_some_and(|l| l.same(&Logo::Drawing(own))), "the own drawing is back");
}

#[test]
fn a_form_shows_the_logo_it_is_given_in_the_place_of_its_logo_object() {
    use kxewf::draw::Prim;
    let p = kxtest::Projekt::mehrzweckhalle("logo-form");
    let mut s = Session::open(p.path()).unwrap();
    let first = s.page_list()[0].0;
    s.ensure_loaded(first).unwrap();
    let m = s.model(first).unwrap();
    let parts: Vec<_> = m.form.clone();
    let body = kxewf::formdef::form_definition(s.doc(first).unwrap(), &parts);
    let at = s.doc(first).unwrap().objs(&parts).iter().position(|o| o.raw_kind().starts_with("Logo")).expect("a logo object");
    let plain = kxewf::formdef::form_prims_with_logo(&body, &[], None).unwrap();
    assert!(plain[at].is_empty(), "no logo given, nothing drawn");
    let texts = |prims: &[Prim]| prims.iter().filter_map(|p| if let Prim::Text { text, .. } = p { Some(text.clone()) } else { None }).collect::<Vec<_>>();
    let text = Logo::Text(TextLogo { lines: vec!["Muster AG".into()], size: 20.0, bold: true });
    let with_text = kxewf::formdef::form_prims_with_logo(&body, &[], Some(&text)).unwrap();
    assert!(texts(&with_text[at]).iter().any(|t| t == "Muster AG"), "{:?}", with_text[at]);
    let pic = Logo::Picture(canonical_png(&picture()).unwrap());
    let with_pic = kxewf::formdef::form_prims_with_logo(&body, &[], Some(&pic)).unwrap();
    assert!(with_pic[at].iter().any(|p| matches!(p, Prim::Image { .. })), "{:?}", with_pic[at]);
}

#[test]
fn a_logo_object_without_a_logo_of_its_own_shows_the_logo_of_the_project() {
    let p = kxtest::Projekt::mehrzweckhalle("brand-sign");
    let mut s = Session::open(p.path()).unwrap();
    s.ensure_loaded(1).unwrap();
    let doc = s.doc(1).unwrap();
    let logo = doc.objects.iter().find(|o| o.raw_kind() == "Logo_lck").expect("a logo object");
    assert_eq!(logo.raw_get("sign").unwrap_or_default().trim(), "0", "the form names no logo");
    let shown: Vec<String> = kxewf::draw::doc_items(doc, &s.logos())
        .iter()
        .filter_map(|i| match &i.prim {
            kxewf::draw::Prim::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(shown.iter().any(|t| t == "Firma AG"), "the logo of the project is drawn: {shown:?}");
}

#[test]
fn clearing_the_logo_takes_the_picture_and_the_drawing_stream_away() {
    let p = kxtest::Projekt::mehrzweckhalle("brand-clear");
    let mut s = Session::open(p.path()).unwrap();
    let png = canonical_png(&kxewf::image::encode_png(&kxewf::image::Raster { w: 2, h: 2, rgba: vec![0, 120, 200, 255, 255, 255, 255, 255, 40, 40, 40, 255, 90, 90, 90, 255] })).unwrap();
    assert!(s.set_logo(&Logo::Picture(png)).unwrap() > 0);
    assert!(s.clear_logo().unwrap() > 0);
    assert!(s.logo().is_none());
    assert_eq!(s.clear_logo().unwrap(), 0, "nothing left to take away");
    s.save().unwrap();
    assert!(Session::open(p.path()).unwrap().logo().is_none(), "saved");
}
