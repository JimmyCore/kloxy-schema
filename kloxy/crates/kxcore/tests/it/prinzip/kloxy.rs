//! The principle commands on a kloxy project next to its EWF original: the same answers, the same sheets and plant model,
//! one undo step each. The kloxy project is the converted sample, so the plant model comes through the adapter.

use kxcatalog::{Author, Catalog};
use kxcore::symbols::SymbolBook;
use kxcore::{exec, exec_arg, CommandOut, Workspace};
use kxmodel::PlacementId;

/// The principle sheet of the sample.
const PAGE: i64 = 100;

/// The sample as an EWF project and as its converted kloxy project.
fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("prk-{tag}"));
    let mut ewf = Workspace::open(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    // the follow-up of either store looks at the state before the first command
    exec(&mut k, "tool.select");
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    (ewf, k, p)
}

/// Catalog with the 18 start units: the folder to hold and the command argument.
fn catalog(tag: &str) -> (kxtest::Temp, String) {
    let temp = kxtest::Temp::new(&format!("prk-cat-{tag}"));
    let dir = temp.join("katalog");
    assert_eq!(Catalog::init_with_seed(&dir, &Author("Test".into())).unwrap(), 18);
    let arg = format!("katalog={}", dir.display());
    (temp, arg)
}

/// The principle symbols (pump FHP001 ...) as a library both workspaces know.
fn with_symbols(ws: &mut [&mut Workspace], tag: &str) -> kxtest::Temp {
    let temp = kxtest::Temp::new(&format!("prk-lib-{tag}"));
    let group = kxewf::symwrite::GroupSpec { code: "P".into(), name: "Prinzip".into(), symbols: kxsdk::library::principle::symbols().into_iter().map(|(i, s)| (i.to_string(), s)).collect() };
    let root = kxewf::symwrite::write_library(temp.path(), "Firma HLK", ("FH", "HLK"), &[group]).unwrap();
    for w in ws.iter_mut() {
        w.doc.book = SymbolBook::load(std::slice::from_ref(&root));
    }
    temp
}

