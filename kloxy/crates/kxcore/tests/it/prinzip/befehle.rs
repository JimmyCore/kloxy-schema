//! Tests of the principle commands (module `principle`): unit, data points, pipe, catalog, reconciliation. Work on a copy of the
//! sample project (principle sheet 100, plant L01) and an own catalog in a temp folder. The sample has no pump symbols;
//! the tests write a small library (`kxsdk::api::library::principle::symbols`) and hang it on `Workspace::book`. The plant
//! model of the sample already holds six units, so the tests count the ones they add.

use kxcatalog::{Author, Catalog};
use kxcore::principle;
use kxcore::symbols::SymbolBook;
use kxcore::Workspace;
use kxcore::{InputEv, Tool};
use kxmodel::{PlacementId, What};
use kxplant::principle::recon::ReconFinding;
use std::path::PathBuf;

/// The principle sheet of the sample.
const PAGE: i64 = 100;

/// A sheet that is no principle sheet.
const ELECTRICAL: i64 = 102;

/// Project with the principle sheet 100 of plant `L01`; hold the copy as `_p`, it is deleted on drop.
fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = kxtest::Projekt::mehrzweckhalle(&format!("principle-{tag}"));
    let w = Workspace::open(proj.path());
    assert!(w.doc.kloxy.is_some(), "{:?}", w.doc.error);
    (w, proj)
}

/// Catalog with the 18 start units (draft) in a fresh folder: the folder to hold, the catalog and its command argument.
fn catalog(tag: &str) -> (kxtest::Temp, PathBuf, String) {
    let temp = kxtest::Temp::new(&format!("pr-cat-{tag}"));
    let dir = temp.join("katalog");
    assert_eq!(Catalog::init_with_seed(&dir, &Author("Test".into())).unwrap(), 18);
    let arg = format!("katalog={}", dir.display());
    (temp, dir, arg)
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.doc.page_nums().into_iter().collect();
    nums.into_iter().map(|n| w.doc.page_bytes(n).0).collect()
}

/// The project file next to the EWF project the twin was made from.
fn sidecar(w: &Workspace) -> PathBuf {
    kxsdk::api::project::sidecar::sidecar_path(&w.doc.twin.as_ref().expect("a twin").ewf)
}

/// The number of undo steps: all taken back and brought again.
fn steps(w: &mut Workspace) -> usize {
    let mut n = 0;
    while w.undo() {
        n += 1;
    }
    for _ in 0..n {
        assert!(w.redo());
    }
    n
}

/// What a pipe added to the principle sheet since `known`: a line in the style of the medium, with the flow arrow if asked,
/// and the code text.
fn new_pipe_work(w: &Workspace, known: &[kxmodel::ElementId], with_arrow: bool) {
    let m = w.doc.model(PAGE).unwrap();
    let new: Vec<kxmodel::ElementId> = m.order.iter().copied().filter(|id| !known.contains(id)).collect();
    assert!(new.len() >= 3, "Linie, Pfeil, Text: {new:?}");
    let line = new.iter().find(|id| m.line_ends(**id).is_some()).expect("neue Linie");
    let looks = w.doc.appearances(PAGE);
    let table = kxsdk::api::principle::media::MediaTable::default();
    let medium = looks.get(line).and_then(|a| a.stroke.as_ref()).and_then(|st| table.medium_of_stroke(st)).map(|m| m.name.to_string());
    assert_eq!(medium.as_deref(), Some("Heizung Vorlauf"), "die Linie trägt den Stil des Mediums");
    if with_arrow {
        assert!(new.iter().any(|id| matches!(m.what(*id), What::Shape(_))), "Fliesspfeil");
    }
    assert!(m.texts.iter().any(|t| new.contains(&t.id) && t.text == "HV"), "Kürzel");
}

/// A title in the band of a column of the sheet, as one step of the schematic.
fn add_title(w: &mut Workspace, page: i64, column: i64, title: &str) {
    w.doc
        .edit_sync(page, |s| kxsdk::api::plant::sheets::add_function_title(s, page, column, title).map(|_| ()).ok_or_else(|| kxmodel::edit::EditError::Refused("no title".into())))
        .expect("title added");
}

/// Changes the plant model by hand, as one step.
fn edit_model(w: &mut Workspace, f: impl FnOnce(&mut kxmodel::PlantModel)) {
    w.doc
        .edit_plant(PAGE, false, |_, plant| {
            f(plant);
            Ok(())
        })
        .expect("model changed");
}

/// The texts of a sheet: free texts and the texts of its devices.
fn sheet_texts(w: &Workspace, page: i64) -> Vec<String> {
    let m = w.doc.model(page).unwrap();
    m.dev_texts().map(|t| t.text.clone()).chain(m.texts.iter().map(|t| t.text.clone())).collect()
}

fn titles(w: &Workspace, page: i64) -> Vec<(i64, String)> {
    kxsdk::api::plant::sheets::page_functions(w.doc.store().unwrap(), page).into_iter().map(|f| (f.column, f.title)).collect()
}

fn agg_tags(w: &Workspace) -> Vec<String> {
    w.doc.plant_model().map(|k| k.aggregates.iter().map(|a| a.tag()).collect()).unwrap_or_default()
}

/// The tags the test added: the plant model of the sample starts with `start` units.
fn new_tags(w: &Workspace, start: usize) -> Vec<String> {
    agg_tags(w).into_iter().skip(start).collect()
}

fn labels(w: &Workspace) -> usize {
    w.doc.plant_model().unwrap().princ_labels.len()
}

fn marks(w: &Workspace) -> usize {
    w.doc.plant_model().unwrap().dp_marks.len()
}

/// Box (x0, y0, x1, y1) of everything on the sheet that is no form.
fn content_box(w: &mut Workspace, page: i64) -> [f64; 4] {
    let items = w.doc.page_items(page);
    let m = w.doc.model(page).unwrap();
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for it in items.iter() {
        let one = kxsdk::api::geom::prim_bbox(&it.prim);
        if it.obj.is_some_and(|o| !matches!(m.what(o), What::Form)) && one.iter().all(|v| v.is_finite()) {
            b = [b[0].min(one[0]), b[1].min(one[1]), b[2].max(one[2]), b[3].max(one[3])];
        }
    }
    b
}

/// A free spot on the principle sheet beside its drawing, where pumps and typicals do not touch anything.
fn free_spot(w: &mut Workspace) -> [f64; 2] {
    let b = content_box(w, PAGE);
    [b[0] - 200.0, b[1] - 150.0]
}

