//! The form of a sheet reads the same from an EWF project and from its kloxy copy; the list areas a company set live in the
//! kloxy project and change what the form says.

use super::open;
use super::parity::kloxy_copy;
use kxmodel::edit::Book;
use kxmodel::form::layout::ListArea;

#[test]
fn every_sheet_of_the_sample_has_the_same_form_in_both_stores() {
    let (mut s, p) = open("form-parity");
    let k = kloxy_copy(&mut s, &p.dir().join("copy.kxs"));
    let sheets = Book::sheets(&s);
    assert!(sheets.len() > 5);
    for info in sheets {
        let id = s.sheet_id(info.number).expect("sheet");
        let (a, b) = (Book::form(&s, id).expect("EWF form"), Book::form(&k, id).expect("kloxy form"));
        assert!(a.title_block.rect.is_some() && !a.title_block.fields.is_empty(), "sheet {} has a title block", info.number);
        assert_eq!(kxmodel::form::layout::Form { name: String::new(), ..a }, kxmodel::form::layout::Form { name: String::new(), ..b }, "sheet {}", info.number);
    }
}

#[test]
fn list_areas_set_in_the_kloxy_project_are_what_its_form_says() {
    let (mut s, p) = open("form-areas");
    let mut k = kloxy_copy(&mut s, &p.dir().join("copy.kxs"));
    let sheet = s.sheet_id(102).expect("sheet");
    let before = Book::form(&k, sheet).unwrap();
    let name = k.form_name(sheet).expect("a form name");
    let area = ListArea { rect: [100.0, 300.0, 1500.0, 1000.0], header_size: 11.0, size: 8.0, header_gap: 18.0, row_height: 11.0 };
    assert!(k.set_form_list_areas(&name, vec![area]));
    let after = Book::form(&k, sheet).unwrap();
    assert_eq!(after.list_areas, vec![area]);
    assert_eq!(kxmodel::form::layout::Form { list_areas: before.list_areas.clone(), ..after }, before, "nothing else of the form changes");
    // the same form on every sheet that uses it
    let on_it: Vec<_> = Book::sheets(&k).into_iter().filter_map(|i| s.sheet_id(i.number)).filter(|id| k.form_name(*id).as_deref() == Some(name.as_str())).collect();
    assert!(on_it.len() > 1);
    for id in on_it {
        assert_eq!(Book::form(&k, id).unwrap().list_areas, vec![area]);
    }
}
