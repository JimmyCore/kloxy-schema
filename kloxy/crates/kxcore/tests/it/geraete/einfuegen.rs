//! Extending a plant in the middle: a terminal placed between two terminals of its strip takes the next free number or
//! an intermediate one, as the company standard says; no existing number changes.

use kxcore::Workspace;
use kxewf::library::SymbolFile;
use kxmodel::placing::TerminalInsert;
use kxmodel::{Class, DeviceId, PlacementId, Role};
use std::collections::BTreeMap;

/// Pins of every terminal placement of the project.
fn numbers(w: &mut Workspace) -> BTreeMap<PlacementId, Vec<String>> {
    let s = w.doc.session.as_mut().unwrap();
    s.devices().placements().iter().filter(|p| p.class == Class::Terminal).map(|p| (p.id, p.pins.clone())).collect()
}

/// Two neighbouring part terminals of one strip in one row: page, strip and the place between them.
fn gap(w: &mut Workspace) -> (i64, DeviceId, [f64; 2]) {
    let s = w.doc.session.as_mut().unwrap();
    let pages: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    for page in pages {
        let m = s.model(page).unwrap();
        let devs = s.devices();
        let mut rows: BTreeMap<(i64, i64), Vec<f64>> = BTreeMap::new();
        for d in m.devices.iter().filter(|d| d.class == Class::Terminal && d.role == Role::Part) {
            let Some(info) = d.placement.and_then(|p| devs.placement(p)) else { continue };
            let Some(dev) = info.device else { continue };
            rows.entry((dev.as_i64(), d.at[1].round() as i64)).or_default().push(d.at[0]);
        }
        for ((dev, y), mut row) in rows {
            row.sort_by(f64::total_cmp);
            if let Some(pair) = row.windows(2).find(|p| p[1] - p[0] >= 10.0) {
                return (page, DeviceId::from_i64(dev), [(pair[0] + pair[1]) / 2.0, y as f64]);
            }
        }
    }
    panic!("no strip with two part terminals in a row");
}

/// Places the terminal symbol `id` at `at` and gives its terminal number.
fn place(w: &mut Workspace, page: i64, id: &str, at: [f64; 2]) -> String {
    let path = w.doc.book.libraries().iter().find_map(|l| l.find(id)).unwrap_or_else(|| panic!("symbol {id}"));
    let sym = SymbolFile::load(&path).unwrap();
    let s = w.doc.session.as_mut().unwrap();
    let new = s.place_symbol(page, &sym, at, None).unwrap();
    let m = s.model(page).unwrap();
    let d = m.devices.iter().find(|d| new.contains(&d.symbol)).expect("the new terminal");
    d.pins.first().map(|p| p.name.clone()).unwrap_or_default()
}

#[test]
fn a_terminal_placed_between_others_changes_no_number_and_follows_the_company_rule() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("einfuegen");
    let company = p.firma();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&company);
    let terminals: Vec<_> = kxsdk::library::electrical::groups().into_iter().filter(|g| g.code == "X").collect();
    let elektro = kxewf::symwrite::write_library(&company.join("Symbole"), "Firma Elektro", ("FE", "Firma Elektro"), &terminals).unwrap();
    let mut w = Workspace::open_ewf(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.doc.book = kxcore::symbols::SymbolBook::load(&[elektro]);
    let (page, strip, at) = gap(&mut w);
    let sym = "FEX002";
    let before = numbers(&mut w);
    let highest = before.values().flatten().filter_map(|n| n.parse::<i64>().ok()).max().unwrap();

    // default: the next free number of the strip
    let n = place(&mut w, page, sym, at);
    let next = kxmodel::placing::next_terminal_number(&w.doc.session.as_mut().unwrap().devices(), strip);
    assert_eq!(n.parse::<i64>().ok(), Some(next - 1), "next free number, got {n}");
    let after = numbers(&mut w);
    assert!(before.iter().all(|(id, pins)| after.get(id) == Some(pins)), "no existing number changed");
    assert!(highest > 0);

    // the company wants intermediate numbers: the next one in the same gap goes after its left neighbour
    let mut std = w.doc.std_get().standard;
    std.terminal_insert = Some(TerminalInsert::Between);
    w.doc.std_save(std, "Zwischennummern").unwrap();
    let at2 = [at[0] - 2.5, at[1]];
    let n2 = place(&mut w, page, sym, at2);
    assert!(n2.contains('.'), "intermediate number, got {n2}");
    let after2 = numbers(&mut w);
    assert!(after.iter().all(|(id, pins)| after2.get(id) == Some(pins)), "no existing number changed");

    // a project opened later follows the saved standard
    let w2 = Workspace::open_ewf(p.path());
    assert_eq!(w2.doc.session.as_ref().unwrap().terminal_insert, TerminalInsert::Between);
}

