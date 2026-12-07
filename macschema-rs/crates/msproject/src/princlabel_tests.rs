//! Text groups at principle symbols on a real sheet (copy of the sample project).

use super::*;
use crate::testutil::{setup, vendor, Scratch};
use msformat::library::{Library, SymbolFile};
use std::collections::BTreeMap;

struct Rig {
    s: Session,
    plant: PlantModel,
    articles: Vec<Article>,
    pump: kxmodel::PlacementId,
    sensor: kxmodel::PlacementId,
    /// index of the electrical sensor's Symb object, to give it an AKS later
    dev: Vec<kxmodel::ElementId>,
    _scratch: Scratch,
}

fn texts(s: &Session) -> Vec<(String, [f64; 2])> {
    let d = s.doc(50).unwrap();
    d.objects.iter().filter(|o| o.raw_kind() == "Text" && o.raw_int("sym").is_none()).filter_map(|o| Some((o.text()?, [o.raw_nums("rect")?[0], o.raw_nums("rect")?[1]]))).collect()
}

fn text_at(s: &Session, label: &str) -> Option<[f64; 2]> {
    texts(s).into_iter().find(|t| t.0 == label).map(|t| t.1)
}

fn sym_of(s: &Session, range: Vec<kxmodel::ElementId>) -> kxmodel::PlacementId {
    let d = s.doc(50).unwrap();
    d.objs(&range).into_iter().find_map(|o| (o.raw_kind() == "Symb").then(|| o.raw_int("sym")).flatten()).map(msformat::devices::placement_id).unwrap()
}

fn rig(name: &str) -> Option<Rig> {
    let (scratch, dir) = setup(&format!("princlabel-{name}"))?;
    let hlk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    let elk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/Elektrotechnik.ewl"));
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    let mut doc = s.doc(12).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(50, doc, "Prinzip").unwrap();
    let load = |l: &Library, id: &str| SymbolFile::load(&l.find(id).unwrap()).unwrap();
    let r = s.place_symbol(50, &load(&hlk, "KTM003"), [300.0, 600.0], None).unwrap();
    let pump = sym_of(&s, r);
    let r = s.place_symbol(50, &load(&hlk, "KTB002"), [300.0, 800.0], None).unwrap();
    let sensor = sym_of(&s, r);
    // the electrical sensor of the same aggregate, without AKS and article for now
    let dev = s.place_symbol(50, &load(&elk, "ETR016"), [700.0, 400.0], None).unwrap();
    let mut plant = PlantModel::default();
    plant.add_numbered("L01", "PU", "001", "Heizgruppenpumpe", "", 0, BTreeMap::new()).unwrap();
    plant.add_numbered("L01", "TF", "021", "Vorlauffühler", "", 0, BTreeMap::new()).unwrap();
    let articles = vec![Article { group: "RNTC".into(), typ: "NTC10".into(), name: "Fühler NTC 10k".into(), maker: "Siemens".into(), fields: vec![] }];
    Some(Rig { s, plant, articles, pump, sensor, dev, _scratch: scratch })
}

fn chan(r: &mut Rig) -> ChanReport {
    let pot = r.s.potentials().unwrap();
    r.s.channel_report_with(&pot, &AksRule::default())
}

fn make(r: &mut Rig, pump: bool, aks: &str) -> PrincipleLabel {
    let sym = if pump { r.pump } else { r.sensor };
    let c = chan(r);
    let vals = values_for(&r.s, &r.plant, &c, &r.articles, aks);
    create(&mut r.s, 50, sym, aks, &starter_template(), &vals).unwrap()
}

fn follow_now(r: &mut Rig, labels: &mut [PrincipleLabel], renames: &[(String, String)]) -> FollowReport {
    let c = chan(r);
    let vals = collect_values(&r.s, &r.plant, &c, &r.articles, labels, renames);
    follow(&mut r.s, labels, &[starter_template()], &vals, renames)
}

/// Sets a field of the electrical sensor (`sTx1` = AKS, `sTyp` = article).
fn set_field(r: &mut Rig, kind: &str, text: &str) {
    let idx = r.dev.iter().copied().find(|i| r.s.doc(50).unwrap().obj(*i).unwrap().raw_kind() == kind).unwrap();
    r.s.set_object_text(50, idx, text);
}