/// Library with the principle symbols (pump FHP001 …) and a workspace that knows it; the folder stays while `_lib` lives.
fn with_symbols(w: &mut Workspace, tag: &str) -> kxtest::Temp {
    let temp = kxtest::Temp::new(&format!("pr-lib-{tag}"));
    let group = kxmodel::library::GroupContent::new("P", "Prinzip", kxsdk::api::library::principle::symbols());
    let root = kxadapter::ewf::write_library(temp.path(), &kxmodel::library::LibraryContent::new("Firma HLK", ("FH", "HLK"), vec![group])).unwrap();
    w.doc.book = SymbolBook::load(&[root]);
    temp
}

/// Two pumps on the principle sheet, 300 pt apart, from `at`; their placements.
fn place_pumps(w: &mut Workspace, at: [f64; 2]) -> Vec<PlacementId> {
    let pump = {
        let info = w.doc.book.find("FHP001").expect("Pumpe in der Testbibliothek");
        w.doc.book.symbol(&info.path).unwrap()
    };
    let mut syms = Vec::new();
    for x in [at[0], at[0] + 300.0] {
        let ids = w.doc.edit(PAGE, |s| kxsdk::api::ops::place(s, PAGE, &pump, [x, at[1]], None)).unwrap().value;
        let m = w.doc.model(PAGE).unwrap();
        syms.push(ids.iter().find_map(|id| m.device_of(*id).and_then(|d| d.placement)).expect("die Pumpe ist ein Gerät"));
    }
    syms
}

// ------------------------------------------------------------------ Catalog

#[test]
fn catalog_command_overview_and_start_catalog() {
    let (mut w, _p) = open("catalog");
    let temp = kxtest::Temp::new("pr-cat-start");
    let dir = temp.join("katalog");
    let arg = format!("katalog={}", dir.display());
    let r = principle::catalog(&mut w, Some(&arg));
    assert!(r.ok && r.message.contains("Kein Katalog"), "{}", r.message);
    // without a catalog the dialog offers the built-in list
    let (b, from) = principle::aggregate_choices(Some(&dir));
    assert!(!from && b.len() == 18 && b[0].code == "PU" && b.iter().all(|c| c.type_id.is_none()));
    let ov = principle::catalog_overview(Some(&dir));
    assert!(!ov.exists && ov.types.is_empty());
    // start catalog
    let r = principle::catalog(&mut w, Some(&format!("{arg};aktion=startkatalog")));
    assert!(r.ok && r.message.contains("18"), "{}", r.message);
    let r = principle::catalog(&mut w, Some(&format!("{arg};aktion=startkatalog")));
    assert!(r.ok && r.message.contains("schon"), "{}", r.message);
    let r = principle::catalog(&mut w, Some(&arg));
    assert!(r.ok && r.message.contains("18 Aggregattypen") && r.message.contains("18 Entwurf"), "{}", r.message);
    let r = principle::catalog(&mut w, Some(&format!("{arg};suche=pumpe")));
    assert!(r.ok && r.message.contains("Treffer") && r.message.contains("Pumpe"), "{}", r.message);
    let r = principle::catalog(&mut w, Some(&format!("{arg};aktion=tanzen")));
    assert!(!r.ok, "{}", r.message);
    // data for the UI
    let (c, from) = principle::aggregate_choices(Some(&dir));
    assert!(from && c.len() == 18 && c[0].code == "PU" && c[0].type_id.as_deref() == Some("aggr.pu"));
    assert!(c[0].params.iter().any(|p| p.key == "drive"));
    let ov = principle::catalog_overview(Some(&dir));
    assert!(ov.exists && ov.types.len() == 18);
    let json = serde_json::to_string(&ov).unwrap();
    assert!(json.contains("aggr.pu") && json.contains("datapoints"));
    assert!(!w.flags().can_undo && !w.flags().dirty);
}

// ------------------------------------------------------------------ Unit

#[test]
fn aggregate_goes_into_the_model_numbers_run_and_params_are_checked() {
    let (mut w, _p) = open("agg-model");
    let (_t, _cat, ca) = catalog("agg-model");
    let start = agg_tags(&w).len();
    let file_before = std::fs::read(sidecar(&w)).ok();
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;name=Heizgruppenpumpe;anlage=L01;{ca}")));
    assert!(r.ok && r.message.contains("PU001 Heizgruppenpumpe") && r.message.contains("=L01"), "{}", r.message);
    assert!(r.changed.is_empty(), "ohne Blatt ändert sich nur das Modell");
    assert!(w.flags().can_undo && w.flags().dirty, "a change of the model alone is a step and an unsaved change");
    let a = &w.doc.plant_model().unwrap().aggregates[start];
    assert_eq!((a.anl.as_str(), a.tag().as_str(), a.type_id.as_str(), a.type_seen), ("L01", "PU001", "aggr.pu", 1));
    assert_eq!(std::fs::read(sidecar(&w)).ok(), file_before, "the project file is written with saving");
    w.save().unwrap();
    assert!(!w.flags().dirty);
    let on_disk = std::fs::read_to_string(sidecar(&w)).expect("Projektdatei beim Speichern geschrieben");
    assert!(on_disk.contains("Heizgruppenpumpe") && on_disk.contains("aggr.pu"), "{on_disk}");
    // numbers count up, also through the type's id, and the name otherwise comes from the type
    let r = principle::aggregate(&mut w, Some(&format!("typ=aggr.pu;anlage=L01;{ca}")));
    assert!(r.ok && r.message.contains("PU002 Pumpe"), "{}", r.message);
    // own number, duplicates rejected
    let r = principle::aggregate(&mut w, Some(&format!("typ=pu;nummer=7;anlage=L01;{ca}")));
    assert!(r.ok && r.message.contains("PU007"), "{}", r.message);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;nummer=7;anlage=L01;{ca}")));
    assert!(!r.ok && r.message.contains("schon"), "{}", r.message);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;nummer=abc;anlage=L01;{ca}")));
    assert!(!r.ok && r.message.contains("Ziffern"), "{}", r.message);
    assert_eq!(new_tags(&w, start), vec!["PU001", "PU002", "PU007"]);
    // parameters: only deviations from the default are saved
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;anlage=L01;param.drive=fu;param=voltage_v:400;{ca}")));
    assert!(r.ok, "{}", r.message);
    let model = w.doc.plant_model().unwrap();
    let p = &model.aggregates.last().unwrap().params;
    assert_eq!(p.get("drive").map(String::as_str), Some("fu"));
    assert!(!p.contains_key("voltage_v"), "400 ist der Vorgabewert: {p:?}");
    for (arg, part) in [
        ("typ=PU;anlage=L01;param.drive=zauber", "nicht erlaubt"),
        ("typ=PU;anlage=L01;param.farbe=rot", "keinen Parameter"),
        ("typ=PU;anlage=L01;param=unsinn", "schlüssel:wert"),
        ("typ=XX;anlage=L01", "gibt es nicht"),
        ("anlage=L01", "Kein Typ"),
        ("typ=PU;anlage=L01;produkt=prod.gibts-nicht", "Produkt"),
        ("typ=PU;blatt=99", "Blatt 99"),
        ("typ=PU;blatt=abc", "keine Zahl"),
    ] {
        let n = agg_tags(&w).len();
        let r = principle::aggregate(&mut w, Some(&format!("{arg};{ca}")));
        assert!(!r.ok && r.message.contains(part), "{arg}: {}", r.message);
        assert_eq!(agg_tags(&w).len(), n, "{arg}: nichts angelegt");
    }
    // without plant and page: the plant of the selected page, dots in the name are allowed
    w.view.set_sel_page(PAGE);
    let r = principle::aggregate(&mut w, Some(&format!("typ=VE;{ca}")));
    assert!(r.ok && r.message.contains("=L01"), "{}", r.message);
    // proposal for the dialog
    let d = principle::aggregate_defaults(&w, PAGE, "PU", "Pumpe").unwrap();
    assert_eq!((d.anl.as_str(), d.num.as_str(), d.columns), ("L01", "009", 8));
    assert!(principle::aggregate_defaults(&w, 99, "PU", "x").is_none());
    assert!(w.flags().can_undo, "the units are steps of the model");
}

