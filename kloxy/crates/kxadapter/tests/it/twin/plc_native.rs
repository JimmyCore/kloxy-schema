//! The PLC in the records of an EWF project: a card (`MMod_D`) with a channel row (`lMod_000`) on its card page and a box
//! (`LAbb_inp`) on another sheet. The twin reads them into its register; the EWF reader reports a sheet that shows an
//! old text and puts the text of the record back.

use kxewf::doc::Obj;
use kxewf::raw::Record;
use kxewf::session::Session;
use kxewf::style::Style;
use kxmodel::edit::Book;
use kxmodel::plcnative::NatChannel;
use kxmodel::{Class, PlacementId, Role};

/// The sample project with every sheet loaded.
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

/// Sets the text of the object of kind `kind` of symbol `sym` on sheet `pg`, past the follow-up.
fn set_page_text(s: &mut Session, pg: i64, sym: PlacementId, kind: &str, t: &str) {
    let doc = s.doc_mut(pg).unwrap();
    let enc = doc.enc;
    doc.objects.iter_mut().find(|o| o.raw_kind() == kind && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(sym)).unwrap().set_text(t, enc);
}

/// The used channel of the card the fixture drew, as the EWF reader reads it.
fn channel(s: &Session, f: &Fixture) -> NatChannel {
    s.native_plc().cards.into_iter().flat_map(|c| c.channels).find(|c| c.row == f.row).expect("the channel row of the card")
}

#[test]
fn a_card_with_its_channel_row_and_box_is_read_from_the_records_into_the_twin() {
    let (p, mut s) = open("plc-native-read");
    let f = fixture(&mut s);
    // the EWF reader: the channel with its address, texts and the box on the other sheet
    assert_eq!(s.kind_label(f.bx), "LAbb_inp");
    let c = channel(&s, &f);
    assert_eq!((c.address.as_str(), c.dp.as_str(), c.text.as_str()), ("AS1.Slot11.DI00", "L01.VE21.SM01", "Störung"));
    let b = c.boxed.as_ref().expect("the box of the channel");
    assert_eq!((b.sym, b.lage.as_str()), (f.bx, format!("{}.2", f.box_page).as_str()));
    assert!(c.stale.is_empty() && b.stale.is_empty(), "box and row show the same");
    let card = s.native_plc().cards.into_iter().find(|k| k.channels.iter().any(|x| x.row == f.row)).unwrap();
    assert_eq!((card.typ.as_str(), card.lage.as_str()), ("PCD2.E165", format!("{}.3", f.card_page).as_str()));
    s.save().unwrap();

    // in the register of the twin the channel row knows its card, the box its row
    let twin = kxadapter::ewf::open_twin(p.path(), None).expect("the twin").project;
    let devs = twin.devices();
    let (r, b) = (devs.placement(f.row).expect("the channel row"), devs.placement(f.bx).expect("the box"));
    let card = devs.placement(r.card.expect("the card of the channel row")).unwrap();
    assert_eq!((card.class, card.role, card.article.as_str(), card.location.as_str()), (Class::PlcModule, Role::Main, "PCD2.E165", format!("{}.3", f.card_page).as_str()));
    assert_eq!((r.class, r.role, b.master), (Class::PlcModule, Role::LinkedPart, Some(f.row)));
    assert_eq!((b.class, b.card, b.location.as_str()), (Class::PlcChannel, None, format!("{}.2", f.box_page).as_str()), "only channel rows name a card");
    let address = r.channel.as_ref().and_then(|ch| ch.address.as_ref()).map(|a| a.value.trim().to_string());
    assert_eq!((address.as_deref(), r.text(1).trim(), r.text(3).trim()), (Some("AS1.Slot11.DI00"), "L01.VE21.SM01", "Störung"));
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
    let c = channel(&s, &f);
    assert_eq!(c.stale, ["Datenpunkt"], "the channel row on the card page");
    assert_eq!(c.boxed.as_ref().unwrap().stale, ["Adresse"], "the box");
    // the data come from the record, not from the old sheet
    assert_eq!(c.dp, "L01.VE21.SM01");
    let shown: usize = [f.bx, f.row].into_iter().map(|p| s.plc_show_sym_texts(p)).sum();
    assert_eq!(shown, 2, "one text per symbol");
    let doc_text = |s: &Session, pg: i64, sym: PlacementId, kind: &str| {
        s.doc(pg).unwrap().objects.iter().find(|o| o.raw_kind() == kind && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(sym)).and_then(|o| o.text()).unwrap_or_default()
    };
    assert_eq!(doc_text(&s, f.box_page, f.bx, "sBez"), "AS1.Slot11.DI00");
    assert_eq!(doc_text(&s, f.card_page, f.row, "sTx1"), "L01.VE21.SM01");
    let c = channel(&s, &f);
    assert!(c.stale.is_empty() && c.boxed.unwrap().stale.is_empty(), "nothing old is left");
}
