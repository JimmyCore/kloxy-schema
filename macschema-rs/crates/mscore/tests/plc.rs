//! SPS-Hardware im Kern: Station anlegen, Module stecken, Kanäle zuweisen, falsche Zuweisungen werden abgelehnt,
//! Rückgängig nimmt die Sidecar-Daten mit, die Projektdatei behält alles. Arbeitet mit einer Kopie des Beispielprojekts.

use mscore::{exec, exec_arg, plc, Workspace};
use std::path::{Path, PathBuf};

/// Tests, die den (globalen) Firmenordner setzen, laufen nacheinander.
static FIRM: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn open_copy(tag: &str) -> (Workspace, PathBuf) {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let dir = std::env::temp_dir().join(format!("mscore-plc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    let mut w = Workspace::open(&dst);
    assert!(w.is_open(), "{:?}", w.error);
    big_page(&mut w, 12);
    (w, dst)
}

/// Die Fälle zeichnen auch auf einer Testfläche weit neben dem Formular und dicht am Rand. Das Blatt ist die Seite (Regel
/// `OffSheet` in `msproject::rules`, dort an der echten Seite geprüft); das Testblatt bekommt darum eine Seite, die
/// Formular und Testfläche fasst.
fn big_page(w: &mut Workspace, page: i64) {
    let s = w.session.as_mut().expect("Projekt offen");
    s.ensure_loaded(page).expect("Blatt");
    s.doc_mut(page).expect("Blatt").set_header("paper", "-10000 -10000 30000 30000");
    w.touch(page);
}

#[test]
fn station_modules_and_assignments() {
    let (mut w, path) = open_copy("flow");
    let r = exec_arg(&mut w, "plc.station", Some("aktion=neu;familie=saia.pcd3;kopf=PCD3.M5540;kennzeichen=-A1;name=Heizung"));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("4 Steckplätze"), "{}", r.message);
    // modules in slots
    for (slot, typ) in [(0, "PCD3.W340"), (1, "PCD3.W600"), (2, "PCD3.E110"), (3, "PCD3.A400")] {
        let r = exec_arg(&mut w, "plc.module", Some(&format!("station=-A1;steckplatz={slot};typ={typ}")));
        assert!(r.ok, "{}", r.message);
    }
    // occupied slot and wrong family are refused
    let r = exec_arg(&mut w, "plc.module", Some("station=-A1;steckplatz=0;typ=PCD3.W300"));
    assert!(!r.ok && r.message.contains("belegt"), "{}", r.message);
    let r = exec_arg(&mut w, "plc.station", Some("aktion=aendern;station=-A1;traeger=PCD3.C100"));
    assert!(r.ok, "{}", r.message);
    let r = exec_arg(&mut w, "plc.module", Some("station=-A1;steckplatz=4;typ=PCD2.W340"));
    assert!(!r.ok && r.message.contains("passt nicht"), "{}", r.message);

    // Pt1000 on W340: the jumper is set by itself
    let r = exec_arg(&mut w, "plc.assign", Some("station=-A1;steckplatz=0;kanal=E3;dp=L01.TF21.X01;geraet=-B1;klasse=AI;signal=Pt1000"));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Adresse 3") && r.message.contains("auf T"), "{}", r.message);
    // an AO data point on an AI channel: refused
    let r = exec_arg(&mut w, "plc.assign", Some("station=-A1;steckplatz=0;kanal=E4;dp=L01.RV21.Y01;klasse=AO;signal=0-10V"));
    assert!(!r.ok && r.message.contains("AO"), "{}", r.message);
    // the same channel twice: refused
    let r = exec_arg(&mut w, "plc.assign", Some("station=-A1;steckplatz=0;kanal=E3;dp=L01.TF22.X01;klasse=AI;signal=Pt1000"));
    assert!(!r.ok && r.message.contains("belegt"), "{}", r.message);
    // the same data point on a second channel: refused, with verschieben=ja moved
    let r = exec_arg(&mut w, "plc.assign", Some("station=-A1;steckplatz=0;kanal=E5;dp=L01.TF21.X01;klasse=AI;signal=Pt1000"));
    assert!(!r.ok && r.message.contains("liegt schon"), "{}", r.message);
    let r = exec_arg(&mut w, "plc.assign", Some("station=-A1;steckplatz=0;kanal=E5;dp=L01.TF21.X01;klasse=AI;signal=Pt1000;verschieben=ja"));
    assert!(r.ok, "{}", r.message);
    // a jumper that does not fit the connected sensor: refused
    let r = exec_arg(&mut w, "plc.config", Some("station=-A1;steckplatz=0;kanal=E5;stellung=V"));
    assert!(!r.ok, "{}", r.message);
    // unused channels to C in one go
    let r = exec_arg(&mut w, "plc.config", Some("station=-A1;steckplatz=0;kanal=E0;stellung=C"));
    assert!(r.ok, "{}", r.message);

    // the overview knows all of it
    let o = plc::overview(&w);
    assert_eq!(o.stations.len(), 1);
    let st = &o.stations[0];
    assert_eq!(st.slots.len(), 8);
    let e5 = st.slots[0].module.as_ref().unwrap().channels.iter().find(|c| c.name == "E5").unwrap();
    assert_eq!(e5.uses[0].dp, "L01.TF21.X01");
    assert_eq!(e5.setting.as_deref(), Some("T"));
    assert_eq!(e5.address, Some(5));
    assert!(o.findings.iter().any(|f| f.code == "PLC016"), "unbenutzte W340-Kanäle ohne Stellung fehlen");

    // undo takes the sidecar part back
    let before = w.kp.as_ref().unwrap().plc.clone();
    assert!(exec(&mut w, "edit.undo").ok);
    assert_ne!(w.kp.as_ref().unwrap().plc, before);
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(w.kp.as_ref().unwrap().plc, before);

    // the project file keeps it
    let w2 = Workspace::open(&path);
    assert_eq!(w2.kp.as_ref().unwrap().plc, before);
}

#[test]
fn eline_station_and_catalog_search() {
    let (mut w, _) = open_copy("eline");
    let r = exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD1.G5020-A20;bus=11"));
    assert!(r.ok, "{}", r.message);
    let r = exec_arg(&mut w, "plc.module", Some("station=-A1;typ=PCD3.E110"));
    assert!(!r.ok && r.message.contains("E-Line"), "{}", r.message);
    let r = exec_arg(&mut w, "plc.assign", Some("station=-A1;kanal=AI3;dp=L02.TF01.X01;klasse=AI;signal=Pt1000"));
    assert!(r.ok, "{}", r.message);
    let r = exec_arg(&mut w, "plc.assign", Some("station=-A1;kanal=RL0;dp=L02.RV01.Y01;klasse=AO"));
    assert!(!r.ok, "{}", r.message);
    // a second E-Line module on the same bus address is refused
    let r = exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD1.E1000-A10;bus=11"));
    assert!(!r.ok && r.message.contains("Busadresse"), "{}", r.message);

    let hits = plc::catalog_search("8 ai pt1000", Some("saia.pcd3"), Some("ea"), None, None, false);
    assert!(hits.iter().any(|h| h.typ == "PCD3.W340"));
    let d = plc::module_detail("PCD3.A251").unwrap();
    assert_eq!(d.terminals.len(), 24);
}

#[test]
fn card_sheet_draws_real_connection_points_and_texts() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("sheet");
    let firm = std::env::temp_dir().join(format!("mscore-plc-firma-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    mscore::projdata::set_company_dir(Some(firm.clone()));
    assert!(exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD3.M5540;kennzeichen=-A1")).ok);
    assert!(exec_arg(&mut w, "plc.module", Some("station=-A1;steckplatz=2;typ=PCD3.W340")).ok);
    let r = exec_arg(&mut w, "plc.assign", Some("station=-A1;steckplatz=2;kanal=E3;dp=L01.TF21.X01;klasse=AI;signal=Pt1000;text=Vorlauf Temperatur"));
    assert!(r.ok, "{}", r.message);
    let form = firm.join("form.ewd");
    std::fs::create_dir_all(&firm).unwrap();
    w.save_template(12, &form).expect("Formular aus Blatt 12");
    let r = exec_arg(&mut w, "plc.sheet", Some(&format!("station=-A1;steckplatz=2;blatt=990;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("9 SPS-Symbolen"), "{}", r.message);
    let s = w.session.as_ref().unwrap();
    let doc = s.doc(990).unwrap();
    let texts: Vec<String> = doc.objects.iter().filter_map(|o| o.text()).map(|t| t.to_string()).collect();
    for want in ["E3", "Adr 35", "L01.TF21.X01", "Vorlauf Temperatur", "Stpl. 2, Adr 32–39", "Stellungen: E3 T", "/990.1"] {
        assert!(texts.iter().any(|t| t == want), "{want} fehlt in {texts:?}");
    }
    assert!(texts.iter().any(|t| t.starts_with("Pt1000") && t.contains("Brücke T")), "{texts:?}");
    // the box of E3 has its connection points named like the terminals of the card
    let pins: Vec<String> = doc.objects.iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.text()).map(|t| t.to_string()).collect();
    assert!(pins.windows(2).any(|p| p[0] == "3" && p[1] == "8"), "{pins:?}");
    // all symbols carry the card designation
    let kens = doc.objects.iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).filter(|t| t.contains("A1.2")).count();
    assert_eq!(kens, 9);
    // the overview lists where every channel is drawn (native contact slots)
    let xrefs = doc.objects.iter().filter(|o| o.raw_kind() == "sQue").filter_map(|o| o.text()).filter(|t| t.starts_with("/990.")).count();
    assert_eq!(xrefs, 8, "{texts:?}");

    // a change of the data shows on the sheet at once
    let r = exec_arg(&mut w, "plc.assign", Some("station=-A1;steckplatz=2;kanal=E5;dp=L01.TF22.X01;klasse=AI;signal=Ni1000;text=Rücklauf"));
    assert!(r.ok, "{}", r.message);
    let has = |w: &mscore::Workspace, page: i64, t: &str| w.session.as_ref().unwrap().doc(page).unwrap().objects.iter().any(|o| o.text().is_some_and(|x| x == t));
    assert!(has(&w, 990, "L01.TF22.X01") && has(&w, 990, "Rücklauf"), "{}", r.message);
    // drawn twice is refused
    let r = exec_arg(&mut w, "plc.place", Some("station=-A1;steckplatz=2;kanal=E3"));
    assert!(!r.ok && r.message.contains("schon gezeichnet"), "{}", r.message);

    // station sheet: the CPU with a row per slot; the card drawn already is not drawn again but listed
    assert!(exec_arg(&mut w, "plc.module", Some("station=-A1;steckplatz=3;typ=PCD3.A400")).ok);
    let r = exec_arg(&mut w, "plc.sheet", Some(&format!("station=-A1;art=station;blatt=991;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("2 SPS-Symbolen") && r.message.contains("1 Symbol war schon"), "{}", r.message);
    let doc = w.session.as_ref().unwrap().doc(991).unwrap();
    let rows: Vec<String> = doc.objects.iter().filter(|o| o.raw_kind() == "sQue").filter_map(|o| o.text()).collect();
    assert!(rows.iter().any(|t| t.starts_with("-A1.2 PCD3.W340") && t.ends_with("/990.1")), "{rows:?}");
    assert!(rows.iter().any(|t| t.starts_with("-A1.3 PCD3.A400") && t.contains("/991.")), "{rows:?}");

    // a box from the library (template, copied sheet) is linked afterwards: the shape follows the channel
    let tile = w.book.find(msproject::plcsymbols::TILE_DO).unwrap();
    let file = w.book.symbol(&tile.path).unwrap();
    let range = w.session.as_mut().unwrap().place_symbol(990, &file, [200.0, 300.0], None).unwrap();
    w.select_ids(990, range);
    let sel = plc::selection(&w).unwrap();
    assert_eq!((sel.role.as_str(), sel.linked, sel.station), ("kanal", false, None));
    let r = exec_arg(&mut w, "plc.link", Some("station=-A1;steckplatz=3;kanal=A1"));
    assert!(r.ok, "{}", r.message);
    let sel = plc::selection(&w).unwrap();
    assert_eq!((sel.channel.as_str(), sel.slot, sel.linked), ("A1", Some(3), true), "{}", r.message);
    assert!(has(&w, 990, "Adr 49"));
    // the A400 overview now lists the place of A1
    let doc = w.session.as_ref().unwrap().doc(991).unwrap();
    assert!(doc.objects.iter().filter(|o| o.raw_kind() == "sQue").filter_map(|o| o.text()).any(|t| t.starts_with("/990.")));
    // one undo step takes the link back
    assert!(exec_arg(&mut w, "edit.undo", None).ok);
    assert!(!has(&w, 990, "Adr 49"), "undo leaves the box unlinked");
    let _ = std::fs::remove_dir_all(&firm);
}

/// Karte = Gerät: eine Karte wird wie ein Symbol gesetzt. Der Klick steckt sie (ohne Station entsteht eine), Esc lässt
/// die Daten unberührt; eine Kanal-Box sieht alle Kanäle aller Karten zur Auswahl und wird mit einem Griff verknüpft.
#[test]
fn card_is_a_device_and_boxes_pick_their_channel() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("card");
    let firm = std::env::temp_dir().join(format!("mscore-plc-firma-card-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    mscore::projdata::set_company_dir(Some(firm.clone()));
    let ev = |kind: &str, x: f64, y: f64| mscore::InputEv { kind: kind.into(), page: 12, x, y, tol: 3.0, shift: false, alt: true, ctrl: false };
    let click = |w: &mut Workspace, x: f64, y: f64| {
        for k in ["move", "down", "up"] {
            w.input(ev(k, x, y));
        }
    };
    assert!(plc::overview(&w).stations.is_empty());
    // no SPS yet: a card alone does not make one
    let r = exec_arg(&mut w, "plc.card", Some("typ=PCD3.E110"));
    assert!(!r.ok && r.message.contains("Keine passende SPS"), "{}", r.message);
    // the CPU: a new SPS when its symbol is clicked into the sheet; Esc leaves nothing
    assert!(exec_arg(&mut w, "plc.card", Some("typ=PCD3.M5540")).ok);
    w.input(ev("cancel", 0.0, 0.0));
    assert!(plc::overview(&w).stations.is_empty(), "Esc: keine SPS ohne Symbol");
    let r = exec_arg(&mut w, "plc.card", Some("typ=PCD3.M5540"));
    assert!(r.ok, "{}", r.message);
    click(&mut w, 200.0, 1300.0);
    assert!(!plc::overview(&w).stations[0].drawn.is_empty());
    // a card: plugged when it is drawn; Esc leaves nothing
    let r = exec_arg(&mut w, "plc.card", Some("typ=PCD3.E110"));
    assert!(r.ok && r.message.contains("-A1.0"), "{}", r.message);
    w.input(ev("cancel", 0.0, 0.0));
    assert!(plc::overview(&w).stations[0].slots.iter().all(|s| s.module.is_none()));
    assert!(exec_arg(&mut w, "plc.card", Some("typ=PCD3.E110")).ok);
    click(&mut w, 600.0, 900.0);
    let ov = plc::overview(&w);
    let card = ov.stations[0].slots.iter().find_map(|s| s.module.as_ref()).expect("Karte gesteckt");
    assert_eq!(card.info.typ, "PCD3.E110");
    let tag = card.tag.clone();
    assert!(!plc::overview(&w).stations[0].slots[0].module.as_ref().unwrap().drawn.is_empty(), "Übersicht gezeichnet");
    // a second card: plugged into the next slot, then drawn with one click
    let r = exec_arg(&mut w, "plc.card", Some("typ=PCD3.A400"));
    assert!(r.ok && r.message.contains("-A1.1"), "{}", r.message);
    click(&mut w, 1400.0, 900.0);
    let n = |w: &Workspace| plc::overview(w).stations[0].slots.iter().filter(|s| s.module.is_some()).count();
    assert_eq!(n(&w), 2);
    // one undo takes the card back, drawing and plug together
    assert!(exec_arg(&mut w, "edit.undo", None).ok);
    assert_eq!(n(&w), 1);
    let ov = plc::overview(&w);

    // a box from the library: all channels to choose from, the fitting ones marked
    let tile = w.book.find("SPK001").unwrap();
    let file = w.book.symbol(&tile.path).unwrap();
    let range = w.session.as_mut().unwrap().place_symbol(12, &file, [600.0, 400.0], None).unwrap();
    w.sel_page = 12;
    w.select_ids(w.sel_page, range);
    // Doppelklick mitten in die Box: gewählt, die Oberfläche öffnet die Auswahl
    w.selection.clear();
    let o = w.input(mscore::InputEv { kind: "double".into(), page: 12, x: 660.0, y: 380.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    assert_eq!(o.open_cmd, Some("plc.pick"), "Box bei 600/400, Doppelklick in die Mitte");
    let sel = plc::selection(&w).unwrap();
    assert_eq!(sel.choices.len(), 8);
    assert!(sel.choices.iter().all(|c| c.fits && c.drawn.is_empty() && !c.current && c.card == tag), "{:?}", sel.choices);
    let r = exec_arg(&mut w, "plc.link", Some(&format!("station={};steckplatz={};kanal=E2", ov.stations[0].id, sel.choices[2].slot)));
    assert!(r.ok, "{}", r.message);
    let sel = plc::selection(&w).unwrap();
    assert!(sel.linked && sel.choices.iter().any(|c| c.current && c.channel == "E2"), "{:?}", sel.choices);
    // the list shows where E2 is drawn
    let ov = plc::overview(&w);
    let e2 = ov.stations[0].slots.iter().find_map(|s| s.module.as_ref()).unwrap().channels.iter().find(|c| c.name == "E2").unwrap().drawn.clone();
    assert!(e2.starts_with("12."), "{e2}");
    let _ = std::fs::remove_dir_all(&firm);
}

/// Voller Grundbaustein: „Karte setzen“ hängt selbst einen Modulträger an.
#[test]
fn card_adds_a_holder_when_the_cpu_is_full() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("holder");
    let firm = std::env::temp_dir().join(format!("mscore-plc-firma-holder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    mscore::projdata::set_company_dir(Some(firm.clone()));
    assert!(exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD3.M5540;kennzeichen=-A1")).ok);
    for t in ["PCD3.E110", "PCD3.E110", "PCD3.A400", "PCD3.A400"] {
        assert!(exec_arg(&mut w, "plc.module", Some(&format!("station=-A1;typ={t}"))).ok);
    }
    let r = exec_arg(&mut w, "plc.card", Some("typ=PCD3.E110"));
    assert!(r.ok && r.message.contains("Modulträger"), "{}", r.message);
    for k in ["move", "down", "up"] {
        w.input(mscore::InputEv { kind: k.into(), page: 12, x: 600.0, y: 900.0, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
    let st = &plc::overview(&w).stations[0];
    assert_eq!(st.holders.len(), 1);
    assert_eq!(st.slots.iter().filter(|s| s.module.is_some()).count(), 5);
    let _ = std::fs::remove_dir_all(&firm);
}

/// Karte aus der Bibliothek gesetzt (ohne Suchfeld) oder schon im Schema: das Symbol ist die Karte. Beim Setzen sofort,
/// für gezeichnete mit „Übernehmen“ (plc.refresh): Typ aus dem Symbol, Steckplatz aus dem Kennzeichen.
#[test]
fn library_cards_in_the_schema_become_cards() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("adopt");
    let firm = std::env::temp_dir().join(format!("mscore-plc-firma-adopt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    mscore::projdata::set_company_dir(Some(firm.clone()));
    mscore::plc::ensure_symbols_now(&mut w);
    assert!(exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD3.M5540;kennzeichen=-A1")).ok);
    let lib = mscore::projdata::company_dir();
    let e110 = msproject::plcsymbols::overview_id(&lib, "PCD3.E110").unwrap();
    let w340 = msproject::plcsymbols::overview_id(&lib, "PCD3.W340").unwrap();
    // schon gezeichnet (kopiert, alte Projekte): nicht in den Daten, „Übernehmen“ holt sie
    let path = w.book.find(&w340).unwrap().path.clone();
    let file = w.book.symbol(&path).unwrap();
    w.session.as_mut().unwrap().place_symbol(12, &file, [400.0, 1200.0], None).unwrap();
    assert_eq!(plc::overview(&w).loose.iter().filter(|b| b.card).count(), 1);
    let r = exec_arg(&mut w, "plc.refresh", None);
    assert!(r.ok && r.message.contains("PCD3.W340"), "{}", r.message);
    let ov = plc::overview(&w);
    assert_eq!((ov.loose.len(), ov.stations.len()), (0, 1));
    // aus der Bibliothek gesetzt: sofort eine Karte derselben Station
    assert!(exec_arg(&mut w, "tool.place", Some(&e110)).ok);
    for k in ["move", "down", "up"] {
        w.input(mscore::InputEv { kind: k.into(), page: 12, x: 1400.0, y: 1200.0, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
    let ov = plc::overview(&w);
    let cards: Vec<String> = ov.stations[0].slots.iter().filter_map(|s| s.module.as_ref()).map(|m| format!("{} {} {}", m.tag, m.info.typ, !m.drawn.is_empty())).collect();
    assert_eq!(cards.len(), 2, "{cards:?}");
    assert!(cards.iter().all(|c| c.ends_with("true")), "{cards:?}");
    assert_eq!(ov.orphans, 0);
    let _ = std::fs::remove_dir_all(&firm);
}

/// Eine PCD1-CPU nimmt PCD2-Karten: „Karte setzen“ steckt sie dort, statt eine zweite Station anzulegen.
#[test]
fn pcd2_card_goes_into_a_pcd1_station() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("pcd1");
    let firm = std::env::temp_dir().join(format!("mscore-plc-firma-pcd1-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    mscore::projdata::set_company_dir(Some(firm.clone()));
    assert!(exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD1.M2120;kennzeichen=-A1")).ok);
    let r = exec_arg(&mut w, "plc.card", Some("typ=PCD2.E110"));
    assert!(r.ok && r.message.contains("-A1.0"), "{}", r.message);
    for k in ["move", "down", "up"] {
        w.input(mscore::InputEv { kind: k.into(), page: 12, x: 600.0, y: 900.0, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
    let ov = plc::overview(&w);
    assert_eq!(ov.stations.len(), 1);
    assert_eq!(ov.stations[0].slots.iter().filter_map(|s| s.module.as_ref()).map(|m| m.info.typ.clone()).collect::<Vec<_>>(), vec!["PCD2.E110".to_string()]);
    let _ = std::fs::remove_dir_all(&firm);
}

/// E/A-Belegung als Tabelle: jedes Feld einzeln ändern; ein Feld auf einem freien Kanal legt die Zeile an, ein leerer
/// Datenpunkt gibt den Kanal frei, ein eingetippter Datenpunkt zieht von seinem alten Kanal um.
#[test]
fn assignment_table_edits_single_fields() {
    let (mut w, _) = open_copy("table");
    assert!(exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD3.M5540;kennzeichen=-A1")).ok);
    assert!(exec_arg(&mut w, "plc.module", Some("station=-A1;steckplatz=0;typ=PCD3.E110")).ok);
    let ch = |w: &Workspace, c: &str| {
        plc::overview(w).stations[0].slots[0].module.as_ref().unwrap().channels.iter().find(|x| x.name == c).unwrap().uses.first().map(|u| (u.dp.clone(), u.text.clone(), u.device.clone()))
    };
    let r = exec_arg(&mut w, "plc.assign", Some("aktion=aendern;station=-A1;steckplatz=0;kanal=E2;feld=text;wert=Störung Pumpe"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(ch(&w, "E2"), Some(("A1.0-E2".into(), "Störung Pumpe".into(), String::new())));
    assert!(exec_arg(&mut w, "plc.assign", Some("aktion=aendern;station=-A1;steckplatz=0;kanal=E2;feld=dp;wert=L01.PU01.S01")).ok);
    assert!(exec_arg(&mut w, "plc.assign", Some("aktion=aendern;station=-A1;steckplatz=0;kanal=E2;feld=geraet;wert=-F12")).ok);
    assert_eq!(ch(&w, "E2"), Some(("L01.PU01.S01".into(), "Störung Pumpe".into(), "-F12".into())));
    // derselbe Datenpunkt auf E5: zieht um
    assert!(exec_arg(&mut w, "plc.assign", Some("aktion=aendern;station=-A1;steckplatz=0;kanal=E5;feld=dp;wert=L01.PU01.S01")).ok);
    assert_eq!(ch(&w, "E2"), None);
    assert_eq!(ch(&w, "E5"), Some(("L01.PU01.S01".into(), "Störung Pumpe".into(), "-F12".into())), "Gerät und Text ziehen mit");
    // leer: frei
    assert!(exec_arg(&mut w, "plc.assign", Some("aktion=aendern;station=-A1;steckplatz=0;kanal=E5;feld=dp;wert=")).ok);
    assert_eq!(ch(&w, "E5"), None);
}

/// Der Ablauf des Zeichners, alles aus dem Schema: SPS und Karten aus der Bibliothek setzen, Kanal-Boxen per
/// Rechtsklick zuweisen. Nie eine SPS von selbst, Kennzeichen nach Pfad, Daten folgen dem Symbol, auch nach dem
/// Speichern.
#[test]
fn drafter_flow_from_the_schema() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, path) = open_copy("flow");
    let firm = std::env::temp_dir().join(format!("mscore-plc-firma-flow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    mscore::projdata::set_company_dir(Some(firm.clone()));
    mscore::plc::ensure_symbols_now(&mut w);
    let lib = mscore::projdata::company_dir();
    let id = |t: &str| msproject::plcsymbols::overview_id(&lib, t).unwrap();
    assert!(exec_arg(&mut w, "proj.tagrule", Some("pfad")).ok);
    const PG: i64 = 12;
    let place = |w: &mut Workspace, sym: &str, x: f64, y: f64| {
        assert!(exec_arg(w, "tool.place", Some(sym)).ok);
        for k in ["move", "down", "up"] {
            w.input(mscore::InputEv { kind: k.into(), page: PG, x, y, tol: 3.0, shift: false, alt: true, ctrl: false });
        }
        w.input(mscore::InputEv { kind: "cancel".into(), page: PG, x, y, tol: 3.0, shift: false, alt: false, ctrl: false });
        // das gesetzte Symbol: das jüngste SPS-Symbol dieser Art
        let s = w.session.as_ref().unwrap();
        s.project().unwrap().symbols().filter(|r| r.get_str("sign").is_some_and(|g| g.trim() == sym)).map(msformat::project::rec_index).max().map(msformat::devices::placement_id).unwrap()
    };
    // ein Punkt auf einer Linie des Symbols (für den Rechtsklick)
    let point_of = |w: &mut Workspace, sym: kxmodel::PlacementId| {
        let items = w.page_items(PG);
        let doc = w.session.as_ref().unwrap().doc(PG).unwrap();
        items
            .iter()
            .find_map(|it| match (&it.prim, it.obj) {
                (msformat::draw::Prim::Path { pts, .. }, Some(o)) if doc.obj(o).unwrap().raw_int("sym").map(msformat::devices::placement_id) == Some(sym) => Some(pts[0]),
                _ => None,
            })
            .unwrap()
    };
    let menu = |w: &mut Workspace, sym: kxmodel::PlacementId| {
        let p = point_of(w, sym);
        let m = w.context_items(PG, p, 2.0);
        fn flat(items: &[mscore::context::MenuItem], out: &mut Vec<(String, String, bool)>) {
            for i in items {
                out.push((i.label.clone(), i.arg.clone().unwrap_or_default(), i.enabled));
                flat(&i.items, out);
            }
        }
        let mut v = Vec::new();
        flat(&m.items, &mut v);
        v
    };

    // 1. SPS aus der Bibliothek: genau eine Station, an ihr Symbol gebunden
    let cpu = place(&mut w, &id("PCD2.M5560"), 300.0, 1200.0);
    let ov = plc::overview(&w);
    assert_eq!(ov.stations.len(), 1);
    assert_eq!(ov.stations[0].head.typ, "PCD2.M5560");
    assert!(!ov.stations[0].drawn.is_empty());
    // 2. PCD3-Karte: passt nicht, bleibt ungesteckt, keine zweite SPS
    let w380 = place(&mut w, &id("PCD3.W380"), 900.0, 1200.0);
    let ov = plc::overview(&w);
    assert_eq!(ov.stations.len(), 1, "keine SPS von selbst");
    assert!(ov.loose.iter().any(|b| b.sym == w380 && b.card));
    let m = menu(&mut w, w380);
    assert!(m.iter().any(|(l, _, on)| l.contains("PCD2.M5560") && l.contains("passt nicht") && !on), "{m:?}");
    // 3. PCD2-Karte: steckt in der einzigen passenden SPS
    let e110 = place(&mut w, &id("PCD2.E110"), 1500.0, 1200.0);
    let ov = plc::overview(&w);
    assert_eq!(ov.stations.len(), 1);
    let card = ov.stations[0].slots.iter().find_map(|s| s.module.as_ref()).expect("gesteckt");
    assert_eq!(card.info.typ, "PCD2.E110");
    // 4. DI-Box: Menü mit E0…E7; DO-Box: keine passende Karte
    let di = place(&mut w, msproject::plcsymbols::TILE_ONE, 400.0, 500.0);
    let m = menu(&mut w, di);
    let chans: Vec<&(String, String, bool)> = m.iter().filter(|(_, a, _)| a.contains("kanal=E")).collect();
    assert_eq!(chans.len(), 8, "{m:?}");
    let dout = place(&mut w, msproject::plcsymbols::TILE_DO, 700.0, 500.0);
    let m = menu(&mut w, dout);
    // keine Kanäle (die E110 hat nur Eingänge); die ungesteckte PCD3-Karte wird mit Grund genannt
    assert!(!m.iter().any(|(_, a, _)| a.contains("kanal=")), "{m:?}");
    assert!(m.iter().any(|(l, _, _)| l.contains("PCD3.W380") && l.contains("passt in keine SPS")), "{m:?}");
    // 5. E7 per Menü: die Karte zeigt die Box bei E7
    let m = menu(&mut w, di);
    let e7 = m.iter().find(|(_, a, _)| a.ends_with("kanal=E7")).unwrap().1.clone();
    // die Kontaktplätze der Übersicht (ohne Symbolnummer im Blatt): der Platz E7 zeigt danach die Lage der Box
    let sque = |w: &Workspace| {
        let doc = w.session.as_ref().unwrap().doc(PG).unwrap();
        doc.objects.iter().filter(|o| o.raw_kind() == "sQue").filter_map(|o| o.text()).filter(|t| t.starts_with("/12.")).count()
    };
    let base = sque(&w);
    let r = exec_arg(&mut w, "plc.link", Some(&e7));
    assert!(r.ok, "{}", r.message);
    let drawn_e7 = |w: &Workspace| plc::overview(w).stations[0].slots.iter().find_map(|s| s.module.as_ref()).unwrap().channels.iter().find(|c| c.name == "E7").unwrap().drawn.clone();
    assert!(drawn_e7(&w).starts_with("12."), "Box bei E7 gezeichnet");
    assert_eq!(sque(&w), base + 1, "Verweis in der Kartenübersicht");
    // 6. Verschieben nach Pfad: Kennzeichen ändern sich, es bleibt eine SPS, Box und Karte gehören zusammen
    let tag_of = |w: &Workspace, sym: kxmodel::PlacementId| {
        let s = w.session.as_ref().unwrap();
        let p = s.project().unwrap();
        let k = p.sym(sym.as_i64()).unwrap().get_str("ken").unwrap().trim().parse::<i64>().unwrap();
        p.ken(k).unwrap().get_str("txt").unwrap_or_default().trim().to_string()
    };
    let before = (tag_of(&w, cpu), tag_of(&w, e110));
    for sym in [cpu, e110] {
        let p = point_of(&mut w, sym);
        w.context_items(PG, p, 2.0);
        assert!(exec_arg(&mut w, "edit.nudge", Some("dx=120;dy=0")).ok);
    }
    assert!(exec_arg(&mut w, "plc.refresh", None).ok);
    let ov = plc::overview(&w);
    assert_eq!(ov.stations.len(), 1, "keine neue SPS nach dem Verschieben");
    let after = (tag_of(&w, cpu), tag_of(&w, e110));
    assert_ne!(before, after, "das Verschieben ändert die Kennzeichen nach Pfad");
    assert_eq!(ov.stations[0].tag.trim_start_matches('-'), after.0, "SPS-Kennzeichen folgt dem Symbol (vorher {before:?})");
    let card = ov.stations[0].slots.iter().find_map(|s| s.module.as_ref()).unwrap();
    assert_eq!(card.tag.trim_start_matches('-'), after.1);
    assert_eq!(tag_of(&w, di), after.1, "die Box trägt das Kennzeichen der Karte");
    assert!(drawn_e7(&w).starts_with("12."));
    assert_eq!(sque(&w), base + 1, "Verweis nach dem Verschieben");
    // 7. Speichern (mit Gelöschtem: die Symbole werden neu nummeriert) und wieder öffnen
    let p = point_of(&mut w, dout);
    w.context_items(PG, p, 2.0);
    assert!(exec_arg(&mut w, "mod.delete", None).ok);
    w.save().unwrap();
    let mut w2 = Workspace::open(&path);
    assert!(w2.is_open());
    big_page(&mut w2, 12);
    assert!(exec_arg(&mut w2, "plc.refresh", None).ok);
    let ov = plc::overview(&w2);
    assert_eq!(ov.stations.len(), 1);
    assert!(!ov.stations[0].drawn.is_empty());
    let card = ov.stations[0].slots.iter().find_map(|s| s.module.as_ref()).unwrap();
    assert!(!card.drawn.is_empty() && card.channels.iter().find(|c| c.name == "E7").unwrap().drawn.starts_with("12."));
    let _ = std::fs::remove_dir_all(&firm);
}

/// Altbestand (frühere Fassung): eine SPS ohne Symbol und ohne Karten, eine Karte in den Daten, deren Symbol ein
/// anderes Kennzeichen trägt. Nachführen bindet die Karte an ihr Symbol (keine zweite) und räumt die leere SPS weg.
#[test]
fn refresh_binds_known_cards_and_drops_empty_stations() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("legacy");
    let firm = std::env::temp_dir().join(format!("mscore-plc-firma-legacy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    mscore::projdata::set_company_dir(Some(firm.clone()));
    mscore::plc::ensure_symbols_now(&mut w);
    assert!(exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD2.M5540;kennzeichen=-A1")).ok);
    assert!(exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD3.M5540;kennzeichen=-A2")).ok);
    assert!(exec_arg(&mut w, "plc.module", Some("station=-A2;steckplatz=0;typ=PCD3.W380")).ok);
    // das Kartensymbol ohne Bindung, mit einem fremden Kennzeichen
    let lib = mscore::projdata::company_dir();
    let id = msproject::plcsymbols::overview_id(&lib, "PCD3.W380").unwrap();
    let path = w.book.find(&id).unwrap().path.clone();
    let file = w.book.symbol(&path).unwrap();
    w.session.as_mut().unwrap().place_symbol(12, &file, [400.0, 1200.0], Some("-K77")).unwrap();
    let r = exec_arg(&mut w, "plc.refresh", None);
    assert!(r.ok, "{}", r.message);
    let ov = plc::overview(&w);
    let tags: Vec<String> = ov.stations.iter().map(|s| s.tag.clone()).collect();
    assert_eq!(tags, vec!["-A2".to_string()], "die leere SPS ohne Symbol ist weg: {}", r.message);
    let cards: Vec<(String, String)> = ov.stations[0].slots.iter().filter_map(|s| s.module.as_ref()).map(|m| (m.tag.clone(), m.drawn.clone())).collect();
    assert_eq!(cards.len(), 1, "keine zweite W380: {cards:?}");
    assert_eq!(cards[0].0, "-K77", "das Kennzeichen im Blatt gilt");
    assert!(!cards[0].1.is_empty());
    let _ = std::fs::remove_dir_all(&firm);
}

/// Was im Schema gelöscht wird, gibt es nicht mehr: Kartensymbol löschen nimmt die Karte (mit Belegung) mit, das
/// SPS-Symbol die SPS. Rückgängig bringt beides zurück.
#[test]
fn deleting_the_symbol_deletes_the_plc() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("delete");
    let firm = std::env::temp_dir().join(format!("mscore-plc-firma-delete-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    mscore::projdata::set_company_dir(Some(firm.clone()));
    mscore::plc::ensure_symbols_now(&mut w);
    let click = |w: &mut Workspace, x: f64, y: f64| {
        for k in ["move", "down", "up"] {
            w.input(mscore::InputEv { kind: k.into(), page: 12, x, y, tol: 3.0, shift: false, alt: true, ctrl: false });
        }
    };
    assert!(exec_arg(&mut w, "plc.card", Some("typ=PCD2.M5560")).ok);
    click(&mut w, 200.0, 1300.0);
    assert!(exec_arg(&mut w, "plc.card", Some("typ=PCD2.E110")).ok);
    click(&mut w, 900.0, 1300.0);
    assert!(exec_arg(&mut w, "plc.assign", Some("aktion=aendern;steckplatz=0;kanal=E1;feld=text;wert=Pumpe")).ok);
    let ov = plc::overview(&w);
    assert_eq!((ov.stations.len(), ov.stations[0].slots.iter().filter(|s| s.module.is_some()).count()), (1, 1));
    // das Kartensymbol löschen: die Karte ist weg
    let sym = |w: &Workspace, card: bool| {
        let ov = plc::overview(w);
        let st = &ov.stations[0];
        let lage = if card { st.slots.iter().find_map(|s| s.module.as_ref()).unwrap().drawn.clone() } else { st.drawn.clone() };
        lage
    };
    assert!(!sym(&w, true).is_empty());
    let card_sym = {
        let s = w.session.as_ref().unwrap();
        s.project().unwrap().symbols().filter(|r| r.get_str("sign").is_some_and(|g| g.trim().starts_with("SPU"))).map(msformat::project::rec_index).max().map(msformat::devices::placement_id).unwrap()
    };
    assert!(exec_arg(&mut w, "plc.select", Some(&format!("sym={card_sym}"))).ok);
    assert!(exec_arg(&mut w, "mod.delete", None).ok);
    let ov = plc::overview(&w);
    assert_eq!(ov.stations.len(), 1);
    assert!(ov.stations[0].slots.iter().all(|s| s.module.is_none()), "Karte mit dem Symbol gelöscht");
    assert!(ov.stations[0].usage.iter().all(|(_, u, _)| *u == 0), "Belegung der Karte weg");
    // Rückgängig: Symbol und Karte wieder da
    assert!(exec_arg(&mut w, "edit.undo", None).ok);
    let ov = plc::overview(&w);
    assert_eq!(ov.stations[0].slots.iter().filter(|s| s.module.is_some()).count(), 1);
    // das SPS-Symbol löschen, solange ihre Karte gezeichnet ist: die SPS bleibt ohne Symbol; dann die Karte löschen:
    // jetzt ist auch die SPS weg
    let cpu_sym = {
        let s = w.session.as_ref().unwrap();
        s.project().unwrap().symbols().filter(|r| r.get_str("sign").is_some_and(|g| g.trim().starts_with("SPC"))).map(msformat::project::rec_index).max().map(msformat::devices::placement_id).unwrap()
    };
    assert!(exec_arg(&mut w, "plc.select", Some(&format!("sym={cpu_sym}"))).ok);
    assert!(exec_arg(&mut w, "mod.delete", None).ok);
    let ov = plc::overview(&w);
    assert_eq!(ov.stations.len(), 1);
    assert!(ov.stations[0].drawn.is_empty());
    assert!(exec_arg(&mut w, "plc.select", Some(&format!("sym={card_sym}"))).ok);
    assert!(exec_arg(&mut w, "mod.delete", None).ok);
    assert!(plc::overview(&w).stations.is_empty(), "nichts mehr gezeichnet, nichts mehr in den Daten");
    let _ = std::fs::remove_dir_all(&firm);
}

// ------------------------------------------------------------------ Fehleranalyse 2026-12-01: je ein Test

fn firm_dir(tag: &str) -> std::path::PathBuf {
    let firm = std::env::temp_dir().join(format!("mscore-plc-firma-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    mscore::projdata::set_company_dir(Some(firm.clone()));
    firm
}

/// Symbol aus der Bibliothek auf Blatt 12 setzen (wie mit dem Symbol-Werkzeug); gibt die Symbolnummer zurück.
fn put_lib(w: &mut Workspace, id: &str, x: f64, y: f64) -> kxmodel::PlacementId {
    assert!(exec_arg(w, "tool.place", Some(id)).ok, "{id}");
    for k in ["move", "down", "up"] {
        w.input(mscore::InputEv { kind: k.into(), page: 12, x, y, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
    w.input(mscore::InputEv { kind: "cancel".into(), page: 12, x, y, tol: 3.0, shift: false, alt: false, ctrl: false });
    let s = w.session.as_ref().unwrap();
    s.project().unwrap().symbols().filter(|r| r.get_str("sign").is_some_and(|g| g.trim() == id)).map(msformat::project::rec_index).max().map(msformat::devices::placement_id).unwrap()
}

fn lib_id(t: &str) -> String {
    msproject::plcsymbols::overview_id(&mscore::projdata::company_dir(), t).unwrap()
}

fn cards_of(w: &Workspace) -> Vec<String> {
    plc::overview(w).stations.iter().flat_map(|st| st.slots.iter().filter_map(|s| s.module.as_ref()).map(|m| format!("{} {} in {}", m.tag, m.info.typ, st.tag))).collect()
}

/// F1 (Meldung des Nutzers): Karte ohne SPS gezeichnet. Sie ist sichtbar (mit Grund), Nachführen sagt es, und
/// sobald die SPS gezeichnet wird, steckt die Karte von selbst.
#[test]
fn f1_card_without_plc_is_reported_and_plugs_when_the_plc_is_drawn() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("f1");
    let firm = firm_dir("f1");
    mscore::plc::ensure_symbols_now(&mut w);
    let card = put_lib(&mut w, &lib_id("PCD2.E165"), 900.0, 1200.0);
    let ov = plc::overview(&w);
    let lc = ov.loose.iter().find(|b| b.sym == card).expect("als ungesteckte Karte sichtbar");
    assert_eq!((lc.typ.as_str(), lc.why.as_str()), ("PCD2.E165", "keine SPS im Schema"));
    let r = exec_arg(&mut w, "plc.refresh", None);
    assert!(r.message.contains("Nicht gesteckt") && r.message.contains("PCD2.E165: keine SPS im Schema"), "{}", r.message);
    // die SPS dazu zeichnen: die Karte steckt sofort
    put_lib(&mut w, &lib_id("PCD2.M5560"), 300.0, 1200.0);
    assert_eq!(cards_of(&w).len(), 1, "{:?}", cards_of(&w));
    assert!(plc::overview(&w).loose.iter().all(|b| !b.card));
    let _ = std::fs::remove_dir_all(&firm);
}

/// F2: SPS und Karte gezeichnet, die Projektdatei (sofort gespeichert) kennt sie, das Schema wird nicht gespeichert.
/// Beim Wiederöffnen: keine SPS ohne Zeichnung, keine Bindung an ein fremdes Symbol.
#[test]
fn f2_reopen_without_saving_the_drawing_leaves_no_phantoms() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, path) = open_copy("f2");
    let firm = firm_dir("f2");
    mscore::plc::ensure_symbols_now(&mut w);
    put_lib(&mut w, &lib_id("PCD2.M5560"), 300.0, 1200.0);
    put_lib(&mut w, &lib_id("PCD2.E110"), 900.0, 1200.0);
    assert_eq!(plc::overview(&w).stations.len(), 1);
    drop(w);
    let mut w2 = Workspace::open(&path);
    big_page(&mut w2, 12);
    mscore::plc::on_open(&mut w2);
    let ov = plc::overview(&w2);
    assert!(ov.stations.is_empty(), "nichts gezeichnet, nichts in den Daten: {:?}", cards_of(&w2));
    // dieselben Nummern für andere Symbole: keine falsche Bindung
    mscore::plc::ensure_symbols_now(&mut w2);
    let di = put_lib(&mut w2, msproject::plcsymbols::TILE_ONE, 400.0, 500.0);
    assert!(plc::overview(&w2).stations.is_empty(), "eine Box macht keine SPS (Nummer {di})");
    let _ = std::fs::remove_dir_all(&firm);
}

/// F3: ein SPS-Symbol, das nicht über das Symbol-Werkzeug kommt (Einfügen, Vorlage, Makro), wird beim nächsten
/// Bearbeiten übernommen, auch wenn es noch gar keine SPS-Daten gibt.
#[test]
fn f3_inserted_plc_symbols_are_taken_over() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("f3");
    let firm = firm_dir("f3");
    mscore::plc::ensure_symbols_now(&mut w);
    let id = lib_id("PCD2.M5560");
    let path = w.book.find(&id).unwrap().path.clone();
    let file = w.book.symbol(&path).unwrap();
    let range = w.session.as_mut().unwrap().place_symbol(12, &file, [300.0, 1200.0], None).unwrap();
    assert!(plc::overview(&w).stations.is_empty());
    // irgendeine Bearbeitung (hier: das Symbol ein Stück schieben)
    w.sel_page = 12;
    w.select_ids(w.sel_page, range);
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0")).ok);
    let ov = plc::overview(&w);
    assert_eq!(ov.stations.len(), 1);
    assert_eq!(ov.stations[0].head.typ, "PCD2.M5560");
    let _ = std::fs::remove_dir_all(&firm);
}

/// F4: In eine andere SPS stecken: Einstellungen und Belegung ziehen mit.
#[test]
fn f4_move_card_to_another_plc_keeps_assignments() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("f4");
    let firm = firm_dir("f4");
    mscore::plc::ensure_symbols_now(&mut w);
    put_lib(&mut w, &lib_id("PCD2.M5560"), 300.0, 1200.0);
    let card = put_lib(&mut w, &lib_id("PCD2.E110"), 900.0, 1200.0);
    put_lib(&mut w, &lib_id("PCD2.M5540"), 1500.0, 1200.0);
    let ov = plc::overview(&w);
    assert_eq!(ov.stations.len(), 2);
    let (first, second) = (ov.stations[0].id, ov.stations[1].id);
    assert!(exec_arg(&mut w, "plc.assign", Some(&format!("aktion=aendern;station={first};steckplatz=0;kanal=E2;feld=text;wert=Störung"))).ok);
    assert!(exec_arg(&mut w, "plc.select", Some(&format!("sym={card}"))).ok);
    let r = exec_arg(&mut w, "plc.plug", Some(&format!("station={second}")));
    assert!(r.ok, "{}", r.message);
    let ov = plc::overview(&w);
    assert!(ov.stations[0].slots.iter().all(|s| s.module.is_none()));
    let m = ov.stations[1].slots.iter().find_map(|s| s.module.as_ref()).expect("in der zweiten SPS");
    assert_eq!(m.channels.iter().find(|c| c.name == "E2").unwrap().uses.first().map(|u| u.text.clone()), Some("Störung".to_string()));
    let _ = std::fs::remove_dir_all(&firm);
}

/// F5: CPU im Schema tauschen: der Typ der SPS folgt dem Symbol (keine Auswahlliste, die etwas anderes behauptet).
#[test]
fn f5_swapping_the_cpu_symbol_changes_the_plc_type() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("f5");
    let firm = firm_dir("f5");
    mscore::plc::ensure_symbols_now(&mut w);
    let cpu = put_lib(&mut w, &lib_id("PCD2.M5560"), 300.0, 1200.0);
    assert!(exec_arg(&mut w, "plc.select", Some(&format!("sym={cpu}"))).ok);
    let r = exec_arg(&mut w, "mod.swap", Some(&lib_id("PCD2.M5540")));
    assert!(r.ok, "{}", r.message);
    let ov = plc::overview(&w);
    assert_eq!(ov.stations.len(), 1);
    assert_eq!(ov.stations[0].head.typ, "PCD2.M5540");
    let _ = std::fs::remove_dir_all(&firm);
}

/// F6: SPS-Symbol löschen, solange ihre Karten gezeichnet sind: die SPS bleibt (ohne Symbol), wieder gesetzt bindet
/// sie sich, Karten und Belegung sind noch da.
#[test]
fn f6_redrawing_the_plc_symbol_keeps_its_cards() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("f6");
    let firm = firm_dir("f6");
    mscore::plc::ensure_symbols_now(&mut w);
    let cpu = put_lib(&mut w, &lib_id("PCD2.M5560"), 300.0, 1200.0);
    put_lib(&mut w, &lib_id("PCD2.E110"), 900.0, 1200.0);
    assert!(exec_arg(&mut w, "plc.assign", Some("aktion=aendern;steckplatz=0;kanal=E1;feld=text;wert=Pumpe")).ok);
    assert!(exec_arg(&mut w, "plc.select", Some(&format!("sym={cpu}"))).ok);
    assert!(exec_arg(&mut w, "mod.delete", None).ok);
    let ov = plc::overview(&w);
    assert_eq!(ov.stations.len(), 1, "die SPS bleibt, ihre Karte ist gezeichnet");
    assert!(ov.stations[0].drawn.is_empty());
    put_lib(&mut w, &lib_id("PCD2.M5560"), 300.0, 1300.0);
    let ov = plc::overview(&w);
    assert_eq!(ov.stations.len(), 1, "wieder gesetzt: dieselbe SPS");
    assert!(!ov.stations[0].drawn.is_empty());
    let m = ov.stations[0].slots.iter().find_map(|s| s.module.as_ref()).unwrap();
    assert_eq!(m.channels.iter().find(|c| c.name == "E1").unwrap().uses.first().map(|u| u.text.clone()), Some("Pumpe".to_string()));
    let _ = std::fs::remove_dir_all(&firm);
}

/// F10: eine eingesetzte Vorlage („-A1“ PCD2 mit Karten „-A1.0“ …) in ein Projekt mit einer alten SPS „-A1“ anderen
/// Typs (nur Daten): beide bleiben getrennt, die eingesetzten Karten bekommen das Kennzeichen ihrer SPS.
#[test]
fn f10_inserted_plc_with_same_tag_stays_separate() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("f10");
    let firm = firm_dir("f10");
    mscore::plc::ensure_symbols_now(&mut w);
    assert!(exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD3.M5560;kennzeichen=-A1")).ok);
    assert!(exec_arg(&mut w, "plc.module", Some("station=-A1;steckplatz=0;typ=PCD3.W340")).ok);
    // wie aus einer Vorlage: Symbole mit ihren Kennzeichen, ohne Werkzeug
    let place = |w: &mut Workspace, t: &str, x: f64, tag: &str| {
        let id = lib_id(t);
        let path = w.book.find(&id).unwrap().path.clone();
        let file = w.book.symbol(&path).unwrap();
        w.session.as_mut().unwrap().place_symbol(12, &file, [x, 1200.0], Some(tag)).unwrap()
    };
    place(&mut w, "PCD2.M5560", 200.0, "-A1");
    let r = place(&mut w, "PCD2.E110", 800.0, "-A1.0");
    w.select_ids(12, r);
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0")).ok);
    let mut cards = cards_of(&w);
    cards.sort();
    assert_eq!(cards, vec!["-A1.0 PCD3.W340 in -A1".to_string(), "-A2.0 PCD2.E110 in -A2".to_string()]);
    let _ = std::fs::remove_dir_all(&firm);
}

/// Echtes Schema mit EWF eigener SPS-Darstellung (nicht in den Testdaten: fremde Firmendaten).
/// `ECHT_SCHEMA=<Kopie>.ewf cargo test -p mscore --test plc native_real_schema -- --ignored --nocapture`
#[test]
#[ignore]
fn native_real_schema() {
    let Ok(path) = std::env::var("ECHT_SCHEMA") else { return };
    let w = mscore::Workspace::open(std::path::Path::new(&path));
    let o = mscore::plc::overview(&w);
    for st in &o.stations {
        println!("Station {} {} Kopf {} Träger {:?} /{}", st.id, st.tag, st.head.typ, st.holders, st.drawn);
        for s in &st.slots {
            if let Some(m) = &s.module {
                let used = m.channels.iter().filter(|c| !c.uses.is_empty()).count();
                let drawn = m.channels.iter().filter(|c| !c.drawn.is_empty()).count();
                let first = m.channels.iter().find(|c| !c.uses.is_empty()).map(|c| format!("{} {} {} /{}", c.name, c.uses[0].dp, c.uses[0].text, c.drawn)).unwrap_or_default();
                println!("  Steckplatz {:2} {} {} /{}: {} belegt, {} Boxen; {}", s.slot, m.tag, m.info.typ, m.drawn, used, drawn, first);
            }
        }
    }
    println!("{} Befunde ({} Fehler, {} Warnungen)", o.findings.len(), o.errors, o.warnings);
    for f in o.findings.iter().take(8) {
        println!("  {:?} {}", f.severity, f.message);
    }
    let diff: Vec<&String> = o.findings.iter().filter(|f| f.code == "PLC030").map(|f| &f.message).collect();
    println!("{} Boxen mit anderen Texten als ihre Kanalzeile", diff.len());
    for m in diff.iter().take(5) {
        println!("  {m}");
    }
    let mut w = w;
    let n = w.session.as_mut().unwrap().refresh_cross_refs().unwrap();
    println!("{n} Verweistexte würde der Nachlauf ändern");
    assert!(!o.stations.is_empty());
}

// ------------------------------------------------------------------ EWF eigene SPS-Darstellung (Umbau Etappe 1–2)

/// Ein Kartenblatt wie im echten Schema, von Hand gebaut: CPU PCD2.M4560 mit Träger C2000, Karte -841D3 PCD2.E165
/// (`MMod_D`) mit Kanalzeile E0 (`lMod_000`) auf dem ersten Blatt, Box (`LAbb_inp`) auf dem zweiten.
/// Gibt (Zeile, Box, Kartenblatt, Boxblatt) zurück.
fn native_fixture(w: &mut Workspace) -> (kxmodel::PlacementId, kxmodel::PlacementId, i64, i64) {
    use msformat::doc::Obj;
    use msformat::raw::Record;
    use msformat::style::Style;
    let pages: Vec<i64> = w.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).take(2).collect();
    let (cp, bp) = (pages[0], pages[1]);
    let s = w.session.as_mut().unwrap();
    let p = s.project_mut().unwrap();
    let idx = |p: &msformat::project::Project, n: i64| p.page_by_num(n).unwrap().index;
    let (ci, bi) = (idx(p, cp), idx(p, bp));
    let first = p.next_sym_index();
    let (cpu, holder, card, row, bx) = (first, first + 1, first + 2, first + 3, first + 4);
    let sym = |id: i64, lines: &[(&str, String)]| {
        let mut r = Record::new(format!("Sym {id}"));
        for (k, v) in lines {
            r.set(k, v);
        }
        r
    };
    p.put_sym(sym(cpu, &[("kind", "MMod_K".into()), ("lage", format!("{cp}.1")), ("pge", ci.to_string()), ("typ", "PCD2.M4560".into())]));
    p.put_sym(sym(holder, &[("kind", "MGer_K".into()), ("lage", format!("{cp}.2")), ("pge", ci.to_string()), ("typ", "PCD2.C2000".into())]));
    p.put_sym(sym(card, &[("kind", "MMod_D".into()), ("lage", format!("{cp}.3")), ("pge", ci.to_string()), ("typ", "PCD2.E165".into()), ("name", "SPS MODUL 16/08".into())]));
    let texts = |a: &str| vec![("txt", "AS1.Slot11.DI00".to_string()), ("tx1", a.to_string()), ("tx2", "Lüftung Sporthalle".into()), ("tx3", "Störung".into())];
    let mut rl = vec![
        ("kind", "lMod_000".to_string()),
        ("lage", format!("{cp}.3")),
        ("pge", ci.to_string()),
        ("sym", bx.to_string()),
        ("mod", card.to_string()),
        ("name", "SPS DP".into()),
        ("ans", "0".into()),
    ];
    rl.extend(texts("L01.VE21.SM01"));
    p.put_sym(sym(row, &rl));
    let mut bl = vec![("kind", "LAbb_inp".to_string()), ("lage", format!("{bp}.2")), ("pge", bi.to_string()), ("sym", row.to_string()), ("name", "SPS unten".into()), ("ans", "0".into())];
    bl.extend(texts("L01.VE21.SM01"));
    p.put_sym(sym(bx, &bl));
    // Blattobjekte: je Symbol eine Gruppe mit Verweis und den vier Kanaltexten
    let group = |s: &mut msformat::session::Session, pg: i64, id: i64, partner: i64, kind: &str, at: [f64; 2], lage: &str| {
        let doc = s.doc_mut(pg).unwrap();
        let enc = doc.enc;
        // Kanalzeilen stehen im echten Schema in gesperrten Gruppen
        let mut b = Obj::new(if kind.starts_with("lMod") { "SBeg_lck" } else { "SBeg" }, Style::initial());
        b.raw_set_nums("bound", &[at[0], at[1], 136.0, 100.0]);
        doc.objects.push(b);
        let mut y = Obj::new("Symb", Style::initial());
        y.raw_set_nums("pt", &at);
        y.rec.set("kind", kind);
        y.raw_set_nums("rect", &[at[0], at[1], 136.0, 100.0]);
        y.rec.set("sym", &id.to_string());
        y.rec.set("ref", &partner.to_string());
        doc.objects.push(y);
        for (n, (k, t)) in [("sLge", format!("/{lage}")), ("sBez", "AS1.Slot11.DI00".into()), ("sTx1", "L01.VE21.SM01".into()), ("sTx2", "Lüftung Sporthalle".into()), ("sTx3", "Störung".into())]
            .into_iter()
            .enumerate()
        {
            let mut o = Obj::new(k, Style::initial());
            o.rec.set("sym", &id.to_string());
            o.raw_set_nums("rect", &[at[0], at[1] + 20.0 * n as f64, 136.0, 9.0]);
            o.set_text(&t, enc);
            doc.objects.push(o);
        }
        doc.objects.push(Obj::new("SEnd", Style::initial()));
    };
    group(s, cp, row, bx, "lMod_000", [560.0, 600.0], &format!("{bp}.2"));
    group(s, bp, bx, row, "LAbb_inp", [400.0, 500.0], &format!("{cp}.3"));
    (msformat::devices::placement_id(row), msformat::devices::placement_id(bx), cp, bp)
}

/// Text eines Feldes (`sTx1` …) des Symbols `sym` auf Blatt `pg`.
fn field_text(w: &Workspace, pg: i64, sym: kxmodel::PlacementId, kind: &str) -> String {
    let d = w.session.as_ref().unwrap().doc(pg).unwrap();
    d.objects.iter().find(|o| o.raw_kind() == kind && o.raw_int("sym").map(msformat::devices::placement_id) == Some(sym)).and_then(|o| o.text()).unwrap_or_default()
}

fn sym_field(w: &Workspace, sym: kxmodel::PlacementId, key: &str) -> String {
    w.session.as_ref().unwrap().project().unwrap().sym(sym.as_i64()).and_then(|r| r.get_str(key)).unwrap_or_default().trim().to_string()
}

#[test]
fn native_card_is_read_from_the_drawing() {
    let (mut w, _) = open_copy("native-read");
    let (row, bx, cp, bp) = native_fixture(&mut w);
    // im Verzeichnis: die Kanalzeile kennt ihre Karte (`mod`), die Box ihre Zeile
    {
        let devs = w.session.as_ref().unwrap().devices();
        let (r, b) = (devs.placement(row).unwrap(), devs.placement(bx).unwrap());
        let card = devs.placement(r.card.expect("Karte der Kanalzeile")).unwrap();
        assert_eq!((card.class, card.role, card.article.as_str()), (kxmodel::Class::PlcModule, kxmodel::Role::Main, "PCD2.E165"));
        assert_eq!((r.class, r.role, b.master), (kxmodel::Class::PlcModule, kxmodel::Role::LinkedPart, Some(row)));
        assert_eq!((b.class, b.card), (kxmodel::Class::PlcChannel, None), "nur Kanalzeilen nennen eine Karte");
        assert_eq!(w.session.as_ref().unwrap().kind_label(bx), "LAbb_inp");
    }
    let o = plc::overview(&w);
    assert_eq!(o.stations.len(), 1, "eine Station aus AS1");
    let st = &o.stations[0];
    assert_eq!(st.head.typ, "PCD2.M4560");
    assert_eq!(st.holders, vec!["PCD2.C2000".to_string()]);
    let m = st.slots.iter().find(|s| s.slot == 11).and_then(|s| s.module.as_ref()).expect("Karte in Steckplatz 11");
    assert_eq!(m.info.typ, "PCD2.E165");
    assert_eq!(m.drawn, format!("{cp}.3"));
    let e0 = m.channels.iter().find(|c| !c.uses.is_empty()).expect("belegter Kanal");
    assert_eq!((e0.uses[0].dp.as_str(), e0.uses[0].text.as_str()), ("L01.VE21.SM01", "Störung"));
    assert_eq!(e0.drawn, format!("{bp}.2"));
    assert!(!o.findings.iter().any(|f| f.code == "PLC030"), "Box und Zeile gleich");
}

#[test]
fn native_texts_stay_equal_on_box_and_row() {
    let (mut w, _) = open_copy("native-texts");
    let (row, bx, cp, bp) = native_fixture(&mut w);
    // an der Box getippt: die Kanalzeile zieht mit, beide Sym-Sätze auch
    let i = w.session.as_ref().unwrap().doc(bp).unwrap().objects.iter().position(|o| o.raw_kind() == "sTx1" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(bx)).unwrap();
    w.checkpoint();
    w.session.as_mut().unwrap().set_object_text_slots(bp, i, "L01.VE21.SM02");
    assert_eq!(field_text(&w, cp, row, "sTx1"), "L01.VE21.SM02");
    assert_eq!((sym_field(&w, row, "tx1"), sym_field(&w, bx, "tx1")), ("L01.VE21.SM02".into(), "L01.VE21.SM02".into()));
    // aus der E/A-Belegung: schreibt in die Kanalzeile, die Box zieht mit; Rückgängig nimmt beides zurück
    let ch = plc::overview(&w).stations[0].slots.iter().find(|s| s.slot == 11).unwrap().module.as_ref().unwrap().channels.iter().find(|c| !c.uses.is_empty()).unwrap().name.clone();
    let r = exec_arg(&mut w, "plc.assign", Some(&format!("aktion=aendern;station=1;steckplatz=11;kanal={ch};feld=text;wert=Störung ausgelöst")));
    assert!(r.ok, "{}", r.message);
    assert_eq!((field_text(&w, cp, row, "sTx3"), field_text(&w, bp, bx, "sTx3")), ("Störung ausgelöst".into(), "Störung ausgelöst".into()));
    assert!(w.undo());
    assert_eq!((field_text(&w, cp, row, "sTx3"), field_text(&w, bp, bx, "sTx3")), ("Störung".into(), "Störung".into()));
    // Gerät gibt es an der Kanalzeile nicht
    assert!(!exec_arg(&mut w, "plc.assign", Some(&format!("aktion=aendern;station=1;steckplatz=11;kanal={ch};feld=geraet;wert=-F1"))).ok);
}

/// Wie im echten Schema: der `Sym`-Satz (von Kanalzeile und Box geteilt) ist neu, ein Blatt zeigt noch den alten Text.
/// Gemeldet je Seite, „Nachführen“ schreibt den `Sym`-Text aufs Blatt.
#[test]
fn native_stale_page_texts_are_reported_and_refresh_shows_the_sym_text() {
    let (mut w, _) = open_copy("native-refresh");
    let (row, bx, cp, bp) = native_fixture(&mut w);
    let set_page = |w: &mut Workspace, pg: i64, sym: kxmodel::PlacementId, kind: &str, t: &str| {
        let doc = w.session.as_mut().unwrap().doc_mut(pg).unwrap();
        let enc = doc.enc;
        doc.objects.iter_mut().find(|o| o.raw_kind() == kind && o.raw_int("sym").map(msformat::devices::placement_id) == Some(sym)).unwrap().set_text(t, enc);
    };
    // Box zeigt eine alte Adresse, das Kartenblatt einen alten Datenpunkt (am Mechanismus vorbei gesetzt)
    set_page(&mut w, bp, bx, "sBez", "AS2.Slot08.DI00");
    set_page(&mut w, cp, row, "sTx1", "A01.TF01.MW01");
    let f = plc::overview(&w).findings;
    let msgs: Vec<&str> = f.iter().filter(|f| f.code == "PLC030").map(|f| f.message.as_str()).collect();
    assert_eq!(msgs.len(), 2, "{msgs:?}");
    assert!(msgs.iter().any(|m| m.starts_with("Box") && m.contains("Adresse")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.starts_with("Kanalzeile") && m.contains("Datenpunkt")), "{msgs:?}");
    // die Daten kommen aus dem Sym-Satz, nicht vom alten Blatt
    let st = &plc::overview(&w).stations[0];
    let e0 = st.slots.iter().find(|s| s.slot == 11).unwrap().module.as_ref().unwrap().channels.iter().find(|c| !c.uses.is_empty()).unwrap();
    assert_eq!(e0.uses[0].dp, "L01.VE21.SM01");
    let r = exec(&mut w, "plc.refresh");
    assert!(r.ok, "{}", r.message);
    assert_eq!(field_text(&w, bp, bx, "sBez"), "AS1.Slot11.DI00");
    assert_eq!(field_text(&w, cp, row, "sTx1"), "L01.VE21.SM01");
    assert!(!plc::overview(&w).findings.iter().any(|f| f.code == "PLC030"));
}

#[test]
fn native_row_shows_where_the_box_moved() {
    let (mut w, _) = open_copy("native-xref");
    let (row, bx, cp, bp) = native_fixture(&mut w);
    w.follow_after();
    let before = sym_field(&w, bx, "lage");
    let (_, objs) = w.session.as_mut().unwrap().locate(bx).unwrap();
    w.checkpoint();
    w.session.as_mut().unwrap().move_objects(bp, &objs, 480.0, 0.0);
    w.touch(bp);
    w.follow_after();
    let after = sym_field(&w, bx, "lage");
    assert_ne!(before, after, "Box in einer anderen Spalte");
    assert_eq!(field_text(&w, cp, row, "sLge"), format!("/{after}"), "die Kanalzeile zeigt die neue Lage der Box");
}

/// Etappe 4: Karte setzen zeichnet das Kartenblatt (Körper + Kanalzeilen mit Adresse und Klemmen), eine Box aus der
/// Bibliothek wird mit einer Kanalzeile verknüpft (Form passt sich an), Rückgängig und Lösen nehmen beides zurück.
#[test]
fn native_card_sheet_and_box_link() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("native-draw");
    let firm = firm_dir("native-draw");
    std::fs::create_dir_all(&firm).unwrap();
    let form = firm.join("form.ewd");
    w.save_template(12, &form).expect("Formular aus Blatt 12");
    let r = exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;station=1;steckplatz=0;blatt=990;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("8 Kanalzeilen"), "{}", r.message);
    // jetzt ein Schema mit Kartenblättern: „stecken“ zeichnet das nächste Kartenblatt in den nächsten Steckplatz
    let r = exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=1;typ=PCD2.W380;blatt=991;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    let nat = w.session.as_ref().unwrap().native_plc();
    assert_eq!(nat.cards.len(), 2);
    let e110 = nat.cards.iter().find(|c| c.typ == "PCD2.E110").unwrap();
    assert_eq!(e110.channels.len(), 8);
    assert_eq!(e110.channels[0].address, "AS1.Slot00.DI00");
    assert_eq!(e110.channels[7].address, "AS1.Slot00.DI07");
    assert!(e110.tag.len() > 1, "Karte mit Kennzeichen: {}", e110.tag);
    let w380 = nat.cards.iter().find(|c| c.typ == "PCD2.W380").unwrap();
    assert_eq!(w380.channels[1].address, "AS1.Slot01.AI01");
    assert_eq!(w380.channels[0].terminals.len(), 2, "W380: Signal und GND je Zeile: {:?}", w.session.as_ref().unwrap().project().unwrap().sym(w380.channels[0].row.as_i64()));
    let row = w380.channels[0].row;
    // Kanalzeile zeigt Adresse und Klemmen auf dem Blatt
    assert_eq!(field_text(&w, 991, row, "sBez"), "AS1.Slot01.AI00");
    // Daten folgen der Zeichnung
    let o = plc::overview(&w);
    assert!(o.native);
    let st = &o.stations[0];
    assert_eq!(st.slots.iter().filter(|s| s.module.is_some()).count(), 2);
    // Box (1 Klemme) setzen und mit dem ersten W380-Kanal verknüpfen: sie wird zur Box mit 2 Klemmen
    let bx = put_lib(&mut w, msproject::plcsymbols::BOX_DOWN, 400.0, 300.0);
    let sel = |w: &mut Workspace, sym: kxmodel::PlacementId| {
        let d = w.session.as_ref().unwrap().doc(12).unwrap();
        let i = d.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(sym)).unwrap();
        let (a, b) = d.group_of(i).unwrap();
        w.sel_page = 12;
        w.set_sel((a..=b).collect::<Vec<usize>>());
    };
    sel(&mut w, bx);
    let s = plc::overview(&w).selected.expect("Box gewählt");
    assert_eq!(s.role, "kanal");
    let ch = s.choices.iter().find(|c| c.slot == 1).expect("Kanäle der W380").channel.clone();
    assert_eq!(s.choices.len(), 16);
    let r = exec_arg(&mut w, "plc.link", Some(&format!("station=1;steckplatz=1;kanal={ch}")));
    assert!(r.ok, "{}", r.message);
    let nb = w
        .session
        .as_ref()
        .unwrap()
        .project()
        .unwrap()
        .symbols()
        .filter(|r| r.get_str("kind").is_some_and(|k| k.trim().starts_with("LAbb_")))
        .map(msformat::project::rec_index)
        .max()
        .map(msformat::devices::placement_id)
        .unwrap();
    assert_eq!(sym_field(&w, nb, "sign"), msproject::plcsymbols::BOX_DOWN_TWO, "getauscht auf 2 Klemmen");
    assert_eq!(sym_field(&w, nb, "sym"), row.to_string());
    assert_eq!(sym_field(&w, row, "sym"), nb.to_string());
    assert_eq!(sym_field(&w, nb, "txt"), "AS1.Slot01.AI00");
    assert_eq!(sym_field(&w, nb, "ken"), sym_field(&w, row, "ken"), "Kennzeichen der Karte");
    assert_eq!(field_text(&w, 12, nb, "sBez"), "AS1.Slot01.AI00");
    assert_eq!(field_text(&w, 12, nb, "sLge"), format!("/{}", sym_field(&w, row, "lage")));
    assert_eq!(field_text(&w, 991, row, "sLge"), format!("/{}", sym_field(&w, nb, "lage")));
    let o = plc::overview(&w);
    let m = o.stations[0].slots.iter().find(|s| s.slot == 1).unwrap().module.as_ref().unwrap();
    assert_eq!(m.channels.iter().find(|c| c.name == ch).unwrap().drawn, sym_field(&w, nb, "lage"));
    // ein Rückgängig-Schritt nimmt Tausch und Verknüpfung zurück
    assert!(w.undo());
    assert_eq!(sym_field(&w, row, "sym"), "");
    // nochmals verknüpfen, dann lösen
    sel(&mut w, bx);
    assert!(exec_arg(&mut w, "plc.link", Some(&format!("station=1;steckplatz=1;kanal={ch}"))).ok);
    let nb = w
        .session
        .as_ref()
        .unwrap()
        .project()
        .unwrap()
        .symbols()
        .filter(|r| r.get_str("kind").is_some_and(|k| k.trim().starts_with("LAbb_")))
        .map(msformat::project::rec_index)
        .max()
        .map(msformat::devices::placement_id)
        .unwrap();
    sel(&mut w, nb);
    let r = exec(&mut w, "plc.unlink");
    assert!(r.ok, "{}", r.message);
    assert_eq!((sym_field(&w, row, "sym"), sym_field(&w, nb, "sym"), sym_field(&w, nb, "txt")), (String::new(), String::new(), String::new()));
    assert_eq!(field_text(&w, 991, row, "sLge"), "");
}

/// Etappe 4: eine CPU in der neuen Darstellung, aus der Bibliothek gesetzt, macht die Station mit ihren Steckplätzen.
#[test]
fn native_cpu_from_the_library_heads_the_station() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("native-cpu");
    let firm = firm_dir("native-cpu");
    std::fs::create_dir_all(&firm).unwrap();
    let form = firm.join("form.ewd");
    w.save_template(12, &form).expect("Formular aus Blatt 12");
    assert!(exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;steckplatz=2;blatt=990;formular={}", form.display()))).ok);
    let r = exec_arg(&mut w, "plc.card", Some("typ=PCD2.M4560"));
    assert!(r.ok, "{}", r.message);
    for k in ["move", "down", "up"] {
        w.input(mscore::InputEv { kind: k.into(), page: 12, x: 300.0, y: 400.0, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
    w.input(mscore::InputEv { kind: "cancel".into(), page: 12, x: 300.0, y: 400.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    let o = plc::overview(&w);
    assert_eq!(o.stations[0].head.typ, "PCD2.M4560");
    assert!(o.stations[0].slots.len() >= 4, "Steckplätze der CPU");
    assert!(o.stations[0].slots.iter().find(|s| s.slot == 2).and_then(|s| s.module.as_ref()).is_some());
}

/// Etappe 5: die SPS-Befehle arbeiten auf dem Abbild der Zeichnung und schreiben in sie zurück: zuweisen, lösen,
/// umstecken (Adressen folgen, auch an der Box), entfernen (Box gelöst, Kartenblatt leer). Brücken gibt es dort nicht.
#[test]
fn native_commands_write_into_the_drawing() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("native-data");
    let firm = firm_dir("native-data");
    std::fs::create_dir_all(&firm).unwrap();
    let form = firm.join("form.ewd");
    w.save_template(12, &form).expect("Formular aus Blatt 12");
    assert!(exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;steckplatz=0;blatt=990;formular={}", form.display()))).ok);
    assert!(exec_arg(&mut w, "plc.card", Some("typ=PCD2.M4560")).ok);
    for k in ["move", "down", "up"] {
        w.input(mscore::InputEv { kind: k.into(), page: 12, x: 300.0, y: 500.0, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
    w.input(mscore::InputEv { kind: "cancel".into(), page: 12, x: 300.0, y: 500.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    let e0 = w.session.as_ref().unwrap().native_plc().cards[0].channels[0].row;
    // zuweisen: Datenpunkt und Text in der Kanalzeile
    let r = exec_arg(&mut w, "plc.assign", Some("station=1;steckplatz=0;kanal=E0;dp=L01.VE21.SM01;text=Störung;klasse=DI"));
    assert!(r.ok, "{}", r.message);
    assert_eq!((sym_field(&w, e0, "tx1"), sym_field(&w, e0, "tx3")), ("L01.VE21.SM01".into(), "Störung".into()));
    assert_eq!(field_text(&w, 990, e0, "sTx1"), "L01.VE21.SM01");
    // Box verknüpfen, dann umstecken: Adresse an Zeile und Box
    let bx = put_lib(&mut w, msproject::plcsymbols::BOX_DOWN, 400.0, 300.0);
    let d = w.session.as_ref().unwrap().doc(12).unwrap();
    let i = d.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(bx)).unwrap();
    let (a, b) = d.group_of(i).unwrap();
    w.sel_page = 12;
    w.set_sel((a..=b).collect::<Vec<usize>>());
    assert!(exec_arg(&mut w, "plc.link", Some("station=1;steckplatz=0;kanal=E0")).ok);
    assert_eq!(field_text(&w, 12, bx, "sTx1"), "L01.VE21.SM01");
    let r = exec_arg(&mut w, "plc.module", Some("aktion=umstecken;station=1;steckplatz=0;nach=3"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(sym_field(&w, e0, "txt"), "AS1.Slot03.DI00");
    assert_eq!(field_text(&w, 12, bx, "sBez"), "AS1.Slot03.DI00");
    let o = plc::overview(&w);
    assert!(o.stations[0].slots.iter().any(|s| s.slot == 3 && s.module.is_some()));
    // lösen: Texte leer, an der Box auch
    let r = exec_arg(&mut w, "plc.assign", Some("aktion=loesen;station=1;steckplatz=3;kanal=E0"));
    assert!(r.ok, "{}", r.message);
    assert_eq!((sym_field(&w, e0, "tx1"), field_text(&w, 12, bx, "sTx1")), (String::new(), String::new()));
    // Brücken stehen nicht im Schema
    assert!(!exec_arg(&mut w, "plc.config", Some("station=1;steckplatz=3;kanal=E0;stellung=x")).ok);
    // entfernen: Box gelöst, Karte weg; Rückgängig bringt sie zurück
    let r = exec_arg(&mut w, "plc.module", Some("aktion=entfernen;station=1;steckplatz=3"));
    assert!(r.ok, "{}", r.message);
    assert!(w.session.as_ref().unwrap().native_plc().cards.is_empty());
    assert_eq!(sym_field(&w, bx, "sym"), "");
    assert!(w.undo());
    assert_eq!(w.session.as_ref().unwrap().native_plc().cards.len(), 1);
}

/// Etappe 6: eine Box aus einer Vorlage trägt schon ihre Beschreibung („Betrieb“). Verknüpft mit einem freien Kanal
/// übernimmt die Kanalzeile sie, auch wenn die Box dabei auf die andere Klemmenzahl getauscht wird.
#[test]
fn native_box_text_fills_an_empty_channel() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("native-boxtext");
    let firm = firm_dir("native-boxtext");
    std::fs::create_dir_all(&firm).unwrap();
    let form = firm.join("form.ewd");
    w.save_template(12, &form).expect("Formular aus Blatt 12");
    assert!(exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;steckplatz=0;blatt=990;formular={}", form.display()))).ok);
    let row = w.session.as_ref().unwrap().native_plc().cards[0].channels[0].row;
    let bx = put_lib(&mut w, msproject::plcsymbols::BOX_UP_TWO, 400.0, 500.0);
    let i = w
        .session
        .as_ref()
        .unwrap()
        .doc(12)
        .unwrap()
        .objects
        .iter()
        .position(|o| o.raw_kind() == "sTx3" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(bx))
        .expect("Feld Beschreibung");
    w.session.as_mut().unwrap().set_object_text_slots(12, i, "Betrieb");
    let d = w.session.as_ref().unwrap().doc(12).unwrap();
    let k = d.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(bx)).unwrap();
    let (a, b) = d.group_of(k).unwrap();
    w.sel_page = 12;
    w.set_sel((a..=b).collect::<Vec<usize>>());
    let r = exec_arg(&mut w, "plc.link", Some("station=1;steckplatz=0;kanal=E0"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(sym_field(&w, row, "tx3"), "Betrieb");
    assert_eq!(field_text(&w, 990, row, "sTx3"), "Betrieb");
    let nb: kxmodel::PlacementId = sym_field(&w, row, "sym").parse().unwrap();
    assert_eq!(sym_field(&w, nb, "sign"), msproject::plcsymbols::BOX_UP, "auf 1 Klemme getauscht");
    assert_eq!(field_text(&w, 12, nb, "sTx3"), "Betrieb");
    assert_eq!(field_text(&w, 12, nb, "sBez"), "AS1.Slot00.DI00");
}

/// Etappe 6: eine CPU der neuen Bibliothek (z.B. aus der Vorlage „SPS-Station“) ist schon ohne Karte eine Station;
/// „Stecken“ zeichnet dann das Kartenblatt.
#[test]
fn native_cpu_alone_is_a_station() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("native-cpualone");
    let firm = firm_dir("native-cpualone");
    std::fs::create_dir_all(&firm).unwrap();
    let form = firm.join("form.ewd");
    w.save_template(12, &form).expect("Formular aus Blatt 12");
    mscore::plc::ensure_symbols_now(&mut w);
    let id = msproject::plcsymbols::native_id(&mscore::projdata::company_dir(), "PCD2.M4560").unwrap();
    put_lib(&mut w, &id, 300.0, 600.0);
    let o = plc::overview(&w);
    assert!(o.native);
    assert_eq!(o.stations.len(), 1);
    assert_eq!(o.stations[0].head.typ, "PCD2.M4560");
    let r = exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=2;typ=PCD2.E110;blatt=990;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    let nat = w.session.as_ref().unwrap().native_plc();
    assert_eq!(nat.cards[0].channels[0].address, "AS1.Slot02.DI00");
}

fn sym_pt(w: &Workspace, pg: i64, sym: kxmodel::PlacementId) -> [f64; 2] {
    let d = w.session.as_ref().unwrap().doc(pg).unwrap();
    let v = d.objects.iter().find(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(sym)).and_then(|o| o.raw_nums("pt")).unwrap();
    [v[0], v[1]]
}

fn slot_refs(w: &Workspace) -> Vec<(kxmodel::PlacementId, String)> {
    let p = w.session.as_ref().unwrap().project().unwrap();
    p.symbols()
        .filter(|r| r.get_str("sign").is_some_and(|g| g.trim() == msproject::plcsymbols::SLOT_REF))
        .map(|r| (msformat::devices::placement_id(msformat::project::rec_index(r)), r.get_str("sym").unwrap_or_default().trim().to_string()))
        .collect()
}

/// Offene Punkte aus Etappe 4: Kartenverweis im Steckplatz der CPU (folgt beim Umstecken, fällt beim Entfernen weg),
/// Speiseschienen L+ / M auf dem Kartenblatt, Kanalzeilen wandern mit dem Kartenkörper.
#[test]
fn native_slot_refs_supply_and_rows_move_with_the_card() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("native-refs");
    let firm = firm_dir("native-refs");
    std::fs::create_dir_all(&firm).unwrap();
    let form = firm.join("form.ewd");
    w.save_template(12, &form).expect("Formular aus Blatt 12");
    mscore::plc::ensure_symbols_now(&mut w);
    let id = msproject::plcsymbols::native_id(&mscore::projdata::company_dir(), "PCD2.M4560").unwrap();
    let cpu = put_lib(&mut w, &id, 300.0, 700.0);
    let at = sym_pt(&w, 12, cpu);
    let r = exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;steckplatz=1;blatt=990;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    let card = w.session.as_ref().unwrap().native_plc().cards[0].sym;
    let m = mscore::plc::module_detail("PCD2.M4560").unwrap();
    // Kartenverweis im Feld von Steckplatz 1, Teilsymbol der Karte
    let refs = slot_refs(&w);
    assert_eq!(refs.len(), 1, "{refs:?}");
    assert_eq!(refs[0].1, card.to_string());
    let rel = msproject::plcsymbols::station_slot_ref_at(&m, 1).unwrap();
    assert_eq!(sym_pt(&w, 12, refs[0].0), [at[0] + rel[0], at[1] + rel[1]]);
    assert!(field_text(&w, 12, refs[0].0, "sLge").starts_with("/990"), "{}", field_text(&w, 12, refs[0].0, "sLge"));
    assert_eq!(field_text(&w, 12, refs[0].0, "sTyp"), "PCD2.E110");
    // Speisung: Schienen L+ und M mit Unterbrechungsstellen, „−“ (Klemme 9) hinunter, „L“ (8) dazu
    let d = w.session.as_ref().unwrap().doc(990).unwrap();
    let names: Vec<String> = d.objects.iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.text()).map(|t| t.trim().to_string()).collect();
    assert_eq!(names.iter().filter(|n| *n == "L+").count(), 2, "{names:?}");
    assert_eq!(names.iter().filter(|n| *n == "M").count(), 2, "{names:?}");
    let pin9 = d
        .objects
        .iter()
        .find(|o| o.raw_kind() == "sAns" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(card) && o.text().is_some_and(|t| t.trim() == "9"))
        .and_then(|o| o.raw_nums("pt"))
        .unwrap();
    assert!(
        d.objects.iter().any(|o| o.raw_kind() == "Line" && o.raw_nums("line").is_some_and(|l| (l[0] - pin9[0]).abs() < 0.01 && (l[1] - pin9[1]).abs() < 0.01 && (l[2] - pin9[0]).abs() < 0.01)),
        "Leitung von Klemme 9 senkrecht hinunter"
    );
    // umstecken: der Verweis wandert in Steckplatz 3
    let r = exec_arg(&mut w, "plc.module", Some("aktion=umstecken;station=1;steckplatz=1;nach=3"));
    assert!(r.ok, "{}", r.message);
    let refs = slot_refs(&w);
    assert_eq!(refs.len(), 1, "{refs:?}");
    let rel = msproject::plcsymbols::station_slot_ref_at(&m, 3).unwrap();
    assert_eq!(sym_pt(&w, 12, refs[0].0), [at[0] + rel[0], at[1] + rel[1]]);
    // Klick auf den Kartenkörper wählt die Zeilen mit; Verschieben nimmt sie mit
    let row = w.session.as_ref().unwrap().native_plc().cards[0].channels[0].row;
    let (cp, rp) = (sym_pt(&w, 990, card), sym_pt(&w, 990, row));
    for k in ["down", "up"] {
        w.input(mscore::InputEv { kind: k.into(), page: 990, x: cp[0], y: cp[1] - 30.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    }
    let d = w.session.as_ref().unwrap().doc(990).unwrap();
    let row_i = d.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(row)).unwrap();
    assert!(
        w.sel().contains(&row_i),
        "Zeile in der Auswahl: {:?} {:?}",
        w.sel_page,
        w.sel().iter().map(|i| (d.objects[*i].raw_kind(), d.objects[*i].raw_get("kind"), d.objects[*i].raw_int("sym"))).collect::<Vec<_>>()
    );
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=2;dy=0")).ok);
    let (cp2, rp2) = (sym_pt(&w, 990, card), sym_pt(&w, 990, row));
    assert!(cp2[0] > cp[0]);
    assert_eq!(rp2[0] - rp[0], cp2[0] - cp[0]);
    // entfernen: der Verweis fällt weg
    let r = exec_arg(&mut w, "plc.module", Some("aktion=entfernen;station=1;steckplatz=3"));
    assert!(r.ok, "{}", r.message);
    let refs = slot_refs(&w);
    assert!(
        refs.is_empty(),
        "{} {refs:?} Karte noch da: {:?} Verweis auf Blatt: {:?}",
        r.message,
        w.session.as_ref().unwrap().project().unwrap().sym(card.as_i64()).is_some(),
        w.session.as_ref().unwrap().doc(12).unwrap().objects.iter().filter(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(refs[0].0)).count()
    );
}

/// Kartenverweis auch im Modulträger: Steckplatz 4 ist der erste des Trägers nach der CPU mit 4 Plätzen.
#[test]
fn native_slot_ref_in_the_holder() {
    let _firm = FIRM.lock().unwrap_or_else(|e| e.into_inner());
    let (mut w, _) = open_copy("native-holder");
    let firm = firm_dir("native-holder");
    std::fs::create_dir_all(&firm).unwrap();
    let form = firm.join("form.ewd");
    w.save_template(12, &form).expect("Formular aus Blatt 12");
    mscore::plc::ensure_symbols_now(&mut w);
    let lib = mscore::projdata::company_dir();
    put_lib(&mut w, &msproject::plcsymbols::native_id(&lib, "PCD2.M4560").unwrap(), 300.0, 700.0);
    let holder = put_lib(&mut w, &msproject::plcsymbols::native_id(&lib, "PCD2.C1000").unwrap(), 300.0, 400.0);
    let at = sym_pt(&w, 12, holder);
    let o = plc::overview(&w);
    assert_eq!(o.stations[0].holders, vec!["PCD2.C1000".to_string()]);
    let r = exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;steckplatz=4;blatt=990;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    let refs = slot_refs(&w);
    assert_eq!(refs.len(), 1, "{refs:?}");
    let m = mscore::plc::module_detail("PCD2.C1000").unwrap();
    let rel = msproject::plcsymbols::station_slot_ref_at(&m, 0).unwrap();
    assert_eq!(sym_pt(&w, 12, refs[0].0), [at[0] + rel[0], at[1] + rel[1]]);
}
