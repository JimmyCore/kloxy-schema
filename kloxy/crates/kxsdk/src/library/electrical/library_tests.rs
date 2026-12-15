use super::{create_electro_library, groups};
use kxewf::library::SymbolFile;
use kxewf::symwrite::SymbolSpec;
use kxmodel::library::Library;
use std::path::Path;

#[test]
fn bibliothek_wird_geschrieben_und_gelesen() {
    let dir = std::env::temp_dir().join(format!("kxsdk-elektro-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = create_electro_library(&dir).unwrap();
    let lib = Library::open(&root);
    let mut n = 0;
    for g in groups() {
        for (_, spec) in g.symbols {
            let p = lib.find(&spec.id).unwrap_or_else(|| panic!("{} fehlt", spec.id));
            let s = SymbolFile::load(&p).unwrap();
            assert_eq!(s.id(), spec.id);
            assert_eq!(s.name(), spec.name);
            assert_eq!(s.kind().trim(), spec.kind);
            assert_eq!(s.pins().len(), spec.pins.len(), "{}", spec.id);
            assert_eq!(s.raw.to_bytes(), std::fs::read(&p).unwrap(), "Rundlauf {}", spec.id);
            n += 1;
        }
    }
    assert_eq!(n, 37);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Coils and contacts of Firma Elektro link like those of EWF: every contact with the tag of the
/// coil takes the matching place in the contact mirror, also after saving. On the sample project Mehrzweckhalle.
#[test]
fn spule_und_kontakte_verknuepfen_sich() {
    use kxewf::session::xref::{library_slots, master_of, que_slots};
    let tmp = std::env::temp_dir().join(format!("kxsdk-elektro-spule-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    let dir = tmp.join("Mehrzweckhalle_Nord.ewf");
    kxtest::copy_dir(&src, &dir);
    let root = create_electro_library(&tmp).unwrap();
    let lib = Library::open(&root);
    let load = |id: &str| SymbolFile::load(&lib.find(id).unwrap()).unwrap();
    assert_eq!(library_slots(&load("FEK004")), vec![("NS_0".to_string(), vec!["11".to_string(), "12".into(), "14".into()]), ("NS_0".to_string(), vec!["21".to_string(), "22".into(), "24".into()])]);
    let mut s = kxewf::session::Session::open(&dir).unwrap();
    let page = 104;
    s.ensure_loaded(page).unwrap();
    let sym_of = |s: &kxewf::session::Session, ids: Vec<kxmodel::ElementId>| s.model(page).unwrap().placement_of(ids).unwrap().as_i64();
    let mut place = |id: &str, x: f64, tag: &str| {
        let r = s.place_symbol(page, &load(id), [x, 600.0], Some(tag)).unwrap_or_else(|| panic!("{id} nicht gesetzt"));
        sym_of(&s, r)
    };
    let coil = place("FEK002", 1300.0, "-K90");
    let contacts = [place("FE1004", 1400.0, "-K90"), place("FE1001", 1500.0, "-K90"), place("FE1002", 1560.0, "-K90")];
    let relay = place("FEK004", 1300.0, "-K91");
    let change = place("FE1003", 1620.0, "-K91");
    let check = |p: &kxewf::project::Project| {
        for c in contacts {
            assert_eq!(master_of(p.sym(c).unwrap()), Some(coil), "Kontakt {c} an der Spule");
        }
        let slots = que_slots(p.sym(coil).unwrap());
        assert_eq!(slots.len(), 5, "{slots:?}");
        assert!(slots.iter().all(|(_, c)| c.is_some()), "alle Plätze belegt: {slots:?}");
        assert_eq!(master_of(p.sym(change).unwrap()), Some(relay));
        assert_eq!(que_slots(p.sym(relay).unwrap()).iter().filter(|(_, c)| *c == Some(change)).count(), 1);
    };
    check(s.project().unwrap());
    s.save().unwrap();
    let again = kxewf::session::Session::open(&dir).unwrap();
    check(again.project().unwrap());
    let _ = std::fs::remove_dir_all(&tmp);
}

/// The pins lie where kits and field feeders expect them (20 pt grid, poles at the top/bottom).
#[test]
fn anschluesse_wie_erwartet() {
    let all: Vec<SymbolSpec> = groups().into_iter().flat_map(|g| g.symbols.into_iter().map(|(_, s)| s)).collect();
    let pins = |id: &str| all.iter().find(|s| s.id == id).unwrap().pins();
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
        for (_, p) in s.pins() {
            assert_eq!(p[0] % 20.0, 0.0, "{} Anschluss ausserhalb des Rasters", s.id);
        }
    }
}