#[test]
fn aggregate_with_title_is_one_undo_step_for_the_schema() {
    let (mut w, _p) = open("agg-title");
    let (_t, cat, ca) = catalog("agg-title");
    let start = agg_tags(&w).len();
    let before = all_bytes(&mut w);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;name=Umwälzpumpe;blatt={PAGE};spalte=2;{ca}")));
    assert!(r.ok && r.changed == vec![PAGE], "{}", r.message);
    assert!(r.message.contains("Spalte 2") && r.message.contains(&format!("Blatt {PAGE}")), "{}", r.message);
    assert!(titles(&w, PAGE).contains(&(2, "PU001 Umwälzpumpe".into())), "{:?}", titles(&w, PAGE));
    assert!(w.flags().can_undo && w.flags().dirty);
    // the model knows it, the reconciliation finds nothing about it
    assert_eq!(new_tags(&w, start), vec!["PU001"]);
    let f = principle::reconcile_findings(&mut w, Some(&cat));
    assert!(f.iter().all(|x| x.tag != "PU001" || (x.kind != "Ansicht fehlt" && x.kind != "Nicht im Modell" && x.kind != "Name abweichend")), "{f:?}");
    let after = all_bytes(&mut w);
    assert_ne!(before, after);
    // undo: the page and the model are as before
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
    assert!(new_tags(&w, start).is_empty());
    assert!(!principle::reconcile_findings(&mut w, Some(&cat)).iter().any(|x| x.tag == "PU001"));
    assert!(w.redo());
    assert_eq!(after, all_bytes(&mut w));
    assert_eq!(new_tags(&w, start), vec!["PU001"]);
    // errors: the page's plant does not match, the column does not exist; nothing created, no step
    let n = agg_tags(&w).len();
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;blatt={PAGE};anlage=ZZ;{ca}")));
    assert!(!r.ok && r.message.contains("gehört zur Anlage =L01"), "{}", r.message);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;blatt={PAGE};spalte=9;{ca}")));
    assert!(!r.ok && r.message.contains("8 Spalten"), "{}", r.message);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;blatt={PAGE};spalte=x;{ca}")));
    assert!(!r.ok && r.message.contains("keine Zahl"), "{}", r.message);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;blatt={PAGE};makro=GibtEsNicht;{ca}")));
    assert!(!r.ok && r.message.contains("Makro"), "{}", r.message);
    assert_eq!(agg_tags(&w).len(), n);
    assert_eq!(after, all_bytes(&mut w));
}

#[test]
fn aggregate_places_a_principle_symbol_with_label_and_data_points() {
    let (mut w, _p) = open("agg-sym");
    let _lib = with_symbols(&mut w, "agg-sym");
    let (_t, _cat, ca) = catalog("agg-sym");
    let (start, labels0, marks0) = (agg_tags(&w).len(), labels(&w), marks(&w));
    let at = free_spot(&mut w);
    let spot = format!("x={};y={}", at[0], at[1]);
    let before = all_bytes(&mut w);
    // errors first: symbol without a spot, unknown symbol, `auto` without a symbol in the catalog type, symbol without a page
    for (arg, part) in [
        (format!("typ=PU;blatt={PAGE};symbol=FHP001"), "Stelle"),
        (format!("typ=PU;blatt={PAGE};symbol=NIX999;{spot}"), "gibt es in den Bibliotheken nicht"),
        (format!("typ=PU;blatt={PAGE};symbol=auto;{spot}"), "kein Prinzip-Symbol"),
        (format!("typ=PU;symbol=FHP001;{spot}"), "brauchen ein Blatt"),
    ] {
        let r = principle::aggregate(&mut w, Some(&format!("{arg};{ca}")));
        assert!(!r.ok && r.message.contains(part), "{arg}: {}", r.message);
    }
    assert_eq!(before, all_bytes(&mut w));
    assert!(new_tags(&w, start).is_empty(), "Fehler legen kein Aggregat an");
    // done: symbol, label and data points in one step
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;name=Pumpe Nord;blatt={PAGE};spalte=1;symbol=FHP001;{spot};aks=L01.PU001;datenpunkte=ja;{ca}")));
    assert!(r.ok && r.changed == vec![PAGE], "{}", r.message);
    assert!(r.message.contains("Beschriftung L01.PU001") && r.message.contains("4 Datenpunkte"), "{}", r.message);
    let plant = w.doc.plant_model().unwrap();
    assert_eq!(plant.princ_labels.len(), labels0 + 1);
    assert_eq!(plant.princ_labels.last().unwrap().aks, "L01.PU001");
    assert_eq!(plant.dp_marks.len(), marks0 + 1);
    assert_eq!(plant.dp_marks.last().unwrap().codes, vec!["S01", "B01", "A01", "B02"]);
    let texts = sheet_texts(&w, PAGE);
    assert!(texts.iter().any(|t| t == "L01.PU001") && texts.iter().any(|t| t == "Pumpe Nord"), "Textgruppe aus dem Modell: {texts:?}");
    assert!(texts.iter().any(|t| t == "S01") && texts.iter().any(|t| t == "B02"), "Datenpunkte: {texts:?}");
    // one undo step for everything on the page
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
}

