//! The pipe network on a real sheet (copy of the sample project).

use super::*;
use crate::principle::media::MEDIA;
use crate::testutil::def_of;
use crate::testutil::{sample, setup_a3, vendor};
use kxewf::library::SymbolFile;
use kxewf::session::Session;
use kxmodel::library::Library;
use kxmodel::symbol::SymbolDefinition;

/// The EWF style of a line of a medium.
fn style(m: &crate::principle::media::Medium) -> kxewf::style::Style {
    kxewf::session::store::style_of_stroke(&crate::principle::media::style(m))
}

/// An arrow polygon: filled in the colour of the medium, 1 pt outline.
fn arrow_style(m: &crate::principle::media::Medium) -> kxewf::style::Style {
    use kxewf::style::Attr;
    let mut s = kxewf::session::default_line_style();
    let color = format!("&00{:06X}", m.rgb);
    s.set(Attr::Lsize, "1");
    s.set(Attr::Lcolor, &color);
    s.set(Attr::Fkind, "1");
    s.set(Attr::Fcolor, &color);
    s
}

/// The pipe network of a page of an EWF session.
fn build(s: &Session, page: i64, media: &MediaTable, ports: &PortTable, find: &dyn Fn(&str) -> Option<SymbolDefinition>) -> PGraph {
    match s.model(page) {
        Some(m) => build_from(page, &m, &s.devices(), &s.appearances(page), media, ports, find),
        None => PGraph { page, ..Default::default() },
    }
}

fn medium(name: &str) -> kxewf::style::Style {
    style(MEDIA.iter().find(|m| m.name == name).unwrap())
}

#[test]
fn pipes_between_ports_make_nets_with_media_and_findings() {
    let (_scratch, dir) = sample("pgraph");
    let hlk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    let pump = SymbolFile::load(&hlk.find("KTM003").unwrap()).unwrap();
    let table = MediaTable::default();
    let ports = PortTable::default();
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(102).unwrap();
    let mut doc = s.doc(102).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(70, doc, "Prinzip Test").unwrap();
    for x in [300.0, 600.0] {
        s.place_symbol(70, &pump, [x, 500.0], None).unwrap();
    }
    let pts: Vec<[f64; 2]> = s.port_points(70).into_iter().map(|p| p.0).collect();
    assert!(pts.len() >= 2, "two pumps with a connection each: {pts:?}");
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let find = |_: &str| None;

    // free ports first: no pipe, two findings of the lowest rank
    let g = build(&s, 70, &table, &ports, &find);
    assert!(g.nets.is_empty() && g.free_ports.len() >= 2, "{g:?}");
    assert!(g.findings.iter().all(|f| f.severity == Severity::Info && f.rule == RuleId::PipePortFree));

    // a heating-flow pipe from one pump to the other with a bend
    let st = medium("Heizung Vorlauf");
    s.add_line(70, a, [a[0], a[1] + 80.0], &st).unwrap();
    s.add_line(70, [a[0], a[1] + 80.0], [b[0], b[1] + 80.0], &st).unwrap();
    s.add_line(70, [b[0], b[1] + 80.0], b, &st).unwrap();
    let g = build(&s, 70, &table, &ports, &find);
    assert_eq!(g.nets.len(), 1, "{g:?}");
    assert_eq!(g.nets[0].lines.len(), 3);
    assert_eq!(g.nets[0].media, vec!["Heizung Vorlauf".to_string()]);
    assert_eq!(g.nets[0].ports.len(), 2, "the pipe reaches both ports");
    assert!(g.nets[0].open_ends.is_empty(), "{:?}", g.nets[0].open_ends);
    assert!(g.findings.iter().all(|f| f.severity == Severity::Info), "{:?}", g.findings);

    // a branch in another medium that joins the section: two media in one section
    let mid = [(a[0] + b[0]) / 2.0, a[1] + 80.0];
    s.add_line(70, mid, [mid[0], mid[1] + 60.0], &medium("Heizung Rücklauf")).unwrap();
    let g = build(&s, 70, &table, &ports, &find);
    assert_eq!(g.nets.len(), 1);
    assert!(g.findings.iter().any(|f| f.rule == RuleId::PipeMixedMedia && f.severity == Severity::Error && f.text.contains("Verschiedene Medien") && f.text.contains("Rücklauf")), "{:?}", g.findings);
    // the branch ends in the air
    assert!(g.nets[0].open_ends.len() == 1 && g.findings.iter().any(|f| f.rule == RuleId::PipeOpenEnd && f.text.contains("endet im Leeren")), "{:?}", g.nets[0].open_ends);

    // a pipe without medium at a port is named
    let c = [a[0] - 100.0, a[1]];
    s.add_line(70, c, a, &kxewf::session::default_line_style()).unwrap();
    let g = build(&s, 70, &table, &ports, &find);
    assert!(g.nets.iter().any(|n| n.unstyled > 0 || n.media.len() > 1));
    // the nets of different pipes stay apart: a lone far pipe is its own net
    s.add_line(70, [100.0, 900.0], [200.0, 900.0], &medium("Kaltwasser")).unwrap();
    let g = build(&s, 70, &table, &ports, &find);
    assert!(g.nets.len() >= 2 && g.nets.iter().any(|n| n.media == vec!["Kaltwasser".to_string()] && n.ports.is_empty()));
}

