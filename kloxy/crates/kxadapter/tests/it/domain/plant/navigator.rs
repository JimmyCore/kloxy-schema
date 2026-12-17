//! The device navigator on a real sheet (copy of a sample project).

use super::super::{sample, vendor};
use kxewf::library::SymbolFile;
use kxewf::session::Session;
use kxmodel::articles::Article;
use kxmodel::chantext::{AksRule, ChanReport};
use kxmodel::edit::{Book, Edit, FormDef, Store, SymbolBody};
use kxmodel::library::Library;
use kxmodel::{CabSlot, CabType, CabinetEdit, PlacementId, Role};
use kxsdk::api::plant::aggregates::PlantModel;
use kxsdk::api::plant::navigator::{build_from, cabinet_in, counts, group_by_anlage, CabRef, DevRef, NavFilter, NavRow, NavSource};
use kxsdk::api::principle::label::{create, starter_template, values_for};
use std::collections::BTreeMap as Map;
use std::sync::Arc;

/// The rows of the project in an EWF session.
fn build(s: &Session, plant: &PlantModel, chan: &ChanReport, articles: &[Article]) -> Vec<NavRow> {
    let (ix, devs) = (s.index(), s.devices());
    let src = NavSource {
        index: &ix,
        devices: &devs,
        tag_of: Box::new(|sym, page| s.tag_of(sym, page)),
        cabinet_listing: Box::new(|sym| s.cabinet_listing(sym)),
        page_place: Box::new(|page| s.page_settings(page).map(|ps| ps.ort)),
    };
    build_from(&src, plant, chan, articles)
}

/// The cabinet of a device in an EWF session.
fn cabinet_of(s: &Session, sym: kxmodel::PlacementId) -> Option<CabRef> {
    let (ix, devs) = (s.index(), s.devices());
    let src = NavSource {
        index: &ix,
        devices: &devs,
        tag_of: Box::new(|sym, page| s.tag_of(sym, page)),
        cabinet_listing: Box::new(|sym| s.cabinet_listing(sym)),
        page_place: Box::new(|page| s.page_settings(page).map(|ps| ps.ort)),
    };
    cabinet_in(&src, sym)
}

