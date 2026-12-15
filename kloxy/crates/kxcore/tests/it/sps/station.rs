//! PLC in the core: the PLC is its drawing (CPU, card pages, channel rows, boxes); jumpers, settings and signals stay
//! beside it in the project file, bound to the symbols.

use crate::zeichnen::hilfe::enlarge_sheets;
use kxcore::{exec, exec_arg, plc, Workspace};
use kxewf::session::plcnative::NativePlc;
use kxmodel::edit::{Edit, Turn};
use kxmodel::{Field, PlacementId};
use kxplant::plc::native::read_model;

/// Working copy of the sample project opened as its twin, with a big first sheet and a form from it. Returns the sheet and
/// the form.
pub(super) fn open_sample(tag: &str) -> (Workspace, kxtest::Projekt, kxcore::projdata::CompanyDirHere, i64, String) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("plc-{tag}"));
    // the cases also draw far beside the form: the sheet is the page (rule `OffSheet`), so the test sheet gets a page that
    // holds form and test area
    let page = kxewf::session::Session::open(p.path()).expect("the sample project").page_nums()[0];
    enlarge_sheets(p.path(), &[page]);
    // the form file the commands take is an EWF sheet file, made from the project before the twin is
    let form = p.dir().join("form.ewd");
    let mut original = kxewf::session::Session::open(p.path()).expect("the sample project");
    original.ensure_loaded(page).unwrap();
    original.save_page_as_template(page, &form).expect("form from the first sheet");
    drop(original);
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let firm = shared_firm();
    kxcore::plc::ensure_symbols_now(&mut w);
    (w, p, firm, page, form.display().to_string())
}

/// Working copy of Schema_A3 opened as its twin, with a big sheet 12 and a form from it: a schematic without a station.
/// Hold the copy as `_p`.
pub(super) fn open_a3(tag: &str) -> (Workspace, kxtest::Projekt, kxcore::projdata::CompanyDirHere, i64, String) {
    let p = kxtest::Projekt::schema_a3(&format!("plc-{tag}"));
    let page = 12;
    enlarge_sheets(p.path(), &[page]);
    let form = p.dir().join("form.ewd");
    let mut original = kxewf::session::Session::open(p.path()).expect("Schema_A3");
    original.ensure_loaded(page).unwrap();
    original.save_page_as_template(page, &form).expect("form from sheet 12");
    drop(original);
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let firm = shared_firm();
    kxcore::plc::ensure_symbols_now(&mut w);
    (w, p, firm, page, form.display().to_string())
}

/// The cards, channel rows and boxes the drawing shows.
pub(super) fn native(w: &Workspace) -> NativePlc {
    read_model(&w.doc.devices())
}

/// The text of `field` of the symbol `p` on sheet `page`, trimmed; empty when it has none.
pub(super) fn field(w: &Workspace, page: i64, p: PlacementId, field: Field) -> String {
    let m = w.doc.model(page).expect("the sheet");
    m.devices.iter().chain(&m.locked_devices).find(|d| d.placement == Some(p)).and_then(|d| d.text(&field)).map(|t| t.text.trim().to_string()).unwrap_or_default()
}

/// The element of the symbol `p` on sheet `page`.
pub(super) fn element_of(w: &Workspace, page: i64, p: PlacementId) -> kxmodel::ElementId {
    let m = w.doc.model(page).expect("the sheet");
    m.devices.iter().chain(&m.locked_devices).find(|d| d.placement == Some(p)).map(|d| d.symbol).expect("the symbol on the sheet")
}

/// Where the symbol `p` stands on sheet `page`.
fn at_of(w: &Workspace, page: i64, p: PlacementId) -> [f64; 2] {
    let m = w.doc.model(page).expect("the sheet");
    m.devices.iter().chain(&m.locked_devices).find(|d| d.placement == Some(p)).map(|d| d.at).expect("the symbol on the sheet")
}

/// Selects the symbol `p` on sheet `page`.
pub(super) fn select_placement(w: &mut Workspace, page: i64, p: PlacementId) {
    let sym = element_of(w, page, p);
    w.select_ids(page, [sym]);
}

/// Edits a text field of the symbol `p` on sheet `page` as typing it would.
fn set_field(w: &mut Workspace, page: i64, p: PlacementId, field: Field, text: &str) {
    let view = element_of(w, page, p);
    let r = w.doc.edit(page, |s| kxsdk::ops::apply(s, page, |sheet| Edit::SetDeviceText { sheet, device: view, field, text: text.into() }).map(|_| ()));
    assert!(r.is_ok(), "{:?}", r.err());
}

