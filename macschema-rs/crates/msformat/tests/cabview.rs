//! Cabinet view (Work object), checked against the positions measured on
//! EWF's own PDF preview of page 18 of the sample project.

mod common;
use common::*;
use msformat::draw::{doc_items_with, Prim};
use msformat::library::{load_articles, Library, SymbolFile};
use msformat::lists::ProjectLists;
use msformat::project::Project;

fn libs() -> Vec<Library> {
    let dir = vendor().join("MacSchema_Data/Bibliotheken");
    std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e == "ewl").unwrap_or(false)).map(|p| Library::open(&p)).collect()).unwrap_or_default()
}

#[test]
fn cabinet_view_matches_the_preview() {
    let src = vendor().join("MacSchema_Package/Inhalt in “Dokumente” bewegen/01_Schemas/01_Elektrotechnik/Schema_A3.ewf");
    if !src.exists() {
        return;
    }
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
    if !src.exists() {
        return;
    }
    let p = Project::open(&src).unwrap();
    let doc = p.load_page(18).unwrap();
    let items = doc_items_with(&doc, &(), &ProjectLists::new(&p, &[]));
    assert!(items.iter().any(|i| matches!(&i.prim, Prim::Placeholder { label, .. } if label == "Schaltschrank-Ansicht")));
}

#[test]
fn update_puts_a_missing_device_on_the_matching_rail() {
    use msformat::raw::Line;
    use msformat::session::Session;
    let Some((_base, dir)) = setup("cabupd") else { return };
    let mut s = Session::open(&dir).unwrap();
    // the sample is complete: nothing to add
    let r0 = s.update_cabinet("3E2").unwrap();
    assert!(r0.added.is_empty(), "{r0:?}");
    // take K3 (sym 145, LC1D12P7) out of the list the way EWF keeps it consistent
    {
        let p = s.project_mut().unwrap();
        let bx = p.main_mut().section_mut("CABINET").unwrap().records_mut().find(|r| r.head_value().trim() == "3E2").unwrap();
        bx.lines.retain(|l| !(l.key() == b"sym" && l.value_str().trim() == "145"));
        bx.set("cnt", "73");
    }
    s.ensure_loaded(18).unwrap();
    {
        let doc = s.doc_mut(18).unwrap();
        let o = doc.objects.iter_mut().find(|o| o.raw_kind() == "Work").unwrap();
        let mut rail = 0;
        for l in o.rec.lines.iter_mut() {
            if l.key() == b"comp" {
                rail = if l.value_str().trim() == "rail" { rail + 1 } else { rail };
            }
            if rail == 2 && l.key() == b"count" {
                *l = Line::new("count 25");
            }
            if rail == 3 && l.key() == b"first" {
                *l = Line::new("first 47");
            }
        }
    }
    let r = s.update_cabinet("3E2").unwrap();
    assert_eq!(r.added, vec![("K3".to_string(), "LC1D12P7".to_string(), 2)], "{r:?}");
    assert!(r.too_wide.is_empty());
    // the ranges are back and the device is in the list again
    let o = s.doc(18).unwrap().objects.iter().find(|o| o.raw_kind() == "Work").unwrap().clone();
    let get = |rail: usize, key: &[u8]| -> String {
        let mut n = 0;
        for l in &o.rec.lines {
            if l.key() == b"comp" && l.value_str().trim() == "rail" {
                n += 1;
            }
            if n == rail && l.key() == key {
                return l.value_str().trim().to_string();
            }
        }
        String::new()
    };
    assert_eq!((get(1, b"count"), get(2, b"first"), get(2, b"count"), get(3, b"first")), ("21".into(), "22".into(), "26".into(), "48".into()));
    // nothing left to add
    assert!(s.update_cabinet("3E2").unwrap().added.is_empty());
    s.save().unwrap();
    verify(&dir, 0);
    // and it is drawn again
    let p = Project::open(&dir).unwrap();
    let arts = load_articles(&vendor().join("MacSchema_Data/Artikeldaten"));
    let libs = libs();
    let lookup = move |id: &str| libs.iter().find_map(|l| l.find(id)).and_then(|f| SymbolFile::load(&f).ok());
    let lists = ProjectLists::new(&p, &arts).with_symbols(&lookup);
    let items = doc_items_with(&p.load_page(18).unwrap(), &(), &lists);
    assert!(items.iter().any(|i| matches!(&i.prim, Prim::Text { text, .. } if text == "-K3")));
    // an unknown cabinet is reported
    assert!(Session::open(&dir).unwrap().update_cabinet("9X9").is_err());
}