/// Runs a command on both stores and checks they answer alike.
fn same(ewf: &mut Workspace, k: &mut Workspace, cmd: &str, arg: &str) -> CommandOut {
    let (a, b) = (exec_arg(ewf, cmd, Some(arg)), exec_arg(k, cmd, Some(arg)));
    // what the follow-up wrote is compared through the sheets and the records the tests look at; its note and the pages it
    // names differ where an EWF project tags in the follow-up and a kloxy project inside the edit
    let said = |m: &str| m.split(" Nachgeführt:").next().unwrap_or_default().to_string();
    assert_eq!((a.ok, said(&a.message)), (b.ok, said(&b.message)), "{cmd} {arg}");
    b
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

/// Both stores show the same on every sheet.
fn same_sheets(ewf: &Workspace, k: &Workspace, what: &str) {
    let (a, b) = (shown(k), shown(ewf));
    for (x, y) in a.iter().zip(&b) {
        if x.1 != y.1 {
            let at = x.1.iter().zip(&y.1).position(|(p, q)| p != q).unwrap_or(x.1.len().min(y.1.len()));
            let tail = |v: &Vec<_>| v.iter().skip(at.saturating_sub(2)).take(8).cloned().collect::<Vec<_>>();
            panic!("the drawing order of sheet {} after {what} differs at {at} of {}/{}: kloxy {:?} EWF {:?}", x.0, x.1.len(), y.1.len(), tail(&x.1), tail(&y.1));
        }
        let only = |p: &[String], q: &[String]| p.iter().filter(|t| !q.contains(t)).cloned().collect::<Vec<_>>();
        assert_eq!((only(&x.2, &y.2), only(&y.2, &x.2)), (vec![], vec![]), "the texts only on kloxy and only on EWF of sheet {} after {what}", x.0);
        assert_eq!(x.2, y.2, "the order of the texts of sheet {} after {what}", x.0);
    }
    assert_eq!(a.len(), b.len());
}

/// Both stores hold the same sheets and the same plant model.
fn alike(ewf: &Workspace, k: &Workspace, what: &str) {
    same_sheets(ewf, k, what);
    let (a, b) = (k.doc.plant_model().unwrap(), ewf.doc.plant_model().unwrap());
    assert_eq!((&a.aggregates, &a.retired, a.next_id), (&b.aggregates, &b.retired, b.next_id), "the units after {what}");
    assert_eq!((&a.princ_labels, &a.dp_marks, &a.elec_refs), (&b.princ_labels, &b.dp_marks, &b.elec_refs), "the records on the sheets after {what}");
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
fn a_unit_with_title_symbol_label_and_marks_is_made_alike_on_both_stores_in_one_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("agg");
    let (_lib, (_cat, ca)) = (with_symbols(&mut [&mut ewf, &mut k], "agg"), catalog("agg"));
    alike(&ewf, &k, "converting");
    let start = shown(&k);
    let plant0 = k.doc.plant_model().cloned().unwrap();
    // errors leave nothing behind
    for arg in [format!("typ=ZZ;blatt={PAGE}"), format!("typ=PU;blatt={PAGE};symbol=FHP001"), format!("typ=PU;blatt={PAGE};spalte=99"), "typ=PU;symbol=FHP001;x=0;y=0".to_string()] {
        let r = same(&mut ewf, &mut k, "pr.aggregate", &format!("{arg};{ca}"));
        assert!(!r.ok, "{arg}: {}", r.message);
    }
    alike(&ewf, &k, "refused units");
    assert!(!k.flags().can_undo);
    // title only, then symbol with label and data points
    let r = same(&mut ewf, &mut k, "pr.aggregate", &format!("typ=PU;name=Pumpe Nord;anlage=L01;blatt=105;spalte=2;{ca}"));
    assert!(r.ok && r.changed.contains(&105), "{}", r.message);
    alike(&ewf, &k, "the title");
    let at = free_spot(&k);
    assert_eq!(at, free_spot(&ewf));
    let r = same(&mut ewf, &mut k, "pr.aggregate", &format!("typ=PU;nummer=9;name=Pumpe Sued;blatt={PAGE};spalte=1;symbol=FHP001;x={};y={};aks=L01.PU009;datenpunkte=ja;{ca}", at[0], at[1]));
    assert!(r.ok && r.message.contains("Beschriftung L01.PU009") && r.message.contains("4 Datenpunkte"), "{}", r.message);
    alike(&ewf, &k, "the symbol");
    let plant = k.doc.plant_model().unwrap();
    assert_eq!(plant.aggregates.len(), plant0.aggregates.len() + 2);
    assert_eq!((plant.princ_labels.len(), plant.dp_marks.len()), (plant0.princ_labels.len() + 1, plant0.dp_marks.len() + 1));
    // each unit is one undo step on either store, the model goes back with the sheet
    for _ in 0..2 {
        assert!(exec(&mut ewf, "edit.undo").ok && exec(&mut k, "edit.undo").ok);
    }
    alike(&ewf, &k, "undo");
    assert_eq!(shown(&k), start);
    for w in [&ewf, &k] {
        let back = w.doc.plant_model().unwrap();
        assert_eq!((&back.aggregates, &back.princ_labels, &back.dp_marks), (&plant0.aggregates, &plant0.princ_labels, &plant0.dp_marks), "the model goes back with the step");
    }
    assert!(!k.flags().can_undo);
    for _ in 0..2 {
        assert!(exec(&mut k, "edit.redo").ok && exec(&mut ewf, "edit.redo").ok);
    }
    alike(&ewf, &k, "redo");
}

#[test]
fn a_company_macro_goes_under_the_title_alike_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("agg-macro");
    let (_cat, ca) = catalog("agg-macro");
    // the motor of sheet 102 as a macro
    let motor = ewf.doc.model(102).unwrap().devices.iter().find(|d| d.tag() == "-102M2").expect("motor -102M2").members.clone();
    ewf.select_ids(102, motor);
    let macros = kxtest::Temp::new("prk-macros");
    assert!(kxcore::insert::save_objects(&mut ewf, macros.path(), "Motor", false).ok);
    ewf.view.clear_selection();
    let file = macros.join("Motor.ewd");
    let r = same(&mut ewf, &mut k, "pr.aggregate", &format!("typ=PU;anlage=L01;blatt=105;spalte=6;makro={};{ca}", file.display()));
    assert!(r.ok && r.changed.contains(&105) && r.message.contains("Makro eingesetzt"), "{}", r.message);
    for w in [&ewf, &k] {
        let tags: Vec<String> = w.doc.model(105).unwrap().devices.iter().map(|d| d.tag()).filter(|t| !t.is_empty()).collect();
        assert!(!tags.is_empty() && !tags.contains(&"-102M2".to_string()), "the copy gets a tag of its own: {tags:?}");
    }
    assert_eq!(k.doc.model(105).unwrap().order.len(), ewf.doc.model(105).unwrap().order.len());
    assert!(exec(&mut k, "edit.undo").ok && !k.flags().can_undo, "title and macro are one step");
}

