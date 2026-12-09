//! Templates: saving a template checks its target and macro names; building the company templates (Einspeisung,
//! SPS-Station, Feldabgang) is a tool started by hand:
//! `VORLAGEN_FIRMA=<company folder> cargo test -p kxcore --test it symbole::vorlagen -- --ignored --nocapture`

use kxcore::{exec_arg, Workspace};
use std::path::PathBuf;

fn firm() -> PathBuf {
    PathBuf::from(std::env::var("VORLAGEN_FIRMA").expect("VORLAGEN_FIRMA setzen"))
}

/// Working copy of the Mehrzweckhalle Nord; hold it as `_p`, it is deleted on drop.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("templates-{tag}"))
}

/// Selects contactor -102Q2 on sheet 102.
fn select_q2(w: &mut Workspace) {
    let ids = w.doc.session.as_ref().unwrap().model(102).unwrap().devices.iter().find(|d| d.tag().trim_start_matches('-') == "102Q2").expect("102Q2").members.clone();
    w.view.set_sel_page(102);
    w.select_ids(102, ids);
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kxcore-rf2-t-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
#[ignore]
fn pins_dump() {
    let _firma = kxcore::projdata::CompanyDirHere::enter(firm());
    let p = kxtest::Projekt::mehrzweckhalle("vorlagen-pins");
    let mut w = Workspace::open(p.path());
    kxcore::plc::ensure_symbols_now(&mut w);
    for id in [
        "ET1008", "ET1009", "ET1010", "ET1017", "ETQ002", "ETF005", "ETF008", "ETF007", "ETT017", "ETX001", "ETX002", "ETX003", "ETX004", "ETQ007", "ETK001", "ET1007", "ET1001", "ETM005", "ETS007",
        "SPK001", "SPK005", "SPK003",
    ] {
        match w.doc.book.find(id) {
            Some(e) => {
                let f = w.doc.book.symbol(&e.path).unwrap();
                println!("{id} {:?} [{}] frame {:?} pins {:?}", f.name(), f.kind(), f.frame(), f.pins());
            }
            None => println!("{id} fehlt"),
        }
    }
    let lib = kxcore::projdata::company_dir();
    for t in ["PCD2.M5560", "PCD2.E110", "PCD2.A400", "PCD2.A200", "PCD2.W340", "PCD2.W610", "PCD2.W605"] {
        match kxsdk::library::plc::overview_id(&lib, t).and_then(|id| w.doc.book.find(&id).map(|e| (id, e.path.clone()))) {
            Some((id, p)) => {
                let f = w.doc.book.symbol(&p).unwrap();
                println!("SPS {t} {id} frame {:?} pins {:?}", f.frame(), f.pins());
            }
            None => println!("SPS {t} fehlt"),
        }
    }
    for m in kxcore::plc::catalog_search("", Some("saia.pcd2"), Some("ea"), Some("AO"), None, false) {
        println!("AO {} {}", m.typ, m.summary);
    }
    println!("Formulare {:?}", kxcore::pages::forms().iter().map(|f| f.path.clone()).collect::<Vec<_>>());
    for id in ["ETK001", "ETK002", "ETK003", "ETK005"] {
        let e = w.doc.book.find(id).unwrap();
        let f = w.doc.book.symbol(&e.path.clone()).unwrap();
        println!("SLOTS {id} {:?}", kxewf::session::xref::library_slots(&f));
    }
    // Verweis-Symbole der Schienen und die Blattgeometrie
    let s = w.doc.session.as_mut().unwrap();
    println!("rail geometry {:?}", kxsdk::wiring::kits::rail_geometry(s, 12));
    let d = s.doc(12).unwrap();
    let h = d.header();
    println!("paper {:?} frame {:?} paths {:?}", h.paper, h.frame, h.paths);
}

#[test]
fn template_target_is_checked_with_its_extension_and_macro_names_are_safe() {
    let proj = work_copy("names");
    let mut w = Workspace::open(proj.path());
    // Blattvorlage: ohne Endung angegeben, die Datei mit `.ewd` gibt es schon: nicht überschreiben
    let dir = temp("tmpl");
    let target = dir.join("Vorlage");
    let r = exec_arg(&mut w, "sheet.template", Some(target.to_str().unwrap()));
    assert!(r.ok, "{}", r.message);
    let file = dir.join("Vorlage.ewd");
    assert!(file.is_file());
    std::fs::write(&file, "Platzhalter").unwrap();
    let r = exec_arg(&mut w, "sheet.template", Some(target.to_str().unwrap()));
    assert!(!r.ok && r.message.contains("schon"), "{}", r.message);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "Platzhalter");
    // Makros: Windows-Gerätenamen werden abgewiesen
    let macros = dir.join("Makros");
    select_q2(&mut w);
    for bad in ["CON", "con", "PRN", "AUX", "NUL", "COM1", "lpt9", "Nul.txt", "Name."] {
        let r = kxcore::macros::macro_save(&mut w, "makro", bad, Some(&macros), None);
        assert!(!r.ok, "{bad:?} muss abgelehnt werden");
    }
    assert!(!macros.join("CON.ewd").exists());
    for good in ["COM", "COM0", "Console", "LPT10", "Mein Makro"] {
        select_q2(&mut w);
        let r = kxcore::macros::macro_save(&mut w, "makro", good, Some(&macros), None);
        assert!(r.ok, "{good:?}: {}", r.message);
    }
    // ein gleichnamiges Makro wird nur mit ueberschreiben=ja ersetzt
    let f = macros.join("Mein Makro.ewd");
    std::fs::write(&f, "alt").unwrap();
    select_q2(&mut w);
    let r = kxcore::macros::macro_save(&mut w, "makro", "Mein Makro", Some(&macros), None);
    assert!(!r.ok && r.message.contains("ueberschreiben=ja"), "{}", r.message);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "alt");
    let r = exec_arg(&mut w, "insert.macro.save", Some(&format!("name=Mein Makro;art=makro;ordner={}", macros.display())));
    assert!(!r.ok);
    let r = exec_arg(&mut w, "insert.macro.save", Some(&format!("name=Mein Makro;art=makro;ueberschreiben=ja;ordner={}", macros.display())));
    assert!(r.ok, "{}", r.message);
    assert_ne!(std::fs::read(&f).unwrap(), b"alt");
}