#[test]
fn the_group_is_made_beside_the_symbol_and_skips_what_has_no_value() {
    let Some(mut r) = rig("t1") else { return };
    let label = make(&mut r, true, "L01.PU01");
    assert_eq!(label.lines.len(), 4);
    assert_eq!(label.lines.iter().filter(|l| !l.text.is_empty()).count(), 2, "AKS and name; no BMK, no article yet");
    let p0 = text_at(&r.s, "L01.PU01").unwrap();
    let p1 = text_at(&r.s, "Heizgruppenpumpe").unwrap();
    assert!(p0[0] > 300.0, "beside the symbol: {p0:?}");
    assert!(p0[1] > p1[1] && (p0[0] - p1[0]).abs() < 0.01, "the AKS above the name, same left edge");
    assert!(create(&mut r.s, 50, r.pump, "  ", &starter_template(), &HashMap::new()).is_err(), "no AKS, no group");
    assert!(create(&mut r.s, 50, msformat::devices::placement_id(9999), "L01.X01", &starter_template(), &HashMap::new()).is_err(), "no such symbol");
}

#[test]
fn lines_follow_the_values_but_never_a_typed_text() {
    let Some(mut r) = rig("t2") else { return };
    let mut labels = vec![make(&mut r, true, "L01.PU01")];
    let rep = follow_now(&mut r, &mut labels, &[]);
    assert_eq!((rep.changed, rep.notes.len()), (0, 0), "nothing to do right after making it: {rep:?}");
    // the aggregate is renamed in the model → the line follows
    r.plant.aggregates[0].name = "Ladepumpe".into();
    let rep = follow_now(&mut r, &mut labels, &[]);
    assert_eq!(rep.changed, 1);
    assert!(text_at(&r.s, "Ladepumpe").is_some() && text_at(&r.s, "Heizgruppenpumpe").is_none());
    // someone types over the line: later renames leave it alone
    let idx = r.s.doc(50).unwrap().objects.iter().position(|o| o.text().as_deref() == Some("Ladepumpe")).unwrap();
    r.s.set_object_text_slots(50, idx, "Nordpumpe");
    r.plant.aggregates[0].name = "Zubringerpumpe".into();
    let rep = follow_now(&mut r, &mut labels, &[]);
    assert_eq!(rep.changed, 0, "{rep:?}");
    assert!(text_at(&r.s, "Nordpumpe").is_some() && text_at(&r.s, "Zubringerpumpe").is_none());
}

#[test]
fn the_group_moves_with_the_symbol_and_lines_that_were_moved_away_are_let_go() {
    let Some(mut r) = rig("t3") else { return };
    let mut labels = vec![make(&mut r, true, "L01.PU01")];
    let before = text_at(&r.s, "L01.PU01").unwrap();
    // move the symbol (with its group of objects)
    let idx = r.s.doc(50).unwrap().objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(r.pump)).unwrap();
    let all = r.s.expand_groups_slots(50, &[idx]);
    r.s.move_objects_slots(50, &all, 50.0, -20.0);
    let rep = follow_now(&mut r, &mut labels, &[]);
    assert_eq!(rep.changed, 2, "{rep:?}");
    let after = text_at(&r.s, "L01.PU01").unwrap();
    assert_eq!([after[0] - before[0], after[1] - before[1]], [50.0, -20.0]);
    assert_eq!(follow_now(&mut r, &mut labels, &[]), FollowReport::default(), "second run: nothing");
    // undo of the move: symbol and texts are back, the record still says "moved"
    let idx = r.s.doc(50).unwrap().objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(r.pump)).unwrap();
    let all = r.s.expand_groups_slots(50, &[idx]);
    r.s.move_objects_slots(50, &all, -50.0, 20.0);
    let t = r.s.doc(50).unwrap().objects.iter().position(|o| o.text().as_deref() == Some("L01.PU01")).unwrap();
    r.s.move_objects_slots(50, &[t], -50.0, 20.0);
    let t2 = r.s.doc(50).unwrap().objects.iter().position(|o| o.text().as_deref() == Some("Heizgruppenpumpe")).unwrap();
    r.s.move_objects_slots(50, &[t2], -50.0, 20.0);
    let rep = follow_now(&mut r, &mut labels, &[]);
    assert_eq!((rep.changed, rep.notes.len()), (0, 0), "a consistent state after undo is accepted: {rep:?}");
    assert_eq!(text_at(&r.s, "L01.PU01").unwrap(), before);
    // a line the person moved away on his own is let go, the other keeps following
    let t = r.s.doc(50).unwrap().objects.iter().position(|o| o.text().as_deref() == Some("Heizgruppenpumpe")).unwrap();
    r.s.move_objects_slots(50, &[t], 0.0, 100.0);
    let rep = follow_now(&mut r, &mut labels, &[]);
    assert_eq!(rep.notes.len(), 1, "{rep:?}");
    assert!(rep.notes[0].contains("Heizgruppenpumpe"));
    r.plant.aggregates[0].name = "Ladepumpe".into();
    follow_now(&mut r, &mut labels, &[]);
    assert!(text_at(&r.s, "Heizgruppenpumpe").is_some(), "the moved line is not touched any more");
}

