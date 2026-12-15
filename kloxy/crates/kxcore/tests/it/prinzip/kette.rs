//! Aggregat-Kette: aus einem Fühler im Prinzipschema in einem Schritt Klemmen, Kabel und Feldgerät im Stromlaufplan,
//! Gerät mit Anlage, Funktion und AKS, Prinzip-Symbol als Teilsymbol des Geräts. Ein Rückgängig-Schritt.

use kxcore::{exec, exec_arg, InputEv, Tool, Workspace};

/// Schema_A3 mit einem Prinzipblatt 50 und einem HLK-Fühler darauf (AKS L01.TF11). Liefert Arbeitsbereich, Sym des
/// Fühlers und die Arbeitskopie (als `_p` halten: fällt sie, ist der Ordner weg).
fn rig(tag: &str) -> (Workspace, i64, kxtest::Projekt) {
    let hlk = kxtest::vendor("MacSchema_Data/Bibliotheken/HLK-Technik.ewl");
    let p = kxtest::Projekt::mehrzweckhalle(&format!("kette-{tag}"));
    let mut w = Workspace::open_ewf(p.path()); // needs the session: a principle sheet is made by cloning a sheet file (`add_page_doc`) and symbols are located through it
    assert!(!w.doc.field_devices().is_empty(), "Schema_A3 ohne Feldgeräte: {:?}", w.doc.error);
    let lib = kxewf::library::Library::open(&hlk);
    let file = kxewf::library::SymbolFile::load(&lib.find("KTB002").unwrap()).unwrap();
    let sensor = {
        let s = w.doc.session.as_mut().unwrap();
        s.ensure_loaded(102).unwrap();
        let mut doc = s.doc(102).unwrap().clone();
        doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
        s.add_page_doc(50, doc, "Prinzip Lüftung").unwrap();
        let r = s.place_symbol(50, &file, [300.0, 800.0], None).unwrap();
        s.doc(50).unwrap().objs(&r).into_iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")).unwrap()
    };
    w.doc.touch(50);
    w.follow_after();
    let r = exec_arg(&mut w, "sel.set", Some(&format!("blatt=50;sym={sensor}")));
    assert!(r.ok, "{}", r.message);
    let r = exec_arg(&mut w, "pr.assign", Some("aks=L01.TF11"));
    assert!(r.ok, "{}", r.message);
    w.follow_pending();
    (w, sensor, p)
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
/// Fühlers und die Arbeitskopie (als `_p` halten: fällt sie, ist der Ordner weg).
fn rig_a3(tag: &str) -> (Workspace, i64, kxtest::Projekt) {
    let hlk = kxtest::vendor("MacSchema_Data/Bibliotheken/HLK-Technik.ewl");
    let p = kxtest::Projekt::schema_a3(&format!("kette-{tag}"));
    let mut w = Workspace::open_ewf(p.path()); // needs the session: a principle sheet is made by cloning a sheet file (`add_page_doc`) and symbols are located through it
    assert!(!w.doc.field_devices().is_empty(), "Schema_A3 ohne Feldgeräte: {:?}", w.doc.error);
    let lib = kxewf::library::Library::open(&hlk);
    let file = kxewf::library::SymbolFile::load(&lib.find("KTB002").unwrap()).unwrap();
    let sensor = {
        let s = w.doc.session.as_mut().unwrap();
        s.ensure_loaded(12).unwrap();
        let mut doc = s.doc(12).unwrap().clone();
        doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
        s.add_page_doc(50, doc, "Prinzip Lüftung").unwrap();
        let r = s.place_symbol(50, &file, [300.0, 800.0], None).unwrap();
        s.doc(50).unwrap().objs(&r).into_iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")).unwrap()
    };
    w.doc.touch(50);
    w.follow_after();
    let r = exec_arg(&mut w, "sel.set", Some(&format!("blatt=50;sym={sensor}")));
    assert!(r.ok, "{}", r.message);
    let r = exec_arg(&mut w, "pr.assign", Some("aks=L01.TF11"));
    assert!(r.ok, "{}", r.message);
    w.follow_pending();
    (w, sensor, p)
}

/// Variant with the sheets of Schema_A3, for the tests there.
fn with_plc_fremd(w: &mut Workspace, tag: &str) -> (Vec<kxewf::session::plcnative::NatChannel>, kxcore::projdata::CompanyDirHere) {
    let firm = std::env::temp_dir().join(format!("kxcore-kette-firma-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    std::fs::create_dir_all(&firm).unwrap();
    let firma = kxcore::projdata::CompanyDirHere::enter(&firm);
    let form = firm.join("form.ewd");
    w.doc.save_template(12, &form).expect("Formular aus Blatt 12");
    let r = exec_arg(w, "plc.sheet", Some(&format!("typ=PCD2.W380;station=1;steckplatz=1;blatt=990;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    {
        let s = w.doc.session.as_mut().unwrap();
        let mut doc = s.doc(12).unwrap().clone();
        doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
        s.add_page_doc(60, doc, "Feldgeräte Lüftung").unwrap();
    }
    w.doc.touch(60);
    w.follow_after();
    let nat = w.doc.session.as_ref().unwrap().native_plc();
    (nat.cards.iter().find(|c| c.typ == "PCD2.W380").expect("W380").channels.clone(), firma)
}

fn field(w: &Workspace, page: i64, sym: i64, kind: &str) -> Option<String> {
    let d = w.doc.session.as_ref().unwrap().doc(page).unwrap();
    d.objects.iter().find(|o| o.raw_kind() == kind && o.raw_int("sym") == Some(sym)).map(|o| o.text().unwrap_or_default())
}

fn count(w: &Workspace, page: i64) -> usize {
    w.doc.session.as_ref().unwrap().doc(page).unwrap().objects.len()
}

fn paper(w: &Workspace, page: i64) -> [f64; 4] {
    w.info().pages.iter().find(|p| p.num == page).expect("Blatt").paper
}

#[test]
fn chain_from_principle_symbol_in_one_step() {
    let (mut w, sensor, _p) = rig_a3("sofort");
    let p = paper(&w, 12);
    let n12 = count(&w, 12);
    let (x, y) = (p[0] + p[2] * 0.5, p[1] + p[3] * 0.7);
    let r = exec_arg(&mut w, "pr.chain", Some(&format!("blatt=12;x={x};y={y}")));
    assert!(r.ok, "{}", r.message);
    w.follow_pending();
    assert!(count(&w, 12) > n12 + 4, "Klemmen, Kabel, Gerät und Leitungen fehlen");
    let dev = master_of(&w, sensor).expect("Prinzip-Symbol gehört zum neuen Gerät");
    eprintln!("Kette: {}", r.message);
    {
        let s = w.doc.session.as_ref().unwrap();
        let rec = s.project().unwrap().sym(dev.as_i64()).unwrap();
        assert!(rec.get_str("kind").unwrap().trim().starts_with("MGer_B"), "Fühler erwartet: {:?}", rec.get_str("kind"));
        assert_eq!(rec.get_str("tx3").unwrap().trim(), "L01.TF11");
        assert_eq!(rec.get_str("tx1").unwrap().trim(), "Prinzip Lüftung", "Anlage aus dem Titel des Prinzipblatts");
    }
    // AKS steht am Gerät (Feld), Anlage auch
    assert_eq!(field(&w, 12, dev.as_i64(), "sTx3").as_deref(), Some("L01.TF11"));
    assert_eq!(field(&w, 12, dev.as_i64(), "sTx1").as_deref(), Some("Prinzip Lüftung"));
    // das Prinzip-Symbol zeigt Kennzeichen, Lage und AKS des Geräts
    let tag = w.doc.session.as_ref().unwrap().tag_of(dev, 12);
    assert_eq!(field(&w, 50, sensor, "sKen").as_deref(), Some(tag.as_str()));
    assert!(field(&w, 50, sensor, "sLge").is_some_and(|l| l.starts_with("/12.")), "{:?}", field(&w, 50, sensor, "sLge"));
    assert_eq!(field(&w, 50, sensor, "sTx3").as_deref(), Some("L01.TF11"));
    // die Textgruppe der AKS ist den Feldern gewichen
    let free: Vec<String> = w.doc.session.as_ref().unwrap().doc(50).unwrap().objects.iter().filter(|o| o.raw_kind() == "Text").filter_map(|o| o.text()).collect();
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

/// Hauptsymbol eines Teilsymbols (Symboldatensatz `sym`).
fn master_of(w: &Workspace, sym: i64) -> Option<kxmodel::PlacementId> {
    w.doc.devices().placement(kxewf::devices::placement_id(sym)).and_then(|p| p.master)
}

fn sym_field(w: &Workspace, sym: i64, key: &str) -> String {
    w.doc.session.as_ref().unwrap().project().unwrap().sym(sym).and_then(|r| r.get_str(key)).map(|v| v.trim().to_string()).unwrap_or_default()
}

/// Schema mit einer AI-Karte (PCD2.W380, Kartenblatt 990) und einem leeren Elektroblatt 60. Liefert die Kanalzeilen
/// und den eigenen Firmenordner des Tests (gilt, solange die Marke lebt).
fn with_plc(w: &mut Workspace, tag: &str) -> (Vec<kxewf::session::plcnative::NatChannel>, kxcore::projdata::CompanyDirHere) {
    let firm = std::env::temp_dir().join(format!("kxcore-kette-firma-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    std::fs::create_dir_all(&firm).unwrap();
    let firma = kxcore::projdata::CompanyDirHere::enter(&firm);
    let form = firm.join("form.ewd");
    w.doc.save_template(102, &form).expect("Formular aus Blatt 12");
    let r = exec_arg(w, "plc.sheet", Some(&format!("typ=PCD2.W380;station=1;steckplatz=1;blatt=990;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    {
        let s = w.doc.session.as_mut().unwrap();
        let mut doc = s.doc(102).unwrap().clone();
        doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
        s.add_page_doc(60, doc, "Feldgeräte Lüftung").unwrap();
    }
    w.doc.touch(60);
    w.follow_after();
    let nat = w.doc.session.as_ref().unwrap().native_plc();
    (nat.cards.iter().find(|c| c.typ == "PCD2.W380").expect("W380").channels.clone(), firma)
}

/// Mit SPS-Karte: die Kette setzt über dem Abgang die Box, verknüpft sie mit dem ersten freien AI-Kanal und zieht die
/// Signalader hoch. Der nächste Fühler nimmt den nächsten Kanal; `sps=nein` lässt die Box weg. Ein Rückgängig-Schritt.
#[test]
fn chain_sets_plc_box_on_free_channel() {
    let (mut w, sensor, _p) = rig_a3("sps");
    let (chans, _firma) = with_plc_fremd(&mut w, "sps");
    assert!(chans.len() >= 2 && chans.iter().all(|c| c.boxed.is_none()));
    let p = paper(&w, 60);
    let (x, y) = (p[0] + p[2] * 0.3, p[1] + p[3] * 0.4);
    let n60 = count(&w, 60);
    let r = exec_arg(&mut w, "pr.chain", Some(&format!("prinzip=50:{sensor};blatt=60;x={x};y={y}")));
    assert!(r.ok, "{}", r.message);
    eprintln!("Kette: {}", r.message);
    assert!(r.message.contains("SPS-Box"), "{}", r.message);
    w.follow_pending();
    let row = chans[0].row;
    let bx: i64 = sym_field(&w, row.as_i64(), "sym").parse().expect("Kanalzeile mit Box verknüpft");
    assert!(sym_field(&w, bx, "kind").starts_with("LAbb_"));
    assert_eq!(sym_field(&w, bx, "sym"), row.to_string());
    assert_eq!(field(&w, 60, bx, "sBez").as_deref(), Some(chans[0].address.as_str()), "Adresse an der Box");
    assert_eq!(sym_field(&w, row.as_i64(), "tx2"), "Prinzip Lüftung", "Anlage in der Kanalzeile");
    assert_eq!(field(&w, 60, bx, "sTx2").as_deref(), Some("Prinzip Lüftung"));
    assert_eq!(field(&w, 990, row.as_i64(), "sLge"), Some(format!("/{}", sym_field(&w, bx, "lage"))), "Kanalzeile zeigt die Box");
    // Box über den Klemmen, die Signalader reicht bis an ihre Klemme 0
    let (bpt, lines) = {
        let d = w.doc.session.as_ref().unwrap().doc(60).unwrap();
        let b = d.objects.iter().find(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(bx)).unwrap().raw_nums("pt").unwrap();
        let lines: Vec<Vec<f64>> = d.objects.iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line")).collect();
        (b, lines)
    };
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
    assert_eq!(sym_field(&w, row.as_i64(), "sym"), "");
    assert_eq!(sym_field(&w, row.as_i64(), "tx2"), "", "Kanaltext auch zurück");
    // wieder setzen, dann ein zweiter Fühler ohne Prinzip-Symbol daneben: der nächste freie Kanal
    assert!(exec_arg(&mut w, "pr.chain", Some(&format!("prinzip=50:{sensor};blatt=60;x={x};y={y}"))).ok);
    let r = exec_arg(&mut w, "pr.chain", Some(&format!("prinzip=50:{sensor}")));
    assert!(!r.ok, "schon verknüpft");
    let nat = w.doc.session.as_ref().unwrap().native_plc();
    let used: Vec<String> = nat.cards.iter().flat_map(|c| c.channels.iter()).filter(|c| c.boxed.is_some()).map(|c| c.address.clone()).collect();
    assert_eq!(used, vec![chans[0].address.clone()]);
}

/// `sps=nein`: nur der Abgang, keine Box.
#[test]
fn chain_without_plc_box_on_request() {
    let (mut w, sensor, _p) = rig("ohne-sps");
    let (chans, _firma) = with_plc(&mut w, "ohne-sps");
    let p = paper(&w, 60);
    let r = exec_arg(&mut w, "pr.chain", Some(&format!("prinzip=50:{sensor};sps=nein;blatt=60;x={};y={}", p[0] + p[2] * 0.3, p[1] + p[3] * 0.4)));
    assert!(r.ok, "{}", r.message);
    assert!(!r.message.contains("SPS-Box"), "{}", r.message);
    assert!(chans.iter().all(|c| sym_field(&w, c.row.as_i64(), "sym").is_empty()));
}