/// The mouse as a click: the symbol or tool in hand lands at the point.
fn click(w: &mut Workspace, page: i64, x: f64, y: f64) {
    for k in ["move", "down", "up"] {
        w.input(kxcore::InputEv { kind: k.into(), page, x, y, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
    w.input(kxcore::InputEv { kind: "cancel".into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false });
}

/// Places a library symbol on `page` like the symbol tool; returns its placement.
pub(super) fn put_on(w: &mut Workspace, page: i64, id: &str, x: f64, y: f64) -> PlacementId {
    let before: std::collections::HashSet<PlacementId> = w.doc.devices().placements().iter().map(|p| p.id).collect();
    assert!(exec_arg(w, "tool.place", Some(id)).ok, "{id}");
    click(w, page, x, y);
    let devs = w.doc.devices();
    devs.placements().iter().filter(|p| p.symbol.trim() == id && !before.contains(&p.id)).map(|p| p.id).max().unwrap_or_else(|| panic!("{id} was not placed"))
}

/// A CPU of the library at (300, 600): the station 1 of a sheet.
pub(super) fn put_cpu(w: &mut Workspace, page: i64) -> PlacementId {
    let id = kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
    put_on(w, page, &id, 300.0, 600.0)
}

/// A station is planned by drawing it: „new station“ puts the CPU on the pointer, the click makes the station.
#[test]
fn a_new_station_is_its_cpu_in_the_drawing() {
    let (mut w, _p, _firm, page, _) = open_sample("station-new");
    let before = plc::overview(&w).stations.len();
    let r = exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD2.M4560"));
    assert!(r.ok, "{}", r.message);
    click(&mut w, page, 300.0, 600.0);
    let o = plc::overview(&w);
    assert_eq!(o.stations.len(), before + 1);
    assert!(o.stations.iter().any(|s| s.head.typ == "PCD2.M4560"));
    assert!(!exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD2.E110")).ok, "a card is no CPU");
}

/// Jumpers and signals are not in the drawing: they stay in the project file, bound to the card symbol, survive undo
/// and reopening, and stay with the card when it moves to another slot.
#[test]
fn jumpers_and_signals_stay_beside_the_drawing() {
    let (mut w, p, _firm, page, form) = open_sample("extras");
    put_cpu(&mut w, page);
    let r = exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.W340;blatt=990;formular={form}")));
    assert!(r.ok, "{}", r.message);
    // Pt1000 on W340: the jumper is set by itself
    let r = exec_arg(&mut w, "plc.assign", Some("station=1;steckplatz=0;kanal=E3;dp=L01.TF21.X01;klasse=AI;signal=Pt1000"));
    assert!(r.ok, "{}", r.message);
    assert!(exec_arg(&mut w, "plc.config", Some("station=1;steckplatz=0;kanal=E0;stellung=C")).ok);
    let e = |w: &Workspace, slot: u16, c: &str| {
        let o = plc::overview(w);
        let ch = o.stations[0].slots.iter().find(|s| s.slot == slot).and_then(|s| s.module.as_ref()).expect("card").channels.iter().find(|x| x.name == c).cloned().unwrap();
        (ch.setting, ch.uses.first().and_then(|u| u.signal.clone()).unwrap_or_default())
    };
    assert_eq!(e(&w, 0, "E3"), (Some("T".into()), "Pt1000".into()));
    assert_eq!(e(&w, 0, "E0").0.as_deref(), Some("C"));
    // undo takes the jumper back, redo brings it
    assert!(exec(&mut w, "edit.undo").ok);
    assert_ne!(e(&w, 0, "E0").0.as_deref(), Some("C"));
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(e(&w, 0, "E0").0.as_deref(), Some("C"));
    // moving the card: the extras move along
    let r = exec_arg(&mut w, "plc.module", Some("aktion=umstecken;station=1;steckplatz=0;nach=3"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(e(&w, 3, "E3"), (Some("T".into()), "Pt1000".into()));
    // reopened: the drawing and the project file give the same PLC
    assert!(exec(&mut w, "file.save").ok);
    let w2 = Workspace::open(p.path());
    assert!(w2.doc.twin.is_some(), "{:?}", w2.doc.error);
    assert_eq!(e(&w2, 3, "E3"), (Some("T".into()), "Pt1000".into()));
    assert_eq!(e(&w2, 3, "E0").0.as_deref(), Some("C"));
}

/// I/O table: every field on its own; a field on a free channel makes the row, an empty data point frees the
/// channel, a data point typed on another channel moves there with device and text.
#[test]
fn assignment_table_edits_single_fields() {
    let (mut w, _p, _firm, page, form) = open_sample("table");
    put_cpu(&mut w, page);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let ch = |w: &Workspace, c: &str| {
        plc::overview(w).stations[0].slots[0].module.as_ref().unwrap().channels.iter().find(|x| x.name == c).unwrap().uses.first().map(|u| (u.dp.clone(), u.text.clone(), u.device.clone()))
    };
    let set = |w: &mut Workspace, c: &str, f: &str, v: &str| {
        let r = exec_arg(w, "plc.assign", Some(&format!("aktion=aendern;station=1;steckplatz=0;kanal={c};feld={f};wert={v}")));
        assert!(r.ok, "{c} {f}={v}: {}", r.message);
    };
    set(&mut w, "E2", "text", "Störung Pumpe");
    assert_eq!(ch(&w, "E2").map(|c| c.1), Some("Störung Pumpe".into()));
    set(&mut w, "E2", "dp", "L01.PU01.S01");
    set(&mut w, "E2", "geraet", "-F12");
    assert_eq!(ch(&w, "E2"), Some(("L01.PU01.S01".into(), "Störung Pumpe".into(), "-F12".into())));
    set(&mut w, "E5", "dp", "L01.PU01.S01");
    assert_eq!(ch(&w, "E2"), None);
    assert_eq!(ch(&w, "E5"), Some(("L01.PU01.S01".into(), "Störung Pumpe".into(), "-F12".into())), "device and text move along");
    set(&mut w, "E5", "dp", "");
    assert_eq!(ch(&w, "E5"), None);
}

/// A box of an earlier library with the terminals at the top becomes the I/O box on opening: mirrored, so it hangs on
/// the same side, the terminal where it was, the wire and the link to its channel row kept.
#[test]
fn old_up_boxes_become_the_mirrored_io_box() {
    let (mut w, _p, _firm, page, form) = open_sample("oldbox");
    put_cpu(&mut w, page);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let row = native(&w).cards[0].channels[0].row;
    let old = kxewf::library::SymbolFile::parse(&kxewf::symwrite::symbol_bytes(&kxsdk::library::plc::native_box("SPB003", "SPS oben", 1))).unwrap();
    let placed = w.doc.edit(page, |s| kxsdk::ops::place(s, page, &old, [800.0, 500.0], None)).expect("the old box is placed").value;
    let bx = w.doc.model(page).unwrap().placement_of(placed.iter().copied()).expect("the old box is a placement");
    // the old box had its outline below the terminal
    let sym = element_of(&w, page, bx);
    w.doc.edit(page, |s| kxsdk::ops::apply(s, page, |sheet| Edit::Turn { sheet, ids: vec![sym], turn: Turn::MirrorY }).map(|_| ())).expect("mirrored");
    assert_eq!(kxplant::plc::ewf::box_side(&w.doc.model(page).unwrap(), bx), Some(-1.0));
    w.doc.edit(page, |s| Ok(kxsdk::ops::add_wires(s, page, &[([800.0, 500.0], [800.0, 400.0])], None, false))).expect("a wire at the terminal");
    let r = w.doc.edit(page, |s| kxsdk::ops::apply(s, page, |sheet| Edit::LinkChannel { sheet, view: sym, row: Some(row) }).map(|_| ()));
    assert!(r.is_ok(), "{:?}", r.err());
    let wires = |w: &Workspace| w.doc.model(page).unwrap().wires.len();
    let before = wires(&w);
    kxcore::plc::on_open(&mut w);
    let devs = w.doc.devices();
    let nb = devs.placements().iter().find(|p| p.master == Some(row)).expect("the box still shows the channel");
    assert_eq!(nb.symbol.trim(), kxsdk::library::plc::BOX_ONE);
    let m = w.doc.model(page).unwrap();
    assert_eq!(kxplant::plc::ewf::box_side(&m, nb.id), Some(-1.0), "mirrored");
    let pin = m.devices.iter().find(|d| d.placement == Some(nb.id)).unwrap().pins[0].at;
    assert_eq!(pin, [800.0, 500.0], "the terminal stays where the wire ends");
    assert_eq!(wires(&w), before);
}

/// A card is a device whose connections are its channels: selecting the card or a box shows every channel with its
/// terminals, channel row and boxes; a free channel is placed as a box from there and then shows it.
#[test]
fn the_card_lists_its_channels_as_connections() {
    let (mut w, _p, _firm, page, form) = open_sample("card-device");
    put_cpu(&mut w, page);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let card = native(&w).cards[0].sym;
    let views = |w: &mut Workspace, pg: i64, sym: PlacementId| {
        select_placement(w, pg, sym);
        kxcore::inspector::inspect_full(w).detail.and_then(|d| d.device).and_then(|d| d.views).expect("views")
    };
    let v = views(&mut w, 990, card);
    let names: Vec<&str> = v.channels.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names.len(), 8, "{names:?}");
    let e0 = &v.channels[0];
    assert_eq!((e0.name.as_str(), e0.kind.as_str()), ("E0", "DI"));
    assert!(!e0.terminals.is_empty());
    assert_eq!(e0.at.len(), 1, "only the channel row: {:?}", e0.at);
    assert_eq!(e0.at[0].page, 990);
    // place the box from the channel: the click links it, the channel shows the box too
    assert!(exec_arg(&mut w, "plc.place", Some(&e0.place)).ok);
    click(&mut w, page, 800.0, 400.0);
    let row = native(&w).cards[0].channels[0].row;
    let devs = w.doc.devices();
    let bx = devs.placements().iter().find(|p| p.master == Some(row)).expect("the box is linked").id;
    assert_eq!(devs.device_of(bx).map(|d| d.id), devs.device_of(card).map(|d| d.id), "box and card are one device");
    let v = views(&mut w, page, bx);
    let e0 = v.channels.iter().find(|c| c.name == "E0").unwrap();
    assert_eq!(e0.at.len(), 2, "{:?}", e0.at);
    assert!(e0.at.iter().any(|a| a.here && a.page == page));
    assert_eq!(v.channels.len(), 8, "the box shows the whole card");
}

/// A plugged card gets a seat on its station's CPU, and the station reads the card from that seat.
#[test]
fn a_plugged_card_has_a_seat_and_the_station_reads_it() {
    let (mut w, _p, _firm, page, form) = open_sample("card-seat");
    put_cpu(&mut w, page);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=2;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let card = native(&w).cards[0].sym;
    let devs = w.doc.devices();
    let card_dev = devs.device_of(card).expect("the card is a device").id;
    let seats = w.doc.seats();
    let seat = seats.iter().find(|x| x.card == card_dev).expect("the card has a seat");
    assert_ne!(seat.carrier, card_dev);
    assert_eq!(seat.slot, "2", "the slot counts on the carrier: {seats:?}");
    // the station comes out the same when read from the seats alone
    let o = plc::overview(&w);
    assert!(o.stations[0].slots.iter().any(|s| s.slot == 2 && s.module.is_some()), "the card sits in slot 2");
}

/// The reader of the model sees the cards, channel rows, boxes and CPUs of the written EWF project as the EWF reader
/// does.
#[test]
fn the_reader_of_the_model_sees_what_the_ewf_reader_sees_after_the_write_back() {
    let (mut w, p, _firm, page, form) = open_sample("reader");
    put_cpu(&mut w, page);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    put_on(&mut w, page, kxsdk::library::plc::BOX_ONE, 800.0, 400.0);
    w.save().expect("saved");
    let model = native(&w);
    let mut s = kxewf::session::Session::open(p.path()).expect("the written project");
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    let ewf = s.native_plc();
    assert_eq!(ewf.cards.len(), 1);
    assert_eq!(model.cards.len(), 1);
    let (a, b) = (&ewf.cards[0], &model.cards[0]);
    assert_eq!((&a.tag, &a.typ, a.page, &a.lage), (&b.tag, &b.typ, b.page, &b.lage));
    assert_eq!(a.channels.len(), b.channels.len());
    for (x, y) in a.channels.iter().zip(&b.channels) {
        assert_eq!((x.index, &x.address, &x.dp, &x.plant, &x.text, &x.terminals, &x.lage), (y.index, &y.address, &y.dp, &y.plant, &y.text, &y.terminals, &y.lage));
    }
    let devices = |n: &NativePlc| n.devices.iter().map(|d| (d.tag.clone(), d.typ.clone(), d.page, d.lage.clone())).collect::<Vec<_>>();
    assert_eq!(devices(&ewf), devices(&model));
    assert_eq!(ewf.loose.len(), 1);
    assert_eq!(model.loose.len(), 1);
}

/// The catalog search and the module detail work without a drawing.
#[test]
fn catalog_search_and_module_detail() {
    let hits = plc::catalog_search("8 ai pt1000", Some("saia.pcd3"), Some("ea"), None, None, false);
    assert!(hits.iter().any(|h| h.typ == "PCD3.W340"));
    assert_eq!(plc::module_detail("PCD3.A251").unwrap().terminals.len(), 24);
}

/// Company folder with the PLC library, written once per test binary and only read by the tests (writing it per test
/// cost 2–15 s). Holds for the test's thread while the guard lives; a test's own files go next to its project copy.
pub(super) fn shared_firm() -> kxcore::projdata::CompanyDirHere {
    static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    let dir = DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join("kxtest").join(format!("plc-firma-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _here = kxcore::projdata::CompanyDirHere::enter(&dir);
        kxsdk::library::plc::ensure_library(&dir, &plc::plc_catalog()).expect("SPS-Bibliothek");
        dir
    });
    kxcore::projdata::CompanyDirHere::enter(dir)
}

/// Real schematic: what the PLC tab shows of it, and what following up would change. Not in the test data (third-party
/// company data), so the run is by hand.
/// `ECHT_SCHEMA=<copy>.ewf cargo test -p kxcore --test it native_real_schema -- --ignored --nocapture`
#[test]
#[ignore = "tool for humans: needs a copy of a real schematic in ECHT_SCHEMA"]
fn native_real_schema() {
    let path = std::env::var("ECHT_SCHEMA").expect("ECHT_SCHEMA names a copy of the schematic");
    let mut w = Workspace::open(std::path::Path::new(&path));
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let o = kxcore::plc::overview(&w);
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
    let r = exec(&mut w, "plc.refresh");
    println!("Nachführen: {}", r.message);
    assert!(!o.stations.is_empty());
}

// ------------------------------------------------------------------ the drawing and what follows it

/// Typing at the box and in the I/O table: box and channel row show the same, undo takes both back, and the field device
/// stays beside the drawing.
#[test]
fn texts_stay_equal_on_box_and_row() {
    let (mut w, _p, _firm, page, form) = open_sample("texts");
    put_cpu(&mut w, page);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let row = native(&w).cards[0].channels[0].row;
    let r = exec_arg(&mut w, "plc.assign", Some("aktion=zuweisen;station=1;steckplatz=0;kanal=E0;dp=L01.VE21.SM01;klasse=DI;text=Störung"));
    assert!(r.ok, "{}", r.message);
    let bx = put_on(&mut w, page, kxsdk::library::plc::BOX_ONE, 800.0, 400.0);
    select_placement(&mut w, page, bx);
    assert!(exec_arg(&mut w, "plc.link", Some("station=1;steckplatz=0;kanal=E0")).ok);
    // typed at the box: the channel row follows
    set_field(&mut w, page, bx, Field::Text(1), "L01.VE21.SM02");
    assert_eq!((field(&w, 990, row, Field::Text(1)), field(&w, page, bx, Field::Text(1))), ("L01.VE21.SM02".into(), "L01.VE21.SM02".into()));
    // from the I/O table: writes into the channel row, the box follows; undo takes both back
    let r = exec_arg(&mut w, "plc.assign", Some("aktion=aendern;station=1;steckplatz=0;kanal=E0;feld=text;wert=Störung ausgelöst"));
    assert!(r.ok, "{}", r.message);
    assert_eq!((field(&w, 990, row, Field::Text(3)), field(&w, page, bx, Field::Text(3))), ("Störung ausgelöst".into(), "Störung ausgelöst".into()));
    assert!(w.undo());
    assert_eq!((field(&w, 990, row, Field::Text(3)), field(&w, page, bx, Field::Text(3))), ("Störung".into(), "Störung".into()));
    // the field device has no place in the drawing: it stays beside it, the row keeps its texts
    let r = exec_arg(&mut w, "plc.assign", Some("aktion=aendern;station=1;steckplatz=0;kanal=E0;feld=geraet;wert=-F1"));
    assert!(r.ok, "{}", r.message);
    let o = plc::overview(&w);
    let u = o.stations[0].slots.iter().find(|s| s.slot == 0).unwrap().module.as_ref().unwrap().channels.iter().find(|c| c.name == "E0").unwrap().uses[0].clone();
    assert_eq!((u.device.as_str(), u.text.as_str()), ("-F1", "Störung"));
    assert_eq!(field(&w, 990, row, Field::Text(3)), "Störung");
}

/// The channel row shows where its box stands: moving the box into another column changes the reference.
#[test]
fn the_row_shows_where_the_box_moved() {
    let (mut w, _p, _firm, page, form) = open_sample("xref");
    put_cpu(&mut w, page);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let row = native(&w).cards[0].channels[0].row;
    let bx = put_on(&mut w, page, kxsdk::library::plc::BOX_ONE, 800.0, 400.0);
    select_placement(&mut w, page, bx);
    assert!(exec_arg(&mut w, "plc.link", Some("station=1;steckplatz=0;kanal=E0")).ok);
    let place_of = |w: &Workspace| w.doc.devices().placement(bx).map(|p| p.location.clone()).unwrap_or_default();
    // the follow-up takes the state as its base before the change
    w.follow_pending();
    let before = place_of(&w);
    assert_eq!(field(&w, 990, row, Field::Location), format!("/{before}"));
    let (sheet, sym) = (w.doc.sheet_id(page).unwrap(), element_of(&w, page, bx));
    w.doc.edit(page, |s| s.apply(&Edit::Move { sheet, ids: vec![sym], by: [480.0, 0.0], wires: kxmodel::edit::Wires::Stay }).map(|_| ())).expect("moved");
    w.follow_pending();
    let after = place_of(&w);
    assert_ne!(before, after, "the box stands in another column");
    assert_eq!(field(&w, 990, row, Field::Location), format!("/{after}"), "the row shows the new place of the box");
}

/// Placing a card draws the card page (body and channel rows with address and terminals); a box from the library is
/// linked with a channel row (its shape adapts); undo and unlink take both back.
#[test]
fn a_card_sheet_is_drawn_and_a_box_is_linked_to_its_row() {
    let (mut w, _p, _firm, page, form) = open_sample("draw");
    let r = exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;station=1;steckplatz=0;blatt=990;formular={form}")));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("8 Kanalzeilen"), "{}", r.message);
    // now a schematic with card pages: „stecken“ draws the next card page into the next slot
    let r = exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=1;typ=PCD2.W380;blatt=991;formular={form}")));
    assert!(r.ok, "{}", r.message);
    let nat = native(&w);
    assert_eq!(nat.cards.len(), 2);
    let e110 = nat.cards.iter().find(|c| c.typ == "PCD2.E110").unwrap();
    assert_eq!(e110.channels.len(), 8);
    assert_eq!(e110.channels[0].address, "AS1.Slot00.DI00");
    assert_eq!(e110.channels[7].address, "AS1.Slot00.DI07");
    assert!(e110.tag.len() > 1, "a card with a tag: {}", e110.tag);
    let w380 = nat.cards.iter().find(|c| c.typ == "PCD2.W380").unwrap();
    assert_eq!(w380.channels[1].address, "AS1.Slot01.AI01");
    assert_eq!(w380.channels[0].terminals.len(), 2, "W380: signal and GND per row: {:?}", w380.channels[0].terminals);
    let (card, row) = (w380.sym, w380.channels[0].row);
    // the channel row shows address and terminals on the sheet
    assert_eq!(field(&w, 991, row, Field::Desc), "AS1.Slot01.AI00");
    // the data follow the drawing
    let o = plc::overview(&w);
    let st = &o.stations[0];
    assert_eq!(st.slots.iter().filter(|s| s.module.is_some()).count(), 2);
    // place a box (1 terminal) and link it with the first W380 channel: it becomes the box with 2 terminals
    let bx = put_on(&mut w, page, kxsdk::library::plc::BOX_ONE, 400.0, 300.0);
    select_placement(&mut w, page, bx);
    let s = plc::overview(&w).selected.expect("a box is selected");
    assert_eq!(s.role, "kanal");
    let ch = s.choices.iter().find(|c| c.slot == 1).expect("the channels of the W380").channel.clone();
    assert_eq!(s.choices.len(), 16);
    let r = exec_arg(&mut w, "plc.link", Some(&format!("station=1;steckplatz=1;kanal={ch}")));
    assert!(r.ok, "{}", r.message);
    let linked = |w: &Workspace| w.doc.devices().placement(row).and_then(|r| r.master);
    let nb = linked(&w).expect("the row has its box");
    let devs = w.doc.devices();
    let (b, r) = (devs.placement(nb).unwrap(), devs.placement(row).unwrap());
    assert_eq!(b.symbol.trim(), kxsdk::library::plc::BOX_TWO, "swapped to 2 terminals");
    assert_eq!((b.master, r.master), (Some(row), Some(nb)));
    assert_eq!(b.channel.as_ref().and_then(|c| c.address.as_ref()).map(|a| a.value.trim().to_string()).as_deref(), Some("AS1.Slot01.AI00"));
    assert_eq!(devs.device_of(nb).map(|d| d.id), devs.device_of(row).map(|d| d.id), "box and row show the card");
    assert_eq!(devs.device_of(nb).map(|d| d.id), devs.device_of(card).map(|d| d.id));
    assert_eq!(field(&w, page, nb, Field::Desc), "AS1.Slot01.AI00");
    assert_eq!(field(&w, page, nb, Field::Location), format!("/{}", r.location));
    assert_eq!(field(&w, 991, row, Field::Location), format!("/{}", b.location));
    let o = plc::overview(&w);
    let m = o.stations[0].slots.iter().find(|s| s.slot == 1).unwrap().module.as_ref().unwrap();
    assert_eq!(m.channels.iter().find(|c| c.name == ch).unwrap().drawn, b.location);
    // one undo step takes swap and link back
    assert!(w.undo());
    assert_eq!(linked(&w), None);
    // link again, then unlink
    select_placement(&mut w, page, bx);
    assert!(exec_arg(&mut w, "plc.link", Some(&format!("station=1;steckplatz=1;kanal={ch}"))).ok);
    let nb = linked(&w).expect("linked again");
    select_placement(&mut w, page, nb);
    let r = exec(&mut w, "plc.unlink");
    assert!(r.ok, "{}", r.message);
    let devs = w.doc.devices();
    assert_eq!((devs.placement(row).and_then(|p| p.master), devs.placement(nb).and_then(|p| p.master)), (None, None));
    assert_eq!(field(&w, page, nb, Field::Desc), "");
    assert_eq!(field(&w, 991, row, Field::Location), "");
}

/// A CPU placed from the library makes the station with its slots.
#[test]
fn a_cpu_from_the_library_heads_the_station() {
    let (mut w, _p, _firm, page, form) = open_a3("cpu");
    assert!(exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;steckplatz=2;blatt=990;formular={form}"))).ok);
    let r = exec_arg(&mut w, "plc.card", Some("typ=PCD2.M4560"));
    assert!(r.ok, "{}", r.message);
    click(&mut w, page, 300.0, 400.0);
    let o = plc::overview(&w);
    assert_eq!(o.stations[0].head.typ, "PCD2.M4560");
    assert!(o.stations[0].slots.len() >= 4, "the slots of the CPU");
    assert!(o.stations[0].slots.iter().find(|s| s.slot == 2).and_then(|s| s.module.as_ref()).is_some());
}

/// The PLC commands work on the drawing and write back into it: assign, unlink, move (addresses follow, at the box too),
/// remove (box unlinked, card page empty).
#[test]
fn the_plc_commands_write_into_the_drawing() {
    let (mut w, _p, _firm, page, form) = open_sample("data");
    put_cpu(&mut w, page);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let e0 = native(&w).cards[0].channels[0].row;
    // assign: data point and text in the channel row
    let r = exec_arg(&mut w, "plc.assign", Some("station=1;steckplatz=0;kanal=E0;dp=L01.VE21.SM01;text=Störung;klasse=DI"));
    assert!(r.ok, "{}", r.message);
    assert_eq!((field(&w, 990, e0, Field::Text(1)), field(&w, 990, e0, Field::Text(3))), ("L01.VE21.SM01".into(), "Störung".into()));
    // link a box, then move the card: address on row and box
    let free = put_on(&mut w, page, kxsdk::library::plc::BOX_ONE, 400.0, 300.0);
    select_placement(&mut w, page, free);
    assert!(exec_arg(&mut w, "plc.link", Some("station=1;steckplatz=0;kanal=E0")).ok);
    let bx = w.doc.devices().placement(e0).and_then(|r| r.master).expect("the row has its box");
    assert_eq!(field(&w, page, bx, Field::Text(1)), "L01.VE21.SM01");
    let r = exec_arg(&mut w, "plc.module", Some("aktion=umstecken;station=1;steckplatz=0;nach=3"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(field(&w, 990, e0, Field::Desc), "AS1.Slot03.DI00");
    assert_eq!(field(&w, page, bx, Field::Desc), "AS1.Slot03.DI00");
    let o = plc::overview(&w);
    assert!(o.stations[0].slots.iter().any(|s| s.slot == 3 && s.module.is_some()));
    // unlink: texts empty, at the box too
    let r = exec_arg(&mut w, "plc.assign", Some("aktion=loesen;station=1;steckplatz=3;kanal=E0"));
    assert!(r.ok, "{}", r.message);
    assert_eq!((field(&w, 990, e0, Field::Text(1)), field(&w, page, bx, Field::Text(1))), (String::new(), String::new()));
    // an unknown jumper position is refused
    assert!(!exec_arg(&mut w, "plc.config", Some("station=1;steckplatz=3;kanal=E0;stellung=x")).ok);
    // remove: box unlinked, card gone; undo brings it back
    let r = exec_arg(&mut w, "plc.module", Some("aktion=entfernen;station=1;steckplatz=3"));
    assert!(r.ok, "{}", r.message);
    assert!(native(&w).cards.is_empty());
    assert_eq!(w.doc.devices().placement(bx).and_then(|p| p.master), None);
    assert!(w.undo());
    assert_eq!(native(&w).cards.len(), 1);
}

/// A box from a template already carries its description („Betrieb“). Linked with a free channel, the channel row
/// takes it, also when the box is swapped to the other terminal count; a box mirrored below the wires stays mirrored.
#[test]
fn a_box_text_fills_an_empty_channel() {
    let (mut w, _p, _firm, page, form) = open_sample("boxtext");
    assert!(exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;steckplatz=0;blatt=990;formular={form}"))).ok);
    let row = native(&w).cards[0].channels[0].row;
    let bx = put_on(&mut w, page, kxsdk::library::plc::BOX_TWO, 400.0, 500.0);
    set_field(&mut w, page, bx, Field::Text(3), "Betrieb");
    select_placement(&mut w, page, bx);
    assert!(exec(&mut w, "mod.flip").ok);
    let side = |w: &Workspace, b| kxplant::plc::ewf::box_side(&w.doc.model(page).unwrap(), b);
    assert_eq!(side(&w, bx), Some(-1.0), "mirrored: the box hangs below its terminals");
    let r = exec_arg(&mut w, "plc.link", Some("station=1;steckplatz=0;kanal=E0"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.doc.devices().placement(row).unwrap().text(3), "Betrieb");
    assert_eq!(field(&w, 990, row, Field::Text(3)), "Betrieb");
    let nb = w.doc.devices().placement(row).and_then(|r| r.master).expect("the row has its box");
    assert_eq!(w.doc.devices().placement(nb).unwrap().symbol.trim(), kxsdk::library::plc::BOX_ONE, "swapped to 1 terminal");
    assert_eq!(side(&w, nb), Some(-1.0), "still mirrored");
    assert_eq!(field(&w, page, nb, Field::Text(3)), "Betrieb");
    assert_eq!(field(&w, page, nb, Field::Desc), "AS1.Slot00.DI00");
}

/// A CPU of the library (e.g. from the template „SPS-Station“) is a station without a card; plugging then draws the
/// card page.
#[test]
fn a_cpu_alone_is_a_station() {
    let (mut w, _p, _firm, page, form) = open_sample("cpualone");
    let before = plc::overview(&w).stations.len();
    put_cpu(&mut w, page);
    let o = plc::overview(&w);
    assert_eq!(o.stations.len(), before + 1);
    assert_eq!(o.stations[0].head.typ, "PCD2.M4560");
    let r = exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=2;typ=PCD2.E110;blatt=990;formular={form}")));
    assert!(r.ok, "{}", r.message);
    assert_eq!(native(&w).cards[0].channels[0].address, "AS1.Slot02.DI00");
}

/// The card references in the CPU's slots of the sheet `page`: the reference and the card it names.
fn slot_refs(w: &Workspace) -> Vec<(PlacementId, Option<PlacementId>)> {
    let devs = w.doc.devices();
    devs.placements().iter().filter(|p| p.symbol.trim() == kxsdk::library::plc::SLOT_REF).map(|p| (p.id, p.master)).collect()
}

/// Card reference in the CPU's slot (follows a move, goes on remove), supply rails L+ / M on the card page, channel
/// rows move with the card body.
#[test]
fn slot_refs_supply_and_rows_move_with_the_card() {
    let (mut w, _p, _firm, page, form) = open_sample("refs");
    let cpu = put_on(&mut w, page, &kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap(), 300.0, 700.0);
    let at = at_of(&w, page, cpu);
    let r = exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;station=1;steckplatz=1;blatt=990;formular={form}")));
    assert!(r.ok, "{}", r.message);
    let card = native(&w).cards[0].sym;
    let m = kxcore::plc::module_detail("PCD2.M4560").unwrap();
    // card reference in the field of slot 1, part symbol of the card
    let refs = slot_refs(&w);
    assert_eq!(refs.len(), 1, "{refs:?}");
    assert_eq!(refs[0].1, Some(card));
    let rel = kxsdk::library::plc::station_slot_ref_at(&m, 1).unwrap();
    assert_eq!(at_of(&w, page, refs[0].0), [at[0] + rel[0], at[1] + rel[1]]);
    assert!(field(&w, page, refs[0].0, Field::Location).starts_with("/990"), "{}", field(&w, page, refs[0].0, Field::Location));
    assert_eq!(field(&w, page, refs[0].0, Field::Type), "PCD2.E110");
    // supply: rails L+ and M with break points, „−“ (terminal 9) down, „L“ (8) to it
    let m990 = w.doc.model(990).unwrap();
    let pins: Vec<(PlacementId, String, [f64; 2])> =
        m990.devices.iter().chain(&m990.locked_devices).flat_map(|d| d.pins.iter().map(move |p| (d.placement.unwrap_or_default(), p.name.trim().to_string(), p.at))).collect();
    assert_eq!(pins.iter().filter(|p| p.1 == "L+").count(), 2, "{pins:?}");
    assert_eq!(pins.iter().filter(|p| p.1 == "M").count(), 2, "{pins:?}");
    let pin9 = pins.iter().find(|p| p.0 == card && p.1 == "9").map(|p| p.2).expect("terminal 9 of the card");
    let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01;
    assert!(
        m990.wires.iter().any(|x| (near(x.a, pin9) && (x.b[0] - pin9[0]).abs() < 0.01 && x.b[1] != pin9[1]) || (near(x.b, pin9) && (x.a[0] - pin9[0]).abs() < 0.01 && x.a[1] != pin9[1])),
        "a wire from terminal 9 straight down"
    );
    // move: the reference goes to slot 3
    let r = exec_arg(&mut w, "plc.module", Some("aktion=umstecken;station=1;steckplatz=1;nach=3"));
    assert!(r.ok, "{}", r.message);
    let refs = slot_refs(&w);
    assert_eq!(refs.len(), 1, "{refs:?}");
    let rel = kxsdk::library::plc::station_slot_ref_at(&m, 3).unwrap();
    assert_eq!(at_of(&w, page, refs[0].0), [at[0] + rel[0], at[1] + rel[1]]);
    // a click on the card body selects the rows too; moving takes them along
    let row = native(&w).cards[0].channels[0].row;
    let (cp, rp) = (at_of(&w, 990, card), at_of(&w, 990, row));
    for k in ["down", "up"] {
        w.input(kxcore::InputEv { kind: k.into(), page: 990, x: cp[0], y: cp[1] - 30.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    }
    let row_sym = element_of(&w, 990, row);
    assert!(w.sel_ids().contains(&row_sym), "the row is selected with the card: {:?}", w.sel_ids());
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=2;dy=0")).ok);
    let (cp2, rp2) = (at_of(&w, 990, card), at_of(&w, 990, row));
    assert!(cp2[0] > cp[0]);
    assert_eq!(rp2[0] - rp[0], cp2[0] - cp[0]);
    // remove: the reference goes
    let r = exec_arg(&mut w, "plc.module", Some("aktion=entfernen;station=1;steckplatz=3"));
    assert!(r.ok, "{}", r.message);
    let refs = slot_refs(&w);
    assert!(refs.is_empty(), "{} {refs:?}", r.message);
}

/// Card reference in the holder too: slot 4 is the holder's first after the CPU with 4 slots.
#[test]
fn a_slot_ref_sits_in_the_holder() {
    let (mut w, _p, _firm, page, form) = open_sample("holder");
    let lib = kxcore::projdata::company_dir();
    put_on(&mut w, page, &kxsdk::library::plc::native_id(&lib, "PCD2.M4560").unwrap(), 300.0, 700.0);
    let holder = put_on(&mut w, page, &kxsdk::library::plc::native_id(&lib, "PCD2.C1000").unwrap(), 300.0, 400.0);
    let at = at_of(&w, page, holder);
    let o = plc::overview(&w);
    assert_eq!(o.stations[0].holders, vec!["PCD2.C1000".to_string()]);
    let r = exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;station=1;steckplatz=4;blatt=990;formular={form}")));
    assert!(r.ok, "{}", r.message);
    let refs = slot_refs(&w);
    assert_eq!(refs.len(), 1, "{refs:?}");
    let m = kxcore::plc::module_detail("PCD2.C1000").unwrap();
    let rel = kxsdk::library::plc::station_slot_ref_at(&m, 0).unwrap();
    assert_eq!(at_of(&w, page, refs[0].0), [at[0] + rel[0], at[1] + rel[1]]);
}
