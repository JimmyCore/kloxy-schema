//! Cabinet view (Work object), checked against the positions measured on
//! EWF's own PDF preview of page 18 of the sample project.

use crate::common::*;
use kxewf::draw::{doc_items_with, Prim};
use kxewf::library::{load_articles, Library, SymbolFile};
use kxewf::lists::ProjectLists;
use kxewf::project::Project;
use kxewf::session::Session;

fn libs() -> Vec<Library> {
    let dir = vendor().join("MacSchema_Data/Bibliotheken");
    std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e == "ewl").unwrap_or(false)).map(|p| Library::open(&p)).collect()).unwrap_or_default()
}

#[test]
fn cabinet_view_matches_the_preview() {
    let src = vendor().join("MacSchema_Package/Inhalt in “Dokumente” bewegen/01_Schemas/01_Elektrotechnik/Schema_A3.ewf");
    assert!(src.exists(), "Testdaten fehlen: {}", src.display());
    let p = Project::open(&src).unwrap();
    let arts = load_articles(&vendor().join("MacSchema_Data/Artikeldaten"));
    let libs = libs();
    let lookup = move |id: &str| libs.iter().find_map(|l| l.find(id)).and_then(|f| SymbolFile::load(&f).ok());
    let lists = ProjectLists::new(&p, &arts).with_symbols(&lookup);
    let doc = p.load_page(18).unwrap();
    let items = doc_items_with(&doc, &(), &lists);
    // labels: (text, left edge of the glyph column, lower end)
    let mut labels: Vec<(String, f64, f64)> = items
        .iter()
        .filter_map(|i| match &i.prim {
            Prim::Text { text, origin, h, rotate, color, .. } if *rotate == 90.0 && color.2 == 255 => Some((text.clone(), origin[0] - h, origin[1])),
            _ => None,
        })
        .collect();
    labels.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap().then(a.1.partial_cmp(&b.1).unwrap()));
    let names: Vec<&str> = labels.iter().map(|l| l.0.as_str()).collect();
    println!("{labels:?}");
    // devices without article data in the project are not drawn (K11…K15, Q2, UT 6)
    assert!(!names.contains(&"-K11") && !names.contains(&"-Q2"), "{names:?}");
    for want in ["-Q3", "-F1", "-F2", "-K5", "-K1", "-K2", "-K3", "-K4", "-X1"] {
        assert!(names.contains(&want), "{want} missing in {names:?}");
    }
    // x positions measured on the preview: devices follow each other with
    // their article width (45 mm = 36 pt) from the rail start at 304.5
    let x_of = |t: &str| labels.iter().find(|l| l.0 == t).map(|l| l.1).unwrap();
    for (t, x) in [("-Q3", 305.0), ("-F1", 341.0), ("-F2", 377.0), ("-K5", 305.0), ("-K1", 341.0), ("-K2", 377.0), ("-K3", 413.0), ("-K4", 449.0), ("-X1", 301.0)] {
        assert!((x_of(t) - x).abs() < 1.5, "{t}: {} vs {x}", x_of(t));
    }
    // rows: Q3 above K5 above X1
    // lower ends measured on the preview (label bottom): Q3 825, F1 843, F2 829, K5 610, K1 599, X1 419
    for (t, y) in [("-Q3", 825.0), ("-F1", 843.0), ("-F2", 829.0), ("-K5", 610.0), ("-K1", 599.0), ("-X1", 419.0)] {
        let got = labels.iter().find(|l| l.0 == t).map(|l| l.2).unwrap();
        assert!((got - y).abs() < 4.0, "{t}: y {got} vs {y} (text length differs a little between the fonts)");
    }
    let y_of = |t: &str| labels.iter().find(|l| l.0 == t).map(|l| l.2).unwrap();
    assert!(y_of("-Q3") > y_of("-K5") && y_of("-K5") > y_of("-X1"));
    // the terminal strip ends at about x = 394 (preview), width of 94 pt
    let right = items
        .iter()
        .filter_map(|i| match &i.prim {
            Prim::Path { pts, fill: Some(_), .. } if pts.iter().all(|q| q[1] > 430.0 && q[1] < 480.0 && q[0] > 300.0 && q[0] < 420.0) => {
                pts.iter().map(|q| q[0]).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))))
            }
            _ => None,
        })
        .fold(0.0_f64, f64::max);
    assert!((right - 394.0).abs() < 4.0, "terminal strip ends at {right}");
}

#[test]
fn without_library_a_placeholder_stays() {
    let src = vendor().join("MacSchema_Package/Inhalt in “Dokumente” bewegen/01_Schemas/01_Elektrotechnik/Schema_A3.ewf");
    assert!(src.exists(), "Testdaten fehlen: {}", src.display());
    let p = Project::open(&src).unwrap();
    let doc = p.load_page(18).unwrap();
    let items = doc_items_with(&doc, &(), &ProjectLists::new(&p, &[]));
    assert!(items.iter().any(|i| matches!(&i.prim, Prim::Placeholder { label, .. } if label == "Schaltschrank-Ansicht")));
}