#[test]
fn devices_move_on_and_between_rails() {
    use msformat::session::{CabMove, Session};
    let Some((_base, dir)) = setup("cabmove") else { return };
    let mut s = Session::open(&dir).unwrap();
    let tags = |s: &mut Session| -> Vec<Vec<String>> { s.cabinet_layout("3E2").unwrap().iter().map(|r| r.groups.iter().map(|g| g.tag.clone()).collect()).collect() };
    let before = tags(&mut s);
    assert_eq!(before[0], vec!["Q3", "F1", "F2"]);
    assert_eq!(before[1], vec!["K5", "K1", "K2", "K3", "K4"]);
    assert!(before[2].len() > 5 && before[2].iter().all(|t| t == "X1"), "every main terminal is its own entry: {:?}", before[2]);
    // F2 (with its neutral disconnector) one place to the left
    let f2 = s.cabinet_layout("3E2").unwrap()[0].groups[2].sym;
    s.move_cabinet_device("3E2", f2, CabMove::Left).unwrap();
    assert_eq!(tags(&mut s)[0], vec!["Q3", "F2", "F1"]);
    assert!(s.move_cabinet_device("3E2", f2, CabMove::Left).is_ok());
    assert!(s.move_cabinet_device("3E2", f2, CabMove::Left).is_err(), "already at the left end");
    // Q3 to the second rail
    let q3 = s.cabinet_layout("3E2").unwrap()[0].groups.iter().find(|g| g.tag == "Q3").unwrap().sym;
    s.move_cabinet_device("3E2", q3, CabMove::ToRail(1)).unwrap();
    let after = tags(&mut s);
    assert_eq!(after[0], vec!["F2", "F1"]);
    assert_eq!(after[1], vec!["K5", "K1", "K2", "K3", "K4", "Q3"]);
    // list and ranges stay consistent: contiguous, same total
    s.ensure_loaded(18).unwrap();
    let o = s.doc(18).unwrap().objects.iter().find(|o| o.raw_kind() == "Work").unwrap().clone();
    let (mut firsts, mut counts) = (vec![], vec![]);
    let mut in_rail = false;
    for l in &o.rec.lines {
        if l.key() == b"comp" {
            in_rail = l.value_str().trim() == "rail";
        }
        if in_rail && l.key() == b"first" {
            firsts.push(l.value_str().trim().parse::<usize>().unwrap());
        }
        if in_rail && l.key() == b"count" {
            counts.push(l.value_str().trim().parse::<usize>().unwrap());
        }
    }
    assert_eq!(firsts[0], 1);
    assert_eq!(firsts[1], firsts[0] + counts[0]);
    assert_eq!(firsts[2], firsts[1] + counts[1]);
    assert_eq!(counts.iter().sum::<usize>(), 72, "the list keeps its 74 entries, two are not on a rail");
    s.save().unwrap();
    verify(&dir, 0);
    // unknown device / rail
    assert!(s.move_cabinet_device("3E2", msformat::devices::placement_id(999), CabMove::Left).is_err());
    assert!(s.move_cabinet_device("3E2", q3, CabMove::ToRail(9)).is_err());
    // and the view shows Q3 on the second rail now
    let p = Project::open(&dir).unwrap();
    let arts = load_articles(&vendor().join("MacSchema_Data/Artikeldaten"));
    let libs = libs();
    let lookup = move |id: &str| libs.iter().find_map(|l| l.find(id)).and_then(|f| SymbolFile::load(&f).ok());
    let lists = ProjectLists::new(&p, &arts).with_symbols(&lookup);
    let items = doc_items_with(&p.load_page(18).unwrap(), &(), &lists);
    let y = |t: &str| {
        items
            .iter()
            .find_map(|i| match &i.prim {
                Prim::Text { text, origin, .. } if text == t => Some(origin[1]),
                _ => None,
            })
            .unwrap()
    };
    assert!((y("-Q3") - y("-K5")).abs() < 30.0 && y("-F1") > y("-Q3") + 100.0, "Q3 {} K5 {} F1 {}", y("-Q3"), y("-K5"), y("-F1"));
}