#[test]
fn a_dashed_frame_names_the_device_once_and_follows_a_rename() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("umrahmen");
    let mut w = Workspace::open_ewf(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let (page, strip, at) = gap(&mut w);
    let s = w.doc.session.as_ref().unwrap();
    let m = s.model(page).unwrap();
    let devs = s.devices();
    let row: Vec<_> = m.devices.iter().filter(|d| (d.at[1] - at[1]).abs() <= 1.0 && d.placement.and_then(|p| devs.device_of(p)).map(|d| d.id) == Some(strip)).map(|d| d.symbol).collect();
    let main = m.devices.iter().find(|d| d.role == Role::Main && d.placement.and_then(|p| devs.device_of(p)).map(|d| d.id) == Some(strip)).map(|d| d.symbol);
    let tag = devs.device(strip).unwrap().tag.clone();
    let before = w.doc.page_bytes(page).0;

    w.select_ids(page, row.clone());
    let r = kxcore::exec(&mut w, "dev.frame");
    assert!(r.ok, "{}", r.message);
    let s = w.doc.session.as_ref().unwrap();
    let m = s.model(page).unwrap();
    let new = w.sel_ids();
    assert!(new.len() >= 2, "frame and name are selected: {new:?}");
    let name = m.device_of(new[1]).expect("the name is a view");
    assert_eq!(s.devices().device_of(name.placement.unwrap()).map(|d| d.id), Some(strip), "linked to the strip");
    assert!(name.tag().ends_with(tag.trim_start_matches('-')), "{} shows {tag}", name.tag());
    assert!(name.pins.is_empty());
    let f = m.extent(new[0]).unwrap();
    assert!(row.iter().all(|v| m.extent(*v).is_some_and(|e| e[0] > f[0] && e[1] > f[1] && e[2] < f[2] && e[3] < f[3])), "the frame encloses the views");
    assert!(!w.doc.loose_marks(page).iter().any(|e| Some(*e) == m.extent(name.symbol)), "the name is no loose symbol");

    // renaming the device renames the name at the frame
    if let Some(main) = main {
        w.doc.checkpoint();
        let s = w.doc.session.as_mut().unwrap();
        kxsdk::ops::apply(s, page, |sheet| kxmodel::edit::Edit::RenameDevice { sheet, device: main, tag: "X77".into() }).unwrap();
        let m = s.model(page).unwrap();
        assert!(m.device_of(new[1]).unwrap().tag().ends_with("X77"), "{}", m.device_of(new[1]).unwrap().tag());
        assert!(w.undo());
    }

    // one undo step takes frame and name away
    assert!(w.undo());
    assert_eq!(w.doc.page_bytes(page).0, before);
}

