//! The PLC in the records of an EWF project: a card (`MMod_D`) with a channel row (`lMod_000`) on its card page and a box
//! (`LAbb_inp`) on another sheet, read as the directory, the station overview and the texts that are out of date.

use kxewf::doc::Obj;
use kxewf::raw::Record;
use kxewf::session::Session;
use kxewf::style::Style;
use kxmodel::{Class, PlacementId, PlcRecord, Role};
use kxplant::plc::native::{derive_with, Derived};
use kxplant::plc::view::{overview, PlcOverview};
use kxplc::Catalog;

/// The sample project with its first two sheets loaded.
fn open(tag: &str) -> (kxtest::Projekt, Session) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    (p, s)
}

struct Fixture {
    row: PlacementId,
    bx: PlacementId,
    card_page: i64,
    box_page: i64,
}

/// A card page as in a real schematic, built by hand: CPU PCD2.M4560 with holder C2000, card PCD2.E165 with channel row
/// E0 on the first sheet and its box on the second.
fn fixture(s: &mut Session) -> Fixture {
    let pages = s.page_nums();
    let (cp, bp) = (pages[0], pages[1]);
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
    let group = |s: &mut Session, pg: i64, id: i64, partner: i64, kind: &str, at: [f64; 2], lage: &str| {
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
    Fixture { row: kxewf::devices::placement_id(row), bx: kxewf::devices::placement_id(bx), card_page: cp, box_page: bp }
}

fn station_overview(s: &Session) -> PlcOverview {
    let cat = Catalog::bundled();
    let devs = s.devices();
    let d: Derived = derive_with(&devs, &s.native_plc(), cat, &PlcRecord::default(), &[]);
    overview(&devs, vec![], &d, &[], false, cat, None)
}

/// Sets the text of the object of kind `kind` of symbol `sym` on sheet `pg`, past the follow-up.
fn set_page_text(s: &mut Session, pg: i64, sym: PlacementId, kind: &str, t: &str) {
    let doc = s.doc_mut(pg).unwrap();
    let enc = doc.enc;
    doc.objects.iter_mut().find(|o| o.raw_kind() == kind && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(sym)).unwrap().set_text(t, enc);
}

#[test]
fn a_card_with_its_channel_row_and_box_is_read_from_the_records() {
    let (_p, mut s) = open("plc-native-read");
    let f = fixture(&mut s);
    // in the directory the channel row knows its card, the box its row
    let devs = s.devices();
    let (r, b) = (devs.placement(f.row).unwrap(), devs.placement(f.bx).unwrap());
    let card = devs.placement(r.card.expect("the card of the channel row")).unwrap();
    assert_eq!((card.class, card.role, card.article.as_str()), (Class::PlcModule, Role::Main, "PCD2.E165"));
    assert_eq!((r.class, r.role, b.master), (Class::PlcModule, Role::LinkedPart, Some(f.row)));
    assert_eq!((b.class, b.card), (Class::PlcChannel, None), "only channel rows name a card");
    assert_eq!(s.kind_label(f.bx), "LAbb_inp");
    // the station comes from the address of the channels
    let o = station_overview(&s);
    // the sample has a station of its own on a later sheet: the one drawn here comes first
    let st = o.stations.iter().find(|x| x.id == 1).expect("station AS1");
    assert_eq!(st.head.typ, "PCD2.M4560");
    assert_eq!(st.holders, vec!["PCD2.C2000".to_string()]);
    let m = st.slots.iter().find(|x| x.slot == 11).and_then(|x| x.module.as_ref()).expect("the card in slot 11");
    assert_eq!(m.info.typ, "PCD2.E165");
    assert_eq!(m.drawn, format!("{}.3", f.card_page));
    let e0 = m.channels.iter().find(|c| !c.uses.is_empty()).expect("the used channel");
    assert_eq!((e0.uses[0].dp.as_str(), e0.uses[0].text.as_str()), ("L01.VE21.SM01", "Störung"));
    assert_eq!(e0.drawn, format!("{}.2", f.box_page));
    assert!(!o.findings.iter().any(|x| x.code == "PLC030"), "box and row show the same");
}

/// As in a real schematic: the `Sym` record (shared by channel row and box) is new, a sheet still shows the old text.
/// Reported per sheet; showing the record's text puts it onto the sheet.
#[test]
fn a_sheet_that_shows_an_old_text_is_reported_and_takes_the_text_of_the_record() {
    let (_p, mut s) = open("plc-native-stale");
    let f = fixture(&mut s);
    // the box shows an old address, the card page an old data point
    set_page_text(&mut s, f.box_page, f.bx, "sBez", "AS2.Slot08.DI00");
    set_page_text(&mut s, f.card_page, f.row, "sTx1", "A01.TF01.MW01");
    let o = station_overview(&s);
    let msgs: Vec<&str> = o.findings.iter().filter(|x| x.code == "PLC030").map(|x| x.message.as_str()).collect();
    assert_eq!(msgs.len(), 2, "{msgs:?}");
    assert!(msgs.iter().any(|m| m.starts_with("Box") && m.contains("Adresse")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.starts_with("Kanalzeile") && m.contains("Datenpunkt")), "{msgs:?}");
    // the data come from the record, not from the old sheet
    let st = o.stations.iter().find(|x| x.id == 1).expect("station AS1");
    let e0 = st.slots.iter().find(|x| x.slot == 11).and_then(|x| x.module.as_ref()).unwrap().channels.iter().find(|c| !c.uses.is_empty()).unwrap();
    assert_eq!(e0.uses[0].dp, "L01.VE21.SM01");
    let shown: usize = [f.bx, f.row].into_iter().map(|p| s.plc_show_sym_texts(p)).sum();
    assert_eq!(shown, 2, "one text per symbol");
    let doc_text = |s: &Session, pg: i64, sym: PlacementId, kind: &str| {
        s.doc(pg).unwrap().objects.iter().find(|o| o.raw_kind() == kind && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(sym)).and_then(|o| o.text()).unwrap_or_default()
    };
    assert_eq!(doc_text(&s, f.box_page, f.bx, "sBez"), "AS1.Slot11.DI00");
    assert_eq!(doc_text(&s, f.card_page, f.row, "sTx1"), "L01.VE21.SM01");
    assert!(!station_overview(&s).findings.iter().any(|x| x.code == "PLC030"));
}