#[test]
fn bmk_and_article_appear_when_the_electrical_device_gets_its_aks() {
    let Some(mut r) = rig("t4") else { return };
    let mut labels = vec![make(&mut r, false, "L01.TF21")];
    assert_eq!(labels[0].lines.iter().filter(|l| !l.text.is_empty()).count(), 2);
    // the electrical sensor gets the AKS and an article: BMK and article name come to the diagram
    set_field(&mut r, "sTx1", "L01.TF21");
    set_field(&mut r, "sTyp", "NTC10");
    let rep = follow_now(&mut r, &mut labels, &[]);
    assert_eq!(rep.changed, 2, "BMK with the reference to the schematic in one line, article name: {rep:?}");
    assert!(text_at(&r.s, "Fühler NTC 10k").is_some());
    let bmk = texts(&r.s).into_iter().find(|t| t.0.starts_with('-') && t.0 != "-");
    assert!(bmk.is_some(), "the BMK of the electrical sensor: {:?}", texts(&r.s));
    // order of the lines: AKS, name, BMK, article, each lower than the one before
    let ys: Vec<f64> = ["L01.TF21", "Vorlauffühler", bmk.unwrap().0.as_str(), "Fühler NTC 10k"].iter().map(|t| text_at(&r.s, t).unwrap()[1]).collect();
    assert!(ys.windows(2).all(|w| w[0] > w[1]), "{ys:?}");
}

#[test]
fn an_aks_rename_moves_the_group_to_the_new_aggregate_and_undo_is_accepted() {
    let Some(mut r) = rig("t5") else { return };
    let mut labels = vec![make(&mut r, true, "L01.PU01")];
    // the AKS of the pump changes to L01.TF21 (its text was rewritten by the follow of the free texts)
    let idx = r.s.doc(50).unwrap().objects.iter().position(|o| o.text().as_deref() == Some("L01.PU01")).unwrap();
    r.s.set_object_text_slots(50, idx, "L01.TF21");
    let rep = follow_now(&mut r, &mut labels, &[("L01.PU01".into(), "L01.TF21".into())]);
    assert_eq!(labels[0].aks, "L01.TF21");
    assert_eq!(rep.changed, 1, "the name line follows the new aggregate: {rep:?}");
    assert!(text_at(&r.s, "Vorlauffühler").is_some());
    // undo: the sheet goes back one step, the record has the newer text; the older one is recognised
    let snap_text = |r: &Rig| texts(&r.s).iter().map(|t| t.0.clone()).collect::<Vec<_>>();
    let idx = r.s.doc(50).unwrap().objects.iter().position(|o| o.text().as_deref() == Some("Vorlauffühler")).unwrap();
    r.s.set_object_text_slots(50, idx, "Heizgruppenpumpe");
    labels[0].aks = "L01.PU01".into();
    let rep = follow_now(&mut r, &mut labels, &[]);
    assert!(snap_text(&r).contains(&"Heizgruppenpumpe".to_string()), "{:?} {rep:?}", snap_text(&r));
}

