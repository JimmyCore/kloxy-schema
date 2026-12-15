//! The principle commands on a kloxy project: the answers, the sheets and the plant model, one undo step each. The project is
//! the sample opened as its kloxy twin.

use kxcatalog::{Author, Catalog};
use kxcore::symbols::SymbolBook;
use kxcore::{exec, exec_arg, CommandOut, Workspace};
use kxmodel::PlacementId;

/// The principle sheet of the sample.
const PAGE: i64 = 100;

/// The sample as a kloxy project.
fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("prk-{tag}"));
    let k = Workspace::open(p.path());
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    (k, p)
}

/// Catalog with the 18 start units: the folder to hold and the command argument.
fn catalog(tag: &str) -> (kxtest::Temp, String) {
    let temp = kxtest::Temp::new(&format!("prk-cat-{tag}"));
    let dir = temp.join("katalog");
    assert_eq!(Catalog::init_with_seed(&dir, &Author("Test".into())).unwrap(), 18);
    let arg = format!("katalog={}", dir.display());
    (temp, arg)
}

/// The principle symbols (pump FHP001 ...) as a library the workspace knows.
fn with_symbols(w: &mut Workspace, tag: &str) -> kxtest::Temp {
    let temp = kxtest::Temp::new(&format!("prk-lib-{tag}"));
    let group = kxewf::symwrite::GroupSpec { code: "P".into(), name: "Prinzip".into(), symbols: kxsdk::library::principle::symbols().into_iter().map(|(i, s)| (i.to_string(), s)).collect() };
    let root = kxewf::symwrite::write_library(temp.path(), "Firma HLK", ("FH", "HLK"), &[group]).unwrap();
    w.doc.book = SymbolBook::load(std::slice::from_ref(&root));
    temp
}

/// Runs a command with its argument.
fn run(w: &mut Workspace, cmd: &str, arg: &str) -> CommandOut {
    exec_arg(w, cmd, Some(arg))
}

/// What the sheets show: drawing order and the text of every free text and device field.
fn shown(w: &Workspace) -> Vec<(i64, Vec<kxmodel::ElementId>, Vec<String>)> {
    w.doc
        .page_nums()
        .into_iter()
        .map(|n| {
            let m = w.doc.model(n).unwrap();
            let texts = m.dev_texts().map(|t| t.text.clone()).chain(m.texts.iter().map(|t| t.text.clone())).collect();
            (n, m.order.clone(), texts)
        })
        .collect()
}

/// A free spot beside the drawing of the principle sheet.
fn free_spot(w: &Workspace) -> [f64; 2] {
    let m = w.doc.model(PAGE).unwrap();
    let mut b = [f64::MAX, f64::MAX];
    for id in m.order.iter().filter(|id| !m.form.contains(id)) {
        if let Some(r) = w.doc.obj_rect(PAGE, *id) {
            b = [b[0].min(r[0]), b[1].min(r[1])];
        }
    }
    [b[0] - 200.0, b[1] - 150.0]
}

#[test]
fn a_unit_with_title_symbol_label_and_marks_is_made_in_one_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("agg");
    let (_lib, (_cat, ca)) = (with_symbols(&mut k, "agg"), catalog("agg"));
    let start = shown(&k);
    let plant0 = k.doc.plant_model().cloned().unwrap();
    // errors leave nothing behind
    for arg in [format!("typ=ZZ;blatt={PAGE}"), format!("typ=PU;blatt={PAGE};symbol=FHP001"), format!("typ=PU;blatt={PAGE};spalte=99"), "typ=PU;symbol=FHP001;x=0;y=0".to_string()] {
        let r = run(&mut k, "pr.aggregate", &format!("{arg};{ca}"));
        assert!(!r.ok, "{arg}: {}", r.message);
    }
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo);
    // title only, then symbol with label and data points
    let r = run(&mut k, "pr.aggregate", &format!("typ=PU;name=Pumpe Nord;anlage=L01;blatt=105;spalte=2;{ca}"));
    assert!(r.ok && r.changed.contains(&105), "{}", r.message);
    let at = free_spot(&k);
    let r = run(&mut k, "pr.aggregate", &format!("typ=PU;nummer=9;name=Pumpe Sued;blatt={PAGE};spalte=1;symbol=FHP001;x={};y={};aks=L01.PU009;datenpunkte=ja;{ca}", at[0], at[1]));
    assert!(r.ok && r.message.contains("Beschriftung L01.PU009") && r.message.contains("4 Datenpunkte"), "{}", r.message);
    let plant = k.doc.plant_model().unwrap();
    assert_eq!(plant.aggregates.len(), plant0.aggregates.len() + 2);
    assert_eq!((plant.princ_labels.len(), plant.dp_marks.len()), (plant0.princ_labels.len() + 1, plant0.dp_marks.len() + 1));
    // each unit is one undo step, the model goes back with the sheet
    for _ in 0..2 {
        assert!(exec(&mut k, "edit.undo").ok);
    }
    assert_eq!(shown(&k), start);
    let back = k.doc.plant_model().unwrap();
    assert_eq!((&back.aggregates, &back.princ_labels, &back.dp_marks), (&plant0.aggregates, &plant0.princ_labels, &plant0.dp_marks), "the model goes back with the step");
    assert!(!k.flags().can_undo);
    for _ in 0..2 {
        assert!(exec(&mut k, "edit.redo").ok);
    }
    assert_eq!(k.doc.plant_model().unwrap().aggregates.len(), plant0.aggregates.len() + 2);
}