#[test]
fn datapoint_command_shows_hides_and_toggles_marks_at_a_symbol() {
    let (mut w, _p) = open("dp");
    let _lib = with_symbols(&mut w, "dp");
    let (_t, cat_dir, ca) = catalog("dp");
    let marks0 = marks(&w);
    let at = free_spot(&mut w);
    // unit with symbol and label, without data points
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;blatt={PAGE};symbol=FHP001;x={};y={};aks=L01.PU001;{ca}", at[0], at[1])));
    assert!(r.ok && !r.message.contains("Datenpunkte"), "{}", r.message);
    let sym = w.doc.plant_model().unwrap().princ_labels.last().unwrap().sym;
    assert_eq!(marks(&w), marks0);
    // required data points for the dialog
    let want = principle::datapoint_targets(&w, "L01.PU001", Some(&cat_dir));
    assert_eq!(want.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), vec!["S01", "B01", "A01", "B02"]);
    assert!(principle::datapoint_targets(&w, "L01.XX999", Some(&cat_dir)).is_empty());
    // errors
    let r = principle::datapoint(&mut w, Some("aktion=tanzen"));
    assert!(!r.ok, "{}", r.message);
    let r = principle::datapoint(&mut w, Some(&format!("blatt={PAGE};{ca}")));
    assert!(!r.ok && r.message.contains("Symbol"), "ohne Symbol und Auswahl: {}", r.message);
    let r = principle::datapoint(&mut w, Some(&format!("blatt={PAGE};symbol=99999;{ca}")));
    assert!(!r.ok && r.message.contains("AKS"), "{}", r.message);
    let r = principle::datapoint(&mut w, Some(&format!("aktion=ausblenden;blatt={PAGE};symbol={sym};{ca}")));
    assert!(r.ok && r.message.contains("keine Datenpunkte"), "{}", r.message);
    let base = all_bytes(&mut w);
    // show: one step, four circles with codes
    let r = principle::datapoint(&mut w, Some(&format!("zeigen;blatt={PAGE};symbol={sym};{ca}")));
    assert!(r.ok && r.changed == vec![PAGE] && r.message.contains("4 Kreise"), "{}", r.message);
    let shown = all_bytes(&mut w);
    assert_ne!(base, shown);
    assert_eq!(marks(&w), marks0 + 1);
    let again = principle::datapoint(&mut w, Some(&format!("zeigen;blatt={PAGE};symbol={sym};{ca}")));
    assert!(again.ok && again.message.contains("schon") && again.changed.is_empty(), "{}", again.message);
    // toggle hides; the selection gives the symbol
    let element = w.doc.model(PAGE).unwrap().devices.iter().find(|d| d.placement == Some(sym)).expect("das Symbol der Pumpe").symbol;
    w.select_ids(PAGE, [element]);
    let r = principle::datapoint(&mut w, Some(&ca));
    assert!(r.ok && r.message.contains("ausgeblendet"), "{}", r.message);
    assert_eq!(base, all_bytes(&mut w), "ausgeblendet = wie vorher");
    assert_eq!(marks(&w), marks0);
    // show again, undo takes the circles off the page
    let r = principle::datapoint(&mut w, Some(&ca));
    assert!(r.ok && r.message.contains("angezeigt"), "{}", r.message);
    assert!(w.undo());
    assert_eq!(base, all_bytes(&mut w));
    // a unit without data points in the catalog type: says so
    edit_model(&mut w, |plant| plant.dp_marks.clear());
    let r = principle::datapoint(&mut w, Some(&format!("aks=L01.XX001;blatt={PAGE};symbol={sym};{ca}")));
    assert!(!r.ok && r.message.contains("Soll-Datenpunkte"), "{}", r.message);
}

// ------------------------------------------------------------------ Pipe

