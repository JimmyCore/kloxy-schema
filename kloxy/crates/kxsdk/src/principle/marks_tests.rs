//! Data point marks on a real sheet (copy of the sample project).

use super::*;
use crate::testutil::{sample, vendor};
use kxcatalog::{Author, Catalog};
use kxewf::library::SymbolFile;
use kxewf::session::Session;
use kxmodel::library::Library;
use std::collections::{BTreeMap, HashMap};

fn catalog(name: &str) -> (std::path::PathBuf, Catalog) {
    let d = std::env::temp_dir().join(format!("sgpt_dpm_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Catalog::init_with_seed(&d, &Author("test".into())).unwrap();
    (d.clone(), Catalog::open(&d))
}

#[test]
fn marks_follow_the_symbol_and_the_data_points_of_the_aggregate() {
    let (_scratch, dir) = sample("dpmarks");
    let (cdir, cat) = catalog("follow");
    let Some(ty) = cat.types.iter().find(|t| t.code == "PU" && !t.datapoints.is_empty()) else { return };
    let hlk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/HLK-Technik.ewl"));
    let pump = SymbolFile::load(&hlk.find("KTM003").unwrap()).unwrap();
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(102).unwrap();
    let mut doc = s.doc(102).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(80, doc, "Prinzip Datenpunkte").unwrap();
    let r = s.place_symbol(80, &pump, [400.0, 500.0], None).unwrap();
    let sym = {
        let d = s.doc(80).unwrap();
        d.objs(&r).into_iter().find_map(|o| (o.raw_kind() == "Symb").then(|| o.raw_int("sym")).flatten()).map(kxewf::devices::placement_id).unwrap()
    };
    let mut plant = PlantModel::default();
    let id = plant.add_numbered("L01", "PU", "001", "Heizgruppenpumpe", &ty.meta.id, ty.meta.version, BTreeMap::new()).unwrap();

    // the target data points of the aggregate
    let want = wanted(&plant, &cat, "L01.PU01");
    assert!(want.len() >= 2, "a pump type has data points: {want:?}");
    assert!(want.iter().all(|(c, _)| c.len() == 3), "{want:?}");
    assert!(wanted(&plant, &cat, "L01.XX99").is_empty(), "no aggregate, no marks");

    // shown: an oval and a text per data point, below the symbol
    let before = s.doc(80).unwrap().objects.len();
    let marks = create(&mut s, 80, sym, "L01.PU01", &want).unwrap();
    assert_eq!(s.doc(80).unwrap().objects.len(), before + 2 * want.len());
    let ovals = s.doc(80).unwrap().objects.iter().filter(|o| o.raw_kind() == "Oval").count();
    assert_eq!(ovals, want.len());
    assert!(create(&mut s, 80, sym, "L01.PU01", &[]).is_err());

    // nothing changed: nothing to do
    let mut list = vec![marks.clone()];
    let mut by: HashMap<String, Vec<(String, String)>> = HashMap::new();
    by.insert("L01.PU01".into(), want.clone());
    assert_eq!(follow(&mut s, &mut list, &by), FollowReport::default());
    assert_eq!(s.doc(80).unwrap().objects.len(), before + 2 * want.len());

    // the symbol moves: the marks move with it
    let group: Vec<usize> = {
        let d = s.doc(80).unwrap();
        let (a, b) = d.group_of(d.objects.iter().position(|o| o.raw_kind() == "Symb").unwrap()).unwrap();
        (a..=b).collect()
    };
    let oval_before = s.doc(80).unwrap().objects.iter().find(|o| o.raw_kind() == "Oval").unwrap().raw_nums("rect").unwrap();
    s.move_objects_slots(80, &group, 50.0, -30.0);
    let rep = follow(&mut s, &mut list, &by);
    assert_eq!(rep.changed, 1, "{rep:?}");
    let oval_after = s.doc(80).unwrap().objects.iter().find(|o| o.raw_kind() == "Oval").unwrap().raw_nums("rect").unwrap();
    assert!((oval_after[0] - oval_before[0] - 50.0).abs() < 0.2 && (oval_after[1] - oval_before[1] + 30.0).abs() < 0.2, "{oval_before:?} → {oval_after:?}");
    assert_eq!(follow(&mut s, &mut list, &by), FollowReport::default(), "second run: nothing");

    // the data points change (a new one): the group is made again in order
    by.insert("L01.PU01".into(), {
        let mut v = want.clone();
        v.push(("Y09".into(), "Neu".into()));
        v
    });
    let rep = follow(&mut s, &mut list, &by);
    assert_eq!(rep.changed, 1);
    assert_eq!(list[0].codes.len(), want.len() + 1);
    assert_eq!(s.doc(80).unwrap().objects.iter().filter(|o| o.raw_kind() == "Oval").count(), want.len() + 1, "made again, not added to the old ones");

    // a turned symbol has another frame: the marks are made again around it, not given up
    let sym_idx = s.doc(80).unwrap().objects.iter().position(|o| o.raw_kind() == "Symb").unwrap();
    let sym_id = kxmodel::ElementId::from_u32(s.doc(80).unwrap().ids()[sym_idx]);
    let turned = s.rotate_symbols(80, &[sym_id], kxmodel::transform::Transform::Rot90);
    assert!(turned > 0, "the pump could be turned");
    {
        let (_, frame_now) = crate::principle::label::symb_geometry(&s, 80, sym).unwrap();
        let rep = follow(&mut s, &mut list, &by);
        assert!(rep.notes.is_empty(), "no note: {rep:?}");
        assert_eq!(list.len(), 1, "still followed");
        let oval = s.doc(80).unwrap().objects.iter().find(|o| o.raw_kind() == "Oval").unwrap().raw_nums("rect").unwrap();
        assert!(oval[1] < frame_now[1], "the marks stand below the turned frame: {oval:?} / {frame_now:?}");
        assert_eq!(follow(&mut s, &mut list, &by), FollowReport::default(), "and stay there");
    }

    // hidden: all objects of the group go
    let n = remove(&mut s, &list[0]);
    assert_eq!(n, 2 * (want.len() + 1));
    assert_eq!(s.doc(80).unwrap().objects.iter().filter(|o| o.raw_kind() == "Oval").count(), 0);

    // a mark deleted by hand stops the following, with a note
    let marks2 = create(&mut s, 80, sym, "L01.PU01", &want).unwrap();
    let first = s.doc(80).unwrap().objects.iter().position(|o| o.raw_kind() == "Oval").unwrap();
    s.delete_objects_slots(80, &[first]);
    let mut list2 = vec![marks2];
    let rep = follow(&mut s, &mut list2, &by);
    assert!(list2.is_empty() && rep.notes.iter().any(|n| n.contains("nicht mehr nachgeführt")), "{rep:?}");
    let _ = (id, std::fs::remove_dir_all(cdir));
}