#[test]
fn a_company_macro_goes_under_the_title_in_one_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("agg-macro");
    let (_cat, ca) = catalog("agg-macro");
    // the motor of sheet 102 as a macro
    let motor = k.doc.model(102).unwrap().devices.iter().find(|d| d.tag() == "-102M2").expect("motor -102M2").members.clone();
    k.select_ids(102, motor);
    let macros = kxtest::Temp::new("prk-macros");
    assert!(kxcore::insert::save_objects(&mut k, macros.path(), "Motor", false).ok);
    k.view.clear_selection();
    let file = macros.join("Motor.kxd");
    let r = run(&mut k, "pr.aggregate", &format!("typ=PU;anlage=L01;blatt=105;spalte=6;makro={};{ca}", file.display()));
    assert!(r.ok && r.changed.contains(&105) && r.message.contains("Makro eingesetzt"), "{}", r.message);
    let tags: Vec<String> = k.doc.model(105).unwrap().devices.iter().map(|d| d.tag()).filter(|t| !t.is_empty()).collect();
    assert!(!tags.is_empty() && !tags.contains(&"-102M2".to_string()), "the copy gets a tag of its own: {tags:?}");
    assert!(exec(&mut k, "edit.undo").ok && !k.flags().can_undo, "title and macro are one step");
}

#[test]
fn data_points_are_shown_and_hidden() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("dp");
    let (_lib, (_cat, ca)) = (with_symbols(&mut k, "dp"), catalog("dp"));
    // a unit with symbol and label, without data points
    let at = free_spot(&k);
    let r = run(&mut k, "pr.aggregate", &format!("typ=PU;nummer=9;blatt={PAGE};symbol=FHP001;x={};y={};aks=L01.PU009;{ca}", at[0], at[1]));
    assert!(r.ok && !r.message.contains("Datenpunkte"), "{}", r.message);
    let plant = k.doc.plant_model().unwrap();
    let (sym, aks) = plant.princ_labels.iter().find(|l| l.aks == "L01.PU009").map(|l| (l.sym, l.aks.clone())).expect("the new label");
    let marked = |w: &Workspace| w.doc.plant_model().unwrap().dp_marks.iter().any(|d| d.sym == sym);
    assert!(!marked(&k));
    for arg in ["aktion=tanzen".to_string(), format!("blatt={PAGE};symbol=99999;{ca}"), format!("aks=L01.XX999;blatt={PAGE};symbol={sym};{ca}")] {
        assert!(!run(&mut k, "pr.datapoint", &arg).ok, "{arg}");
    }
    let r = run(&mut k, "pr.datapoint", &format!("ausblenden;blatt={PAGE};symbol={sym};{ca}"));
    assert!(r.ok && r.message.contains("keine Datenpunkte") && r.changed.is_empty(), "{}", r.message);
    let before = shown(&k);
    let r = run(&mut k, "pr.datapoint", &format!("zeigen;blatt={PAGE};symbol={sym};aks={aks};{ca}"));
    assert!(r.ok && r.changed.contains(&PAGE) && r.message.contains("4 Kreise"), "{}", r.message);
    assert!(marked(&k));
    assert_ne!(shown(&k), before);
    let r = run(&mut k, "pr.datapoint", &format!("zeigen;blatt={PAGE};symbol={sym};{ca}"));
    assert!(r.ok && r.message.contains("schon") && r.changed.is_empty(), "{}", r.message);
    // the selection gives the symbol, a toggle hides the marks again
    let element = k.doc.model(PAGE).unwrap().devices.iter().find(|d| d.placement == Some(sym)).expect("the symbol").symbol;
    k.select_ids(PAGE, [element]);
    let r = run(&mut k, "pr.datapoint", &ca);
    assert!(r.ok && r.message.contains("ausgeblendet"), "{}", r.message);
    assert_eq!(shown(&k), before);
    assert!(exec(&mut k, "edit.undo").ok);
    assert!(marked(&k));
}