#[test]
fn pipe_draws_a_medium_line_between_ports_as_one_undo_step() {
    let (mut w, _p) = open("pipe");
    let _lib = with_symbols(&mut w, "pipe");
    // two pumps on the principle page
    let at = free_spot(&mut w);
    let syms = place_pumps(&mut w, at);
    // the principle page has own symbols already; only our two pumps should count
    let ports: Vec<principle::PipePort> = principle::pipe_ports(&w, PAGE).into_iter().filter(|p| p.sym.is_some_and(|s| syms.contains(&s))).collect();
    assert_eq!(ports.len(), 4, "{ports:?}");
    let p1 = ports.iter().filter(|p| p.sym == Some(syms[0])).map(|p| p.pt).max_by(|a, b| a[0].total_cmp(&b[0])).unwrap(); // Druckseite der ersten Pumpe
    let p2 = ports.iter().filter(|p| p.sym == Some(syms[1])).map(|p| p.pt).min_by(|a, b| a[0].total_cmp(&b[0])).unwrap(); // Saugseite der zweiten
    let nothing = kxtest::Temp::new("pr-media");
    let media = principle::media(Some(&nothing.join("gibt-es-nicht")));
    assert_eq!(media.len(), 16);
    assert_eq!((media[0].name.as_str(), media[0].short.as_str(), media[0].color.as_str(), media[0].index), ("Heizung Vorlauf", "HV", "#D03030", 1));
    assert!(serde_json::to_string(&media).unwrap().contains("Zuluft"));

    // plan: ends snap to the pins, the pipe is straight and nothing is drawn
    let before = all_bytes(&mut w);
    let plan = principle::pipe_plan(&mut w, PAGE, [p1[0] + 1.0, p1[1] - 1.0], [p2[0] - 1.5, p2[1]], Some("HV"), None).unwrap();
    assert!(plan.from_port && plan.to_port, "{plan:?}");
    assert_eq!(plan.path, vec![p1, p2], "gerade Verbindung zweier fluchtender Anschlüsse");
    assert_eq!(plan.medium.as_deref(), Some("Heizung Vorlauf"));
    assert_eq!(before, all_bytes(&mut w));

    // command: medium, arrow and code
    let known = w.doc.model(PAGE).unwrap().order.clone();
    let arg = format!("blatt={PAGE};medium=Heizung Vorlauf;von={},{};nach={},{};pfeil=vor;kuerzel=ja", p1[0], p1[1], p2[0], p2[1]);
    let r = principle::pipe(&mut w, Some(&arg));
    assert!(r.ok && r.changed == vec![PAGE], "{}", r.message);
    assert!(r.message.contains("Heizung Vorlauf") && r.message.contains("Fliesspfeil") && r.message.contains("Kürzel"), "{}", r.message);
    new_pipe_work(&w, &known, true);
    let base = steps(&mut w) - 1;
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert_eq!(steps(&mut w), base, "genau ein Schritt");

    // ordinary wire without medium, backward arrow
    let r = principle::pipe(&mut w, Some(&format!("blatt={PAGE};von={},{};nach={},{}", p1[0], p1[1], p2[0], p2[1])));
    assert!(r.ok && r.message.contains("Leitung"), "{}", r.message);
    assert!(w.undo());

    // errors: nothing drawn, no step
    for (arg, part) in [
        (format!("blatt={PAGE}"), "Anfang und Ende"),
        (format!("blatt={ELECTRICAL};medium=HV;von=100,100;nach=200,200"), "kein Prinzipschema"),
        (format!("blatt={PAGE};medium=Zauberwasser;von=100,100;nach=200,200"), "Medium"),
        (format!("blatt={PAGE};medium=HV;von=100,100;nach=100,100"), "übereinander"),
        (format!("blatt={PAGE};medium=HV;von=100;nach=200,200"), "verstehe ich nicht"),
        (format!("blatt={PAGE};von=100,100;nach=200,200;pfeil=vor"), "gehören zu einem Medium"),
        (format!("blatt={PAGE};medium=HV;von=100,100;nach=200,200;pfeil=quer"), "vor oder rueck"),
        ("blatt=99;medium=HV;von=100,100;nach=200,200".to_string(), "Blatt 99"),
    ] {
        let r = principle::pipe(&mut w, Some(&arg));
        assert!(!r.ok && r.message.contains(part), "{arg}: {}", r.message);
    }
    assert_eq!(before, all_bytes(&mut w));
    assert_eq!(steps(&mut w), base, "no step");
    // free on the page (no pin): a right-angled route in the core's line mode
    let (a, b) = ([at[0], at[1] - 60.0], [at[0] + 100.0, at[1] - 20.0]);
    let plan = principle::pipe_plan(&mut w, PAGE, a, b, Some("Zuluft"), None).unwrap();
    assert!(!plan.from_port && !plan.to_port && plan.path.len() >= 2 && plan.path.first() == Some(&a) && plan.path.last() == Some(&b), "{plan:?}");
    assert!(serde_json::to_string(&plan).unwrap().contains("Zuluft"));
    // a plan without a route is not drawn
    let bad = principle::PipePlan { page: PAGE, medium: None, path: vec![[0.0, 0.0]], from_port: false, to_port: false };
    assert!(!principle::apply_pipe(&mut w, &bad, None, false, None).ok);
}

/// The pipe check also compares the network with the plant model: a unit drawn without a pipe, and a pump that has
/// different media at its connections.
#[test]
fn the_pipe_check_compares_the_network_with_the_plant_model() {
    let (mut w, _p) = open("pipe-check");
    let _lib = with_symbols(&mut w, "pipe-check");
    let (_t, _cat, ca) = catalog("pipe-check");
    let findings = |w: &mut Workspace, part: &str| w.doc.pipe_check().expect("Rohrnetz").items.iter().filter(|f| f.text.contains("L01.PU001") && f.text.contains(part)).count();
    assert_eq!(findings(&mut w, "L01.PU001"), 0);

    // a pump with its text group, and no pipe at all
    let at = free_spot(&mut w);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;name=Pumpe Nord;blatt={PAGE};spalte=1;symbol=FHP001;x={};y={};aks=L01.PU001;{ca}", at[0], at[1])));
    assert!(r.ok, "{}", r.message);
    assert_eq!(findings(&mut w, "keinen Rohranschluss"), 1);
    let found = w.doc.pipe_check().unwrap().items.into_iter().find(|f| f.text.contains("keinen Rohranschluss")).unwrap();
    assert!(found.rule == "Rohrnetz" && found.page == PAGE && !found.objs.is_empty(), "{found:?}");

    // heating flow on one side, cold water on the other: a pump moves one medium
    let sym = w.doc.plant_model().unwrap().princ_labels.last().expect("the text group of the pump").sym;
    let ports: Vec<[f64; 2]> = principle::pipe_ports(&w, PAGE).into_iter().filter(|p| p.sym == Some(sym)).map(|p| p.pt).collect();
    assert_eq!(ports.len(), 2, "{ports:?}");
    let (left, right) = (*ports.iter().min_by(|a, b| a[0].total_cmp(&b[0])).unwrap(), *ports.iter().max_by(|a, b| a[0].total_cmp(&b[0])).unwrap());
    for (from, to, medium) in [(left, [left[0] - 80.0, left[1]], "Heizung Vorlauf"), (right, [right[0] + 80.0, right[1]], "Kaltwasser")] {
        let r = principle::pipe(&mut w, Some(&format!("blatt={PAGE};medium={medium};von={},{};nach={},{}", from[0], from[1], to[0], to[1])));
        assert!(r.ok, "{}", r.message);
    }
    assert_eq!(findings(&mut w, "keinen Rohranschluss"), 0, "both connections have a pipe now");
    assert_eq!(findings(&mut w, "verschiedene Medien"), 1);
    // flow and return of one circuit are no mistake
    assert!(w.undo());
    let r = principle::pipe(&mut w, Some(&format!("blatt={PAGE};medium=Heizung Rücklauf;von={},{};nach={},{}", right[0], right[1], right[0] + 80.0, right[1])));
    assert!(r.ok, "{}", r.message);
    assert_eq!(findings(&mut w, "verschiedene Medien"), 0);
}

// ------------------------------------------------------------------ Reconciliation

fn do_action(w: &mut Workspace, cat: &str, f: &ReconFinding, label_part: &str) -> kxcore::CommandOut {
    let a = f.actions.iter().find(|a| a.label.contains(label_part)).unwrap_or_else(|| panic!("keine Handlung „{label_part}“ bei {f:?}"));
    principle::reconcile(w, Some(&format!("{};{cat}", a.arg)))
}