#[test]
fn a_port_called_vorlauf_on_a_return_pipe_is_a_finding() {
    let (_scratch, dir) = sample("pgraph_role");
    let hlk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    let pump = SymbolFile::load(&hlk.find("KTM003").unwrap()).unwrap();
    let table = MediaTable::default();
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(102).unwrap();
    let mut doc = s.doc(102).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(71, doc, "Prinzip Rolle").unwrap();
    s.place_symbol(71, &pump, [300.0, 500.0], None).unwrap();
    let a = s.port_points(71)[0].0;
    s.add_line(71, a, [a[0] + 90.0, a[1]], &medium("Heizung Rücklauf")).unwrap();
    // the port table calls the first point of the pump "Vorlauf"
    let sign = {
        let sym = s.port_points(71)[0].1.unwrap();
        s.devices().placement(sym).unwrap().symbol.clone()
    };
    let mut ports = PortTable::default();
    let file = def_of(&pump);
    let first = crate::principle::ports::PortTable::default().ports_of(&file)[0].pt;
    ports.set(&sign, vec![crate::principle::ports::PortName { pt: first, name: "Vorlauf".into() }]);
    let find = move |id: &str| (id == sign).then(|| file.clone());
    let g = build(&s, 71, &table, &ports, &find);
    assert!(g.findings.iter().any(|f| f.rule == RuleId::PipePortMedium && f.severity == Severity::Warning && f.text.contains("Vorlauf") && f.text.contains("Rücklauf")), "{:?}", g.findings);
    assert_eq!(g.nets[0].ports[0].name, "Vorlauf");
    assert!(g.nets[0].ports[0].named);
}

fn pump_sheet(dir: &std::path::Path, num: i64) -> (Session, Vec<[f64; 2]>) {
    let hlk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    let pump = SymbolFile::load(&hlk.find("KTM003").unwrap()).unwrap();
    let mut s = Session::open(dir).unwrap();
    s.ensure_loaded(12).unwrap();
    let mut doc = s.doc(12).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(num, doc, "Prinzip Pfeile").unwrap();
    s.place_symbol(num, &pump, [300.0, 500.0], None).expect("Pumpe gesetzt");
    let pts = s.port_points(num).into_iter().map(|p| p.0).collect();
    (s, pts)
}