#[test]
fn units_are_renamed_and_reconciled() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("rename");
    let (_cat, ca) = catalog("rename");
    let r = run(&mut k, "pr.reconcile", &ca);
    assert!(r.ok, "{}", r.message);
    // a unit gets its column title, then a new number and name; the title follows
    let r = run(&mut k, "pr.aggregate", &format!("typ=PU;name=Pumpe;anlage=L01;blatt=105;spalte=1;{ca}"));
    assert!(r.ok, "{}", r.message);
    let id = k.doc.plant_model().unwrap().aggregates.last().unwrap().id;
    let r = run(&mut k, "pr.rename", &format!("id={id};nummer=7;name=Ladepumpe"));
    assert!(r.ok && r.message.contains("Umbenannt"), "{}", r.message);
    let titles = kxsdk::plant::sheets::page_functions(k.doc.store().unwrap(), 105);
    assert!(titles.iter().any(|t| t.title == "PU007 Ladepumpe"), "{titles:?}");
    for arg in ["id=9999;nummer=1".to_string(), format!("id={id};nummer=abc"), "nummer=3".to_string()] {
        assert!(!run(&mut k, "pr.rename", &arg).ok, "{arg}");
    }
    // the model goes back and forth with the step
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(k.doc.plant_model().unwrap().get(id).map(|a| (a.num.as_str(), a.name.as_str())), Some(("001", "Pumpe")));
    assert!(exec(&mut k, "edit.redo").ok);
    assert_eq!(k.doc.plant_model().unwrap().get(id).map(|a| (a.num.as_str(), a.name.as_str())), Some(("007", "Ladepumpe")));
    // the reconciliation: check, reset the titles to the model, take a unit out
    for arg in [
        format!("aktion=pruefen;{ca}"),
        format!("aktion=zuruecksetzen;id={id};{ca}"),
        format!("aktion=gesehen;id={id};{ca}"),
        format!("aktion=entfernen;id={id}"),
        format!("aktion=entfernen;id={id}"),
        format!("aktion=alle_uebernehmen;{ca}"),
    ] {
        let r = run(&mut k, "pr.reconcile", &arg);
        assert!(!r.message.is_empty(), "{arg}");
    }
    assert!(k.doc.plant_model().unwrap().get(id).is_none(), "the unit taken out stays out");
}

#[test]
fn a_typical_is_placed_in_one_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("typical");
    let at = free_spot(&k);
    let id = kxsdk::principle::typical::all().first().expect("a typical").id;
    let start = shown(&k);
    for arg in [format!("typ=NIX;blatt={PAGE}"), format!("typ={id};blatt=102;anlage=L01"), format!("typ={id};blatt={PAGE};x=abc;y=1;anlage=L01")] {
        assert!(!run(&mut k, "pr.typical", &arg).ok, "{arg}");
    }
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo);
    let r = run(&mut k, "pr.typical", &format!("typ={id};blatt={PAGE};anlage=L01;x={};y={}", at[0], at[1]));
    assert!(r.ok && r.changed.contains(&PAGE), "{}", r.message);
    assert_ne!(shown(&k), start);
    // the tool places it by a click, like the command
    assert!(exec_arg(&mut k, "tool.typical", Some(&format!("{id};anlage=L01"))).ok);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo);
}

/// A principle symbol of the sample that no device carries.
fn bare_symbol(w: &Workspace) -> (kxmodel::ElementId, PlacementId) {
    let m = w.doc.model(PAGE).unwrap();
    let d = m.devices.iter().find(|d| d.tag().is_empty() && d.placement.is_some()).expect("a principle symbol without a device");
    (d.symbol, d.placement.unwrap())
}

