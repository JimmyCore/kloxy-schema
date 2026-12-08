//! Bibliotheken verwalten (Plan `docs/symbolbibliothek-plan.md` S8.4) am Beispielprojekt Mehrzweckhalle Nord (eigenes
//! Projekt): die Liste nennt die Bibliotheken in ihrer Reihenfolge; Grundsymbole mit eigener Fassung (der Drehstrommotor)
//! werden nicht angeboten, ausser man will es; Umbenennen, Umordnen und Ausschalten wirken auf Suche, Explorer und KI,
//! Kennungen gelten weiter; ein Bibliotheksordner lässt sich hinzufügen und wieder entfernen. Eine Datei, ein Test: die
//! Einstellungen gelten für den ganzen Ablauf. Das Fachgebiet einer Bibliothek (Elektro, Prinzip) gilt statt des Namens.

use mscore::ai::agents::Store;
use mscore::symlibs;
use mscore::symtree;
use mscore::Workspace;
use msproject::symgroups::Field;
use msproject::symlibs::LibPref;
use serde_json::json;
use std::path::Path;

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn pref(key: &str, name: &str, off: bool) -> LibPref {
    LibPref { key: key.into(), name: name.into(), off, ..Default::default() }
}

#[test]
fn libraries_are_ordered_renamed_switched_off_and_duplicates_hidden() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = std::env::temp_dir().join(format!("mscore-bibliotheken-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.schemagpt.json"), dir.join("Mehrzweckhalle_Nord.schemagpt.json")).unwrap();
    let firma = dir.join("Firma");
    mscore::settings::update(&json!({ "paths": { "company_dir": firma.display().to_string() } })).unwrap();
    msproject::elektrosymbols::create_electro_library(&firma).unwrap();
    let mut w = Workspace::open(&dir.join("Mehrzweckhalle_Nord.ewf"));
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(dir.join("auftraege"));
    let with_base = w.book.find("ETM019").is_some();

    // die Liste: Firma Elektro zuerst, eigene vor fremden; jede Bibliothek mit ihrer Zahl
    let l = symlibs::list(&mut w.book);
    assert_eq!(l.libs[0].name, "Firma Elektro");
    assert!(l.libs[0].own && l.libs[0].writable && !l.libs[0].off && !l.libs[0].added && l.libs[0].count > 30);
    assert!(!l.show_duplicates);
    // angeboten: als Treffer oder als Variante eines Treffers (Familien stehen einmal da)
    let ids =
        |w: &mut Workspace, q: &str| w.book.find_symbols(q, Some(false), 0).into_iter().flat_map(|h| std::iter::once(h.id.clone()).chain(h.variants.into_iter().map(|v| v.id))).collect::<Vec<_>>();
    if with_base {
        let base = l.libs.iter().find(|r| r.name == "Grundsymbole").unwrap();
        assert!(!base.own && base.shadowed >= 20, "{base:?}");
        // der eigene Drehstrommotor ersetzt die beiden der Grundsymbole: in der Suche und den Fachgruppen nur einmal
        let m = ids(&mut w, "drehstrom");
        assert_eq!(m[0], "FEM001");
        assert!(!m.contains(&"ETM005".to_string()) && !m.contains(&"ETM019".to_string()), "{m:?}");
        let t = symtree::tree(&mut w.book);
        let sym = |id: &str| t.libs.iter().flat_map(|l| &l.sectors).flat_map(|s| &s.groups).flat_map(|g| &g.syms).find(|s| s.id == id).cloned().unwrap();
        assert_eq!(sym("ETM019").shadowed, "FEM001");
        assert_eq!(sym("ETM006").shadowed, "", "Stern-Dreieck hat keine eigene Fassung");
        // Schütz -01 hat keine eigene Fassung und bleibt
        assert!(ids(&mut w, "schütz -01").contains(&"ETK002".to_string()));
        // doppelte zeigen: wieder da
        symlibs::set(&mut w, vec![], true).unwrap();
        assert!(ids(&mut w, "drehstrom").contains(&"ETM019".to_string()));
        assert!(mscore::settings::with(|s| s.symbols.show_duplicates), "bleibt in den Einstellungen");
        symlibs::set(&mut w, vec![], false).unwrap();
    }

    // umbenennen und umordnen: die Grundsymbole zuerst, Firma Elektro heisst «Elektro»
    let mut prefs: Vec<LibPref> = symlibs::list(&mut w.book).libs.iter().map(|r| pref(&r.key, "", false)).collect();
    prefs[0].name = "Elektro".into();
    let fe = prefs.remove(0);
    prefs.push(fe);
    let l = symlibs::set(&mut w, prefs.clone(), false).unwrap();
    assert_eq!(l.libs.last().unwrap().name, "Elektro");
    assert_eq!(symtree::tree(&mut w.book).libs.last().unwrap().label, "Elektro");
    let hit = w.book.find_symbols("motor", Some(false), 0).into_iter().find(|h| h.id == "FEM001").unwrap();
    assert_eq!(hit.library, "Elektro");
    if with_base {
        let first = w.book.find_symbols("motor", Some(false), 1);
        assert_eq!(first[0].library, "Grundsymbole", "die Reihenfolge geht vor der Güte");
        // KI: dieselbe Liste
        let z = w.ai_new_task(1).unwrap();
        let (v, _) = w.ai_tool(z, "list_symbol_libraries", &json!({})).unwrap();
        let libs = v["libraries"].as_array().unwrap();
        assert_eq!(libs.last().unwrap()["name"], "Elektro");
        assert!(libs.iter().any(|x| x["name"] == "Grundsymbole" && x["hidden_duplicates"].as_u64().unwrap() >= 20));
        assert!(libs.iter().all(|x| x["principle_symbols"].is_u64()));
    }

    // ausschalten: nicht mehr angeboten, die Kennung gilt weiter (gesetzte Symbole, Rollen)
    let off: Vec<LibPref> = prefs.iter().map(|p| LibPref { off: p.name == "Elektro", ..p.clone() }).collect();
    let l = symlibs::set(&mut w, off, false).unwrap();
    assert!(l.libs.iter().any(|r| r.name == "Elektro" && r.off));
    assert!(!ids(&mut w, "drehstrom").contains(&"FEM001".to_string()));
    assert!(symtree::tree(&mut w.book).libs.iter().all(|l| l.label != "Elektro"));
    assert!(w.book.find("FEM001").is_some());
    if with_base {
        // ohne eigene Fassung im Angebot sind die Grundsymbole wieder ganz da
        assert!(ids(&mut w, "drehstrom").contains(&"ETM005".to_string()));
    }
    assert_eq!(mscore::settings::with(|s| s.symbols.libraries.iter().filter(|p| p.off).count()), 1);
    symlibs::set(&mut w, vec![], false).unwrap();

    // einen Bibliotheksordner hinzufügen und wieder entfernen
    let mut spec = msproject::elektrosymbols::groups().remove(0);
    spec.symbols.truncate(1);
    let extra = msformat::symwrite::write_library(&dir.join("Kunde"), "Kunde Spezial", ("KS", "Kunde Spezial"), &[spec]).unwrap();
    assert!(symlibs::add(&mut w, &dir.join("gibt-es-nicht.ewl")).is_err());
    let l = symlibs::add(&mut w, &extra).unwrap();
    let row = l.libs.iter().find(|r| r.name == "Kunde Spezial").unwrap();
    assert!(row.added && !row.own && row.count == 1, "{row:?}");
    assert!(symlibs::add(&mut w, &extra).is_err(), "schon geladen");
    let fe = l.libs.iter().find(|r| r.name == "Firma Elektro").unwrap().path.clone();
    assert!(symlibs::remove(&mut w, Path::new(&fe)).is_err(), "Firmenbibliotheken nur ausschalten");
    let l = symlibs::remove(&mut w, &extra).unwrap();
    assert!(l.libs.iter().all(|r| r.name != "Kunde Spezial"));

    // eigene Fassung als Rolle: die Kopie der ersten Klemme lässt sich für deren Rolle verwenden, das Original nicht
    assert_eq!(w.book.role("klemme.erste").unwrap().id, "FEX001");
    let copy = mscore::symbol_edit::copy_symbol(&mut w, "FEX001", None).unwrap();
    assert!(copy.message.contains("Klemme, erste der Leiste"), "{}", copy.message);
    let offers = w.book.role_offers(&copy.id);
    assert_eq!(offers.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), ["klemme.erste"], "{offers:?}");
    assert!(w.book.role_offers("FEX001").is_empty(), "schon Symbol der Rolle");
    assert!(w.book.role_offers("FEK001").is_empty(), "keine Fassung einer Klemme");
    assert!(mscore::symbol_edit::use_for_roles(&mut w, &copy.id, &["klemme.pe".into()]).unwrap_err().contains("passt nicht"), "Art passt nicht");
    assert!(mscore::symbol_edit::use_for_roles(&mut w, &copy.id, &["gibt.es.nicht".into()]).is_err());
    let msg = mscore::symbol_edit::use_for_roles(&mut w, &copy.id, &["klemme.erste".into()]).unwrap();
    assert!(msg.contains(&copy.id), "{msg}");
    assert_eq!(w.book.role("klemme.erste").unwrap().id, copy.id);
    assert!(w.book.role_offers(&copy.id).is_empty());
    let std = msproject::standard::Standard::load(&firma).unwrap();
    assert_eq!(std.symbol_roles.get("klemme.erste"), Some(&copy.id), "im Firmenstandard gespeichert");

    // Fachgebiet: eine Kundenbibliothek mit Prinzipsymbolen, deren Name kein «HLK» enthält
    let mut spec = msproject::elektrosymbols::groups().remove(0);
    spec.symbols.truncate(1);
    let sym = &mut spec.symbols[0].1;
    (sym.name, sym.kind) = ("Lüftungsklappe".into(), String::new());
    sym.pins.clear();
    sym.fields.clear();
    let luft = msformat::symwrite::write_library(&dir.join("Kunde"), "Kunde Lüftung", ("KL", "Kunde Lüftung"), &[spec]).unwrap();
    let l = symlibs::add(&mut w, &luft).unwrap();
    let row = l.libs.iter().find(|r| r.name == "Kunde Lüftung").unwrap().clone();
    assert_eq!((row.field, row.principle), (Field::Auto, 0), "am Namen nicht als Prinzip erkannt");
    let id = w.book.index().iter().find(|s| s.name == "Lüftungsklappe").unwrap().id.clone();
    let klappe = |w: &mut Workspace| w.book.find_symbols("lüftungsklappe", None, 0).into_iter().find(|h| h.id == id).unwrap();
    assert!(!klappe(&mut w).principle);
    let with_field = |field: Field| vec![LibPref { key: row.key.clone(), field, ..Default::default() }];
    let l = symlibs::set(&mut w, with_field(Field::Prinzip), false).unwrap();
    let r = l.libs.iter().find(|r| r.key == row.key).unwrap();
    assert_eq!((r.field, r.principle), (Field::Prinzip, 1));
    let hit = klappe(&mut w);
    assert!(hit.principle && hit.fach.starts_with("p."), "{hit:?}");
    assert_eq!(mscore::settings::with(|s| s.symbols.libraries[0].field), Field::Prinzip, "bleibt in den Einstellungen");
    let t = symtree::tree(&mut w.book);
    assert!(t.libs.iter().flat_map(|l| &l.sectors).flat_map(|s| &s.groups).flat_map(|g| &g.syms).any(|s| s.id == id && s.principle));
    // die Firma HLK als Elektro: ihre Prinzipsymbole sind es nicht mehr
    let hlk = symlibs::list(&mut w.book).libs.iter().find(|r| r.principle > 0 && r.key != row.key).map(|r| r.key.clone());
    if let Some(hlk) = hlk {
        let l = symlibs::set(&mut w, vec![LibPref { key: hlk.clone(), field: Field::Elektro, ..Default::default() }], false).unwrap();
        assert_eq!(l.libs.iter().find(|r| r.key == hlk).unwrap().principle, 0);
    }
    symlibs::set(&mut w, vec![], false).unwrap();
    assert!(!klappe(&mut w).principle);
    symlibs::remove(&mut w, &luft).unwrap();
    assert!(mscore::settings::with(|s| s.paths.libraries.is_empty()));
    let _ = std::fs::remove_dir_all(&dir);
}
