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
    let mut w = Workspace::open(p.path());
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
    std.terminal_insert = TerminalInsert::Between;
    w.doc.std_save(std, "Zwischennummern").unwrap();
    let at2 = [at[0] - 2.5, at[1]];
    let n2 = place(&mut w, page, sym, at2);
    assert!(n2.contains('.'), "intermediate number, got {n2}");
    let after2 = numbers(&mut w);
    assert!(after.iter().all(|(id, pins)| after2.get(id) == Some(pins)), "no existing number changed");

    // a project opened later follows the saved standard
    let w2 = Workspace::open(p.path());
    assert_eq!(w2.doc.session.as_ref().unwrap().terminal_insert, TerminalInsert::Between);
}