#[test]
fn new_cabinet_view_in_a_project_without_one() {
    use msformat::session::Session;
    let Some((_base, dir)) = setup("cabnew") else { return };
    let mut s = Session::open(&dir).unwrap();
    let libs = libs();
    let housing = libs.iter().find_map(|l| l.find("ESA003")).and_then(|f| SymbolFile::load(&f).ok()).unwrap();
    // an Ort with a view exists already
    let form = vendor().join("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    assert!(s.add_cabinet_view(30, &form, "Schaltkasten", "3E2", &housing).is_err());
    // a second cabinet: devices of +3E2 are not moved, the new box stays empty
    let r = s.add_cabinet_view(30, &form, "Schaltkasten +9Z", "9Z", &housing).unwrap();
    assert!(r.added.is_empty(), "{r:?}");
    assert_eq!(s.cabinet_orts(), vec!["3E2".to_string(), "9Z".to_string()]);
    let layout = s.cabinet_layout("9Z").unwrap();
    assert_eq!(layout.len(), 3, "the housing brings its three rails");
    assert!((layout[0].length_mm - 440.0).abs() < 0.5, "{}", layout[0].length_mm);
    s.save().unwrap();
    verify(&dir, 0);
    // the Work object looks like EWF's: same components as the sample, shifted by the position
    let mut s2 = Session::open(&dir).unwrap();
    s2.ensure_loaded(30).unwrap();
    let work = s2.doc(30).unwrap().objects.iter().find(|o| o.raw_kind() == "Work").unwrap().clone();
    let text: Vec<String> = work.rec.lines.iter().map(|l| String::from_utf8_lossy(&l.text).to_string()).collect();
    assert!(text.contains(&"rect 76 1026 352 28".to_string()), "{text:?}");
    assert!(text.contains(&"rect 68 1120 368 32".to_string()));
    assert!(text.contains(&"ort 9Z".to_string()) && text.contains(&"scale 0.8".to_string()));
    assert_eq!(text.iter().filter(|l| l.starts_with("comp ")).count(), 8);
    // it is a device: tag and Sym exist
    let p = Project::open(&dir).unwrap();
    assert!(p.symbols().any(|r| r.get_str("kind").map(|k| k.trim() == "MCom_A").unwrap_or(false) && r.get_str("box").is_some() && r.get_str("sign").map(|s| s.trim() == "ESA003").unwrap_or(false)));
    // and it is drawn
    let arts = load_articles(&vendor().join("MacSchema_Data/Artikeldaten"));
    let lookup = move |id: &str| libs.iter().find_map(|l| l.find(id)).and_then(|f| SymbolFile::load(&f).ok());
    let lists = ProjectLists::new(&p, &arts).with_symbols(&lookup);
    let items = doc_items_with(&p.load_page(30).unwrap(), &(), &lists);
    assert!(!items.iter().any(|i| matches!(&i.prim, Prim::Placeholder { .. })));
    assert!(items.iter().filter(|i| matches!(&i.prim, Prim::Path { .. })).count() > 40);
}

#[test]
fn rebuilt_view_places_all_devices_sensibly() {
    use msformat::session::Session;
    let Some((_base, dir)) = setup("cabrebuild") else { return };
    let mut s = Session::open(&dir).unwrap();
    let libs = libs();
    let housing = libs.iter().find_map(|l| l.find("ESA003")).and_then(|f| SymbolFile::load(&f).ok()).unwrap();
    // remove the existing view: Work object of page 18 and the box of +3E2
    s.ensure_loaded(18).unwrap();
    let wi = s.doc(18).unwrap().objects.iter().position(|o| o.raw_kind() == "Work").unwrap();
    s.delete_objects_slots(18, &[wi]);
    {
        let p = s.project_mut().unwrap();
        let sec = p.main_mut().section_mut("CABINET").unwrap();
        sec.entries.retain(|e| !matches!(e, msformat::raw::Entry::Record(r) if r.head_value().trim() == "3E2"));
        sec.set_count(0);
    }
    assert!(s.cabinet_orts().is_empty());
    let form = vendor().join("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    let r = s.add_cabinet_view(31, &form, "Schaltkasten", "3E2", &housing).unwrap();
    let tags: Vec<&str> = r.added.iter().map(|a| a.0.as_str()).collect();
    for t in ["Q3", "F1", "F2", "K5", "K1", "K2", "K3", "K4", "X1"] {
        assert!(tags.contains(&t), "{t} not placed: {tags:?}");
    }
    let layout = s.cabinet_layout("3E2").unwrap();
    // terminals stand together, contactors together
    let rail_of = |t: &str| layout.iter().position(|r| r.groups.iter().any(|g| g.tag == t)).unwrap();
    assert_eq!(rail_of("K1"), rail_of("K4"));
    assert_eq!(rail_of("K1"), rail_of("K5"));
    assert_ne!(rail_of("X1"), rail_of("K1"), "terminals on their own rail");
    assert!(layout.iter().all(|r| r.used_mm() <= r.length_mm + 0.01), "{:?}", layout.iter().map(|r| r.used_mm()).collect::<Vec<_>>());
    s.save().unwrap();
    verify(&dir, 0);
}

#[test]
fn every_housing_of_the_library_works() {
    use msformat::session::Session;
    let libs = libs();
    let mut housings: Vec<(String, SymbolFile)> = Vec::new();
    for l in &libs {
        for id in ["ESA001", "ESA002", "ESA003", "ESA004", "ESA005", "ESA006"] {
            if let Some(f) = l.find(id) {
                if let Ok(sf) = SymbolFile::load(&f) {
                    housings.push((id.to_string(), sf));
                }
            }
        }
    }
    println!("{:?}", housings.iter().map(|h| (h.0.clone(), h.1.name(), h.1.kind(), h.1.frame())).collect::<Vec<_>>());
    for (id, h) in housings.iter().filter(|h| h.1.kind().trim() == "MCom_A") {
        let Some((_base, dir)) = setup(&format!("cabh{id}")) else { return };
        let mut s = Session::open(&dir).unwrap();
        let form = vendor().join("MacSchema_Data/Formulare/A3-Formular_1.ewp");
        let r = s.add_cabinet_view(40, &form, "Schaltkasten", "7Q", h);
        println!("{id} {} -> {:?}", h.name(), r.as_ref().map(|u| u.added.len()));
        if id == "ESA001" {
            let e = r.unwrap_err();
            assert!(e.contains("zu gross"), "{e}");
            assert_eq!(s.cabinet_orts(), vec!["3E2".to_string()], "nothing was created");
            continue;
        }
        assert!(r.is_ok(), "{id}: {r:?}");
        assert!(!s.cabinet_layout("7Q").unwrap().is_empty());
        s.save().unwrap();
        verify(&dir, 0);
    }
}

#[test]
fn geometry_and_placing_at_a_position() {
    use msformat::session::{CabMove, Session};
    let Some((_base, dir)) = setup("cabgeo") else { return };
    let mut s = Session::open(&dir).unwrap();
    let libs = libs();
    s.symbol_lookup = Some(std::sync::Arc::new(move |id: &str| libs.iter().find_map(|l| l.find(id)).and_then(|f| SymbolFile::load(&f).ok())));
    s.ensure_loaded(18).unwrap();
    let g = s.cabinet_geometry(18);
    assert_eq!(g.len(), 1);
    let g = &g[0];
    assert_eq!(g.ort, "3E2");
    assert_eq!(g.rails.len(), 3);
    let q3 = g.devices.iter().find(|d| d.tag == "Q3").unwrap();
    // measured on the preview: Q3 starts at the rail start, 45 mm = 36 pt wide, 89 mm = 71.2 pt high
    assert!((q3.rect[0] - 304.0).abs() < 1.5 && (q3.rect[2] - q3.rect[0] - 36.0).abs() < 0.5 && (q3.rect[3] - q3.rect[1] - 71.2).abs() < 0.5, "{:?}", q3.rect);
    assert_eq!(q3.rail, 0);
    assert_eq!(g.devices.iter().find(|d| d.tag == "K2").unwrap().rail, 1);
    // the neutral disconnector is a sub device of F2
    let f2: Vec<_> = g.devices.iter().filter(|d| d.tag == "F2").collect();
    assert_eq!(f2.len(), 2);
    assert_eq!(f2[0].master, f2[1].master);
    // put K4 as the second device of rail 1, then Q3 to the end of rail 3 and back to the front of rail 1
    let k4 = g.devices.iter().find(|d| d.tag == "K4").unwrap().master;
    let tags = |s: &mut Session| -> Vec<Vec<String>> { s.cabinet_layout("3E2").unwrap().iter().map(|r| r.groups.iter().map(|g| g.tag.clone()).collect()).collect() };
    s.move_cabinet_device("3E2", k4, CabMove::ToRailAt(0, 1)).unwrap();
    assert_eq!(tags(&mut s)[0], vec!["Q3", "K4", "F1", "F2"]);
    s.move_cabinet_device("3E2", k4, CabMove::ToRailAt(0, 0)).unwrap();
    assert_eq!(tags(&mut s)[0], vec!["K4", "Q3", "F1", "F2"]);
    // same rail: Q3 behind F1 (counting without Q3 itself)
    let q3m = g.devices.iter().find(|d| d.tag == "Q3").unwrap().master;
    s.move_cabinet_device("3E2", q3m, CabMove::ToRailAt(0, 2)).unwrap();
    assert_eq!(tags(&mut s)[0], vec!["K4", "F1", "Q3", "F2"]);
    // far behind the end: the end
    s.move_cabinet_device("3E2", q3m, CabMove::ToRailAt(0, 99)).unwrap();
    assert_eq!(tags(&mut s)[0], vec!["K4", "F1", "F2", "Q3"]);
    s.save().unwrap();
    verify(&dir, 0);
}
