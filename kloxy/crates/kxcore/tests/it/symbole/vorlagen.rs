//! Templates: saving a template checks its target and macro names. Building the company templates is a tool started
//! by hand, among the tests of `plant::templates`.

use kxcore::{exec_arg, Workspace};
use std::path::PathBuf;

/// Working copy of the Mehrzweckhalle Nord; hold it as `_p`, it is deleted on drop.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("templates-{tag}"))
}

/// Selects contactor -102Q2 on sheet 102.
fn select_q2(w: &mut Workspace) {
    let ids = w.doc.model(102).unwrap().devices.iter().find(|d| d.tag().trim_start_matches('-') == "102Q2").expect("102Q2").members.clone();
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
fn template_target_is_checked_with_its_extension_and_macro_names_are_safe() {
    let proj = work_copy("names");
    let mut w = Workspace::open_ewf(proj.path()); // needs the EWF session: the sheet template is the EWF sheet file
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