fn find<'a>(list: &'a [ReconFinding], kind: &str, tag: &str) -> &'a ReconFinding {
    list.iter().find(|f| f.kind == kind && f.tag == tag).unwrap_or_else(|| panic!("kein Befund „{kind}“ zu {tag}: {list:?}"))
}

/// The units of the sample have no title in the schematic: take them out of the model (the app's own action), so only the
/// differences a test makes show up.
fn drop_sample_aggregates(w: &mut Workspace) {
    // the first change moves the aggregates to the project and gives them its ids: read the list again each time
    while let Some(id) = w.doc.plant_model().unwrap().aggregates.first().map(|a| a.id) {
        let r = principle::reconcile(w, Some(&format!("aktion=entfernen;id={id}")));
        assert!(r.ok, "{}", r.message);
    }
    assert!(agg_tags(w).is_empty());
}

#[test]
fn reconcile_reports_and_fixes_model_schema_differences_one_step_each() {
    let (mut w, _p) = open("recon");
    let (_t, cat_dir, ca) = catalog("recon");
    // the sample's units are all missing in the schematic: that is the first difference
    let r = principle::reconcile(&mut w, Some(&ca));
    assert!(r.ok && r.message.contains("Abgleich: 6 Warnungen"), "{}", r.message);
    drop_sample_aggregates(&mut w);
    // empty: nothing to report
    let r = principle::reconcile(&mut w, Some(&ca));
    assert!(r.ok && r.message.contains("stimmen überein"), "{}", r.message);
    // a title in the schematic the model does not know
    add_title(&mut w, PAGE, 3, "TF007 Vorlauffühler");
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let f = find(&list, "Nicht im Modell", "TF007");
    assert_eq!((f.severity, f.anl.as_str(), f.pages.clone()), ("hinweis", "L01", vec![PAGE]));
    assert!(serde_json::to_string(&list).unwrap().contains("uebernehmen"));
    let r = principle::reconcile(&mut w, Some(&ca));
    assert!(r.ok && r.message.contains("Abgleich: 0 Warnungen, 1 Hinweise"), "{}", r.message);
    let before = all_bytes(&mut w);
    let r = do_action(&mut w, &ca, f, "übernehmen");
    assert!(r.ok && r.message.contains("TF007 Vorlauffühler"), "{}", r.message);
    assert_eq!(agg_tags(&w), vec!["TF007"]);
    assert_eq!(w.doc.plant_model().unwrap().aggregates[0].type_id, "aggr.tf", "Katalogtyp zum Code");
    assert_eq!(before, all_bytes(&mut w), "das Schema bleibt unverändert");
    assert!(principle::reconcile_findings(&mut w, Some(&cat_dir)).iter().all(|f| f.kind != "Nicht im Modell"));
    let r = do_action(&mut w, &ca, f, "übernehmen");
    assert!(!r.ok, "zweites Mal: {}", r.message);

    // renumbered in EWF: model PU001, the schematic now has PU005
    assert!(principle::aggregate(&mut w, Some(&format!("typ=PU;name=Pumpe;anlage=L01;{ca}"))).ok);
    add_title(&mut w, PAGE, 1, "PU005 Pumpe");
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let missing = find(&list, "Ansicht fehlt", "PU001");
    assert_eq!(missing.severity, "warnung");
    let unknown = find(&list, "Nicht im Modell", "PU005");
    assert!(unknown.actions.iter().any(|a| a.label.contains("umnummeriert")), "{:?}", unknown.actions);
    let r = do_action(&mut w, &ca, missing, "Ist PU005");
    assert!(r.ok && r.message.contains("PU001 → PU005"), "{}", r.message);
    assert_eq!(agg_tags(&w), vec!["TF007", "PU005"]);
    assert!(principle::reconcile_findings(&mut w, Some(&cat_dir)).iter().all(|f| f.tag != "PU005" && f.tag != "PU001"));

    // name changed in the schematic: adopt into the model …
    add_title(&mut w, PAGE, 4, "TF007 Rücklauf");
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let name = list.iter().find(|f| f.kind == "Name abweichend" && f.tag == "TF007").expect("Name abweichend");
    let r = do_action(&mut w, &ca, name, "übernehmen");
    assert!(r.ok && r.message.contains("TF007"), "{}", r.message);
    assert_eq!(w.doc.plant_model().unwrap().find_tag("L01", "TF007").unwrap().name, "Rücklauf");
    // … or reset the schematic: one step, the page changes and comes back with undo
    let pu5 = w.doc.plant_model().unwrap().find_tag("L01", "PU005").unwrap().id;
    edit_model(&mut w, |plant| plant.get_mut(pu5).unwrap().name = "Ladepumpe".into());
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let diff = find(&list, "Name abweichend", "PU005");
    assert!(diff.text.contains("Ladepumpe"));
    let before = all_bytes(&mut w);
    let r = do_action(&mut w, &ca, diff, "Schema zurücksetzen");
    assert!(r.ok && r.message.contains("zurückgesetzt") && !r.changed.is_empty(), "{}", r.message);
    assert!(titles(&w, PAGE).iter().any(|t| t.1 == "PU005 Ladepumpe"), "{:?}", titles(&w, PAGE));
    assert_ne!(before, all_bytes(&mut w));
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert!(w.flags().can_undo, "the earlier steps of the model stay");
    // reset again and then nothing more to do
    assert!(do_action(&mut w, &ca, diff, "Schema zurücksetzen").ok);
    let r = principle::reconcile(&mut w, Some(&format!("aktion=zuruecksetzen;id={pu5};{ca}")));
    assert!(r.ok && r.message.contains("stimmen schon") && r.changed.is_empty(), "{}", r.message);

    // remove: gone from the model, the number stays taken
    let id = w.doc.plant_model().unwrap().find_tag("L01", "TF007").unwrap().id;
    let r = principle::reconcile(&mut w, Some(&format!("aktion=entfernen;id={id}")));
    assert!(r.ok && r.message.contains("gesperrt"), "{}", r.message);
    assert_eq!(w.doc.plant_model().unwrap().next_num("L01", "TF", &[]), "008");
    let r = principle::reconcile(&mut w, Some(&format!("aktion=entfernen;id={id}")));
    assert!(!r.ok && r.message.contains("nicht mehr"), "{}", r.message);
    w.save().unwrap();
    let side = kxsdk::api::project::sidecar::KProject::load(&sidecar(&w)).expect("the sidecar");
    assert!(side.objects.contains("\"number\": \"005\""), "the aggregate is among the own objects");
}