#[test]
fn a_principle_symbol_is_linked_given_an_aks_and_unlinked() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("link");
    let (element, sym) = bare_symbol(&k);
    let start = shown(&k);
    k.select_ids(PAGE, [element]);
    // an AKS on a symbol without a device gives it a text group
    let r = run(&mut k, "pr.assign", "aks=L01.PU01");
    assert!(r.ok, "{}", r.message);
    assert!(k.doc.plant_model().unwrap().princ_labels.iter().any(|l| l.sym == sym && l.aks == "L01.PU01"));
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo);
    // the link with a device of the circuit diagram
    for arg in ["bmk=".to_string(), "bmk=-NIRGENDS".to_string(), "aktion=entfernen".to_string()] {
        assert!(!run(&mut k, "pr.link", &arg).ok, "{arg}");
    }
    k.select_ids(PAGE, [element]);
    let r = run(&mut k, "pr.link", "bmk=-102Q2");
    assert!(r.ok && r.message.contains("verknüpft"), "{}", r.message);
    let devs = k.doc.devices();
    let master = devs.placement(sym).and_then(|p| p.master).expect("the symbol is a part of the device");
    assert_eq!(devs.placement(master).map(|p| p.page), Some(102));
    assert!(k.doc.plant_model().unwrap().princ_labels.iter().any(|l| l.sym == sym && l.native));
    let r = run(&mut k, "pr.link", "bmk=-102Q2");
    assert!(r.ok && r.message.contains("Schon"), "{}", r.message);
    let r = run(&mut k, "pr.link", "aktion=entfernen");
    assert!(r.ok, "{}", r.message);
    assert!(k.doc.devices().placement(sym).is_some_and(|p| p.master.is_none()));
    for _ in 0..2 {
        assert!(exec(&mut k, "edit.undo").ok);
    }
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo, "one undo step each");
}

#[test]
fn a_chain_is_drawn_from_a_principle_symbol_in_one_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("chain");
    assert!(!k.doc.field_devices().is_empty(), "field devices in the libraries");
    let (_, sym) = bare_symbol(&k);
    let start = shown(&k);
    let paper = k.doc.header(105).unwrap().paper;
    let (x, y) = (paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.7);
    for arg in [format!("prinzip={PAGE}:999999;blatt=105;x={x};y={y}"), format!("prinzip=102:{sym};blatt=105;x={x};y={y}")] {
        let r = run(&mut k, "pr.chain", &arg);
        assert!(!r.ok, "{arg}: {}", r.message);
    }
    let arg = format!("prinzip={PAGE}:{sym};aks=L01.TF11;blatt=105;x={x};y={y}");
    let r = run(&mut k, "pr.chain", &arg);
    assert!(r.ok && r.message.contains("Kette L01.TF11"), "{}", r.message);
    let master = k.doc.devices().placement(sym).and_then(|p| p.master).expect("the symbol belongs to the new device");
    assert_eq!(k.doc.devices().placement(master).map(|p| p.page), Some(105));
    assert!(k.doc.devices().placement(master).is_some_and(|p| p.texts.iter().any(|t| t.0 == 3 && t.1 == "L01.TF11")));
    let r = run(&mut k, "pr.chain", &format!("prinzip={PAGE}:{sym}"));
    assert!(!r.ok && r.message.contains("gehört schon"), "{}", r.message);
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo, "one undo step");
}

#[test]
fn the_text_group_follows_a_moved_symbol_in_the_step_of_the_move() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("follow");
    let label = k.doc.plant_model().unwrap().princ_labels.iter().find(|l| !l.native && !l.aks.is_empty()).expect("a text group").clone();
    let element = k.doc.model(PAGE).unwrap().devices.iter().find(|d| d.placement == Some(label.sym)).expect("its symbol").symbol;
    let (start, plant0) = (shown(&k), k.doc.plant_model().cloned().unwrap());
    let sheet = k.doc.sheet_id(PAGE).unwrap();
    k.doc.edit(PAGE, |s| s.apply(&kxmodel::edit::Edit::Move { sheet, ids: vec![element], by: [40.0, 0.0], wires: kxmodel::edit::Wires::Stay }).map(|_| ())).expect("moved");
    assert!(k.follow_pending(), "the follow-up has something to write");
    let moved = k.doc.plant_model().unwrap().princ_labels.iter().find(|l| l.sym == label.sym).unwrap().clone();
    assert_eq!(moved.at[0], label.at[0] + 400, "the text group stands where the symbol is");
    // the move and what followed are one undo step
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(shown(&k), start);
    assert_eq!(k.doc.plant_model(), Some(&plant0));
    assert!(!k.flags().can_undo, "one step");
}
