//! The principle commands on the kloxy twin of an EWF project: written back with the project, the EWF files and the plant
//! model of the sidecar read as after the same commands on the EWF project itself.

use super::twin::{changed, snapshot, switch};
use super::twin_commands::{without_dates as without_changed_days, without_preview};
use kxcatalog::{Author, Catalog};
use kxcore::settings::SettingsHere;
use kxcore::symbols::SymbolBook;
use kxcore::{exec_arg, Workspace};
use kxmodel::PlantModel;
use kxsdk::project::sidecar::{sidecar_path, KProject};
use std::collections::BTreeMap;

/// The principle sheet of the sample.
const PRINCIPLE: i64 = 100;

/// What the commands leave of the sample, saved: the EWF files (main file and sheets) and the plant model of the sidecar.
pub(super) struct Left {
    pub(super) files: BTreeMap<String, Vec<u8>>,
    pub(super) plant: PlantModel,
    /// per sheet: the tags of its devices and its texts, sorted, as the saved EWF project reads
    pub(super) read: BTreeMap<i64, (Vec<String>, Vec<String>)>,
}

/// What the saved EWF project at `path` shows on each sheet.
fn read_sheets(path: &std::path::Path) -> BTreeMap<i64, (Vec<String>, Vec<String>)> {
    let mut s = kxewf::session::Session::open(path).expect("the saved project");
    s.page_nums()
        .into_iter()
        .map(|n| {
            s.ensure_loaded(n).unwrap();
            let m = s.model(n).unwrap();
            let mut tags: Vec<String> = m.devices.iter().map(|d| d.tag()).collect();
            let mut texts: Vec<String> = m.dev_texts().map(|t| t.text.clone()).chain(m.texts.iter().map(|t| t.text.clone())).collect();
            tags.sort();
            texts.sort();
            (n, (tags, texts))
        })
        .collect()
}

/// The file without the lines that carry the seconds a symbol was made at (the time the test runs) and without the line
/// state records of the symbol drawings (EWF writes the start state of a drawing redundantly, the twin only what differs).
fn without_clock(bytes: &[u8]) -> Vec<u8> {
    bytes.split_inclusive(|b| *b == 10).filter(|l| !l.starts_with(b"secs ") && !l.starts_with(b"lcaps ") && !l.starts_with(b"ljoin ") && !l.starts_with(b"lsize ")).flatten().copied().collect()
}

/// Runs `run` on the sample opened as EWF (`twin` false) or as its kloxy twin, with the principle symbols as the only library
/// when `symbols` is set, and saves.
pub(super) fn after(tag: &str, twin: bool, symbols: bool, run: impl FnOnce(&mut Workspace)) -> Left {
    switch(twin);
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut w = Workspace::open(p.path());
    assert_eq!(w.doc.twin.is_some(), twin, "{:?}", w.info().error);
    let temp = kxtest::Temp::new(&format!("{tag}-lib"));
    if symbols {
        let group = kxewf::symwrite::GroupSpec { code: "P".into(), name: "Prinzip".into(), symbols: kxsdk::library::principle::symbols().into_iter().map(|(i, s)| (i.to_string(), s)).collect() };
        let root = kxewf::symwrite::write_library(temp.path(), "Firma HLK", ("FH", "HLK"), &[group]).unwrap();
        w.doc.book = SymbolBook::load(std::slice::from_ref(&root));
    }
    run(&mut w);
    w.save().expect("saved");
    let files = snapshot(p.path()).into_iter().filter(|(n, _)| n.ends_with(".ewm") || n.ends_with(".ewd")).map(|(n, b)| (n, without_clock(&without_changed_days(&b)))).collect();
    let plant = KProject::load(&sidecar_path(p.path())).expect("the sidecar").plant;
    let read = read_sheets(p.path());
    Left { files, plant, read }
}

/// The same commands on the EWF project and on its twin leave the same EWF files and the same plant model in the sidecar.
pub(super) fn same_left(tag: &str, symbols: bool, run: impl Fn(&mut Workspace)) -> (Left, Left) {
    let ewf = after(&format!("{tag}-ewf"), false, symbols, &run);
    let twin = after(&format!("{tag}-twin"), true, symbols, &run);
    assert_eq!(changed(&ewf.files, &twin.files), Vec::<String>::new(), "the EWF files differ");
    assert_eq!(ewf.read, twin.read);
    assert_eq!((&twin.plant.aggregates, &twin.plant.princ_labels, &twin.plant.dp_marks), (&ewf.plant.aggregates, &ewf.plant.princ_labels, &ewf.plant.dp_marks), "the plant model differs");
    (ewf, twin)
}