#[test]
fn reconcile_handles_catalog_links_and_parameters() {
    let (mut w, _p) = open("recon-cat");
    let (_t, cat_dir, ca) = catalog("recon-cat");
    assert!(principle::aggregate(&mut w, Some(&format!("typ=PU;blatt={PAGE};spalte=1;{ca}"))).ok);
    let id = w.doc.plant_model().unwrap().find_tag("L01", "PU001").unwrap().id;
    // the catalog entry changes: finding with change log, "gesehen" settles it
    let mut cat = Catalog::open(&cat_dir);
    let mut t = cat.aggregate_type("aggr.pu").unwrap().clone();
    t.note = "neu".into();
    cat.save_type(t, Some(1), &Author("Test".into()), "Hinweis").unwrap();
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let newer = find(&list, "Katalog geändert", "PU001");
    assert_eq!(newer.severity, "warnung");
    assert!(do_action(&mut w, &ca, newer, "gesehen").ok);
    assert!(principle::reconcile_findings(&mut w, Some(&cat_dir)).iter().all(|f| f.kind != "Katalog geändert"));
    // without a catalog type (adopted from the schematic): link
    edit_model(&mut w, |plant| plant.get_mut(id).unwrap().type_id.clear());
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let un = find(&list, "Ohne Katalogtyp", "PU001");
    assert_eq!(un.severity, "hinweis");
    let r = do_action(&mut w, &ca, un, "verknüpfen");
    assert!(r.ok && r.message.contains("aggr.pu"), "{}", r.message);
    assert_eq!(w.doc.plant_model().unwrap().get(id).unwrap().type_id, "aggr.pu");
    let r = principle::reconcile(&mut w, Some(&format!("aktion=verknuepfen;id={id};typ=aggr.gibts-nicht;{ca}")));
    assert!(!r.ok && r.message.contains("gibt es nicht"), "{}", r.message);
    // a parameter value the type no longer allows
    edit_model(&mut w, |plant| {
        plant.get_mut(id).unwrap().params.insert("drive".into(), "zauber".into());
    });
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let bad = find(&list, "Parameter", "PU001");
    assert!(bad.text.contains("zauber"));
    assert!(do_action(&mut w, &ca, bad, "entfernen").ok);
    assert!(w.doc.plant_model().unwrap().get(id).unwrap().params.is_empty());
    let r = principle::reconcile(&mut w, Some(&format!("aktion=parameter_entfernen;id={id};key=drive;{ca}")));
    assert!(!r.ok && r.message.contains("gibt es nicht"), "{}", r.message);
    // discontinued
    let mut cat = Catalog::open(&cat_dir);
    cat.set_type_status("aggr.pu", kxcatalog::Status::Deprecated, None, &Author("Test".into())).unwrap();
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    assert!(list.iter().any(|f| f.kind == "Abgekündigt" && f.tag == "PU001"), "{list:?}");
    // the findings are also rows of the findings table
    let rows = principle::reconcile_problems(&mut w, Some(&cat_dir));
    assert!(!rows.is_empty() && rows.iter().all(|p| p.source == "Abgleich" && !p.text.is_empty()));
    // without a catalog (empty folder) the catalog findings are left out
    let nothing = kxtest::Temp::new("pr-leer");
    let list = principle::reconcile_findings(&mut w, Some(nothing.path()));
    assert!(list.iter().all(|f| f.kind != "Abgekündigt" && f.kind != "Katalog geändert"));
}

#[test]
fn reconcile_rejects_bad_actions_and_adopts_all_titles() {
    let (mut w, _p) = open("recon-bad");
    let (_t, _cat, ca) = catalog("recon-bad");
    let start = agg_tags(&w).len();
    let saved = std::fs::read(sidecar(&w)).expect("die Projektdatei des Beispiels");
    for (arg, part) in [
        ("aktion=tanzen", "Unbekannte Aktion"),
        ("aktion=entfernen", "Welches Aggregat"),
        ("aktion=entfernen;id=abc", "keine Zahl"),
        ("aktion=nachfuehren;id=77", "nicht mehr"),
        ("aktion=gesehen;id=77", "nicht mehr"),
        ("aktion=uebernehmen;anlage=L01;tag=XX999", "steht in keinem"),
        ("aktion=alle_uebernehmen", "Keine neuen"),
    ] {
        let r = principle::reconcile(&mut w, Some(&format!("{arg};{ca}")));
        assert!(!r.ok && r.message.contains(part), "{arg}: {}", r.message);
    }
    assert!(!w.flags().can_undo && !w.flags().dirty);
    assert_eq!(std::fs::read(sidecar(&w)).unwrap(), saved, "Fehleingaben ändern die Projektdatei nicht");
    // adopt all titles
    for (c, t) in [(1, "PU003 Pumpe"), (2, "VE005 Ventilator"), (3, "Steuersicherung")] {
        add_title(&mut w, PAGE, c, t);
    }
    let r = principle::reconcile(&mut w, Some(&format!("aktion=alle_uebernehmen;{ca}")));
    assert!(r.ok && r.message.contains("2 Aggregate"), "{}", r.message);
    assert_eq!(new_tags(&w, start), vec!["PU003", "VE005"]);
    assert_eq!(w.doc.plant_model().unwrap().next_num("L01", "PU", &[]), "004");
}

#[test]
fn aggregate_puts_a_company_macro_under_the_title() {
    // the motor of sheet 102 as a macro, put under a title on the empty sheet 105
    let (mut w, _p) = open("agg-macro");
    let (_t, _cat, ca) = catalog("agg-macro");
    let motor = w.doc.model(102).unwrap().devices.iter().find(|d| d.tag() == "-102M2").expect("Motor -102M2").members.clone();
    w.select_ids(102, motor);
    let macros = kxtest::Temp::new("pr-macros");
    assert!(kxcore::insert::save_objects(&mut w, macros.path(), "Motor", false).ok);
    w.view.clear_selection();
    let file = macros.join("Motor.kxd");
    let before = all_bytes(&mut w);
    let n0 = w.doc.model(105).unwrap().order.len();
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;anlage=L01;blatt=105;spalte=6;makro={};{ca}", file.display())));
    assert!(r.ok && r.changed == vec![105] && r.message.contains("Makro eingesetzt"), "{}", r.message);
    assert!(w.doc.model(105).unwrap().order.len() > n0 + 1, "Titel und Makro");
    assert!(titles(&w, 105).iter().any(|t| t.1 == "PU001 Pumpe"), "{:?}", titles(&w, 105));
    let tags_of = |w: &Workspace, page: i64| -> Vec<String> { w.doc.model(page).unwrap().devices.iter().map(|d| d.tag()).filter(|t| !t.is_empty()).collect() };
    assert!(!tags_of(&w, 105).is_empty(), "das Makro bringt ein Gerät");
    let all: Vec<String> = [102, 105].iter().flat_map(|p| tags_of(&w, *p)).collect();
    assert_eq!(all.iter().filter(|t| t.as_str() == "-102M2").count(), 1, "die Kopie bekommt ein neues Kennzeichen: {all:?}");
    // title and macro are one step
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
}

