//! A page of an EWF project, and a template page file, read as a sheet template.

use super::open;
use super::parity::{both, compare};
use kxadapter::ewf::{template_from_ewd, template_of, template_to_ewd};
use kxewf::session::Session;
use kxkxp::file::{Item, SheetKind};
use kxkxp::template::SheetTemplate;
use kxmodel::edit::Book;
use kxsdk::api::wiring::template::add_from_template;

use super::parity::PAGE;

#[test]
fn a_page_is_a_template_with_its_form_title_and_everything_but_the_form() {
    let (mut s, _p) = open("template-of");
    let t = template_of(&mut s, PAGE).expect("the page");
    let title = Book::sheets(&s).into_iter().find(|i| i.number == PAGE).map(|i| i.title).unwrap();
    assert_eq!(t.title, title.trim());
    let form = t.form.as_ref().expect("the form of the page");
    assert_eq!(form.format, "ewf");
    assert!(t.drawing.items.iter().all(|i| !matches!(i, Item::Form { .. })), "the form is kept apart");
    assert!(t.drawing.items.iter().any(|i| matches!(i, Item::Device(_))) && t.drawing.items.iter().any(|i| matches!(i, Item::Wire { .. })));
    assert!(!t.drawing.symbols.is_empty() && !t.drawing.devices.is_empty());
    assert_eq!(t.kind, None, "the kind is estimated, nobody chose it");
    assert!(template_of(&mut s, 999).is_err());
}

#[test]
fn a_chosen_kind_goes_into_the_template() {
    let (mut s, _p) = open("template-kind");
    s.sheet_kind_override.insert(PAGE, kxmodel::SheetKind::Principle);
    assert_eq!(template_of(&mut s, PAGE).unwrap().kind, Some(SheetKind::Principle));
}

#[test]
fn a_template_page_file_reads_like_the_page_it_was_saved_from_with_register_tags_without_prefix() {
    let (mut s, p) = open("template-ewd");
    s.ensure_loaded(PAGE).unwrap();
    let file = p.dir().join("Vorlage.ewd");
    s.save_page_as_template(PAGE, &file).unwrap();
    let from_page = template_of(&mut s, PAGE).unwrap();
    let from_file = template_from_ewd(&file).expect("the template page");
    assert_eq!(from_file.title, from_page.title);
    assert_eq!(from_file.form.as_ref().map(|f| &f.body), from_page.form.as_ref().map(|f| &f.body));
    assert_eq!(from_file.drawing.items.len(), from_page.drawing.items.len());
    assert_eq!(from_file.drawing.symbols.len(), from_page.drawing.symbols.len());
    let tags = |t: &kxkxp::template::SheetTemplate| {
        let mut v: Vec<String> = t.drawing.devices.iter().map(|d| d.tag.clone()).collect();
        v.sort();
        v
    };
    assert_eq!(tags(&from_file), tags(&from_page), "a device of a page file is named as the register names it");
    assert!(template_from_ewd(&p.dir().join("gibt-es-nicht.ewd")).is_err());
    std::fs::write(p.dir().join("kaputt.ewd"), "keine Seite").unwrap();
    assert!(template_from_ewd(&p.dir().join("kaputt.ewd")).is_err());
}

#[test]
fn a_new_sheet_from_a_template_lands_the_same_on_both_stores_and_needs_a_form() {
    let (mut s, mut k, _sheet, _p) = both("template-add");
    let t = template_of(&mut s, PAGE).unwrap();
    let a = add_from_template(&mut s, &t, 300, "Neu", None).expect("on EWF");
    let b = add_from_template(&mut k, &t, 300, "Neu", None).expect("on kloxy");
    assert_eq!(a, b, "the sheet and what was placed");
    assert!(a.1.objects.len() > 20 && a.1.left_out.is_empty(), "{:?}", a.1);
    compare(&s, &k, a.0, "the new sheet");
    assert_eq!(Book::sheets(&s).into_iter().find(|i| i.number == 300).map(|i| i.title), Some("Neu".to_string()));
    // the template's title stands in for an empty one
    let c = add_from_template(&mut k, &t, 301, " ", None).expect("untitled");
    assert_eq!(Book::sheets(&k).into_iter().find(|i| i.number == 301).map(|i| i.title), Some(t.title.clone()));
    assert_ne!(c.0, b.0);
    // a template without a form takes the one it is given, else it is refused
    let form = std::sync::Arc::new(t.form.as_ref().and_then(|f| f.definition()).expect("an EWF form"));
    let bare = SheetTemplate { form: None, ..t };
    let Err(refused) = add_from_template(&mut k, &bare, 302, "", None) else { panic!("no form") };
    assert!(refused.to_string().contains("kein Formular"), "{refused}");
    assert!(add_from_template(&mut k, &bare, 302, "Mit Formular", Some(&form)).is_ok());
}