#[test]
fn removing_and_a_missing_symbol() {
    let Some(mut r) = rig("t6") else { return };
    let mut labels = vec![make(&mut r, true, "L01.PU01")];
    let n = texts(&r.s).len();
    assert_eq!(remove(&mut r.s, &labels[0]), 2);
    assert_eq!(texts(&r.s).len(), n - 2);
    // a group whose symbol was deleted is reported, nothing else happens
    let mut labels2 = vec![make(&mut r, true, "L01.PU01")];
    let idx = r.s.doc(50).unwrap().objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(r.pump)).unwrap();
    r.s.delete_objects_slots(50, &[idx]);
    let rep = follow_now(&mut r, &mut labels2, &[]);
    assert_eq!((rep.changed, rep.notes.len()), (0, 1), "{rep:?}");
    labels.clear();
}

#[test]
fn principle_symbols_are_recognised_by_kind_and_connection_points() {
    let hlk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    let elk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/Elektrotechnik.ewl"));
    let fluid = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/Hydraulik-Pneumatik.ewl"));
    if !hlk.root.exists() {
        return;
    }
    let load = |l: &Library, id: &str| SymbolFile::load(&l.find(id).unwrap()).unwrap();
    assert!(is_principle_symbol(&load(&hlk, "KTY003")), "three-way valve: no kind, three sPnt");
    assert!(is_principle_symbol(&load(&hlk, "KTM003")), "pump: one sPnt is enough");
    assert!(!is_principle_symbol(&load(&elk, "ETR016")), "an electrical sensor has a kind");
    assert!(!is_principle_symbol(&load(&fluid, "FT1001")), "no kind but no connection points: not asked");
    // the company principle symbols
    for (_, spec) in crate::principle::symbols() {
        let f = SymbolFile::parse(&msformat::symwrite::symbol_bytes(&spec)).unwrap();
        assert!(is_principle_symbol(&f), "{}", spec.id);
    }
}

