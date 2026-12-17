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

/// Every form kloxy makes, written to a scratch folder.
fn preset_forms(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    use kxadapter::ewf::form_bytes as bytes;
    use kxsdk::api::standard::forms::{Division, FormSpec, TitleStyle};
    std::fs::create_dir_all(dir).unwrap();
    let mut out = Vec::new();
    for title in TitleStyle::ALL {
        for division in [Division::Eight, Division::Ten] {
            let spec = FormSpec { title, division };
            let path = dir.join(spec.file_name());
            std::fs::write(&path, bytes(spec)).unwrap();
            out.push(path);
        }
    }
    out
}

#[test]
fn a_form_file_reads_as_a_free_sheet_and_writes_back_byte_exact_when_unchanged() {
    let p = kxtest::Projekt::mehrzweckhalle("adapter-form-read");
    for path in preset_forms(&p.dir().join("Formulare")) {
        let read = kxadapter::ewf::read_form(&path).expect("the form reads");
        let sheet = read.sheet().expect("one sheet");
        let fields = sheet.items.iter().filter(|i| matches!(i, kxkxp::file::Item::Form { form: kxkxp::file::FormKind::Field(_), part: None, look: Some(_), .. })).count();
        assert!(fields > 10, "{}: the fields are form items with their look ({fields})", path.display());
        assert!(sheet.items.iter().any(|i| matches!(i, kxkxp::file::Item::Line { .. })), "the lines are free lines");
        assert!(!sheet.items.iter().any(|i| matches!(i, kxkxp::file::Item::Other { .. })), "{}: nothing without a type", path.display());
        let before = std::fs::read(&path).unwrap();
        assert!(kxadapter::ewf::write_form(&path, &read, sheet).unwrap().is_empty());
        assert_eq!(std::fs::read(&path).unwrap(), before, "unchanged, the file keeps its bytes");
    }
}

#[test]
fn a_new_field_is_written_locked_and_the_kept_parts_keep_their_bytes() {
    use kxkxp::file::{FormKind, Item};
    let p = kxtest::Projekt::mehrzweckhalle("adapter-form-write");
    let path = preset_forms(&p.dir().join("Formulare")).remove(0);
    let read = kxadapter::ewf::read_form(&path).unwrap();
    let mut sheet = read.sheet().unwrap().clone();
    let look = sheet.items.iter().find_map(|i| if let Item::Form { look: Some(l), .. } = i { Some(l.clone()) } else { None });
    let id = sheet.head.next_id;
    sheet.head.next_id += 1;
    sheet.items.push(Item::Form { id, form: FormKind::Field("kx:project.number".into()), part: None, text: None, outline: Some([100.0, 100.0, 300.0, 114.0]), look });
    sheet.head.order.push(id);
    let before = kxewf::doc::Doc::parse(&std::fs::read(&path).unwrap()).unwrap();
    assert!(kxadapter::ewf::write_form(&path, &read, &sheet).unwrap().is_empty(), "nothing lost");
    let after = kxewf::doc::Doc::parse(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(after.objects.len(), before.objects.len() + 1);
    assert!(after.objects.iter().all(|o| o.is_locked()), "a form file holds locked parts");
    for (a, b) in before.objects.iter().zip(&after.objects) {
        assert_eq!(a.rec, b.rec, "a kept part keeps its record");
    }
    let new = after.objects.last().unwrap();
    assert_eq!(new.raw_get("kind").as_deref().map(str::trim), Some("kx:project.number"));
    // read again, the field is a field of the form
    let again = kxadapter::ewf::read_form(&path).unwrap();
    assert!(again.sheet().unwrap().items.iter().any(|i| matches!(i, Item::Form { form: FormKind::Field(k), .. } if k == "kx:project.number")));
}
