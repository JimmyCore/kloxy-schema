//! The cabinet records of a project: they come into the kloxy copy of an EWF project, go from there into a new EWF project
//! and read the same, and the earlier project file shape has none.

use super::open;
use kxadapter::ewf as convert;
use kxewf::library::{Library, SymbolFile};
use kxmodel::edit::{Edit, FormDef, Schematic, SymbolBody};
use kxmodel::{CabType, CabinetEdit, Role};
use std::sync::Arc;

const SHEET: i64 = 102;
const PLACE: &str = "TZ01";
const VIEW: i64 = 110;
const FORM: &str = "MacSchema_Data/Formulare/A3-Formular_1.ewp";

/// Gives the first eight main and part devices of the sheet an article of one of three types, and the types their sizes.
fn dimension(s: &mut dyn Schematic) {
    let sheet = s.open_sheet(SHEET).expect("the sheet");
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
    assert_eq!(picks.len(), 8);
    for (n, device) in picks.into_iter().enumerate() {
        s.apply(&Edit::SetArticle { sheet, device, article: format!("TYP-{}", n % 3) }).expect("article");
    }
    for (n, width) in [18.0, 36.0, 45.0].into_iter().enumerate() {
        s.apply_cabinet(&CabinetEdit::SetType { typ: CabType { typ: format!("TYP-{n}"), width, height: 80.0, mounting: String::new(), picture: None } }).expect("type");
    }
}

#[test]
fn a_cabinet_view_comes_into_the_kloxy_copy_and_goes_into_a_new_ewf_project_unchanged() {
    let (mut s, p) = open("cabinet-record");
    let form_path = kxtest::vendor(FORM);
    let form = Arc::new(FormDef { name: "A3-Formular_1.ewp".into(), body: SymbolBody::Ewf(std::fs::read(&form_path).expect("the form")) });
    let lib = kxtest::vendor("MacSchema_Data/Symbols.ewl");
    s.symbol_lookup = Some(Arc::new(move |id: &str| Library::open(&lib).find(id).and_then(|f| SymbolFile::load(&f).ok())));
    assert!(convert::to_kloxy(&mut s).data.project.cabinets.is_none(), "the sample has no cabinet");
    dimension(&mut s);
    let housing = Library::open(&kxtest::vendor("MacSchema_Data/Symbols.ewl")).find("ESA003").and_then(|f| SymbolFile::load(&f).ok()).expect("the housing");
    let made = kxadapter::ewf::add_view(&mut s, VIEW, &form, "Schrank", PLACE, &kxadapter::ewf::definition_of(&housing).unwrap()).expect("the view");
    assert_eq!(made.added.len(), 8);
    let rails = kxsdk::api::cabinet::rails(&mut s, PLACE).expect("rails");

    // into the kloxy copy: the view with its list, the types, and the housing as a placement
    let c = convert::to_kloxy(&mut s);
    let cabs = c.data.project.cabinets.clone().expect("the record");
    assert_eq!((cabs.views.len(), cabs.views[0].place.as_str(), cabs.views[0].list.len()), (1, PLACE, s.cabinets().views[0].list.len()));
    assert_eq!(cabs.types.iter().map(|t| (t.typ.as_str(), t.width)).collect::<Vec<_>>(), vec![("TYP-0", 18.0), ("TYP-1", 36.0), ("TYP-2", 45.0)]);
    assert!(c.data.placements.iter().any(|x| x.id == cabs.views[0].housing.as_i64()), "the housing is a placement of the data");

    // into a new EWF project and read again: the same devices on the same rails, the same sizes (a terminal strip arrives
    // without the parts that have no main symbol there, so its width is not compared)
    let target = p.dir().join("Cabinet.ewf");
    let (mut back, report) = convert::to_ewf(&c.data, &c.sheets, p.path(), &form_path, &target).expect("written");
    assert!(!report.notes.iter().any(|n| n.contains("Schaltschrank") || n.contains("Arbeitsfeld") || n.contains("Gerätetext")), "{:?}", report.notes);
    assert_eq!(kxsdk::api::cabinet::places(&mut back), vec![PLACE.to_string()]);
    let again = kxsdk::api::cabinet::rails(&mut back, PLACE).expect("rails of the new project");
    let tags = |r: &[kxmodel::CabRail]| r.iter().map(|r| r.groups.iter().map(|g| (g.tag.clone(), g.typ.clone())).collect::<Vec<_>>()).collect::<Vec<_>>();
    assert_eq!(tags(&again), tags(&rails));
    assert_eq!(back.cabinets().types, s.cabinets().types);
    assert_eq!(kxsdk::api::cabinet::page_of(&mut back, PLACE), kxsdk::api::cabinet::page_of(&mut s, PLACE));
}

#[test]
fn the_sizes_of_a_type_and_a_refused_view_go_through_the_store_and_undo_takes_them_back() {
    use kxmodel::edit::{Book, History, Undo};
    let (mut s, p) = open("cabinet-undo");
    let c = convert::to_kloxy(&mut s);
    let mut folder = kxkxp::Folder::create(&p.dir().join("copy.kxs"), c.data);
    for f in c.sheets {
        folder.put_sheet(f);
    }
    let mut k = kxkxp::store::Project::new(folder);
    assert!(k.cabinets().is_none());
    let typ = |width: f64| CabType { typ: "KA".into(), width, height: 90.0, mounting: String::new(), picture: None };
    let mark = k.mark();
    k.apply_cabinet(&CabinetEdit::SetType { typ: typ(17.5) }).expect("a size");
    k.apply_cabinet(&CabinetEdit::SetType { typ: typ(35.0) }).expect("another size of the same type");
    assert_eq!(k.cabinets().map(|c| c.types.clone()), Some(vec![typ(35.0)]));
    let step = k.since(&mark);
    assert_eq!(step.revert(&mut k), 0);
    assert!(k.cabinets().is_none());
    assert_eq!(step.apply(&mut k), 0);
    assert_eq!(k.cabinets().map(|c| c.types.clone()), Some(vec![typ(35.0)]));
    // somebody else changed the sizes since: the step does not overwrite that, and counts it
    k.apply_cabinet(&CabinetEdit::SetType { typ: typ(70.0) }).unwrap();
    assert_eq!(step.revert(&mut k), 1);
    assert_eq!(k.cabinets().map(|c| c.types[0].width), Some(70.0));
    // a view whose housing stands on no sheet is refused and changes nothing
    let rec = kxmodel::CabinetRec { place: "9Z9".into(), housing: kxmodel::PlacementId::from_i64(99_999), at: [0.0, 0.0], frame: [0.0; 4], scale: 0.8, comps: vec![], list: vec![] };
    let before = k.cabinets().cloned();
    assert!(k.apply_cabinet(&CabinetEdit::Add { rec }).is_err());
    assert_eq!(k.cabinets().cloned(), before);
}