#[test]
fn rows_show_where_a_device_is_represented_and_what_is_missing() {
    let (_scratch, dir) = sample("devnav");
    let hlk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    let elk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/Elektrotechnik.ewl"));
    let load = |l: &Library, id: &str| SymbolFile::load(&l.find(id).unwrap()).unwrap();
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(102).unwrap();
    let mut doc = s.doc(102).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(50, doc, "Navigator").unwrap();
    // the electrical sensor L01.TF21 with an article, wired to an I/O box with a data point text
    let r = s.place_symbol(50, &load(&elk, "ETR016"), [400.0, 400.0], None).unwrap();
    let (sp, st, sty) = {
        let d = s.doc(50).unwrap();
        let pins: Vec<[f64; 2]> = d.objs(&r).into_iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt")).map(|v| [v[0], v[1]]).collect();
        let find = |k: &str| r.iter().copied().find(|i| d.obj(*i).unwrap().raw_kind() == k).unwrap();
        (pins, find("sTx1"), find("sTyp"))
    };
    s.set_object_text(50, st, "L01.TF21");
    s.set_object_text(50, sty, "NTC10");
    let rb = s.place_symbol(50, &load(&elk, "ETD013"), [400.0, 800.0], None).unwrap();
    let (bp, btx) = {
        let d = s.doc(50).unwrap();
        let o = d.objs(&rb).into_iter().find(|o| o.raw_kind() == "sAns").unwrap();
        (o.raw_nums("pt").unwrap(), rb.iter().copied().find(|i| d.obj(*i).unwrap().raw_kind() == "sTx1").unwrap())
    };
    s.set_object_text(50, btx, "L01.TF21.MW01");
    let top = sp.iter().copied().fold(sp[0], |a, b| if b[1] > a[1] { b } else { a });
    let style = kxewf::session::default_line_style();
    s.add_line(50, [bp[0], bp[1]], [bp[0], top[1] + 60.0], &style).unwrap();
    s.add_line(50, [bp[0], top[1] + 60.0], [top[0], top[1] + 60.0], &style).unwrap();
    s.add_line(50, [top[0], top[1] + 60.0], top, &style).unwrap();
    // the pump of the diagram with a text group for L01.PU01
    let rp = s.place_symbol(50, &load(&hlk, "KTM003"), [200.0, 600.0], None).unwrap();
    let pump = {
        let d = s.doc(50).unwrap();
        d.objs(&rp).into_iter().find_map(|o| (o.raw_kind() == "Symb").then(|| o.raw_int("sym")).flatten()).map(kxewf::devices::placement_id).unwrap()
    };
    let mut plant = PlantModel::default();
    plant.add_numbered("L01", "PU", "001", "Heizgruppenpumpe", "", 0, Map::new()).unwrap();
    plant.add_numbered("L01", "TF", "021", "Vorlauffühler", "", 0, Map::new()).unwrap();
    let ve = plant.add_numbered("L01", "VE", "001", "Ventilator", "", 0, Map::new()).unwrap();
    plant.get_mut(ve).unwrap().product_id = Some("prod.x-y".into());
    let articles = vec![Article { group: "RNTC".into(), typ: "NTC10".into(), name: "Fühler NTC 10k".into(), maker: "Siemens".into(), fields: vec![] }];
    let pot = s.potentials().unwrap();
    let chan = s.channel_report_with(&pot, &AksRule::default());
    let vals = values_for(&s, &plant, &chan, &articles, "L01.PU01");
    plant.princ_labels.push(create(&mut s, 50, pump, "L01.PU01", &starter_template(), &vals).unwrap());

    let pot = s.potentials().unwrap();
    let chan = s.channel_report_with(&pot, &AksRule::default());
    let rows = build(&s, &plant, &chan, &articles);
    let by = |aks: &str| rows.iter().find(|r| r.aks == aks).unwrap_or_else(|| panic!("no row {aks}: {:?}", rows.iter().map(|r| r.label()).collect::<Vec<_>>()));

    // the sensor: electrical, one channel, an article the data know; no symbol in the diagram
    let tf = by("L01.TF21");
    assert!(tf.has_electrical() && !tf.has_principle(), "{tf:?}");
    assert_eq!(tf.title, "Vorlauffühler");
    assert_eq!(tf.article.as_deref(), Some("NTC10"));
    assert!(tf.article_known);
    assert_eq!(tf.channels.len(), 1);
    assert_eq!(tf.channels[0].text, "L01.TF21.MW01");
    assert!(tf.electrical[0].tag.starts_with('-'), "{:?}", tf.electrical[0]);
    // the pump: only the text group at the principle symbol
    let pu = by("L01.PU01");
    assert!(pu.has_principle() && !pu.has_electrical() && !pu.has_channel() && !pu.has_article());
    assert_eq!(pu.principle[0].sym, pump);
    // an aggregate nobody uses yet comes last, without AKS
    let last = rows.last().unwrap();
    assert!(last.aks.is_empty() && last.title.starts_with("VE001"), "{last:?}");
    assert!(rows.iter().filter(|r| r.aks.is_empty()).count() == 1);
    // the rows by plant: the aggregate without a device is in its plant as well
    let g = group_by_anlage(&rows);
    assert_eq!(g.len(), 1, "{g:?}");
    assert_eq!(g[0].0, "L01");
    assert_eq!(g[0].1.len(), rows.len());
    assert!(by("L01.TF21").incomplete() && by("L01.PU01").incomplete());
    // a free aggregate proposes the AKS a new device gets, and that AKS finds the aggregate again
    assert_eq!(last.suggest, "L01.VE001");
    assert_eq!(last.product.as_deref(), Some("prod.x-y"));
    assert!(by("L01.TF21").product.is_none());
    assert_eq!(last.target_aks(), Some("L01.VE001"));
    assert_eq!(by("L01.TF21").target_aks(), Some("L01.TF21"));
    assert!(kxsdk::api::principle::label::aggregate_for(&plant, &last.suggest).is_some());
    // the filters and the counts
    assert!(NavFilter::NoPrinciple.keeps(tf) && !NavFilter::NoPrinciple.keeps(pu));
    assert!(NavFilter::NoElectrical.keeps(pu) && !NavFilter::NoElectrical.keeps(tf));
    assert!(NavFilter::NoChannel.keeps(pu) && !NavFilter::NoChannel.keeps(tf));
    assert!(!NavFilter::NoArticle.keeps(pu), "no article is expected where there is no electrical device");
    // The hall also has two field sensors without an article or a principle symbol in this model.
    let (n, no_p, no_e, no_a) = counts(&rows);
    assert_eq!((n, no_p, no_e, no_a), (5, 4, 2, 2), "{rows:#?}");
    // an unknown article type is shown, but not as known
    let mut a2 = articles.clone();
    a2[0].typ = "ANDERS".into();
    let rows2 = build(&s, &plant, &chan, &a2);
    let tf2 = rows2.iter().find(|r| r.aks == "L01.TF21").unwrap();
    assert!(tf2.has_article() && !tf2.article_known);
}

