//! The principle commands on the kloxy twin of an EWF project: written back with the project, the EWF files, the sheets
//! they read as and the plant model of the sidecar hold what the commands did.

use super::twin::snapshot;
use super::twin_commands::without_dates as without_changed_days;
use kxcatalog::{Author, Catalog};
use kxcore::settings::SettingsHere;
use kxcore::symbols::SymbolBook;
use kxcore::{exec_arg, Workspace};
use kxmodel::PlantModel;
use kxsdk::api::project::sidecar::{sidecar_path, KProject};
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

/// What the saved EWF project at `path` shows on each sheet, read through the adapter.
fn read_sheets(path: &std::path::Path) -> BTreeMap<i64, (Vec<String>, Vec<String>)> {
    use kxmodel::edit::{Book, Store};
    let (_t, mut k) = super::ewf_read(path);
    k.sheets()
        .into_iter()
        .map(|info| {
            let n = info.number;
            let sheet = k.open_sheet(n).unwrap();
            let m = Store::sheet(&k, sheet).unwrap();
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

/// Runs `run` on the sample opened as its kloxy twin, with the principle symbols as the only library when `symbols` is set,
/// and saves.
pub(super) fn after(tag: &str, symbols: bool, run: impl FnOnce(&mut Workspace)) -> Left {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut w = Workspace::open(p.path());
    assert!(w.doc.twin.is_some(), "{:?}", w.info().error);
    let temp = kxtest::Temp::new(&format!("{tag}-lib"));
    if symbols {
        let group = kxmodel::library::GroupContent::new("P", "Prinzip", kxsdk::api::library::principle::symbols());
        let root = kxadapter::ewf::write_library(temp.path(), &kxmodel::library::LibraryContent::new("Firma HLK", ("FH", "HLK"), vec![group])).unwrap();
        w.doc.book = SymbolBook::load(std::slice::from_ref(&root));
    }
    run(&mut w);
    w.save().expect("saved");
    let files = snapshot(p.path()).into_iter().filter(|(n, _)| n.ends_with(".ewm") || n.ends_with(".ewd")).map(|(n, b)| (n, without_clock(&without_changed_days(&b)))).collect();
    let plant = KProject::load(&sidecar_path(p.path())).expect("the sidecar").plant;
    let read = read_sheets(p.path());
    Left { files, plant, read }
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
fn a_unit_with_symbol_label_and_data_points_is_written_back() {
    let _settings = SettingsHere::enter();
    let (_cat, ca) = catalog_arg("twin-pr-unit");
    let left = after("twin-pr-unit", true, |w| {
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
    assert!(left.plant.princ_labels.iter().any(|l| l.aks == "L01.PU009"), "the label is in the sidecar");
}

/// EWF -> kloxy -> EWF keeps the principle data: what the twin wrote back to the sidecar is what it holds, and opens again as the same.
#[test]
fn the_principle_data_survive_the_way_from_ewf_to_kloxy_and_back() {
    let _settings = SettingsHere::enter();
    let (_cat, ca) = catalog_arg("twin-pr-round");
    let p = kxtest::Projekt::mehrzweckhalle("twin-pr-round");
    let before = KProject::load(&sidecar_path(p.path())).expect("the sidecar").plant;
    let mut w = Workspace::open(p.path());
    // the aggregates of the sidecar show as the schematic's own until a change moves them to the project
    let held = w.doc.plant_model().unwrap();
    let keys = |m: &kxmodel::PlantModel| m.aggregates.iter().map(|a| (a.anl.clone(), a.code.clone(), a.num.clone(), a.name.clone())).collect::<Vec<_>>();
    assert_eq!(keys(&held), keys(&before), "the twin holds the plant model of the sidecar");
    assert_eq!(held.princ_labels, before.princ_labels);
    drop(held);
    let r = exec_arg(&mut w, "pr.aggregate", Some(&format!("typ=PU;name=Pumpe;anlage=L01;blatt=105;spalte=2;{ca}")));
    assert!(r.ok, "{}", r.message);
    let model = w.doc.plant_model().unwrap().into_owned();
    assert_eq!(model.aggregates.len(), before.aggregates.len() + 1);
    w.save().expect("saved");
    drop(w);
    // the project file of the EWF project
    let written = KProject::load(&sidecar_path(p.path())).expect("the sidecar").plant;
    assert!(written.aggregates.is_empty(), "the aggregates are in the project, among the own objects");
    assert_eq!((&written.princ_labels, &written.dp_marks), (&model.princ_labels, &model.dp_marks));
    // and as a twin again
    let w = Workspace::open(p.path());
    assert!(w.doc.twin.is_some(), "{:?}", w.info().error);
    let again = w.doc.plant_model().unwrap();
    assert_eq!((&again.aggregates, &again.princ_labels, &again.dp_marks), (&model.aggregates, &model.princ_labels, &model.dp_marks));
}

#[test]
fn a_typical_is_written_back() {
    let _settings = SettingsHere::enter();
    let id = kxsdk::api::principle::typical::all().first().expect("a typical").meta.id.clone();
    let left = after("twin-pr-typical", false, |w| {
        let at = free_spot(w);
        let r = exec_arg(w, "pr.typical", Some(&format!("typ={id};blatt={PRINCIPLE};anlage=L01;x={};y={}", at[0], at[1])));
        assert!(r.ok, "{}", r.message);
    });
    assert!(!left.files.is_empty());
}

#[test]
fn linking_and_unlinking_a_principle_symbol_is_written_back() {
    let _settings = SettingsHere::enter();
    let left = after("twin-pr-link", false, |w| {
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
    assert!(left.plant.princ_labels.iter().any(|l| l.native), "the link is a native record in the sidecar");
}

/// A chain is drawn on the principle sheet and on the sheet of the chain, and the twin writes both back with the chain in the
/// plant model.
#[test]
fn a_chain_is_written_back() {
    let _settings = SettingsHere::enter();
    let left = after("twin-pr-chain", false, |w| {
        let m = w.doc.model(PRINCIPLE).unwrap();
        let sym = m.devices.iter().find(|d| d.tag().is_empty() && d.placement.is_some()).and_then(|d| d.placement).expect("a principle symbol without a device");
        let paper = w.doc.header(105).unwrap().paper;
        let (x, y) = (paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.7);
        let r = exec_arg(w, "pr.chain", Some(&format!("prinzip={PRINCIPLE}:{sym};aks=L01.TF11;blatt=105;x={x};y={y}")));
        assert!(r.ok && r.message.contains("Kette L01.TF11"), "{}", r.message);
    });
    let base = after("twin-pr-chain-base", false, |_| {});
    assert_ne!(left.read[&PRINCIPLE], base.read[&PRINCIPLE], "the chain is drawn on the principle sheet");
    assert_ne!(left.read[&105], base.read[&105], "and on the sheet of the chain");
    assert!(left.read[&105].1.iter().any(|t| t.starts_with("L01.TF11")), "{:?}", left.read[&105].1);
}