#[test]
fn the_session_reads_the_cabinet_view_of_the_sample() {
    use kxmodel::CabSlot;
    let (_base, dir) = setup("cabread").expect("Schema_A3 in vendor/");
    let mut s = Session::open(&dir).unwrap();
    let c = s.cabinets();
    assert_eq!(c.views.len(), 1);
    let v = &c.views[0];
    assert_eq!(v.place, "3E2");
    assert_eq!(v.list.len(), 74);
    assert_eq!(v.list.iter().filter(|e| matches!(e, CabSlot::Break)).count(), 2, "two entries are breaks");
    let rails: Vec<_> = kxmodel::cabinet::rails(v);
    assert_eq!(rails.len(), 3);
    assert_eq!(rails[0].first, 1);
    assert_eq!(rails.iter().map(|r| r.count).sum::<usize>(), 72);
    assert!((rails[0].length_mm - 440.0).abs() < 0.5);
    assert_eq!(s.devices().placement(v.housing).map(|p| p.page), Some(18));
    // the dimensions of the types come from the project
    let t = c.typ("LC1D12P7").expect("the contactor has its dimensions in TYPES");
    assert_eq!((t.width, t.height), (45.0, 77.0));
}

#[test]
fn a_new_list_is_written_where_ewf_keeps_it() {
    use kxmodel::{CabSlot, CabinetEdit};
    let (_base, dir) = setup("cabset").expect("Schema_A3 in vendor/");
    let mut s = Session::open(&dir).unwrap();
    let v = s.cabinets().views[0].clone();
    // the first two devices change places, the first rail shows one entry less and the second one more
    let mut list = v.list.clone();
    list.swap(0, 1);
    let mut counts: Vec<usize> = kxmodel::cabinet::rails(&v).iter().map(|r| r.count).collect();
    counts[0] -= 1;
    counts[1] += 1;
    s.apply_cabinet(&CabinetEdit::SetList { place: "3E2".into(), list: list.clone(), counts: counts.clone() }).unwrap();
    s.save().unwrap();
    verify(&dir, 0);
    let mut again = Session::open(&dir).unwrap();
    let w = again.cabinets().views[0].clone();
    assert_eq!(w.list, list);
    assert_eq!(kxmodel::cabinet::rails(&w).iter().map(|r| (r.first, r.count)).collect::<Vec<_>>(), vec![(1, counts[0]), (1 + counts[0], counts[1]), (1 + counts[0] + counts[1], counts[2])]);
    // the box says the same: the entries in order, their number
    let p = again.project().unwrap();
    let bx = p.main.section("CABINET").unwrap().records().find(|r| r.head_value().trim() == "3E2").unwrap();
    assert_eq!(bx.get_str("cnt").unwrap().trim(), "74");
    let CabSlot::Device(first) = list[0] else { panic!("the list starts with a device") };
    assert_eq!(bx.lines.iter().find(|l| l.key() == b"sym").unwrap().value_str().trim(), first.as_i64().to_string());
    // a list for a rail count the view does not have is refused and changes nothing
    assert!(again.apply_cabinet(&CabinetEdit::SetList { place: "3E2".into(), list: list.clone(), counts: vec![1] }).is_err());
    assert!(again.apply_cabinet(&CabinetEdit::SetList { place: "9X9".into(), list, counts }).is_err());
    assert_eq!(again.cabinets().views[0], w);
}

#[test]
fn the_dimensions_of_a_type_are_written_into_types() {
    use kxmodel::{CabType, CabinetEdit};
    let (_base, dir) = setup("cabtype").expect("Schema_A3 in vendor/");
    let mut s = Session::open(&dir).unwrap();
    let new = CabType { typ: "XYZ-1".into(), width: 54.5, height: 90.0, mounting: "A-B".into(), picture: Some("ETX001".into()) };
    s.apply_cabinet(&CabinetEdit::SetType { typ: new.clone() }).unwrap();
    let changed = CabType { width: 36.0, ..s.cabinets().typ("LC1D12P7").unwrap().clone() };
    s.apply_cabinet(&CabinetEdit::SetType { typ: changed.clone() }).unwrap();
    s.save().unwrap();
    let mut again = Session::open(&dir).unwrap();
    let c = again.cabinets();
    assert_eq!(c.typ("XYZ-1"), Some(&new));
    assert_eq!(c.typ("LC1D12P7"), Some(&changed));
    assert!(again.apply_cabinet(&CabinetEdit::SetType { typ: CabType { typ: " ".into(), ..new } }).is_err());
}
