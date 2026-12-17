//! Fachgruppen, Symbolsuche und Familien am Beispielprojekt
//! Mehrzweckhalle Nord (eigenes Projekt): der Baum trägt Fachgruppe und Familie je Symbol, die Suche stellt eigene
//! Symbole vor die Grundsymbole, findet über Synonyme und eigene Suchwörter (Begleitdatei im Firmenordner), zählt
//! gesetzte Symbole und nennt eine Familie einmal mit ihren Varianten; Tab wechselt am Zeiger die Variante; das
//! KI-Werkzeug `search_symbols` liefert dasselbe. Eine Datei, ein Test: der Firmenordner gilt für den ganzen Ablauf.

use kxagents::agents::Store;
use kxcore::symtree;
use kxcore::Workspace;
use kxcore::{exec, exec_arg, InputEv};
use kxsdk::api::symbols::groups::Entry;
use serde_json::json;

#[test]
fn groups_and_search_put_own_symbols_first_and_learn_words() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("symbolsuche");
    let firma = p.firma();
    // über die Einstellungen wie in der App: Setzen schreibt die Zählung dorthin und gilt dann weiter
    kxcore::settings::update(&json!({ "paths": { "company_dir": firma.display().to_string() } })).unwrap();
    kxsdk::api::library::electrical::create_electro_library(&firma, kxadapter::ewf::write_library).unwrap();
    let mut w = Workspace::open(p.path());
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(p.dir().join("auftraege"));
    let with_base = w.doc.book.find("ETM019").is_some();

    // Baum: Fachgruppen in fester Reihenfolge, jedes Symbol mit seiner
    let t = symtree::tree(&mut w.doc.book);
    assert_eq!(t.fach.first().map(|f| f.key.as_str()), Some("einspeisung"));
    let all: Vec<&symtree::TreeSym> = t.libs.iter().flat_map(|l| &l.sectors).flat_map(|s| &s.groups).flat_map(|g| &g.syms).collect();
    let fach_of = |id: &str| all.iter().find(|s| s.id == id).map(|s| s.fach.clone()).unwrap();
    assert_eq!(fach_of("FEM001"), "antriebe");
    assert_eq!(fach_of("FEQ001"), "schutz");
    assert_eq!(fach_of("FEX001"), "verbindung");
    assert!(all.iter().all(|s| t.fach.iter().any(|f| f.key == s.fach)), "jede Fachgruppe steht in der Liste");
    assert!(t.libs.iter().find(|l| l.name == "Firma Elektro").unwrap().company);

    // «motor»: der eigene Drehstrommotor zuerst, Grundsymbole danach
    let hits = w.doc.book.find_symbols("motor", Some(false), 0);
    assert_eq!(hits[0].id, "FEM001", "{:?}", hits.iter().take(5).map(|h| &h.id).collect::<Vec<_>>());
    assert!(hits[0].own && hits[0].library == "Firma Elektro" && hits[0].fach == "antriebe");
    if with_base {
        let first_base = hits.iter().position(|h| !h.own).unwrap();
        assert!(hits[..first_base].iter().all(|h| h.own) && hits[first_base..].iter().filter(|h| !h.aside).all(|h| !h.own), "eigene vor fremden");
        assert_eq!(hits[first_base].library, "Grundsymbole");
    }
    // Synonym: «Pumpe» findet den Motor und sagt, worüber
    let p = w.doc.book.find_symbols("Pumpe", Some(false), 5);
    assert_eq!((p[0].id.as_str(), p[0].via.as_str()), ("FEM001", "pumpe"));
    assert_eq!(w.doc.book.find_symbols("ls", Some(false), 1)[0].fach, "schutz");
    // Sicherheitskette: Not-Halt unter jedem üblichen Wort, der Rauchmelder als Feldgerät mit Anschlüssen
    for q in ["Not-Halt", "nothalt", "Notaus", "not halt"] {
        let h = w.doc.book.find_symbols(q, Some(false), 3);
        assert_eq!(h.first().map(|h| h.id.as_str()), Some("FES003"), "{q}: {:?}", h.iter().map(|h| &h.id).collect::<Vec<_>>());
    }
    assert_eq!(w.doc.book.find_symbols("rauchmelder", Some(false), 1)[0].id, "FEB001");
    let rm = w.doc.field_devices().into_iter().find(|d| d.name == "Rauchmelder").expect("Rauchmelder als Feldgerät");
    assert_eq!(rm.pins, 4, "Speisung +/− und Alarmkontakt 11/12");

    // gesetzt wird gezählt: bei gleich gutem Treffer vorne, bleibt in den Einstellungen
    // «-m» (Kennbuchstabe) passt bei allen Motoren gleich gut: der zuletzt genannte fremde rückt nach dreimal Setzen vor
    let m = w.doc.book.find_symbols("-m", Some(false), 0);
    let base: Vec<String> = m.iter().filter(|h| !h.own && !h.aside).map(|h| h.id.clone()).collect();
    if base.len() >= 2 {
        let last = base.last().unwrap().clone();
        for _ in 0..3 {
            w.doc.book.remember(&last);
        }
        assert_eq!(kxcore::settings::with(|s| s.symbols.uses.get(&last.to_uppercase()).copied()), Some(3));
        let again: Vec<String> = w.doc.book.find_symbols("-m", Some(false), 0).into_iter().filter(|h| !h.own && !h.aside).map(|h| h.id).collect();
        assert_eq!(again[0], last, "oft gesetzt rückt vor");
    }

    // eigene Suchwörter und Fachgruppe in der Begleitdatei
    assert!(w.doc.book.find_symbols("reihenklemme", Some(false), 0).iter().all(|h| h.id != "FEX002"));
    w.doc.book.set_einordnung("FEX002", &Entry { woerter: vec!["Reihenklemme".into()], ..Default::default() }).unwrap();
    let r = w.doc.book.find_symbols("reihenkl", Some(false), 0);
    assert_eq!((r[0].id.as_str(), r[0].via.as_str()), ("FEX002", "reihenkl"));
    assert!(firma.join("Symbole").join(kxsdk::api::symbols::groups::FILE).is_file());
    w.doc.book.set_einordnung("FEH001", &Entry { fach: "verbraucher".into(), ..Default::default() }).unwrap();
    assert_eq!(w.doc.book.find_symbols("leuchtmelder", None, 1)[0].fach, "verbraucher");
    assert!(w.doc.book.set_einordnung("FEH001", &Entry { fach: "quatsch".into(), ..Default::default() }).unwrap_err().contains("melder"));
    w.doc.book.set_einordnung("FEH001", &Entry::default()).unwrap();
    assert_eq!(w.doc.book.find_symbols("leuchtmelder", None, 1)[0].fach, "melder");

    // Familien: Schütz -10/-11 ist ein Eintrag, im Baum mit der ersten Kennung und dem Namen der Variante
    let t = symtree::tree(&mut w.doc.book);
    let all: Vec<&symtree::TreeSym> = t.libs.iter().flat_map(|l| &l.sectors).flat_map(|s| &s.groups).flat_map(|g| &g.syms).collect();
    let k2 = all.iter().find(|s| s.id == "FEK002").unwrap();
    assert_eq!((k2.family.as_str(), k2.family_title.as_str(), k2.variant.as_str()), ("FEK001", "Schütz", "-11"));
    assert!(all.iter().find(|s| s.id == "FEM001").unwrap().family.is_empty(), "der Motor steht allein");
    let s = w.doc.book.find_symbols("schütz", Some(false), 0);
    assert_eq!(s[0].id, "FEK001");
    assert_eq!(s[0].variants.iter().map(|v| (v.id.as_str(), v.label.as_str())).collect::<Vec<_>>(), [("FEK001", "-10"), ("FEK002", "-11")]);
    assert!(!s.iter().any(|h| h.id == "FEK002"), "eine Familie, ein Treffer");
    // «-11» findet die Variante selbst
    assert_eq!(w.doc.book.find_symbols("schütz -11", Some(false), 1)[0].id, "FEK002");

    // Tab am Zeiger: nächste Variante, Drehung bleibt; Umschalt+Tab zurück; ohne Familie eine Meldung
    assert!(exec_arg(&mut w, "tool.place", Some("FEK001")).ok);
    assert!(exec(&mut w, "tool.place.rotate").ok);
    // der Plan am Zeiger (Schattenbild) zeigt, was ein Klick setzt
    let plan = |w: &mut Workspace| w.input(InputEv { kind: "move".into(), page: 1, x: 6000.0, y: 6000.0, tol: 3.0, shift: false, alt: true, ctrl: false }).place_plan.map(|p| (p.id, p.rot)).unwrap();
    let r = exec(&mut w, "tool.place.variant");
    assert!(r.ok && r.message.contains("-11"), "{}", r.message);
    assert_eq!(plan(&mut w), ("FEK002".to_string(), 1));
    assert!(exec(&mut w, "tool.place.variant").ok);
    assert_eq!(plan(&mut w).0, "FEK001", "rundum");
    assert!(exec(&mut w, "tool.place.variant.back").ok);
    assert_eq!(plan(&mut w).0, "FEK002");
    assert!(exec_arg(&mut w, "tool.place", Some("FEM001")).ok);
    assert!(!exec(&mut w, "tool.place.variant").ok);
    assert_eq!(plan(&mut w).0, "FEM001");
    exec(&mut w, "tool.select");

    // von Hand: der Hilfsschütz kommt zur Familie, mit eigenem Namen der Variante
    w.doc.book.set_einordnung("FEK003", &Entry { familie: "Schütz".into(), variante: "Hilfsschütz".into(), ..Default::default() }).unwrap();
    let v = w.doc.book.variants("FEK001");
    assert_eq!(v.iter().map(|v| v.label.as_str()).collect::<Vec<_>>(), ["-10", "-11", "Hilfsschütz"]);
    w.doc.book.set_einordnung("FEK003", &Entry::default()).unwrap();
    assert_eq!(w.doc.book.variants("FEK001").len(), 2);

    // KI: dieselbe Suche, mit Fachgruppe und Herkunft
    let z = w.ai_new_task(1).unwrap();
    let (v, line) = w.ai_tool(z, "search_symbols", &json!({ "query": "pumpe" })).unwrap();
    assert!(line.starts_with("Symbole gesucht: „pumpe“"), "{line}");
    assert_eq!(v[0]["id"], "FEM001", "{v}");
    assert_eq!((v[0]["group"].as_str(), v[0]["own"].as_bool()), (Some("Motoren und Antriebe"), Some(true)));
    assert!(w.ai_tool(z, "search_symbols", &json!({ "query": " " })).unwrap_err().contains("query"));
    let (v, _) = w.ai_tool(z, "search_symbols", &json!({ "query": "schütz" })).unwrap();
    assert_eq!((v[0]["id"].as_str(), v[0]["family"].as_str()), (Some("FEK001"), Some("Schütz")), "{v}");
    assert_eq!(v[0]["variants"][1], json!({ "id": "FEK002", "variant": "-11" }));
    // mehrere Begriffe in einem Aufruf: je Begriff dieselben ersten Treffer, höchstens 8
    let (v, line) = w.ai_tool(z, "search_symbols", &json!({ "queries": ["Pumpe", "schütz", "pumpe", " "] })).unwrap();
    assert!(line.starts_with("Symbole gesucht: 2 Begriffe"), "{line}");
    let r = v["results"].as_array().unwrap();
    assert_eq!((r[0]["query"].as_str(), r[1]["query"].as_str()), (Some("pumpe"), Some("schütz")), "klein, ohne doppelte und leere: {v}");
    assert_eq!((r[0]["hits"][0]["id"].as_str(), r[1]["hits"][0]["id"].as_str()), (Some("FEM001"), Some("FEK001")), "{v}");
    assert!(r.iter().all(|x| x["hits"].as_array().unwrap().len() <= 8));
    assert!(w.ai_tool(z, "search_symbols", &json!({ "queries": [] })).unwrap_err().contains("query"));

    kxcore::settings::update(&json!({ "paths": { "company_dir": "" } })).unwrap();
}
