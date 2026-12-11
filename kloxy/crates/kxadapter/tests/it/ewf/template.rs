//! A page of an EWF project, and a template page file, read as a sheet template.

use super::open;
use super::parity::{both, compare};
use kxadapter::ewf::{template_from_ewd, template_of};
use kxkxp::file::{Item, SheetKind};
use kxkxp::template::SheetTemplate;
use kxmodel::edit::Book;
use kxsdk::wiring::template::add_from_template;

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