#[test]
fn data_points_are_shown_and_hidden_alike_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("dp");
    let (_lib, (_cat, ca)) = (with_symbols(&mut [&mut ewf, &mut k], "dp"), catalog("dp"));
    // a unit with symbol and label, without data points
    let at = free_spot(&k);
    let r = same(&mut ewf, &mut k, "pr.aggregate", &format!("typ=PU;nummer=9;blatt={PAGE};symbol=FHP001;x={};y={};aks=L01.PU009;{ca}", at[0], at[1]));
    assert!(r.ok && !r.message.contains("Datenpunkte"), "{}", r.message);
    let plant = k.doc.plant_model().unwrap();
    let (sym, aks) = plant.princ_labels.iter().find(|l| l.aks == "L01.PU009").map(|l| (l.sym, l.aks.clone())).expect("the new label");
    let marked = |w: &Workspace| w.doc.plant_model().unwrap().dp_marks.iter().any(|d| d.sym == sym);
    assert!(!marked(&k) && !marked(&ewf));
    for arg in ["aktion=tanzen".to_string(), format!("blatt={PAGE};symbol=99999;{ca}"), format!("aks=L01.XX999;blatt={PAGE};symbol={sym};{ca}")] {
        assert!(!same(&mut ewf, &mut k, "pr.datapoint", &arg).ok, "{arg}");
    }
    let r = same(&mut ewf, &mut k, "pr.datapoint", &format!("ausblenden;blatt={PAGE};symbol={sym};{ca}"));
    assert!(r.ok && r.message.contains("keine Datenpunkte") && r.changed.is_empty(), "{}", r.message);
    let before = shown(&k);
    let r = same(&mut ewf, &mut k, "pr.datapoint", &format!("zeigen;blatt={PAGE};symbol={sym};aks={aks};{ca}"));
    assert!(r.ok && r.changed.contains(&PAGE) && r.message.contains("4 Kreise"), "{}", r.message);
    assert!(marked(&k) && marked(&ewf));
    alike(&ewf, &k, "showing");
    assert_ne!(shown(&k), before);
    let r = same(&mut ewf, &mut k, "pr.datapoint", &format!("zeigen;blatt={PAGE};symbol={sym};{ca}"));
    assert!(r.ok && r.message.contains("schon") && r.changed.is_empty(), "{}", r.message);
    // the selection gives the symbol, a toggle hides the marks again
    let element = k.doc.model(PAGE).unwrap().devices.iter().find(|d| d.placement == Some(sym)).expect("the symbol").symbol;
    for w in [&mut ewf, &mut k] {
        w.select_ids(PAGE, [element]);
    }
    let r = same(&mut ewf, &mut k, "pr.datapoint", &ca);
    assert!(r.ok && r.message.contains("ausgeblendet"), "{}", r.message);
    alike(&ewf, &k, "hiding");
    assert_eq!(shown(&k), before);
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    alike(&ewf, &k, "undoing the hiding");
    assert!(marked(&k) && marked(&ewf));
}