#[test]
fn templates_are_picked_by_symbol_and_old_records_still_read() {
    let general = starter_template();
    let pumps = PrincipleTemplate { name: "Pumpen".into(), applies: vec!["FHP001".into(), "Pumpe".into()], lines: vec!["{aks}".into()], size: 12.0, side: Side::Below };
    let tpls = vec![pumps.clone(), general.clone()];
    // by id prefix and by a word of the name, case does not matter
    assert_eq!(pick_template(&tpls, "FHP001", "Pumpe").unwrap().name, "Pumpen");
    assert_eq!(pick_template(&tpls, "KTM003", "Doppelpumpe").unwrap().name, "Pumpen", "a word of the name");
    assert_eq!(pick_template(&tpls, "FHP002", "Absperrarmatur").unwrap().name, "Prinzip-Symbol", "the general one");
    // without a general template the first one is the fallback; no templates, no pick
    assert_eq!(pick_template(std::slice::from_ref(&pumps), "FHP002", "Absperrarmatur").unwrap().name, "Pumpen");
    assert!(pick_template(&[], "X", "Y").is_none());
    // a record written before templates had names reads, and a template without applies/side reads
    let old = r#"{"page":50,"sym":3,"aks":"L01.PU01","at":[3000,6000],"lines":[{"text":"L01.PU01","rel":[100,20],"size":100}]}"#;
    let l: PrincipleLabel = serde_json::from_str(old).unwrap();
    assert_eq!((l.template.as_str(), l.lines[0].prev.as_str()), ("", ""));
    let t: PrincipleTemplate = serde_json::from_str(r#"{"name":"X","lines":["{aks}"],"size":10.0}"#).unwrap();
    assert_eq!((t.applies.len(), t.side), (0, Side::Right));
    // the name is stored only when there is one
    assert!(!serde_json::to_string(&l).unwrap().contains("template"));
}

#[test]
fn the_side_decides_where_the_group_stands_and_a_group_keeps_its_template() {
    let Some(mut r) = rig("t7") else { return };
    let c = chan(&mut r);
    let vals = values_for(&r.s, &r.plant, &c, &r.articles, "L01.PU01");
    let (_, rect) = symb_geometry(&r.s, 50, r.pump).unwrap();
    let mk = |side: Side, name: &str| PrincipleTemplate { name: name.into(), applies: vec![], lines: vec!["{aks}".into(), "{aggregat.name}".into()], size: 10.0, side };
    let right = create(&mut r.s, 50, r.pump, "L01.PU01", &mk(Side::Right, "R"), &vals).unwrap();
    let below = create(&mut r.s, 50, r.pump, "L01.PU01", &mk(Side::Below, "U"), &vals).unwrap();
    let left = create(&mut r.s, 50, r.pump, "L01.PU01", &mk(Side::Left, "L"), &vals).unwrap();
    let origin = [pt(right.at[0]), pt(right.at[1])];
    let first = |l: &PrincipleLabel| [origin[0] + pt(l.lines[0].rel[0]), origin[1] + pt(l.lines[0].rel[1])];
    assert!(first(&right)[0] > rect[0] + rect[2], "right of the symbol");
    assert!(first(&left)[0] < rect[0], "left of the symbol");
    assert!(first(&below)[1] < rect[1] && (first(&below)[0] - rect[0]).abs() < 0.01, "below, at its left edge");
    assert_eq!((right.template.as_str(), below.template.as_str()), ("R", "U"));
    // a group follows the template it was made with, not the first of the list
    let other = PrincipleTemplate { name: "Anders".into(), lines: vec!["{aggregat.name}".into(), "{aks}".into()], ..mk(Side::Right, "Anders") };
    let mut labels = vec![right];
    r.plant.aggregates[0].name = "Ladepumpe".into();
    let c = chan(&mut r);
    let vals = collect_values(&r.s, &r.plant, &c, &r.articles, &labels, &[]);
    let rep = follow(&mut r.s, &mut labels, &[other, mk(Side::Right, "R")], &vals, &[]);
    assert_eq!(rep.changed, 1, "the name line of template R follows, template 'Anders' is not used: {rep:?}");
    assert!(text_at(&r.s, "Ladepumpe").is_some());
}

#[test]
fn the_company_profile_keeps_the_group_templates() {
    use crate::firma::CompanyProfile;
    let dir = std::env::temp_dir().join(format!("msproject-ptpl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // nothing saved: no templates of its own, the starter one applies
    assert!(CompanyProfile::load(&dir).is_none() || CompanyProfile::load(&dir).unwrap().princ_templates.is_none());
    let cp = CompanyProfile {
        princ_templates: Some(vec![PrincipleTemplate { name: "Pumpen".into(), applies: vec!["FHP001".into()], lines: vec!["{aks}".into(), "{aggregat.name}".into()], size: 12.0, side: Side::Below }]),
        ..Default::default()
    };
    cp.save(&dir).unwrap();
    let back = CompanyProfile::load(&dir).unwrap();
    assert_eq!(back.princ_templates, cp.princ_templates);
    // a profile written before the templates existed reads with `None`
    let old = CompanyProfile { princ_templates: None, ..Default::default() };
    old.save(&dir).unwrap();
    let text = std::fs::read_to_string(dir.join(crate::firma::FILE)).unwrap();
    assert!(!text.contains("princ_templates"), "not written when there is none");
    assert!(CompanyProfile::load(&dir).unwrap().princ_templates.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_symbol_without_aggregate_gets_a_placeholder_group_that_the_real_one_replaces() {
    let Some(mut r) = rig("placeholder") else { return };
    let tpl = starter_template();
    let label = create_placeholder(&mut r.s, 50, r.pump, &tpl, "Pumpe").unwrap();
    assert_eq!(label.aks, "", "the record has no AKS");
    assert!(text_at(&r.s, "AKS?").is_some() && text_at(&r.s, "Pumpe").is_some(), "{:?}", texts(&r.s));
    // it follows nothing but the symbol: no value is written into it
    let mut labels = vec![label.clone()];
    let rep = follow_now(&mut r, &mut labels, &[]);
    assert_eq!(rep, FollowReport::default());
    assert!(text_at(&r.s, "AKS?").is_some());
    // the symbol moves: the group moves with it
    let before = text_at(&r.s, "AKS?").unwrap();
    let group: Vec<usize> = {
        let d = r.s.doc(50).unwrap();
        let (a, b) = d.group_of(d.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(r.pump)).unwrap()).unwrap();
        (a..=b).collect()
    };
    r.s.move_objects_slots(50, &group, 40.0, 25.0);
    let rep = follow_now(&mut r, &mut labels, &[]);
    assert!(rep.changed >= 1, "{rep:?}");
    let after = text_at(&r.s, "AKS?").unwrap();
    assert!((after[0] - before[0] - 40.0).abs() < 0.2 && (after[1] - before[1] - 25.0).abs() < 0.2, "{before:?} → {after:?}");
    // an aggregate is assigned: the placeholder goes, the real group stands
    assert!(remove(&mut r.s, &labels[0]) >= 2);
    assert!(text_at(&r.s, "AKS?").is_none());
    let real = make(&mut r, true, "L01.PU01");
    assert_eq!(real.aks, "L01.PU01");
    assert!(text_at(&r.s, "L01.PU01").is_some() && text_at(&r.s, "Heizgruppenpumpe").is_some(), "{:?}", texts(&r.s));
}

#[test]
fn the_group_stays_clear_of_the_pipes() {
    let Some(mut r) = rig("pipes") else { return };
    // a company pump: connection points at the middle of the left and right edge
    let (_, spec) = crate::principle::symbols().into_iter().find(|(_, sp)| sp.id == "FHP001").unwrap();
    let file = SymbolFile::parse(&msformat::symwrite::symbol_bytes(&spec)).unwrap();
    let range = r.s.place_symbol(50, &file, [500.0, 300.0], None).unwrap();
    let sym = sym_of(&r.s, range);
    // right was asked: a pipe leaves there, so the group goes above
    let t = clear_of_pipes(&r.s, 50, sym, &starter_template());
    assert_eq!(t.side, Side::Above);
    let left = PrincipleTemplate { side: Side::Left, ..starter_template() };
    assert_eq!(clear_of_pipes(&r.s, 50, sym, &left).side, Side::Above);
    // below is free for this symbol: that stays
    let below = PrincipleTemplate { side: Side::Below, ..starter_template() };
    assert_eq!(clear_of_pipes(&r.s, 50, sym, &below).side, Side::Below);
    // the group above stands over the symbol's frame, not beside it
    let c = chan(&mut r);
    let vals = values_for(&r.s, &r.plant, &c, &r.articles, "L01.PU01");
    let label = create(&mut r.s, 50, sym, "L01.PU01", &t, &vals).unwrap();
    let (_, rect) = symb_geometry(&r.s, 50, sym).unwrap();
    let first = text_at(&r.s, "L01.PU01").unwrap();
    assert!(first[1] >= rect[1] + rect[3], "above the frame: text at {first:?}, frame {rect:?}");
    assert!(first[0] >= rect[0] - 1.0 && first[0] <= rect[0] + rect[2], "{first:?} {rect:?}");
    assert!(!label.lines.is_empty());
}

#[test]
fn the_group_says_where_the_electrical_device_stands() {
    let Some(mut r) = rig("xref") else { return };
    let c = chan(&mut r);
    let v = values_for(&r.s, &r.plant, &c, &r.articles, "L01.PU01");
    assert!(!v.contains_key("verweis.elektro"), "no electrical device yet");
    // the electrical sensor gets the AKS of the aggregate
    set_field(&mut r, "sTx1", "L01.PU01");
    let c = chan(&mut r);
    let v = values_for(&r.s, &r.plant, &c, &r.articles, "L01.PU01");
    let v = v.get("verweis.elektro").cloned().unwrap_or_default();
    assert!(v.starts_with("/50."), "sheet 50, then the column (IEC 61082, ASCII for the PDF): {v:?}");
    // the starter template has the line: it shows in the group
    let label = make(&mut r, true, "L01.PU01");
    assert!(label.lines.iter().any(|l| l.text.starts_with('-') && l.text.contains(" /50.")), "BMK and reference in one line: {:?}", label.lines);
}
