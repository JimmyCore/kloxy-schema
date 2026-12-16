use super::{groups, library};
use kxmodel::symbol::SymbolDefinition;

#[test]
fn every_symbol_sits_at_its_id() {
    let lib = library();
    let mut n = 0;
    for (group, item, def) in lib.symbols() {
        assert_eq!(def.id, lib.id_of(group, item));
        assert!(def.device && !def.name.is_empty(), "{}", def.id);
        n += 1;
    }
    assert_eq!(n, 37);
}

/// The pins lie where kits and field feeders expect them (20 pt grid, poles at the top/bottom).
#[test]
fn anschluesse_wie_erwartet() {
    let all: Vec<SymbolDefinition> = groups().into_iter().flat_map(|g| g.symbols.into_iter().map(|(_, s)| s)).collect();
    let pins = |id: &str| all.iter().find(|s| s.id == id).unwrap().pin_list();
    assert_eq!(
        pins("FEQ001").iter().map(|p| (p.0.as_str(), p.1)).collect::<Vec<_>>(),
        vec![("1", [-20.0, 0.0]), ("2", [-20.0, -70.0]), ("3", [0.0, 0.0]), ("4", [0.0, -70.0]), ("5", [20.0, 0.0]), ("6", [20.0, -70.0])]
    );
    assert_eq!(pins("FEM001").iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), vec!["U1", "V1", "W1", "PE"]);
    assert_eq!(pins("FEF003").iter().map(|p| (p.0.as_str(), p.1)).collect::<Vec<_>>(), vec![("1", [0.0, 0.0]), ("2", [0.0, -40.0]), ("3", [20.0, 0.0]), ("4", [20.0, -40.0])]);
    assert_eq!(pins("FER001").len(), 3);
    // Schütz und Hauptkontakt wie die Grundsymbole (Vorlagen und Pakete tauschen sie aus)
    assert_eq!(pins("FEK001").iter().map(|p| (p.0.as_str(), p.1)).collect::<Vec<_>>(), vec![("A1", [0.0, 0.0]), ("A2", [0.0, -40.0])]);
    assert_eq!(
        pins("FE1004").iter().map(|p| (p.0.as_str(), p.1)).collect::<Vec<_>>(),
        pins("FEQ001").iter().map(|p| (p.0.as_str(), [p.1[0], if p.1[1] < 0.0 { -40.0 } else { 0.0 }])).collect::<Vec<_>>()
    );
    assert_eq!(pins("FET001").iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), vec!["L", "N", "PE", "L+", "M"]);
    for s in &all {
        for (_, p) in s.pin_list() {
            assert_eq!(p[0] % 20.0, 0.0, "{} Anschluss ausserhalb des Rasters", s.id);
        }
    }
}

/// A coil carries one slot per contact of its mirror, with the contact numbers.
#[test]
fn a_coil_has_its_contact_mirror() {
    let all: Vec<SymbolDefinition> = groups().into_iter().flat_map(|g| g.symbols.into_iter().map(|(_, s)| s)).collect();
    let relay = all.iter().find(|s| s.id == "FEK004").unwrap();
    let slots: Vec<(&str, usize)> = relay.slots.iter().map(|s| (s.contact.as_str(), s.parts.len())).collect();
    assert_eq!(slots, [("NS_0", 3), ("NS_0", 3)]);
    assert_eq!(all.iter().find(|s| s.id == "FEK002").unwrap().slots.len(), 5);
}