/// Gives eight devices of sheet 102 a dimensioned article and adds a cabinet view of the place TZ01 on a new sheet;
/// gives the place.
fn with_cabinet(s: &mut Session) -> String {
    const PLACE: &str = "TZ01";
    let lib = kxtest::vendor("MacSchema_Data/Symbols.ewl");
    let lookup = lib.clone();
    s.symbol_lookup = Some(Arc::new(move |id: &str| Library::open(&lookup).find(id).and_then(|f| SymbolFile::load(&f).ok())));
    let sheet = s.open_sheet(102).expect("sheet 102");
    let devs = s.devices();
    let picks: Vec<_> = s
        .sheet(sheet)
        .expect("the model")
        .devices
        .iter()
        .filter(|d| d.placement.and_then(|p| devs.placement(p)).is_some_and(|i| matches!(i.role, Role::Main | Role::Part)))
        .take(8)
        .map(|d| d.id)
        .collect();
    for (n, device) in picks.into_iter().enumerate() {
        s.apply(&Edit::SetArticle { sheet, device, article: format!("TYP-{}", n % 3) }).expect("article");
    }
    for (n, width) in [18.0, 36.0, 45.0].into_iter().enumerate() {
        s.apply_cabinet(&CabinetEdit::SetType { typ: CabType { typ: format!("TYP-{n}"), width, height: 80.0, mounting: String::new(), picture: None } }).expect("type");
    }
    let form_path = kxtest::vendor("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    let form = Arc::new(FormDef { name: "A3-Formular_1.ewp".into(), body: SymbolBody::Ewf(std::fs::read(&form_path).expect("the form")) });
    let housing = Library::open(&lib).find("ESA003").and_then(|f| SymbolFile::load(&f).ok()).expect("the housing");
    kxadapter::ewf::add_view(s, 110, &form, "Schrank", PLACE, &kxadapter::ewf::definition_of(&housing).unwrap()).expect("the view");
    PLACE.to_string()
}

#[test]
fn cabinet_mark_follows_the_cabinet_list() {
    let (_scratch, dir) = sample("devnav_cab");
    let mut s = Session::open(&dir).unwrap();
    for (n, _) in s.page_list() {
        s.ensure_loaded(n).unwrap();
    }
    let ort = with_cabinet(&mut s);
    // the devices of the cabinet list are in the cabinet
    let listed: Vec<kxmodel::PlacementId> = s.cabinets().view(&ort).expect("the view").list.iter().filter_map(|c| if let CabSlot::Device(p) = c { Some(*p) } else { None }).collect();
    assert!(!listed.is_empty());
    let mut found = 0;
    for id in &listed {
        if let Some(c) = cabinet_of(&s, *id) {
            assert!(c.listed && c.view.is_some(), "{c:?}");
            found += 1;
        }
    }
    assert!(found > 0, "no device of the list has an Ort of its own");
    // a device of the project that is not in the list is not listed
    let other = s.devices().placements().iter().map(|p| p.id).find(|i| !listed.contains(i) && cabinet_of(&s, *i).is_some_and(|c| c.ort == ort));
    if let Some(o) = other {
        let c = cabinet_of(&s, o).unwrap();
        assert!(!c.listed || c.sym != o);
    }
    // a row is expected in the cabinet only when the Ort has a view; "no cabinet" shows only then
    let row = NavRow {
        cabinet: vec![CabRef { sym: PlacementId::from_i64(1), ort: "X".into(), view: None, listed: false }],
        electrical: vec![DevRef { page: 1, sym: PlacementId::from_i64(1), tag: String::new() }],
        ..Default::default()
    };
    assert!(!row.cabinet_expected() && !NavFilter::NoCabinet.keeps(&row));
    let row2 = NavRow { cabinet: vec![CabRef { sym: PlacementId::from_i64(1), ort: "X".into(), view: Some((2, kxmodel::ElementId::from_u32(1))), listed: false }], ..row };
    assert!(row2.cabinet_expected() && NavFilter::NoCabinet.keeps(&row2) && !row2.has_cabinet());
}