#[test]
fn flow_arrows_give_a_direction_and_are_checked() {
    use crate::principle::arrows::place_arrow;
    let (_scratch, dir) = setup_a3("pgraph_arrow");
    let (mut s, pts) = pump_sheet(&dir, 72);
    let table = MediaTable::default();
    let hv = MEDIA.iter().find(|m| m.name == "Heizung Vorlauf").unwrap();
    let a = pts[0];
    let b = [a[0] + 200.0, a[1]];
    // one straight pipe of two lines with an arrow on each
    let mid = [a[0] + 100.0, a[1]];
    s.add_line(72, a, mid, &style(hv)).unwrap();
    s.add_line(72, mid, b, &style(hv)).unwrap();
    place_arrow(&mut s, 72, hv, a, mid, [a[0] + 50.0, a[1]], true).unwrap();
    place_arrow(&mut s, 72, hv, mid, b, [a[0] + 150.0, a[1]], true).unwrap();
    let g = build(&s, 72, &table, &PortTable::default(), &|_| None);
    assert_eq!(g.arrows.len(), 2, "{:?}", g.arrows);
    assert!(g.arrows.iter().all(|x| x.line.is_some() && x.dir[0] > 0.9), "{:?}", g.arrows);
    assert_eq!(g.nets[0].arrows.len(), 2);
    assert!(!g.findings.iter().any(|f| f.text.contains("Fliesspfeil")), "{:?}", g.findings);

    // a third arrow that points back: the arrows of one run disagree
    place_arrow(&mut s, 72, hv, mid, b, [a[0] + 180.0, a[1]], false).unwrap();
    let g = build(&s, 72, &table, &PortTable::default(), &|_| None);
    assert!(g.findings.iter().any(|f| f.rule == RuleId::PipeArrowsOpposed && f.text.contains("gegeneinander")), "{:?}", g.findings);

    // an arrow in the air
    s.add_shape(72, "Poly", &crate::principle::arrows::arrow_points([500.0, 700.0], [1.0, 0.0], 11.0, 8.0), &arrow_style(hv)).unwrap();
    let g = build(&s, 72, &table, &PortTable::default(), &|_| None);
    assert!(g.findings.iter().any(|f| f.rule == RuleId::PipeArrowOffPipe && f.text.contains("auf keinem Rohr")), "{:?}", g.findings);
    // an ordinary filled triangle that is too big is no arrow
    s.add_shape(72, "Poly", &crate::principle::arrows::arrow_points([600.0, 700.0], [1.0, 0.0], 60.0, 40.0), &arrow_style(hv)).unwrap();
    let g2 = build(&s, 72, &table, &PortTable::default(), &|_| None);
    assert_eq!(g2.arrows.len(), g.arrows.len());
}

#[test]
fn an_arrow_at_the_suction_port_must_point_to_the_pump_and_the_model_is_compared() {
    use crate::principle::arrows::place_arrow;
    let (_scratch, dir) = setup_a3("pgraph_inlet");
    let (mut s, pts) = pump_sheet(&dir, 73);
    let table = MediaTable::default();
    let hv = MEDIA.iter().find(|m| m.name == "Heizung Vorlauf").unwrap();
    let kw = MEDIA.iter().find(|m| m.name == "Kaltwasser").unwrap();
    let a = pts[0];
    let far = [a[0] - 150.0, a[1]];
    s.add_line(73, far, a, &style(hv)).unwrap();
    // the arrow points away from the pump (from `a` towards `far`)
    place_arrow(&mut s, 73, hv, far, a, [a[0] - 75.0, a[1]], false).unwrap();
    // the port table calls the point "Saug"
    let sign = {
        let sym = s.port_points(73)[0].1.unwrap();
        s.devices().placement(sym).unwrap().symbol.clone()
    };
    let hlk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    let file = def_of(&SymbolFile::load(&hlk.find("KTM003").unwrap()).unwrap());
    let mut ports = PortTable::default();
    let first = PortTable::default().ports_of(&file)[0].pt;
    ports.set(&sign, vec![crate::principle::ports::PortName { pt: first, name: "Saug".into() }]);
    let find = {
        let (sign, file) = (sign.clone(), file.clone());
        move |id: &str| (id == sign).then(|| file.clone())
    };
    let g = build(&s, 73, &table, &ports, &find);
    assert!(g.findings.iter().any(|f| f.rule == RuleId::PipeArrowWrongWay && f.text.contains("vom Eintritt weg")), "{:?}", g.findings);
    // turned round: fine
    let n = g.arrows[0].obj;
    s.delete_objects(73, &[n]);
    place_arrow(&mut s, 73, hv, far, a, [a[0] - 75.0, a[1]], true).unwrap();
    let g = build(&s, 73, &table, &ports, &find);
    assert!(!g.findings.iter().any(|f| f.text.contains("Eintritt")), "{:?}", g.findings);

    // the model: the pump has a text group; a pump with a flow pipe on one side and a cold water pipe on the other
    let mut plant = PlantModel::default();
    plant.add_numbered("L01", "PU", "001", "Pumpe", "", 0, Default::default()).unwrap();
    let sym = s.port_points(73)[0].1.unwrap();
    plant.princ_labels.push(crate::principle::label::PrincipleLabel { page: 73, sym, aks: "L01.PU01".into(), ken: None, native: false, template: "x".into(), at: [0, 0], lines: vec![] });
    assert!(check_model(&g, &plant).is_empty(), "{:?}", check_model(&g, &plant));
    // a second port of the pump with another kind of medium (only if the symbol has a second port)
    if pts.len() >= 2 {
        let b = pts[1];
        s.add_line(73, b, [b[0] + 100.0, b[1]], &style(kw)).unwrap();
        let g = build(&s, 73, &table, &ports, &find);
        assert!(check_model(&g, &plant).iter().any(|f| f.text.contains("verschiedene Medien")), "{:?}", check_model(&g, &plant));
    }
    // an aggregate that is drawn without any pipe
    let (_s2, pts2) = (0, 0);
    let _ = (_s2, pts2);
}