#[test]
fn units_are_renamed_and_reconciled_alike_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("rename");
    let (_cat, ca) = catalog("rename");
    let r = same(&mut ewf, &mut k, "pr.reconcile", &ca);
    assert!(r.ok, "{}", r.message);
    // a unit gets its column title, then a new number and name; the title follows
    let r = same(&mut ewf, &mut k, "pr.aggregate", &format!("typ=PU;name=Pumpe;anlage=L01;blatt=105;spalte=1;{ca}"));
    assert!(r.ok, "{}", r.message);
    let id = k.doc.plant_model().unwrap().aggregates.last().unwrap().id;
    let r = same(&mut ewf, &mut k, "pr.rename", &format!("id={id};nummer=7;name=Ladepumpe"));
    assert!(r.ok && r.message.contains("Umbenannt"), "{}", r.message);
    alike(&ewf, &k, "renaming");
    for w in [&ewf, &k] {
        let titles = kxsdk::plant::sheets::page_functions(w.doc.store().unwrap(), 105);
        assert!(titles.iter().any(|t| t.title == "PU007 Ladepumpe"), "{titles:?}");
    }
    for arg in ["id=9999;nummer=1".to_string(), format!("id={id};nummer=abc"), "nummer=3".to_string()] {
        assert!(!same(&mut ewf, &mut k, "pr.rename", &arg).ok, "{arg}");
    }
    // the model goes back and forth with the step on both stores
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    for w in [&ewf, &k] {
        assert_eq!(w.doc.plant_model().unwrap().get(id).map(|a| (a.num.as_str(), a.name.as_str())), Some(("001", "Pumpe")));
    }
    alike(&ewf, &k, "undoing the renaming");
    assert!(exec(&mut k, "edit.redo").ok && exec(&mut ewf, "edit.redo").ok);
    alike(&ewf, &k, "redoing the renaming");
    // the reconciliation: check, reset the titles to the model, take a unit out
    for arg in [
        format!("aktion=pruefen;{ca}"),
        format!("aktion=zuruecksetzen;id={id};{ca}"),
        format!("aktion=gesehen;id={id};{ca}"),
        format!("aktion=entfernen;id={id}"),
        format!("aktion=entfernen;id={id}"),
        format!("aktion=alle_uebernehmen;{ca}"),
    ] {
        same(&mut ewf, &mut k, "pr.reconcile", &arg);
        alike(&ewf, &k, &arg);
    }
}

#[test]
fn a_typical_is_placed_alike_on_both_stores_in_one_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("typical");
    let at = free_spot(&k);
    let id = kxsdk::principle::typical::all().first().expect("a typical").id;
    let start = shown(&k);
    for arg in [format!("typ=NIX;blatt={PAGE}"), format!("typ={id};blatt=102;anlage=L01"), format!("typ={id};blatt={PAGE};x=abc;y=1;anlage=L01")] {
        assert!(!same(&mut ewf, &mut k, "pr.typical", &arg).ok, "{arg}");
    }
    alike(&ewf, &k, "refused typicals");
    assert!(!k.flags().can_undo);
    let r = same(&mut ewf, &mut k, "pr.typical", &format!("typ={id};blatt={PAGE};anlage=L01;x={};y={}", at[0], at[1]));
    assert!(r.ok && r.changed.contains(&PAGE), "{}", r.message);
    alike(&ewf, &k, "the typical");
    assert_ne!(shown(&k), start);
    // the tool places it by a click, like the command
    assert!(exec_arg(&mut k, "tool.typical", Some(&format!("{id};anlage=L01"))).ok);
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    alike(&ewf, &k, "undo");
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
fn a_principle_symbol_is_linked_given_an_aks_and_unlinked_alike_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("link");
    let (element, sym) = bare_symbol(&k);
    assert_eq!((element, sym), bare_symbol(&ewf));
    let start = shown(&k);
    for w in [&mut ewf, &mut k] {
        w.select_ids(PAGE, [element]);
    }
    // an AKS on a symbol without a device gives it a text group
    let r = same(&mut ewf, &mut k, "pr.assign", "aks=L01.PU01");
    assert!(r.ok, "{}", r.message);
    alike(&ewf, &k, "assigning an AKS");
    assert!(k.doc.plant_model().unwrap().princ_labels.iter().any(|l| l.sym == sym && l.aks == "L01.PU01"));
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    alike(&ewf, &k, "undoing the AKS");
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo);
    // the link with a device of the circuit diagram
    for arg in ["bmk=".to_string(), "bmk=-NIRGENDS".to_string(), "aktion=entfernen".to_string()] {
        assert!(!same(&mut ewf, &mut k, "pr.link", &arg).ok, "{arg}");
    }
    for w in [&mut ewf, &mut k] {
        w.select_ids(PAGE, [element]);
    }
    let r = same(&mut ewf, &mut k, "pr.link", "bmk=-102Q2");
    assert!(r.ok && r.message.contains("verknüpft"), "{}", r.message);
    alike(&ewf, &k, "linking");
    for w in [&ewf, &k] {
        let devs = w.doc.devices();
        let master = devs.placement(sym).and_then(|p| p.master).expect("the symbol is a part of the device");
        assert_eq!(devs.placement(master).map(|p| p.page), Some(102));
        assert!(w.doc.plant_model().unwrap().princ_labels.iter().any(|l| l.sym == sym && l.native));
    }
    let r = same(&mut ewf, &mut k, "pr.link", "bmk=-102Q2");
    assert!(r.ok && r.message.contains("Schon"), "{}", r.message);
    let r = same(&mut ewf, &mut k, "pr.link", "aktion=entfernen");
    assert!(r.ok, "{}", r.message);
    alike(&ewf, &k, "unlinking");
    assert!(k.doc.devices().placement(sym).is_some_and(|p| p.master.is_none()));
    for _ in 0..2 {
        assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    }
    alike(&ewf, &k, "undoing both");
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo, "one undo step each");
}