pub(super) fn catalog_arg(tag: &str) -> (kxtest::Temp, String) {
    let temp = kxtest::Temp::new(&format!("{tag}-cat"));
    let dir = temp.join("katalog");
    assert_eq!(Catalog::init_with_seed(&dir, &Author("Test".into())).unwrap(), 18);
    let arg = format!("katalog={}", dir.display());
    (temp, arg)
}

/// A free spot beside the drawing of the principle sheet.
fn free_spot(w: &Workspace) -> [f64; 2] {
    let m = w.doc.model(PRINCIPLE).unwrap();
    let mut b = [f64::MAX, f64::MAX];
    for id in m.order.iter().filter(|id| !m.form.contains(id)) {
        if let Some(r) = w.doc.obj_rect(PRINCIPLE, *id) {
            b = [b[0].min(r[0]), b[1].min(r[1])];
        }
    }
    [b[0] - 200.0, b[1] - 150.0]
}

#[test]
fn a_unit_with_symbol_label_and_data_points_is_written_back_as_ewf_makes_it() {
    let _settings = SettingsHere::enter();
    let (_cat, ca) = catalog_arg("twin-pr-unit");
    let (ewf, _) = same_left("twin-pr-unit", true, |w| {
        let at = free_spot(w);
        let r = exec_arg(
            w,
            "pr.aggregate",
            Some(&format!("typ=PU;nummer=9;name=Pumpe Sued;anlage=L01;blatt={PRINCIPLE};spalte=1;symbol=FHP001;x={};y={};aks=L01.PU009;datenpunkte=ja;{ca}", at[0], at[1])),
        );
        assert!(r.ok && r.message.contains("Beschriftung L01.PU009"), "{}", r.message);
        let r = exec_arg(w, "pr.rename", Some(&format!("id={};nummer=7;name=Ladepumpe", w.doc.plant_model().unwrap().aggregates.last().unwrap().id)));
        assert!(r.ok, "{}", r.message);
        let sym = w.doc.plant_model().unwrap().princ_labels.iter().find(|l| l.aks == "L01.PU009").expect("the label").sym;
        let r = exec_arg(w, "pr.datapoint", Some(&format!("ausblenden;blatt={PRINCIPLE};symbol={sym};{ca}")));
        assert!(r.ok, "{}", r.message);
        let r = exec_arg(w, "pr.reconcile", Some(&format!("aktion=pruefen;{ca}")));
        assert!(r.ok, "{}", r.message);
    });
    assert!(ewf.plant.princ_labels.iter().any(|l| l.aks == "L01.PU009"), "the label is in the sidecar");
}

/// EWF -> kloxy -> EWF keeps the principle data: what the twin wrote back reads the same on both sides, as EWF and as twin.
#[test]
fn the_principle_data_survive_the_way_from_ewf_to_kloxy_and_back() {
    let _settings = SettingsHere::enter();
    let (_cat, ca) = catalog_arg("twin-pr-round");
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-pr-round");
    let before = KProject::load(&sidecar_path(p.path())).expect("the sidecar").plant;
    let mut w = Workspace::open(p.path());
    assert_eq!(w.doc.plant_model(), Some(&before), "the twin holds the plant model of the sidecar");
    let r = exec_arg(&mut w, "pr.aggregate", Some(&format!("typ=PU;name=Pumpe;anlage=L01;blatt=105;spalte=2;{ca}")));
    assert!(r.ok, "{}", r.message);
    let model = w.doc.plant_model().cloned().unwrap();
    assert_eq!(model.aggregates.len(), before.aggregates.len() + 1);
    w.save().expect("saved");
    drop(w);
    // read as an EWF project
    switch(false);
    let w = Workspace::open(p.path());
    assert!(w.doc.session.is_some());
    assert_eq!(
        (&w.doc.plant_model().unwrap().aggregates, &w.doc.plant_model().unwrap().princ_labels, &w.doc.plant_model().unwrap().dp_marks),
        (&model.aggregates, &model.princ_labels, &model.dp_marks)
    );
    drop(w);
    // and as a twin again
    switch(true);
    let w = Workspace::open(p.path());
    assert!(w.doc.twin.is_some(), "{:?}", w.info().error);
    assert_eq!(
        (&w.doc.plant_model().unwrap().aggregates, &w.doc.plant_model().unwrap().princ_labels, &w.doc.plant_model().unwrap().dp_marks),
        (&model.aggregates, &model.princ_labels, &model.dp_marks)
    );
}