// ------------------------------------------------------------------ Pipe as a pointer tool

fn ev(kind: &str, page: i64, p: [f64; 2]) -> InputEv {
    InputEv { kind: kind.into(), page, x: p[0], y: p[1], tol: 2.0, shift: false, alt: false, ctrl: false }
}

#[test]
fn pipe_tool_previews_sets_the_start_and_draws_with_the_second_click_as_one_step() {
    let (mut w, _p) = open("pipe-tool");
    let _lib = with_symbols(&mut w, "pipe-tool");
    let at = free_spot(&mut w);
    let syms = place_pumps(&mut w, at);
    w.save().unwrap();
    let ports: Vec<principle::PipePort> = principle::pipe_ports(&w, PAGE).into_iter().filter(|p| p.sym.is_some_and(|s| syms.contains(&s))).collect();
    let p1 = ports.iter().filter(|p| p.sym == Some(syms[0])).map(|p| p.pt).max_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
    let p2 = ports.iter().filter(|p| p.sym == Some(syms[1])).map(|p| p.pt).min_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
    let before = all_bytes(&mut w);
    let base = steps(&mut w);

    // errors when switching on: nothing is switched on
    for (arg, part) in [("medium=Zauberwasser", "Medium"), ("medium=Leitung;kuerzel=ja", "gehören zu einem Medium"), ("medium=HV;pfeil=quer", "vor oder rueck")] {
        let r = kxcore::exec_arg(&mut w, "pr.pipe", Some(arg));
        assert!(!r.ok && r.message.contains(part), "{arg}: {}", r.message);
        assert_eq!(w.tool(), Tool::Select);
    }

    // switch on through the command (choice window of the UI)
    let r = kxcore::exec_arg(&mut w, "pr.pipe", Some("medium=HV;pfeil=vor;kuerzel=ja"));
    assert!(r.ok && r.message.contains("Heizung Vorlauf"), "{}", r.message);
    assert_eq!(r.flags.as_ref().map(|f| f.tool), Some(Tool::Pipe));
    assert!(serde_json::to_string(&r.flags).unwrap().contains("\"pipe\""));

    // before the start: only the snap point (snaps to the pin), no preview
    let o = w.input(ev("move", PAGE, [p1[0] + 0.5, p1[1] - 0.5]));
    assert_eq!(o.snap, Some(p1));
    assert!(o.preview.is_empty() && o.committed.is_none());
    // the first click sets the start, draws nothing
    let o = w.input(ev("down", PAGE, [p1[0] + 0.5, p1[1] - 0.5]));
    assert!(o.committed.is_none());
    assert_eq!(before, all_bytes(&mut w));
    assert_eq!(steps(&mut w), base, "no step");
    // preview: the route as line pieces, without drawing anything
    let o = w.input(ev("move", PAGE, [p2[0] - 1.0, p2[1] + 1.0]));
    assert_eq!(o.snap, Some(p2));
    assert_eq!(o.preview, vec![[p1[0], p1[1], p2[0], p2[1]]], "gerade Verbindung zweier fluchtender Anschlüsse");
    assert_eq!(before, all_bytes(&mut w));
    // the second click draws: line, flow arrow, code; one step
    let known = w.doc.model(PAGE).unwrap().order.clone();
    let o = w.input(ev("down", PAGE, [p2[0] - 1.0, p2[1] + 1.0]));
    assert!(o.committed.is_some(), "{}", o.message);
    assert!(o.message.contains("Fliesspfeil") && o.message.contains("Kürzel"), "{}", o.message);
    new_pipe_work(&w, &known, false);
    assert_eq!(w.tool(), Tool::Pipe, "das Werkzeug bleibt für das nächste Rohr");
    // after drawing the next pipe starts anew: preview only after a new start
    assert!(w.input(ev("move", PAGE, [p2[0] + 40.0, p2[1] + 40.0])).preview.is_empty());
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert_eq!(steps(&mut w), base, "genau ein Schritt");

    // free on the page, second pipe: start, end, a route in the core's line mode
    let (a, b) = ([at[0], at[1] - 60.0], [at[0] + 100.0, at[1] - 20.0]);
    assert!(w.input(ev("down", PAGE, a)).committed.is_none());
    let o = w.input(ev("move", PAGE, b));
    assert!(!o.preview.is_empty() && o.snap.is_some(), "{:?}", o.preview);
    assert!(w.input(ev("down", PAGE, b)).committed.is_some());
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));

    // on a page without principle: hint, nothing placed
    let o = w.input(ev("move", ELECTRICAL, [100.0, 100.0]));
    assert!(o.hint.as_deref().unwrap_or("").contains("Prinzip"), "{:?}", o.hint);
    assert!(w.input(ev("down", ELECTRICAL, [100.0, 100.0])).committed.is_none());

    // Esc ends the tool; further clicks draw nothing
    assert!(w.input(ev("down", PAGE, p1)).committed.is_none());
    let o = w.input(ev("cancel", PAGE, p1));
    assert_eq!(o.flags.as_ref().map(|f| f.tool), Some(Tool::Select));
    assert_eq!(w.tool(), Tool::Select);
    assert!(w.input(ev("move", PAGE, p2)).preview.is_empty());
    assert_eq!(before, all_bytes(&mut w));
    assert_eq!(steps(&mut w), base, "no step");

    // another tool clears the pipe tool
    assert!(kxcore::exec_arg(&mut w, "pr.pipe", Some("medium=Zuluft")).ok);
    assert!(kxcore::exec(&mut w, "tool.line").ok);
    assert_eq!(w.tool(), Tool::Line);
    assert!(w.input(ev("move", PAGE, p2)).preview.is_empty());
}
