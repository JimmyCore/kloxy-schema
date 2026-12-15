//! PLC in the core: the PLC is its drawing (CPU, card pages, channel rows, boxes); jumpers, settings and signals stay
//! beside it in the project file, bound to the symbols.

use kxcore::{exec, exec_arg, plc, Workspace};

/// Working copy of Schema_A3 (deleted when the copy drops: hold it as `_p`, not `_`).
fn open_copy_a3(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::schema_a3(&format!("plc-{tag}"));
    let mut w = Workspace::open_ewf(p.path()); // needs the raw native PLC records of EWF (the tests below read and edit them as objects)
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    big_page(&mut w, 12);
    (w, p)
}

/// The cases also draw far beside the form. The sheet is the page (rule `OffSheet`), so the test sheet gets a page
/// that holds form and test area.
pub(super) fn big_page(w: &mut Workspace, page: i64) {
    let s = w.doc.session.as_mut().expect("Projekt offen");
    s.ensure_loaded(page).expect("Blatt");
    s.doc_mut(page).expect("Blatt").set_header("paper", "-10000 -10000 30000 30000");
    w.doc.touch(page);
}

/// Working copy of the sample project with the PLC library, a big first sheet and a form from it. Returns the sheet
/// and the form.
pub(super) fn open_sample(tag: &str) -> (Workspace, kxtest::Projekt, kxcore::projdata::CompanyDirHere, i64, String) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("plc-{tag}"));
    let mut w = Workspace::open_ewf(p.path()); // needs the EWF side of the store parity tests: the same PLC commands run on the EWF session and on the twin
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let firm = shared_firm();
    kxcore::plc::ensure_symbols_now(&mut w);
    let page = w.doc.session.as_ref().unwrap().page_nums()[0];
    big_page(&mut w, page);
    let form = p.dir().join("form.ewd");
    w.doc.save_template(page, &form).expect("form from the first sheet");
    (w, p, firm, page, form.display().to_string())
}

