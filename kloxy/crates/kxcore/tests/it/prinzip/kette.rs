//! Aggregat-Kette: aus einem Fühler im Prinzipschema in einem Schritt Klemmen, Kabel und Feldgerät im Stromlaufplan,
//! Gerät mit Anlage, Funktion und AKS, Prinzip-Symbol als Teilsymbol des Geräts. Ein Rückgängig-Schritt.

use super::{add_sheet, field, place_symbol};
use kxcore::{exec, exec_arg, InputEv, Tool, Workspace};
use kxmodel::plcnative::NatChannel;
use kxmodel::{Class, Field, FieldKind, PlacementId};

/// The sensor KTB002 of the HLK library.
fn sensor_file() -> kxmodel::symbol::SymbolDefinition {
    let lib = kxmodel::library::Library::open(&kxtest::vendor("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    kxadapter::ewf::read_library_symbol(&lib.find("KTB002").unwrap()).unwrap()
}

/// The project as a kloxy project with a principle sheet 50 ("Prinzip Lüftung", form of sheet `like`) and an HLK sensor on it
/// (AKS L01.TF11). Gives the workspace and the placement of the sensor.
fn rig_on(p: &kxtest::Projekt, like: i64) -> (Workspace, PlacementId) {
    let mut w = Workspace::open(p.path());
    assert!(w.doc.kloxy.is_some() && !w.doc.field_devices().is_empty(), "no field devices: {:?}", w.doc.error);
    add_sheet(&mut w, 50, "Prinzip Lüftung", like, true);
    let (sensor, parts) = place_symbol(&mut w, 50, &sensor_file(), [300.0, 800.0]);
    w.follow_pending();
    w.select_ids(50, parts);
    let r = exec_arg(&mut w, "pr.assign", Some("aks=L01.TF11"));
    assert!(r.ok, "{}", r.message);
    w.follow_pending();
    (w, sensor)
}

/// The sample with a principle sheet 50 and a sensor on it.
fn rig(tag: &str) -> (Workspace, PlacementId, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("kette-{tag}"));
    let (w, sensor) = rig_on(&p, 102);
    (w, sensor, p)
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn rig_a3(tag: &str) -> (Workspace, PlacementId, kxtest::Projekt) {
    let p = kxtest::Projekt::schema_a3(&format!("kette-{tag}"));
    let (w, sensor) = rig_on(&p, 12);
    (w, sensor, p)
}

/// A schematic with an AI card (PCD2.W380, card sheet 990) and an empty electrical sheet 60 on the form of sheet `like`.
/// Gives the channel rows and the company folder of the test (it holds while the mark lives).
fn with_plc(w: &mut Workspace, tag: &str, like: i64) -> (Vec<NatChannel>, kxcore::projdata::CompanyDirHere) {
    let firm = std::env::temp_dir().join(format!("kxcore-kette-firma-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    std::fs::create_dir_all(&firm).unwrap();
    let firma = kxcore::projdata::CompanyDirHere::enter(&firm);
    // the form file the command takes is an EWF sheet file, read from the project the twin was made from
    let form = firm.join("form.ewd");
    let ewf = w.doc.twin.as_ref().expect("a twin").ewf.clone();
    let mut original = kxewf::session::Session::open(&ewf).expect("the EWF project");
    original.ensure_loaded(like).unwrap();
    original.save_page_as_template(like, &form).unwrap_or_else(|e| panic!("form from sheet {like}: {e}"));
    let r = exec_arg(w, "plc.sheet", Some(&format!("typ=PCD2.W380;station=1;steckplatz=1;blatt=990;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    add_sheet(w, 60, "Feldgeräte Lüftung", like, false);
    w.follow_pending();
    (cards(w).into_iter().find(|c| c.0 == "PCD2.W380").expect("W380").1, firma)
}

/// The cards of the drawing with their channels: type and rows.
fn cards(w: &Workspace) -> Vec<(String, Vec<NatChannel>)> {
    kxplant::plc::native::read_model(&w.doc.devices()).cards.into_iter().map(|c| (c.typ, c.channels)).collect()
}

/// The channel row `row` as the drawing shows it now.
fn channel(w: &Workspace, row: PlacementId) -> NatChannel {
    cards(w).into_iter().flat_map(|c| c.1).find(|c| c.row == row).expect("the channel row")
}

fn count(w: &Workspace, page: i64) -> usize {
    w.doc.model(page).unwrap().order.len()
}

fn paper(w: &Workspace, page: i64) -> [f64; 4] {
    w.info().pages.iter().find(|p| p.num == page).expect("Blatt").paper
}

/// The principle symbol's device (the main symbol it is a part of).
fn master_of(w: &Workspace, sym: PlacementId) -> Option<PlacementId> {
    w.doc.devices().placement(sym).and_then(|p| p.master)
}

#[test]
fn chain_from_principle_symbol_in_one_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, sensor, _p) = rig_a3("sofort");
    let p = paper(&w, 12);
    let n12 = count(&w, 12);
    let (x, y) = (p[0] + p[2] * 0.5, p[1] + p[3] * 0.7);
    let r = exec_arg(&mut w, "pr.chain", Some(&format!("blatt=12;x={x};y={y}")));
    assert!(r.ok, "{}", r.message);
    w.follow_pending();
    assert!(count(&w, 12) > n12 + 4, "Klemmen, Kabel, Gerät und Leitungen fehlen");
    let dev = master_of(&w, sensor).expect("Prinzip-Symbol gehört zum neuen Gerät");
    {
        let devs = w.doc.devices();
        let d = devs.placement(dev).unwrap();
        assert_eq!(d.class, Class::Field(FieldKind::Sensor), "Fühler erwartet");
        assert_eq!(d.text(3).trim(), "L01.TF11");
        assert_eq!(d.text(1).trim(), "Prinzip Lüftung", "Anlage aus dem Titel des Prinzipblatts");
    }
    // AKS steht am Gerät (Feld), Anlage auch
    assert_eq!(field(&w, 12, dev, &Field::Text(3)).as_deref(), Some("L01.TF11"));
    assert_eq!(field(&w, 12, dev, &Field::Text(1)).as_deref(), Some("Prinzip Lüftung"));
    // das Prinzip-Symbol zeigt Kennzeichen, Lage und AKS des Geräts
    let tag = field(&w, 12, dev, &Field::Tag).expect("Kennzeichen am Gerät");
    assert_eq!(field(&w, 50, sensor, &Field::Tag), Some(tag));
    assert!(field(&w, 50, sensor, &Field::Location).is_some_and(|l| l.starts_with("/12.")), "{:?}", field(&w, 50, sensor, &Field::Location));
    assert_eq!(field(&w, 50, sensor, &Field::Text(3)).as_deref(), Some("L01.TF11"));
    // die Textgruppe der AKS ist den Feldern gewichen
    let free: Vec<String> = w.doc.model(50).unwrap().texts.iter().map(|t| t.text.clone()).collect();
    assert!(!free.iter().any(|t| t == "L01.TF11"), "{free:?}");
    assert_eq!(w.tool(), Tool::Select);
    // ein Rückgängig-Schritt nimmt alles zurück
    assert!(exec(&mut w, "edit.undo").ok);
    w.follow_pending();
    assert_eq!(count(&w, 12), n12);
    assert_eq!(master_of(&w, sensor), None);
    // noch einmal: schon verknüpft geht nicht
    let r = exec_arg(&mut w, "pr.chain", Some(&format!("prinzip=50:{sensor};blatt=12;x={x};y={y}")));
    assert!(r.ok, "{}", r.message);
    let r = exec_arg(&mut w, "pr.chain", Some(&format!("prinzip=50:{sensor}")));
    assert!(!r.ok && r.message.contains("gehört schon"), "{}", r.message);
}

#[test]
fn chain_tool_places_on_click() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, sensor, _p) = rig("klick");
    let r = exec_arg(&mut w, "pr.chain", Some("aks=L01.TF11"));
    assert!(r.ok, "{}", r.message);
    assert!(r.ghost.is_some(), "Schattenbild des Feldgeräts");
    assert_eq!(w.tool(), Tool::Feeder);
    // ein Klick im Prinzipschema setzt nichts
    let p = paper(&w, 50);
    let out = w.input(InputEv { kind: "down".into(), page: 50, x: p[0] + p[2] * 0.5, y: p[1] + p[3] * 0.5, tol: 3.0, shift: false, alt: false, ctrl: false });
    assert!(out.committed.is_none());
    assert_eq!(master_of(&w, sensor), None);
    // der Klick auf dem Elektroblatt setzt die Kette
    let p = paper(&w, 102);
    let out = w.input(InputEv { kind: "down".into(), page: 102, x: p[0] + p[2] * 0.4, y: p[1] + p[3] * 0.7, tol: 3.0, shift: false, alt: false, ctrl: false });
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(master_of(&w, sensor).is_some());
    assert_eq!(w.tool(), Tool::Select, "nach der Kette wieder Auswahl");
}

/// Mit SPS-Karte: die Kette setzt über dem Abgang die Box, verknüpft sie mit dem ersten freien AI-Kanal und zieht die
/// Signalader hoch. Der nächste Fühler nimmt den nächsten Kanal; `sps=nein` lässt die Box weg. Ein Rückgängig-Schritt.
#[test]
fn chain_sets_plc_box_on_free_channel() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, sensor, _p) = rig_a3("sps");
    let (chans, _firma) = with_plc(&mut w, "sps", 12);
    assert!(chans.len() >= 2 && chans.iter().all(|c| c.boxed.is_none()));
    let p = paper(&w, 60);
    let (x, y) = (p[0] + p[2] * 0.3, p[1] + p[3] * 0.4);
    let n60 = count(&w, 60);
    let r = exec_arg(&mut w, "pr.chain", Some(&format!("prinzip=50:{sensor};blatt=60;x={x};y={y}")));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("SPS-Box"), "{}", r.message);
    w.follow_pending();
    let row = chans[0].row;
    let now = channel(&w, row);
    let b = now.boxed.clone().expect("Kanalzeile mit Box verknüpft");
    assert_eq!(b.page, 60);
    assert_eq!(field(&w, 60, b.sym, &Field::Desc).as_deref(), Some(chans[0].address.as_str()), "Adresse an der Box");
    assert_eq!(now.plant, "Prinzip Lüftung", "Anlage in der Kanalzeile");
    assert_eq!(field(&w, 60, b.sym, &Field::Text(2)).as_deref(), Some("Prinzip Lüftung"));
    assert_eq!(field(&w, 990, row, &Field::Location), Some(format!("/{}", b.lage)), "Kanalzeile zeigt die Box");
    // Box über den Klemmen, die Signalader reicht bis an ihre Klemme 0
    let m = w.doc.model(60).unwrap();
    let bpt = m.devices.iter().find(|d| d.placement == Some(b.sym)).expect("the box").at;
    let lines: Vec<[f64; 4]> = m.wires.iter().map(|x| [x.a[0], x.a[1], x.b[0], x.b[1]]).collect();
    let pin0 = if chans[0].terminals.len() >= 2 { bpt[0] - 10.0 } else { bpt[0] };
    let reaches = |x: f64| lines.iter().any(|l| (l[0] - x).abs() < 0.01 && (l[2] - x).abs() < 0.01 && (l[1].max(l[3]) - bpt[1]).abs() < 0.01);
    // der Bezug läuft mit Knick 20 pt unter der Box hinüber
    let knee = |x: f64| lines.iter().any(|l| (l[1] - l[3]).abs() < 0.01 && (l[1] - (bpt[1] - 20.0)).abs() < 0.01 && (l[0].min(l[2]) - x).abs() < 0.01);
    assert!(reaches(pin0), "Signalader bis an die Box: {bpt:?}");
    // passiver Fühler B/M an einer Box mit zwei Klemmen (W380: Signal und Bezug): auch M geht an die Box
    if chans[0].terminals.len() >= 2 {
        assert!(reaches(pin0 + 20.0) && knee(pin0 + 20.0), "Bezug M an Box-Klemme 1: {lines:?}");
    }
    // das Prinzip-Symbol ist weiter mit dem Gerät verknüpft
    assert!(master_of(&w, sensor).is_some());
    // ein Rückgängig-Schritt nimmt auch Box und Verknüpfung zurück
    assert!(exec(&mut w, "edit.undo").ok);
    w.follow_pending();
    assert_eq!(count(&w, 60), n60);
    let back = channel(&w, row);
    assert!(back.boxed.is_none());
    assert_eq!(back.plant, "", "Kanaltext auch zurück");
    // wieder setzen; ein zweites Mal geht nicht, der Kanal bleibt der erste
    assert!(exec_arg(&mut w, "pr.chain", Some(&format!("prinzip=50:{sensor};blatt=60;x={x};y={y}"))).ok);
    let r = exec_arg(&mut w, "pr.chain", Some(&format!("prinzip=50:{sensor}")));
    assert!(!r.ok, "schon verknüpft");
    let used: Vec<String> = cards(&w).into_iter().flat_map(|c| c.1).filter(|c| c.boxed.is_some()).map(|c| c.address).collect();
    assert_eq!(used, vec![chans[0].address.clone()]);
}

/// `sps=nein`: nur der Abgang, keine Box.
#[test]
fn chain_without_plc_box_on_request() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, sensor, _p) = rig("ohne-sps");
    let (chans, _firma) = with_plc(&mut w, "ohne-sps", 102);
    let p = paper(&w, 60);
    let r = exec_arg(&mut w, "pr.chain", Some(&format!("prinzip=50:{sensor};sps=nein;blatt=60;x={};y={}", p[0] + p[2] * 0.3, p[1] + p[3] * 0.4)));
    assert!(r.ok, "{}", r.message);
    assert!(!r.message.contains("SPS-Box"), "{}", r.message);
    assert!(chans.iter().all(|c| channel(&w, c.row).boxed.is_none()));
}