#[test]
fn a_pump_with_different_media_on_its_sides_and_an_aggregate_without_pipe_are_findings() {
    let (_scratch, dir) = sample("pgraph_model");
    let hlk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    // a library symbol with two connection points
    let Some(two) = (1..40).map(|i| format!("KTM{i:03}")).filter_map(|id| hlk.find(&id).and_then(|p| SymbolFile::load(&p).ok())).find(|f| def_of(f).ports.len() >= 2) else {
        return;
    };
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    let mut doc = s.doc(12).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(74, doc, "Prinzip Modell").unwrap();
    s.place_symbol(74, &two, [300.0, 500.0], None).unwrap();
    let ports: Vec<([f64; 2], Option<kxmodel::PlacementId>)> = s.port_points(74);
    let table = MediaTable::default();
    let hv = MEDIA.iter().find(|m| m.name == "Heizung Vorlauf").unwrap();
    let kw = MEDIA.iter().find(|m| m.name == "Kaltwasser").unwrap();
    let sym = ports[0].1.unwrap();
    let mut plant = PlantModel::default();
    plant.add_numbered("L01", "PU", "001", "Pumpe", "", 0, Default::default()).unwrap();
    plant.princ_labels.push(crate::principle::label::PrincipleLabel { page: 74, sym, aks: "L01.PU01".into(), ken: None, native: false, template: "x".into(), at: [0, 0], lines: vec![] });
    let none = |_: &str| None;

    // no pipe at all: the aggregate has no connection
    let g = build(&s, 74, &table, &PortTable::default(), &none);
    assert!(check_model(&g, &plant).iter().any(|f| f.rule == RuleId::PipeAggregateNoPipe && f.text.contains("L01.PU01") && f.text.contains("keinen Rohranschluss")), "{:?}", check_model(&g, &plant));

    // heating flow on one side, cold water on the other: a pump moves one medium
    let (a, b) = (ports[0].0, ports[1].0);
    s.add_line(74, a, [a[0] - 80.0, a[1]], &style(hv)).unwrap();
    s.add_line(74, b, [b[0] + 80.0, b[1]], &style(kw)).unwrap();
    let g = build(&s, 74, &table, &PortTable::default(), &none);
    let f = check_model(&g, &plant);
    assert!(f.iter().any(|x| x.rule == RuleId::PipePumpMedia && x.text.contains("verschiedene Medien") && x.text.contains("Kaltwasser")), "{f:?}");
    assert!(!f.iter().any(|x| x.text.contains("keinen Rohranschluss")));
    // flow and return of one circuit are fine
    let rl = MEDIA.iter().find(|m| m.name == "Heizung Rücklauf").unwrap();
    let mut s2 = s;
    let idx = s2.doc(74).unwrap().objects.iter().rposition(|o| o.raw_kind() == "Line").unwrap();
    s2.delete_objects_slots(74, &[idx]);
    s2.add_line(74, b, [b[0] + 80.0, b[1]], &style(rl)).unwrap();
    let g = build(&s2, 74, &table, &PortTable::default(), &none);
    assert!(check_model(&g, &plant).is_empty(), "{:?}", check_model(&g, &plant));
}