#[test]
fn project_numbering_is_persisted_in_the_project_settings_and_masked_by_the_company_lock() {
    use kxcore::settings::Origin;
    let _settings = kxcore::settings::SettingsHere::enter();
    let sample = kxtest::Projekt::mehrzweckhalle("project-terminal-number");
    let _company = kxcore::projdata::CompanyDirHere::enter(sample.firma());
    let mut w = Workspace::open_ewf(sample.path());
    assert!(w.project_create().ok);
    let view = w.doc.terminal_numbering().unwrap();
    let file = view.project.unwrap();
    assert_eq!(view.effective.origin, Origin::Default);
    assert!(!w.set_terminal_numbering(&file.with_extension("other"), Some(TerminalInsert::Between)).ok);
    assert!(w.set_terminal_numbering(&file, Some(TerminalInsert::Between)).ok);
    w.save().unwrap();
    let mut w = Workspace::open_ewf(sample.path());
    assert_eq!(w.doc.terminal_numbering().unwrap().effective.origin, Origin::Project);
    assert_eq!(w.doc.session.as_ref().unwrap().terminal_insert, TerminalInsert::Between);

    let reset = w.set_terminal_numbering(&file, None);
    assert!(reset.ok, "{}", reset.message);
    assert_eq!(w.doc.session.as_ref().unwrap().terminal_insert, TerminalInsert::Next);
    assert_eq!(w.doc.terminal_numbering().unwrap().effective.origin, Origin::Default);
    assert!(w.set_terminal_numbering(&file, Some(TerminalInsert::Between)).ok);

    let mut std = w.doc.std_get().standard;
    std.terminal_insert = Some(TerminalInsert::Next);
    std.locks.insert("numbering.terminal_insert".into());
    let saved = w.doc.std_save(std, "Vorgabe für neue Klemmen").unwrap();
    let locked = w.doc.terminal_numbering().unwrap().effective;
    assert!(locked.locked);
    assert_eq!((locked.origin, locked.value), (Origin::Company, TerminalInsert::Next));
    assert!(!w.set_terminal_numbering(&file, None).ok);
    let mut std = saved.standard;
    std.locks.clear();
    w.doc.std_save(std, "Projektwahl zulassen").unwrap();
    assert_eq!(w.doc.session.as_ref().unwrap().terminal_insert, TerminalInsert::Between);

    kxcore::settings::update(&serde_json::json!({ "sheet": { "work_on_kloxy": true } })).unwrap();
    let mut twin = Workspace::open(sample.path());
    assert!(twin.doc.twin.is_some(), "{:?}", twin.doc.open_notice);
    assert_eq!(twin.doc.kloxy.as_ref().unwrap().terminal_insert, TerminalInsert::Between);
    assert_eq!(twin.doc.terminal_numbering().unwrap().project, Some(file));
}

#[test]
fn an_older_project_file_keeps_its_numbering_until_the_project_settings_take_over() {
    use kxcore::settings::Origin;
    let _settings = kxcore::settings::SettingsHere::enter();
    let sample = kxtest::Projekt::mehrzweckhalle("project-terminal-old");
    let _company = kxcore::projdata::CompanyDirHere::enter(sample.firma());
    let mut w = Workspace::open_ewf(sample.path());
    assert!(w.project_create().ok);
    // a project file of the older kind: the rule in its head
    let link = w.doc.project.as_mut().expect("the project");
    let mut head = link.project.head().clone();
    head.terminal_insert = Some(TerminalInsert::Between);
    link.project.apply(&kxproject::Edit::SetHead(head)).unwrap();
    link.project.save(&link.file).unwrap();
    let mut w = Workspace::open_ewf(sample.path());
    let view = w.doc.terminal_numbering().unwrap();
    assert_eq!((view.effective.origin, view.effective.value), (Origin::Project, TerminalInsert::Between));
    // the settings take over: the head gives the rule up, so resetting follows the company again
    let file = view.project.unwrap();
    assert!(w.set_terminal_numbering(&file, Some(TerminalInsert::Next)).ok);
    assert_eq!(w.doc.project.as_ref().unwrap().project.head().terminal_insert, None);
    assert!(w.set_terminal_numbering(&file, None).ok);
    assert_eq!(w.doc.terminal_numbering().unwrap().effective.origin, Origin::Default);
}