#[test]
fn a_chain_is_drawn_from_a_principle_symbol_alike_on_both_stores_in_one_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("chain");
    assert!(!ewf.doc.field_devices().is_empty() && !k.doc.field_devices().is_empty(), "field devices in the libraries");
    let (_, sym) = bare_symbol(&k);
    let start = shown(&k);
    let paper = ewf.doc.header(105).unwrap().paper;
    let (x, y) = (paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.7);
    for arg in [format!("prinzip={PAGE}:{sym}"), format!("prinzip={PAGE}:999999;blatt=105;x={x};y={y}"), format!("prinzip=102:{sym};blatt=105;x={x};y={y}")] {
        let (a, b) = (exec_arg(&mut ewf, "pr.chain", Some(&arg)), exec_arg(&mut k, "pr.chain", Some(&arg)));
        assert_eq!(a.ok, b.ok, "{arg}: {} / {}", a.message, b.message);
        exec(&mut ewf, "tool.select");
        exec(&mut k, "tool.select");
    }
    let arg = format!("prinzip={PAGE}:{sym};aks=L01.TF11;blatt=105;x={x};y={y}");
    let r = same(&mut ewf, &mut k, "pr.chain", &arg);
    assert!(r.ok && r.message.contains("Kette L01.TF11"), "{}", r.message);
    alike(&ewf, &k, "the chain");
    for w in [&ewf, &k] {
        let master = w.doc.devices().placement(sym).and_then(|p| p.master).expect("the symbol belongs to the new device");
        assert_eq!(w.doc.devices().placement(master).map(|p| p.page), Some(105));
        assert!(w.doc.devices().placement(master).is_some_and(|p| p.texts.iter().any(|t| t.0 == 3 && t.1 == "L01.TF11")));
    }
    let r = same(&mut ewf, &mut k, "pr.chain", &format!("prinzip={PAGE}:{sym}"));
    assert!(!r.ok && r.message.contains("gehört schon"), "{}", r.message);
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    alike(&ewf, &k, "undo");
    assert_eq!(shown(&k), start);
    assert!(!k.flags().can_undo, "one undo step");
}

#[test]
fn the_text_group_follows_a_moved_symbol_in_the_step_of_the_move_alike_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("follow");
    let label = k.doc.plant_model().unwrap().princ_labels.iter().find(|l| !l.native && !l.aks.is_empty()).expect("a text group").clone();
    let element = k.doc.model(PAGE).unwrap().devices.iter().find(|d| d.placement == Some(label.sym)).expect("its symbol").symbol;
    let (start, plant0) = (shown(&k), k.doc.plant_model().cloned().unwrap());
    for w in [&mut ewf, &mut k] {
        let sheet = w.doc.sheet_id(PAGE).unwrap();
        w.doc.edit(PAGE, |s| s.apply(&kxmodel::edit::Edit::Move { sheet, ids: vec![element], by: [40.0, 0.0], wires: kxmodel::edit::Wires::Stay }).map(|_| ())).expect("moved");
        assert!(w.follow_pending(), "the follow-up has something to write");
    }
    alike(&ewf, &k, "moving the symbol");
    let moved = k.doc.plant_model().unwrap().princ_labels.iter().find(|l| l.sym == label.sym).unwrap().clone();
    assert_eq!(moved.at[0], label.at[0] + 400, "the text group stands where the symbol is");
    // the move and what followed are one undo step
    assert!(exec(&mut k, "edit.undo").ok && exec(&mut ewf, "edit.undo").ok);
    alike(&ewf, &k, "undoing the move");
    assert_eq!(shown(&k), start);
    assert_eq!(k.doc.plant_model(), Some(&plant0));
    assert!(!k.flags().can_undo && !ewf.flags().can_undo, "one step");
}