#[test]
fn a_typical_is_written_back_as_ewf_places_it() {
    let _settings = SettingsHere::enter();
    let id = kxsdk::principle::typical::all().first().expect("a typical").id;
    let (ewf, _) = same_left("twin-pr-typical", false, |w| {
        let at = free_spot(w);
        let r = exec_arg(w, "pr.typical", Some(&format!("typ={id};blatt={PRINCIPLE};anlage=L01;x={};y={}", at[0], at[1])));
        assert!(r.ok, "{}", r.message);
    });
    assert!(!ewf.files.is_empty());
}

#[test]
fn linking_and_unlinking_a_principle_symbol_is_written_back_as_ewf_does_it() {
    let _settings = SettingsHere::enter();
    let (ewf, _) = same_left("twin-pr-link", false, |w| {
        let m = w.doc.model(PRINCIPLE).unwrap();
        let d = m.devices.iter().find(|d| d.tag().is_empty() && d.placement.is_some()).expect("a principle symbol without a device");
        let element = d.symbol;
        w.select_ids(PRINCIPLE, [element]);
        let r = exec_arg(w, "pr.link", Some("bmk=-102Q2"));
        assert!(r.ok && r.message.contains("verknüpft"), "{}", r.message);
        assert!(w.doc.plant_model().unwrap().princ_labels.iter().any(|l| l.native && l.sym == d.placement.unwrap()));
        let r = exec_arg(w, "pr.link", Some("aktion=entfernen"));
        assert!(r.ok, "{}", r.message);
        // linked again after it was unlinked
        w.select_ids(PRINCIPLE, [element]);
        let r = exec_arg(w, "pr.link", Some("bmk=-102Q2"));
        assert!(r.ok, "{}", r.message);
    });
    assert!(ewf.plant.princ_labels.iter().any(|l| l.native), "the link is a native record in the sidecar");
}

/// The files of a run with the preview of the sheets left out (what two runs may differ in).
pub(super) fn masked(l: &Left) -> BTreeMap<String, Vec<u8>> {
    l.files.iter().map(|(n, b)| (n.clone(), if n.ends_with(".ewd") { without_preview(b) } else { b.clone() })).collect()
}

/// A chain is drawn on the principle sheet and on the sheet of the chain, and the twin writes every file back as EWF does
/// (only the preview of the sheets is masked), and so is the plant model.
#[test]
fn a_chain_is_written_back_as_ewf_draws_it() {
    let _settings = SettingsHere::enter();
    let run = |w: &mut Workspace| {
        let m = w.doc.model(PRINCIPLE).unwrap();
        let sym = m.devices.iter().find(|d| d.tag().is_empty() && d.placement.is_some()).and_then(|d| d.placement).expect("a principle symbol without a device");
        let paper = w.doc.header(105).unwrap().paper;
        let (x, y) = (paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.7);
        let r = exec_arg(w, "pr.chain", Some(&format!("prinzip={PRINCIPLE}:{sym};aks=L01.TF11;blatt=105;x={x};y={y}")));
        assert!(r.ok && r.message.contains("Kette L01.TF11"), "{}", r.message);
    };
    let ewf = after("twin-pr-chain-ewf", false, false, run);
    let twin = after("twin-pr-chain-twin", true, false, run);
    assert_eq!(changed(&masked(&ewf), &masked(&twin)), Vec::<String>::new(), "the EWF files differ");
    assert_eq!(ewf.read, twin.read, "the sheets read differently");
    assert_eq!((&twin.plant.aggregates, &twin.plant.princ_labels, &twin.plant.dp_marks), (&ewf.plant.aggregates, &ewf.plant.princ_labels, &ewf.plant.dp_marks), "the plant model differs");
}