/// What a sheet is, without the ids and the order: its devices, wires, junctions, texts and shapes.
fn signature(file: &std::path::Path) -> Vec<String> {
    let mut s = Session::open(file).expect("the template page");
    let page = s.page_nums()[0];
    s.ensure_loaded(page).unwrap();
    let m = s.model(page).expect("the sheet");
    let mut v: Vec<String> = Vec::new();
    for d in &m.devices {
        let pins: Vec<String> = d.pins.iter().map(|p| format!("{}@{:?}", p.name, p.at)).collect();
        let texts: Vec<String> = d.texts.iter().map(|t| format!("{:?}={}", t.field, t.text)).collect();
        v.push(format!("device {} {:?} {:?} at {:?} pins {pins:?} texts {texts:?}", d.symbol_name, d.class, d.role, d.at));
    }
    v.extend(m.wires.iter().map(|x| format!("wire {:?} {:?}", x.a, x.b)));
    v.extend(m.junctions.iter().map(|x| format!("junction {:?}", x.at)));
    v.extend(m.texts.iter().map(|x| format!("text {} {:?}", x.text, x.at)));
    v.extend(m.shapes.iter().map(|x| format!("shape {:?} {:?}", x.kind, x.bbox)));
    v.sort();
    v
}

#[test]
fn a_template_is_written_as_a_template_page_that_reads_back_the_same() {
    let (mut s, p) = open("template-export");
    s.ensure_loaded(PAGE).unwrap();
    let old = p.dir().join("Alt.ewd");
    s.save_page_as_template(PAGE, &old).unwrap();
    let t = template_from_ewd(&old).expect("the old template page");
    let new = p.dir().join("Neu.ewd");
    let report = template_to_ewd(&t, None, &new).expect("exported");
    assert!(report.devices > 5 && report.elements > 20, "{report:?}");
    // the same sheet as the page it came from
    let (a, b) = (signature(&old), signature(&new));
    assert_eq!(a.len(), b.len(), "{report:?}");
    assert_eq!(a, b, "what the exported page shows");
    // and the same template again
    let back = template_from_ewd(&new).expect("the exported page");
    assert_eq!(back.title, t.title);
    assert_eq!(back.form.as_ref().map(|f| &f.body), t.form.as_ref().map(|f| &f.body), "the form is the one of the template");
    assert_eq!(back.drawing.items.len(), t.drawing.items.len());
    let tags = |t: &SheetTemplate| {
        let mut v: Vec<String> = t.drawing.devices.iter().map(|d| d.tag.clone()).collect();
        v.sort();
        v
    };
    assert_eq!(tags(&back), tags(&t));
    // written again from what was read back, the page is the same bytes
    let again = p.dir().join("Nochmal.ewd");
    template_to_ewd(&back, None, &again).expect("exported again");
    assert_eq!(std::fs::read(&new).unwrap(), std::fs::read(&again).unwrap(), "the second export is the first");
}

#[test]
fn an_export_needs_a_form_takes_the_given_one_and_says_what_it_leaves_out() {
    let (mut s, p) = open("template-export-form");
    let t = template_of(&mut s, PAGE).unwrap();
    let bare = SheetTemplate { form: None, kind: Some(SheetKind::Principle), ..t.clone() };
    let file = p.dir().join("Ohne.ewd");
    let Err(refused) = template_to_ewd(&bare, None, &file) else { panic!("no form") };
    assert!(refused.contains("kein Formular"), "{refused}");
    assert!(!file.exists());
    let bytes: Vec<u8> = t.form.as_ref().unwrap().body.chars().map(|c| c as u8).collect();
    let report = template_to_ewd(&bare, Some(&bytes), &file).expect("with the form given");
    assert!(report.notes.iter().any(|n| n.contains("Blattart")), "{:?}", report.notes);
    assert_eq!(template_from_ewd(&file).unwrap().form.map(|f| f.body), t.form.map(|f| f.body));
    // a form in a format EWF does not read
    let alien = SheetTemplate { form: Some(kxkxp::file::FormRec { name: "X".into(), format: "svg".into(), body: String::new(), list_areas: vec![] }), ..bare };
    assert!(template_to_ewd(&alien, None, &p.dir().join("Fremd.ewd")).is_err());
}