/// A station is planned by drawing it: „new station“ puts the CPU on the pointer, the click makes the station.
#[test]
fn a_new_station_is_its_cpu_in_the_drawing() {
    let (mut w, _p, _firm, page, _) = open_sample("station-new");
    let before = plc::overview(&w).stations.len();
    let r = exec_arg(&mut w, "plc.station", Some("aktion=neu;kopf=PCD2.M4560"));
    assert!(r.ok, "{}", r.message);
    for k in ["move", "down", "up"] {
        w.input(kxcore::InputEv { kind: k.into(), page, x: 300.0, y: 600.0, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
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
    let cpu = kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
    put_on(&mut w, page, &cpu, 300.0, 600.0);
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
    let w2 = Workspace::open_ewf(p.path()); // needs the EWF side of the store parity tests: reopened as EWF writes it
    assert_eq!(e(&w2, 3, "E3"), (Some("T".into()), "Pt1000".into()));
    assert_eq!(e(&w2, 3, "E0").0.as_deref(), Some("C"));
}

/// I/O table: every field on its own; a field on a free channel makes the row, an empty data point frees the
/// channel, a data point typed on another channel moves there with device and text.
#[test]
fn assignment_table_edits_single_fields() {
    let (mut w, _p, _firm, page, form) = open_sample("table");
    let cpu = kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
    put_on(&mut w, page, &cpu, 300.0, 600.0);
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
    let cpu = kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
    put_on(&mut w, page, &cpu, 300.0, 600.0);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let row = w.doc.session.as_ref().unwrap().native_plc().cards[0].channels[0].row;
    let old = kxewf::library::SymbolFile::parse(&kxewf::symwrite::symbol_bytes(&kxsdk::library::plc::native_box("SPB003", "SPS oben", 1))).unwrap();
    let s = w.doc.session.as_mut().unwrap();
    let r = kxsdk::ops::place(s, page, &old, [800.0, 500.0], None).unwrap();
    let bx = s.model(page).unwrap().placement_of(r.iter().copied()).unwrap();
    // the old box had its outline below the terminal
    let sym = s.model(page).unwrap().devices.iter().find(|d| d.placement == Some(bx)).unwrap().symbol;
    kxsdk::ops::apply(s, page, |sheet| kxmodel::edit::Edit::Turn { sheet, ids: vec![sym], turn: kxmodel::edit::Turn::MirrorY }).unwrap();
    assert_eq!(kxplant::plc::ewf::box_side(&s.model(page).unwrap(), bx), Some(-1.0));
    kxsdk::ops::add_wire(s, page, [800.0, 500.0], [800.0, 400.0], None).unwrap();
    s.plc_link(bx, row).unwrap();
    let wires = |w: &Workspace| w.doc.model(page).unwrap().wires.len();
    let before = wires(&w);
    kxcore::plc::on_open(&mut w);
    let s = w.doc.session.as_ref().unwrap();
    let devs = s.devices();
    let nb = devs.placements().iter().find(|p| p.master == Some(row)).expect("the box still shows the channel");
    assert_eq!(nb.symbol.trim(), kxsdk::library::plc::BOX_ONE);
    let m = s.model(page).unwrap();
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
    let cpu = kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
    put_on(&mut w, page, &cpu, 300.0, 600.0);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let card = w.doc.session.as_ref().unwrap().native_plc().cards[0].sym;
    let views = |w: &mut Workspace, pg: i64, sym: kxmodel::PlacementId| {
        let m = w.doc.model(pg).unwrap();
        let id = m.devices.iter().chain(m.locked_devices.iter()).find(|d| d.placement == Some(sym)).unwrap().symbol;
        w.select_ids(pg, [id]);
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
    for k in ["move", "down", "up"] {
        w.input(kxcore::InputEv { kind: k.into(), page, x: 800.0, y: 400.0, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
    let s = w.doc.session.as_ref().unwrap();
    let row = s.native_plc().cards[0].channels[0].row;
    let devs = s.devices();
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
    let cpu = kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
    put_on(&mut w, page, &cpu, 300.0, 600.0);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=2;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let s = w.doc.session.as_ref().unwrap();
    let card = s.native_plc().cards[0].sym;
    let devs = s.devices();
    let card_dev = devs.device_of(card).expect("the card is a device").id;
    let seats = w.doc.seats();
    let seat = seats.iter().find(|x| x.card == card_dev).expect("the card has a seat");
    assert_ne!(seat.carrier, card_dev);
    assert_eq!(seat.slot, "2", "the slot counts on the carrier: {seats:?}");
    // the station comes out the same when read from the seats alone
    let o = plc::overview(&w);
    assert!(o.stations[0].slots.iter().any(|s| s.slot == 2 && s.module.is_some()), "the card sits in slot 2");
}

/// The reader of the model sees the cards, channel rows, boxes and CPUs as the EWF reader does.
#[test]
fn the_reader_of_the_model_sees_what_the_ewf_reader_sees() {
    let (mut w, _p, _firm, page, form) = open_sample("reader");
    let cpu = kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
    put_on(&mut w, page, &cpu, 300.0, 600.0);
    assert!(exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=0;typ=PCD2.E110;blatt=990;formular={form}"))).ok);
    let bx = put_on(&mut w, page, kxsdk::library::plc::BOX_ONE, 800.0, 400.0);
    let s = w.doc.session.as_ref().unwrap();
    let ewf = s.native_plc();
    let model = kxplant::plc::native::read_model(&s.devices());
    assert_eq!(ewf.cards.len(), 1);
    assert_eq!(model.cards.len(), 1);
    let (a, b) = (&ewf.cards[0], &model.cards[0]);
    assert_eq!((a.sym, &a.tag, &a.typ, a.page, &a.lage), (b.sym, &b.tag, &b.typ, b.page, &b.lage));
    assert_eq!(a.channels.len(), b.channels.len());
    for (x, y) in a.channels.iter().zip(&b.channels) {
        assert_eq!((x.row, x.index, &x.address, &x.dp, &x.plant, &x.text, &x.terminals, &x.lage), (y.row, y.index, &y.address, &y.dp, &y.plant, &y.text, &y.terminals, &y.lage));
    }
    let devices = |n: &kxewf::session::plcnative::NativePlc| n.devices.iter().map(|d| (d.sym, d.tag.clone(), d.typ.clone(), d.page, d.lage.clone())).collect::<Vec<_>>();
    assert_eq!(devices(&ewf), devices(&model));
    assert_eq!(ewf.loose.iter().map(|b| b.sym).collect::<Vec<_>>(), model.loose.iter().map(|b| b.sym).collect::<Vec<_>>());
    assert_eq!(model.loose.iter().map(|b| b.sym).collect::<Vec<_>>(), vec![bx]);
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

/// Places a library symbol on sheet 12 like the symbol tool; returns its placement.
fn put_lib(w: &mut Workspace, id: &str, x: f64, y: f64) -> kxmodel::PlacementId {
    put_on(w, 12, id, x, y)
}

/// Places a library symbol on `page` like the symbol tool; returns its placement.
pub(super) fn put_on(w: &mut Workspace, page: i64, id: &str, x: f64, y: f64) -> kxmodel::PlacementId {
    assert!(exec_arg(w, "tool.place", Some(id)).ok, "{id}");
    for k in ["move", "down", "up"] {
        w.input(kxcore::InputEv { kind: k.into(), page, x, y, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
    w.input(kxcore::InputEv { kind: "cancel".into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false });
    let s = w.doc.session.as_ref().unwrap();
    s.project().unwrap().symbols().filter(|r| r.get_str("sign").is_some_and(|g| g.trim() == id)).map(kxewf::project::rec_index).max().map(kxewf::devices::placement_id).unwrap()
}

/// Real schematic with EWF's own PLC representation (not in the test data: third-party company data).
/// `ECHT_SCHEMA=<copy>.ewf cargo test -p kxcore --test it native_real_schema -- --ignored --nocapture`
#[test]
#[ignore]
fn native_real_schema() {
    let Ok(path) = std::env::var("ECHT_SCHEMA") else { return };
    let w = kxcore::Workspace::open_ewf(std::path::Path::new(&path)); // needs the raw native PLC records of the EWF session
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
    let mut w = w;
    let n = w.doc.session.as_mut().unwrap().refresh_cross_refs().unwrap();
    println!("{n} Verweistexte würde der Nachlauf ändern");
    assert!(!o.stations.is_empty());
}

// ------------------------------------------------------------------ EWF's own PLC representation

/// A card page as in the real schematic, built by hand: CPU PCD2.M4560 with holder C2000, card -841D3 PCD2.E165
/// (`MMod_D`) with channel row E0 (`lMod_000`) on the first sheet, box (`LAbb_inp`) on the second.
/// Returns (row, box, card page, box page).
fn native_fixture(w: &mut Workspace) -> (kxmodel::PlacementId, kxmodel::PlacementId, i64, i64) {
    use kxewf::doc::Obj;
    use kxewf::raw::Record;
    use kxewf::style::Style;
    let pages: Vec<i64> = w.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).take(2).collect();
    let (cp, bp) = (pages[0], pages[1]);
    let s = w.doc.session.as_mut().unwrap();
    let p = s.project_mut().unwrap();
    let idx = |p: &kxewf::project::Project, n: i64| p.page_by_num(n).unwrap().index;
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
    // sheet objects: per symbol a group with reference and the four channel texts
    let group = |s: &mut kxewf::session::Session, pg: i64, id: i64, partner: i64, kind: &str, at: [f64; 2], lage: &str| {
        let doc = s.doc_mut(pg).unwrap();
        let enc = doc.enc;
        // channel rows sit in locked groups in the real schematic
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
    (kxewf::devices::placement_id(row), kxewf::devices::placement_id(bx), cp, bp)
}

/// Text of a field (`sTx1` …) of symbol `sym` on sheet `pg`.
fn field_text(w: &Workspace, pg: i64, sym: kxmodel::PlacementId, kind: &str) -> String {
    let d = w.doc.session.as_ref().unwrap().doc(pg).unwrap();
    d.objects.iter().find(|o| o.raw_kind() == kind && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(sym)).and_then(|o| o.text()).unwrap_or_default()
}

fn sym_field(w: &Workspace, sym: kxmodel::PlacementId, key: &str) -> String {
    w.doc.session.as_ref().unwrap().project().unwrap().sym(sym.as_i64()).and_then(|r| r.get_str(key)).unwrap_or_default().trim().to_string()
}

#[test]
fn native_card_is_read_from_the_drawing() {
    let (mut w, _p) = open_copy_a3("native-read");
    let (row, bx, cp, bp) = native_fixture(&mut w);
    // in the directory: the channel row knows its card (`mod`), the box its row
    {
        let devs = w.doc.devices();
        let (r, b) = (devs.placement(row).unwrap(), devs.placement(bx).unwrap());
        let card = devs.placement(r.card.expect("Karte der Kanalzeile")).unwrap();
        assert_eq!((card.class, card.role, card.article.as_str()), (kxmodel::Class::PlcModule, kxmodel::Role::Main, "PCD2.E165"));
        assert_eq!((r.class, r.role, b.master), (kxmodel::Class::PlcModule, kxmodel::Role::LinkedPart, Some(row)));
        assert_eq!((b.class, b.card), (kxmodel::Class::PlcChannel, None), "nur Kanalzeilen nennen eine Karte");
        assert_eq!(w.doc.session.as_ref().unwrap().kind_label(bx), "LAbb_inp");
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
    let (mut w, _p) = open_copy_a3("native-texts");
    let (row, bx, cp, bp) = native_fixture(&mut w);
    // typed at the box: the channel row follows, both Sym records too
    let i = w.doc.session.as_ref().unwrap().doc(bp).unwrap().objects.iter().position(|o| o.raw_kind() == "sTx1" && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(bx)).unwrap();
    w.doc.checkpoint();
    w.doc.session.as_mut().unwrap().set_object_text_slots(bp, i, "L01.VE21.SM02");
    assert_eq!(field_text(&w, cp, row, "sTx1"), "L01.VE21.SM02");
    assert_eq!((sym_field(&w, row, "tx1"), sym_field(&w, bx, "tx1")), ("L01.VE21.SM02".into(), "L01.VE21.SM02".into()));
    // from the I/O table: writes into the channel row, the box follows; undo takes both back
    let ch = plc::overview(&w).stations[0].slots.iter().find(|s| s.slot == 11).unwrap().module.as_ref().unwrap().channels.iter().find(|c| !c.uses.is_empty()).unwrap().name.clone();
    let r = exec_arg(&mut w, "plc.assign", Some(&format!("aktion=aendern;station=1;steckplatz=11;kanal={ch};feld=text;wert=Störung ausgelöst")));
    assert!(r.ok, "{}", r.message);
    assert_eq!((field_text(&w, cp, row, "sTx3"), field_text(&w, bp, bx, "sTx3")), ("Störung ausgelöst".into(), "Störung ausgelöst".into()));
    assert!(w.undo());
    assert_eq!((field_text(&w, cp, row, "sTx3"), field_text(&w, bp, bx, "sTx3")), ("Störung".into(), "Störung".into()));
    // the channel row has no device: it stays beside the drawing, the row keeps its texts
    let r = exec_arg(&mut w, "plc.assign", Some(&format!("aktion=aendern;station=1;steckplatz=11;kanal={ch};feld=geraet;wert=-F1")));
    assert!(r.ok, "{}", r.message);
    let o = plc::overview(&w);
    let u = o.stations[0].slots.iter().find(|s| s.slot == 11).unwrap().module.as_ref().unwrap().channels.iter().find(|c| c.name == ch).unwrap().uses[0].clone();
    assert_eq!((u.device.as_str(), u.text.as_str()), ("-F1", "Störung"));
    assert_eq!(field_text(&w, cp, row, "sTx3"), "Störung");
}

/// As in the real schematic: the `Sym` record (shared by channel row and box) is new, a sheet still shows the old
/// text. Reported per sheet; refreshing writes the `Sym` text onto the sheet.
#[test]
fn native_stale_page_texts_are_reported_and_refresh_shows_the_sym_text() {
    let (mut w, _p) = open_copy_a3("native-refresh");
    let (row, bx, cp, bp) = native_fixture(&mut w);
    let set_page = |w: &mut Workspace, pg: i64, sym: kxmodel::PlacementId, kind: &str, t: &str| {
        let doc = w.doc.session.as_mut().unwrap().doc_mut(pg).unwrap();
        let enc = doc.enc;
        doc.objects.iter_mut().find(|o| o.raw_kind() == kind && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(sym)).unwrap().set_text(t, enc);
    };
    // the box shows an old address, the card page an old data point (set past the mechanism)
    set_page(&mut w, bp, bx, "sBez", "AS2.Slot08.DI00");
    set_page(&mut w, cp, row, "sTx1", "A01.TF01.MW01");
    let f = plc::overview(&w).findings;
    let msgs: Vec<&str> = f.iter().filter(|f| f.code == "PLC030").map(|f| f.message.as_str()).collect();
    assert_eq!(msgs.len(), 2, "{msgs:?}");
    assert!(msgs.iter().any(|m| m.starts_with("Box") && m.contains("Adresse")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.starts_with("Kanalzeile") && m.contains("Datenpunkt")), "{msgs:?}");
    // the data come from the Sym record, not from the old sheet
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
    let (mut w, _p) = open_copy_a3("native-xref");
    let (row, bx, cp, bp) = native_fixture(&mut w);
    w.follow_after();
    let before = sym_field(&w, bx, "lage");
    let (_, objs) = w.doc.session.as_mut().unwrap().locate(bx).unwrap();
    w.doc.checkpoint();
    w.doc.session.as_mut().unwrap().move_objects(bp, &objs, 480.0, 0.0);
    w.doc.touch(bp);
    w.follow_after();
    let after = sym_field(&w, bx, "lage");
    assert_ne!(before, after, "Box in einer anderen Spalte");
    assert_eq!(field_text(&w, cp, row, "sLge"), format!("/{after}"), "die Kanalzeile zeigt die neue Lage der Box");
}

/// Placing a card draws the card page (body and channel rows with address and terminals); a box from the library is
/// linked with a channel row (its shape adapts); undo and unlink take both back.
#[test]
fn native_card_sheet_and_box_link() {
    let (mut w, p) = open_copy_a3("native-draw");
    let _firma = shared_firm();
    let form = p.dir().join("form.ewd");
    w.doc.save_template(12, &form).expect("Formular aus Blatt 12");
    let r = exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;station=1;steckplatz=0;blatt=990;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("8 Kanalzeilen"), "{}", r.message);
    // now a schematic with card pages: „stecken“ draws the next card page into the next slot
    let r = exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=1;typ=PCD2.W380;blatt=991;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    let nat = w.doc.session.as_ref().unwrap().native_plc();
    assert_eq!(nat.cards.len(), 2);
    let e110 = nat.cards.iter().find(|c| c.typ == "PCD2.E110").unwrap();
    assert_eq!(e110.channels.len(), 8);
    assert_eq!(e110.channels[0].address, "AS1.Slot00.DI00");
    assert_eq!(e110.channels[7].address, "AS1.Slot00.DI07");
    assert!(e110.tag.len() > 1, "Karte mit Kennzeichen: {}", e110.tag);
    let w380 = nat.cards.iter().find(|c| c.typ == "PCD2.W380").unwrap();
    assert_eq!(w380.channels[1].address, "AS1.Slot01.AI01");
    assert_eq!(w380.channels[0].terminals.len(), 2, "W380: Signal und GND je Zeile: {:?}", w.doc.session.as_ref().unwrap().project().unwrap().sym(w380.channels[0].row.as_i64()));
    let row = w380.channels[0].row;
    // the channel row shows address and terminals on the sheet
    assert_eq!(field_text(&w, 991, row, "sBez"), "AS1.Slot01.AI00");
    // the data follow the drawing
    let o = plc::overview(&w);
    let st = &o.stations[0];
    assert_eq!(st.slots.iter().filter(|s| s.module.is_some()).count(), 2);
    // place a box (1 terminal) and link it with the first W380 channel: it becomes the box with 2 terminals
    let bx = put_lib(&mut w, kxsdk::library::plc::BOX_ONE, 400.0, 300.0);
    let sel = |w: &mut Workspace, sym: kxmodel::PlacementId| {
        let d = w.doc.session.as_ref().unwrap().doc(12).unwrap();
        let i = d.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(sym)).unwrap();
        let (a, b) = d.group_of(i).unwrap();
        w.view.set_sel_page(12);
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
        .doc
        .session
        .as_ref()
        .unwrap()
        .project()
        .unwrap()
        .symbols()
        .filter(|r| r.get_str("kind").is_some_and(|k| k.trim().starts_with("LAbb_")))
        .map(kxewf::project::rec_index)
        .max()
        .map(kxewf::devices::placement_id)
        .unwrap();
    assert_eq!(sym_field(&w, nb, "sign"), kxsdk::library::plc::BOX_TWO, "swapped to 2 terminals");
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
    // one undo step takes swap and link back
    assert!(w.undo());
    assert_eq!(sym_field(&w, row, "sym"), "");
    // link again, then unlink
    sel(&mut w, bx);
    assert!(exec_arg(&mut w, "plc.link", Some(&format!("station=1;steckplatz=1;kanal={ch}"))).ok);
    let nb = w
        .doc
        .session
        .as_ref()
        .unwrap()
        .project()
        .unwrap()
        .symbols()
        .filter(|r| r.get_str("kind").is_some_and(|k| k.trim().starts_with("LAbb_")))
        .map(kxewf::project::rec_index)
        .max()
        .map(kxewf::devices::placement_id)
        .unwrap();
    sel(&mut w, nb);
    let r = exec(&mut w, "plc.unlink");
    assert!(r.ok, "{}", r.message);
    assert_eq!((sym_field(&w, row, "sym"), sym_field(&w, nb, "sym"), sym_field(&w, nb, "txt")), (String::new(), String::new(), String::new()));
    assert_eq!(field_text(&w, 991, row, "sLge"), "");
}

/// A CPU placed from the library makes the station with its slots.
#[test]
fn native_cpu_from_the_library_heads_the_station() {
    let (mut w, p) = open_copy_a3("native-cpu");
    let _firma = shared_firm();
    let form = p.dir().join("form.ewd");
    w.doc.save_template(12, &form).expect("Formular aus Blatt 12");
    assert!(exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;steckplatz=2;blatt=990;formular={}", form.display()))).ok);
    let r = exec_arg(&mut w, "plc.card", Some("typ=PCD2.M4560"));
    assert!(r.ok, "{}", r.message);
    for k in ["move", "down", "up"] {
        w.input(kxcore::InputEv { kind: k.into(), page: 12, x: 300.0, y: 400.0, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
    w.input(kxcore::InputEv { kind: "cancel".into(), page: 12, x: 300.0, y: 400.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    let o = plc::overview(&w);
    assert_eq!(o.stations[0].head.typ, "PCD2.M4560");
    assert!(o.stations[0].slots.len() >= 4, "Steckplätze der CPU");
    assert!(o.stations[0].slots.iter().find(|s| s.slot == 2).and_then(|s| s.module.as_ref()).is_some());
}

/// The PLC commands work on the image of the drawing and write back into it: assign, unlink, move (addresses follow,
/// at the box too), remove (box unlinked, card page empty).
#[test]
fn native_commands_write_into_the_drawing() {
    let (mut w, p) = open_copy_a3("native-data");
    let _firma = shared_firm();
    let form = p.dir().join("form.ewd");
    w.doc.save_template(12, &form).expect("Formular aus Blatt 12");
    assert!(exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;steckplatz=0;blatt=990;formular={}", form.display()))).ok);
    assert!(exec_arg(&mut w, "plc.card", Some("typ=PCD2.M4560")).ok);
    for k in ["move", "down", "up"] {
        w.input(kxcore::InputEv { kind: k.into(), page: 12, x: 300.0, y: 500.0, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
    w.input(kxcore::InputEv { kind: "cancel".into(), page: 12, x: 300.0, y: 500.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    let e0 = w.doc.session.as_ref().unwrap().native_plc().cards[0].channels[0].row;
    // assign: data point and text in the channel row
    let r = exec_arg(&mut w, "plc.assign", Some("station=1;steckplatz=0;kanal=E0;dp=L01.VE21.SM01;text=Störung;klasse=DI"));
    assert!(r.ok, "{}", r.message);
    assert_eq!((sym_field(&w, e0, "tx1"), sym_field(&w, e0, "tx3")), ("L01.VE21.SM01".into(), "Störung".into()));
    assert_eq!(field_text(&w, 990, e0, "sTx1"), "L01.VE21.SM01");
    // link a box, then move the card: address on row and box
    let bx = put_lib(&mut w, kxsdk::library::plc::BOX_ONE, 400.0, 300.0);
    let d = w.doc.session.as_ref().unwrap().doc(12).unwrap();
    let i = d.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(bx)).unwrap();
    let (a, b) = d.group_of(i).unwrap();
    w.view.set_sel_page(12);
    w.set_sel((a..=b).collect::<Vec<usize>>());
    assert!(exec_arg(&mut w, "plc.link", Some("station=1;steckplatz=0;kanal=E0")).ok);
    assert_eq!(field_text(&w, 12, bx, "sTx1"), "L01.VE21.SM01");
    let r = exec_arg(&mut w, "plc.module", Some("aktion=umstecken;station=1;steckplatz=0;nach=3"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(sym_field(&w, e0, "txt"), "AS1.Slot03.DI00");
    assert_eq!(field_text(&w, 12, bx, "sBez"), "AS1.Slot03.DI00");
    let o = plc::overview(&w);
    assert!(o.stations[0].slots.iter().any(|s| s.slot == 3 && s.module.is_some()));
    // unlink: texts empty, at the box too
    let r = exec_arg(&mut w, "plc.assign", Some("aktion=loesen;station=1;steckplatz=3;kanal=E0"));
    assert!(r.ok, "{}", r.message);
    assert_eq!((sym_field(&w, e0, "tx1"), field_text(&w, 12, bx, "sTx1")), (String::new(), String::new()));
    // an unknown jumper position is refused
    assert!(!exec_arg(&mut w, "plc.config", Some("station=1;steckplatz=3;kanal=E0;stellung=x")).ok);
    // remove: box unlinked, card gone; undo brings it back
    let r = exec_arg(&mut w, "plc.module", Some("aktion=entfernen;station=1;steckplatz=3"));
    assert!(r.ok, "{}", r.message);
    assert!(w.doc.session.as_ref().unwrap().native_plc().cards.is_empty());
    assert_eq!(sym_field(&w, bx, "sym"), "");
    assert!(w.undo());
    assert_eq!(w.doc.session.as_ref().unwrap().native_plc().cards.len(), 1);
}

/// A box from a template already carries its description („Betrieb“). Linked with a free channel, the channel row
/// takes it, also when the box is swapped to the other terminal count; a box mirrored below the wires stays mirrored.
#[test]
fn native_box_text_fills_an_empty_channel() {
    let (mut w, p) = open_copy_a3("native-boxtext");
    let _firma = shared_firm();
    let form = p.dir().join("form.ewd");
    w.doc.save_template(12, &form).expect("Formular aus Blatt 12");
    assert!(exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;steckplatz=0;blatt=990;formular={}", form.display()))).ok);
    let row = w.doc.session.as_ref().unwrap().native_plc().cards[0].channels[0].row;
    let bx = put_lib(&mut w, kxsdk::library::plc::BOX_TWO, 400.0, 500.0);
    let i = w
        .doc
        .session
        .as_ref()
        .unwrap()
        .doc(12)
        .unwrap()
        .objects
        .iter()
        .position(|o| o.raw_kind() == "sTx3" && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(bx))
        .expect("Feld Beschreibung");
    w.doc.session.as_mut().unwrap().set_object_text_slots(12, i, "Betrieb");
    let d = w.doc.session.as_ref().unwrap().doc(12).unwrap();
    let k = d.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(bx)).unwrap();
    let (a, b) = d.group_of(k).unwrap();
    w.view.set_sel_page(12);
    w.set_sel((a..=b).collect::<Vec<usize>>());
    assert!(exec(&mut w, "mod.flip").ok);
    let side = |w: &Workspace, b| kxplant::plc::ewf::box_side(&w.doc.model(12).unwrap(), b);
    assert_eq!(side(&w, bx), Some(-1.0), "mirrored: the box hangs below its terminals");
    let r = exec_arg(&mut w, "plc.link", Some("station=1;steckplatz=0;kanal=E0"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(sym_field(&w, row, "tx3"), "Betrieb");
    assert_eq!(field_text(&w, 990, row, "sTx3"), "Betrieb");
    let nb: kxmodel::PlacementId = sym_field(&w, row, "sym").parse().unwrap();
    assert_eq!(sym_field(&w, nb, "sign"), kxsdk::library::plc::BOX_ONE, "swapped to 1 terminal");
    assert_eq!(side(&w, nb), Some(-1.0), "still mirrored");
    assert_eq!(field_text(&w, 12, nb, "sTx3"), "Betrieb");
    assert_eq!(field_text(&w, 12, nb, "sBez"), "AS1.Slot00.DI00");
}

/// A CPU of the library (e.g. from the template „SPS-Station“) is a station without a card; plugging then draws the
/// card page.
#[test]
fn native_cpu_alone_is_a_station() {
    let (mut w, p) = open_copy_a3("native-cpualone");
    let _firma = shared_firm();
    let form = p.dir().join("form.ewd");
    w.doc.save_template(12, &form).expect("Formular aus Blatt 12");
    kxcore::plc::ensure_symbols_now(&mut w);
    let id = kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
    put_lib(&mut w, &id, 300.0, 600.0);
    let o = plc::overview(&w);
    assert_eq!(o.stations.len(), 1);
    assert_eq!(o.stations[0].head.typ, "PCD2.M4560");
    let r = exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz=2;typ=PCD2.E110;blatt=990;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    let nat = w.doc.session.as_ref().unwrap().native_plc();
    assert_eq!(nat.cards[0].channels[0].address, "AS1.Slot02.DI00");
}

fn sym_pt(w: &Workspace, pg: i64, sym: kxmodel::PlacementId) -> [f64; 2] {
    let d = w.doc.session.as_ref().unwrap().doc(pg).unwrap();
    let v = d.objects.iter().find(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(sym)).and_then(|o| o.raw_nums("pt")).unwrap();
    [v[0], v[1]]
}

fn slot_refs(w: &Workspace) -> Vec<(kxmodel::PlacementId, String)> {
    let p = w.doc.session.as_ref().unwrap().project().unwrap();
    p.symbols()
        .filter(|r| r.get_str("sign").is_some_and(|g| g.trim() == kxsdk::library::plc::SLOT_REF))
        .map(|r| (kxewf::devices::placement_id(kxewf::project::rec_index(r)), r.get_str("sym").unwrap_or_default().trim().to_string()))
        .collect()
}

/// Card reference in the CPU's slot (follows a move, goes on remove), supply rails L+ / M on the card page, channel
/// rows move with the card body.
#[test]
fn native_slot_refs_supply_and_rows_move_with_the_card() {
    let (mut w, p) = open_copy_a3("native-refs");
    let _firma = shared_firm();
    let form = p.dir().join("form.ewd");
    w.doc.save_template(12, &form).expect("Formular aus Blatt 12");
    kxcore::plc::ensure_symbols_now(&mut w);
    let id = kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
    let cpu = put_lib(&mut w, &id, 300.0, 700.0);
    let at = sym_pt(&w, 12, cpu);
    let r = exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;steckplatz=1;blatt=990;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    let card = w.doc.session.as_ref().unwrap().native_plc().cards[0].sym;
    let m = kxcore::plc::module_detail("PCD2.M4560").unwrap();
    // card reference in the field of slot 1, part symbol of the card
    let refs = slot_refs(&w);
    assert_eq!(refs.len(), 1, "{refs:?}");
    assert_eq!(refs[0].1, card.to_string());
    let rel = kxsdk::library::plc::station_slot_ref_at(&m, 1).unwrap();
    assert_eq!(sym_pt(&w, 12, refs[0].0), [at[0] + rel[0], at[1] + rel[1]]);
    assert!(field_text(&w, 12, refs[0].0, "sLge").starts_with("/990"), "{}", field_text(&w, 12, refs[0].0, "sLge"));
    assert_eq!(field_text(&w, 12, refs[0].0, "sTyp"), "PCD2.E110");
    // supply: rails L+ and M with break points, „−“ (terminal 9) down, „L“ (8) to it
    let d = w.doc.session.as_ref().unwrap().doc(990).unwrap();
    let names: Vec<String> = d.objects.iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.text()).map(|t| t.trim().to_string()).collect();
    assert_eq!(names.iter().filter(|n| *n == "L+").count(), 2, "{names:?}");
    assert_eq!(names.iter().filter(|n| *n == "M").count(), 2, "{names:?}");
    let pin9 = d
        .objects
        .iter()
        .find(|o| o.raw_kind() == "sAns" && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(card) && o.text().is_some_and(|t| t.trim() == "9"))
        .and_then(|o| o.raw_nums("pt"))
        .unwrap();
    assert!(
        d.objects.iter().any(|o| o.raw_kind() == "Line" && o.raw_nums("line").is_some_and(|l| (l[0] - pin9[0]).abs() < 0.01 && (l[1] - pin9[1]).abs() < 0.01 && (l[2] - pin9[0]).abs() < 0.01)),
        "Leitung von Klemme 9 senkrecht hinunter"
    );
    // move: the reference goes to slot 3
    let r = exec_arg(&mut w, "plc.module", Some("aktion=umstecken;station=1;steckplatz=1;nach=3"));
    assert!(r.ok, "{}", r.message);
    let refs = slot_refs(&w);
    assert_eq!(refs.len(), 1, "{refs:?}");
    let rel = kxsdk::library::plc::station_slot_ref_at(&m, 3).unwrap();
    assert_eq!(sym_pt(&w, 12, refs[0].0), [at[0] + rel[0], at[1] + rel[1]]);
    // a click on the card body selects the rows too; moving takes them along
    let row = w.doc.session.as_ref().unwrap().native_plc().cards[0].channels[0].row;
    let (cp, rp) = (sym_pt(&w, 990, card), sym_pt(&w, 990, row));
    for k in ["down", "up"] {
        w.input(kxcore::InputEv { kind: k.into(), page: 990, x: cp[0], y: cp[1] - 30.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    }
    let d = w.doc.session.as_ref().unwrap().doc(990).unwrap();
    let row_i = d.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(row)).unwrap();
    assert!(
        w.sel().contains(&row_i),
        "Zeile in der Auswahl: {:?} {:?}",
        w.view.sel_page(),
        w.sel().iter().map(|i| (d.objects[*i].raw_kind(), d.objects[*i].raw_get("kind"), d.objects[*i].raw_int("sym"))).collect::<Vec<_>>()
    );
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=2;dy=0")).ok);
    let (cp2, rp2) = (sym_pt(&w, 990, card), sym_pt(&w, 990, row));
    assert!(cp2[0] > cp[0]);
    assert_eq!(rp2[0] - rp[0], cp2[0] - cp[0]);
    // remove: the reference goes
    let r = exec_arg(&mut w, "plc.module", Some("aktion=entfernen;station=1;steckplatz=3"));
    assert!(r.ok, "{}", r.message);
    let refs = slot_refs(&w);
    assert!(
        refs.is_empty(),
        "{} {refs:?} Karte noch da: {:?} Verweis auf Blatt: {:?}",
        r.message,
        w.doc.session.as_ref().unwrap().project().unwrap().sym(card.as_i64()).is_some(),
        w.doc.session.as_ref().unwrap().doc(12).unwrap().objects.iter().filter(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(refs[0].0)).count()
    );
}

/// Card reference in the holder too: slot 4 is the holder's first after the CPU with 4 slots.
#[test]
fn native_slot_ref_in_the_holder() {
    let (mut w, p) = open_copy_a3("native-holder");
    let _firma = shared_firm();
    let form = p.dir().join("form.ewd");
    w.doc.save_template(12, &form).expect("Formular aus Blatt 12");
    kxcore::plc::ensure_symbols_now(&mut w);
    let lib = kxcore::projdata::company_dir();
    put_lib(&mut w, &kxsdk::library::plc::native_id(&lib, "PCD2.M4560").unwrap(), 300.0, 700.0);
    let holder = put_lib(&mut w, &kxsdk::library::plc::native_id(&lib, "PCD2.C1000").unwrap(), 300.0, 400.0);
    let at = sym_pt(&w, 12, holder);
    let o = plc::overview(&w);
    assert_eq!(o.stations[0].holders, vec!["PCD2.C1000".to_string()]);
    let r = exec_arg(&mut w, "plc.sheet", Some(&format!("typ=PCD2.E110;steckplatz=4;blatt=990;formular={}", form.display())));
    assert!(r.ok, "{}", r.message);
    let refs = slot_refs(&w);
    assert_eq!(refs.len(), 1, "{refs:?}");
    let m = kxcore::plc::module_detail("PCD2.C1000").unwrap();
    let rel = kxsdk::library::plc::station_slot_ref_at(&m, 0).unwrap();
    assert_eq!(sym_pt(&w, 12, refs[0].0), [at[0] + rel[0], at[1] + rel[1]]);
}
