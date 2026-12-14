//! The typed form read from every company form file.

use kxewf::doc::Doc;
use kxmodel::form::layout::{Form, LabelSide};
use kxmodel::form::FieldKey;

const FORMS: [&str; 8] = [
    "A3-Formular_1.ewp",
    "A3-Formular_2 (0-9).ewp",
    "A3-Formular_2 (1-8).ewp",
    "A3-Formular_3 (1-8).ewp",
    "A3-Formular_4 (0-9).ewp",
    "A3-Formular_4 (1-8).ewp",
    "A4-Formular.ewp",
    "ISO Blattkopf.ewp",
];

/// A form with its first path, number of paths, path width, where the numbers stand, title block box and drawing area.
type Expected = (&'static str, i64, i64, f64, Option<LabelSide>, [f64; 4], [f64; 4]);

fn form(name: &str) -> (Form, Vec<u8>, Doc) {
    let bytes = std::fs::read(kxtest::vendor(&format!("MacSchema_Data/Formulare/{name}"))).unwrap();
    let doc = Doc::parse(&bytes).unwrap();
    (Form::of(name, &kxewf::model::sheet(&doc)), bytes, doc)
}

#[test]
fn every_company_form_reads_unchanged_and_gives_its_zones_title_block_and_drawing_area() {
    let expect: [Expected; 8] = [
        ("A3-Formular_1.ewp", 1, 8, 200.0, None, [40.0, 41.0, 1640.0, 234.0], [40.0, 234.0, 1640.0, 1148.0]),
        ("A3-Formular_2 (0-9).ewp", 0, 10, 160.0, None, [40.0, 39.0, 1640.0, 119.0], [40.0, 119.0, 1640.0, 1148.0]),
        ("A3-Formular_2 (1-8).ewp", 1, 8, 200.0, Some(LabelSide::Top), [40.0, 39.0, 1640.0, 119.0], [40.0, 119.0, 1640.0, 1124.0]),
        ("A3-Formular_3 (1-8).ewp", 1, 8, 200.0, Some(LabelSide::Top), [40.0, 39.0, 1640.0, 119.0], [40.0, 119.0, 1640.0, 1124.0]),
        ("A3-Formular_4 (0-9).ewp", 0, 10, 160.0, Some(LabelSide::Top), [40.0, 39.0, 1640.0, 125.0], [40.0, 125.0, 1640.0, 1084.0]),
        ("A3-Formular_4 (1-8).ewp", 1, 8, 200.0, Some(LabelSide::Top), [40.0, 39.0, 1640.0, 108.0], [40.0, 108.0, 1640.0, 1084.0]),
        ("A4-Formular.ewp", 1, 9, 80.0, Some(LabelSide::Top), [240.0, 40.0, 800.0, 86.0], [40.0, 86.0, 800.0, 1126.0]),
        ("ISO Blattkopf.ewp", 1, 8, 200.0, None, [920.0, 42.0, 1640.0, 202.0], [40.0, 202.0, 1640.0, 1148.0]),
    ];
    assert_eq!(expect.len(), FORMS.len());
    for (name, first, count, width, label, block, area) in expect {
        let (f, bytes, doc) = form(name);
        assert_eq!(doc.to_bytes(), bytes, "{name} is written back as it was read");
        assert_eq!((f.zones.first, f.zones.count, f.zones.width, f.zones.label), (first, count, width, label), "{name} zones");
        assert_eq!(f.title_block.rect, Some(block), "{name} title block");
        assert_eq!(f.drawing_area, area, "{name} drawing area");
        assert!(f.drawing_area[0] >= f.sheet.frame[0] && f.drawing_area[2] <= f.sheet.frame[2], "{name} area lies in the frame");
        let l = f.list_areas[0];
        assert!(l.rect[0] >= f.drawing_area[0] && l.rect[2] <= f.drawing_area[2] && l.rect[1] >= f.drawing_area[1] && l.rect[3] <= f.drawing_area[3], "{name} list area lies in the drawing area");
        for key in [FieldKey::SheetNumber, FieldKey::SheetTitle(0), FieldKey::Project(0)] {
            assert!(f.data_keys().contains(&key), "{name} has {key:?}");
        }
    }
}

#[test]
fn the_sheet_size_and_the_logo_follow_the_form() {
    let a3 = form("A3-Formular_1.ewp").0;
    assert_eq!((a3.sheet.paper, a3.sheet.landscape, a3.sheet.margins), ([0.0, 0.0, 1680.0, 1188.0], true, [40.0; 4]));
    assert_eq!(a3.title_block.logo, Some([440.0, 62.0, 640.0, 142.0]));
    let a4 = form("A4-Formular.ewp").0;
    assert_eq!((a4.sheet.paper, a4.sheet.landscape, a4.title_block.logo), ([0.0, 0.0, 840.0, 1188.0], false, None));
    // fields: the keys the form names, each once as data, and the free fields are not data
    assert!(form("A3-Formular_3 (1-8).ewp").0.data_keys().contains(&FieldKey::Modified("dd.MM.yyyy".into())));
    assert!(!a3.data_keys().contains(&FieldKey::Free));
}
