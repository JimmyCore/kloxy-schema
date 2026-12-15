//! Sheet templates of the company in the kloxy format: saved from either store, a new sheet from them and from the old
//! MacSchema pages, and the company folder turned over.

use kxcore::{exec, exec_arg, Workspace};
use kxkxp::template::SheetTemplate;
use std::path::{Path, PathBuf};

/// The sheets the templates are made of: power section, supply, field devices, and the principle diagram.
const SHEETS: [(i64, &str); 4] = [(102, "Leistung"), (101, "Einspeisung"), (104, "Feld"), (100, "Prinzip")];

/// The sample as a kloxy schematic next to its EWF original; hold the project as `_p`.
fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    (ewf, k, p)
}

/// What a sheet is, without the ids and without the order the elements were put on it: its devices, wires, junctions,
/// texts and shapes. Equal for two sheets that look and connect the same.
fn signature(w: &Workspace, page: i64) -> Vec<String> {
    let m = w.doc.model(page).expect("the sheet");
    let mut v: Vec<String> = Vec::new();
    for d in &m.devices {
        let pins: Vec<String> = d.pins.iter().map(|p| format!("{}@{:?}", p.name, p.at)).collect();
        let texts: Vec<String> = d.texts.iter().map(|t| format!("{:?}={}", t.field, t.text)).collect();
        v.push(format!("device {} {:?} {:?} at {:?} pins {pins:?} texts {texts:?}", d.symbol_name, d.class, d.role, d.at));
    }
    v.extend(m.wires.iter().map(|x| format!("wire {:?} {:?}", x.a, x.b)));
    v.extend(m.junctions.iter().map(|x| format!("junction {:?}", x.at)));
    v.extend(m.texts.iter().map(|x| format!("text {} {:?}", x.text, x.at)));
    v.extend(m.shapes.iter().map(|x| format!("shape {:?} {:?}", x.kind, x.bbox)));
    v.sort();
    v
}

/// What the page list shows of a sheet.
fn listed(w: &Workspace, page: i64) -> (String, [f64; 4], &'static str) {
    let p = w.info().pages.into_iter().find(|p| p.num == page).expect("the sheet in the list");
    (p.title, p.paper, p.kind)
}

/// The sheets of `SHEETS` saved as old template pages (`.ewd`) in the templates folder of `firma`, as MacSchema keeps them.
fn old_templates(ewf: &Workspace, firma: &Path) -> Vec<PathBuf> {
    let dir = firma.join("Vorlagen").join("Alt");
    std::fs::create_dir_all(&dir).unwrap();
    SHEETS
        .iter()
        .map(|(page, name)| {
            let file = dir.join(format!("{name}.ewd"));
            ewf.doc.save_template(*page, &file).expect("a template page");
            file
        })
        .collect()
}

#[test]
fn a_sheet_is_saved_as_a_kloxy_template_from_either_store_and_refused_when_taken() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("tpl-save");
    let firma = p.firma();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firma);
    let file = firma.join("Vorlagen/Leistung/Lüfter.kxt");
    let saved = |w: &mut Workspace| {
        let _ = std::fs::remove_file(&file);
        let r = exec_arg(w, "tpl.save", Some("blatt=102;ordner=Leistung;name=Lüfter"));
        assert!(r.ok, "{}", r.message);
        SheetTemplate::load(&file).expect("a kloxy template")
    };
    let (from_ewf, from_kloxy) = (saved(&mut ewf), saved(&mut k));
    assert_eq!(from_ewf.title, from_kloxy.title);
    assert_eq!(from_ewf.form.as_ref().map(|f| &f.body), from_kloxy.form.as_ref().map(|f| &f.body), "the same form");
    assert_eq!(from_ewf.drawing, from_kloxy.drawing, "the same drawing from either store");
    assert!(from_kloxy.drawing.devices.len() >= 3 && !from_kloxy.drawing.symbols.is_empty(), "the contactors and motors come with their symbols");

    let again = exec_arg(&mut k, "tpl.save", Some("blatt=102;ordner=Leistung;name=Lüfter"));
    assert!(!again.ok && again.message.contains("gibt es schon"), "{}", again.message);
    assert!(exec_arg(&mut k, "tpl.save", Some("blatt=102;ordner=Leistung;name=Lüfter;ersetzen=ja")).ok);
    assert!(!exec_arg(&mut k, "tpl.save", Some("blatt=999;name=Nichts")).ok, "no such sheet");
    assert!(!exec_arg(&mut k, "tpl.save", Some("blatt=102;name=a:b")).ok, "no path characters in a name");
    assert!(!k.info().can_undo, "saving a template changes nothing");
}

#[test]
fn a_new_sheet_from_a_kloxy_template_is_the_one_from_the_old_page() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (ewf, mut k_old, p) = pair("tpl-new");
    let firma = p.firma();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firma);
    let olds = old_templates(&ewf, &firma);
    // the same sheets saved as kloxy templates by the kloxy schematic
    let (_, mut k_new, _q) = pair("tpl-new-b");
    for (page, name) in SHEETS {
        let r = exec_arg(&mut k_new, "tpl.save", Some(&format!("blatt={page};ordner=Neu;name={name}")));
        assert!(r.ok, "{}", r.message);
    }
    for ((page, name), old) in SHEETS.iter().zip(&olds) {
        let new = firma.join(format!("Vorlagen/Neu/{name}.kxt"));
        let r_old = k_old.page_from_template(200, old, "Aus Vorlage").unwrap_or_else(|e| panic!("{name}: {e}"));
        let r_new = k_new.page_from_template(200, &new, "Aus Vorlage").unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(r_old.message.contains(name) && r_new.message.contains(name), "{} / {}", r_old.message, r_new.message);
        assert_eq!(signature(&k_old, 200), signature(&k_new, 200), "{name}: the same sheet from either file");
        assert_eq!(listed(&k_old, 200), listed(&k_new, 200), "{name}: the same title, paper and kind");
        assert_eq!(listed(&k_new, 200).0, "Aus Vorlage");
        assert!(!signature(&k_new, 200).is_empty(), "{name}: something was placed");
        // the sheet has what the original sheet had
        let original = signature(&k_new, *page);
        let devices = |s: &[String]| s.iter().filter(|l| l.starts_with("device")).count();
        assert_eq!(devices(&signature(&k_new, 200)), devices(&original), "{name}: devices");
        assert_eq!(signature(&k_new, 200).iter().filter(|l| l.starts_with("wire")).count(), original.iter().filter(|l| l.starts_with("wire")).count(), "{name}: wires");
        // one step takes the sheet back
        assert!(exec(&mut k_old, "edit.undo").ok && exec(&mut k_new, "edit.undo").ok);
        assert!(!k_old.info().pages.iter().any(|p| p.num == 200) && !k_new.info().pages.iter().any(|p| p.num == 200), "{name}: undone");
    }
}

#[test]
fn a_new_sheet_from_a_template_lands_on_an_ewf_project_as_on_a_kloxy_one() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("tpl-ewf");
    let firma = p.firma();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firma);
    let olds = old_templates(&ewf, &firma);
    assert!(exec_arg(&mut k, "tpl.save", Some("blatt=102;ordner=Neu;name=Leistung")).ok);
    let new = firma.join("Vorlagen/Neu/Leistung.kxt");
    for from in [&olds[0], &new] {
        let r = ewf.page_from_template(200, from, "Aus Vorlage").unwrap_or_else(|e| panic!("{e}"));
        assert!(r.message.contains("angelegt"), "{}", r.message);
        let r = k.page_from_template(200, from, "Aus Vorlage").unwrap_or_else(|e| panic!("{e}"));
        assert!(r.message.contains("angelegt"), "{}", r.message);
        assert_eq!(listed(&ewf, 200), listed(&k, 200));
        // tags are made by the store's own rules; the drawing is the same
        let drawn = |w: &Workspace| signature(w, 200).into_iter().filter(|l| !l.starts_with("device")).collect::<Vec<_>>();
        assert_eq!(drawn(&ewf), drawn(&k));
        assert_eq!(ewf.doc.model(200).unwrap().devices.len(), k.doc.model(200).unwrap().devices.len());
        assert!(exec(&mut ewf, "edit.undo").ok && exec(&mut k, "edit.undo").ok);
    }
    // a number in use, and a file that is no template, are refused with a message
    let Err(refused) = k.page_from_template(102, &new, "") else { panic!("sheet 102 exists") };
    assert!(refused.contains("Blatt konnte nicht angelegt werden"), "{refused}");
    std::fs::write(firma.join("kaputt.kxt"), "{").unwrap();
    assert!(k.page_from_template(201, &firma.join("kaputt.kxt"), "").is_err());
    // the page insert command takes a kloxy template as well
    assert!(k.page_insert(201, &new.display().to_string(), 0, "Eingesetzt").is_ok());
    assert_eq!(listed(&k, 201).0, "Eingesetzt");
}

#[test]
fn the_converted_company_folder_gives_the_same_sheets_as_before() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (ewf, mut before, p) = pair("tpl-convert");
    let firma = p.firma();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firma);
    let olds = old_templates(&ewf, &firma);
    std::fs::write(firma.join("Vorlagen/Alt/Kaputt.ewd"), "keine Seite").unwrap();
    let tree = kxcore::templates::tree();
    assert_eq!(tree.len(), 1);
    assert!(tree[0].children.iter().all(|n| !n.kloxy), "all old before converting");

    // what the old pages give
    let mut was = Vec::new();
    for (i, old) in olds.iter().enumerate() {
        let page = 300 + i as i64;
        before.page_from_template(page, old, "X").unwrap();
        was.push((signature(&before, page), listed(&before, page)));
    }

    let r = exec(&mut before, "tpl.convert");
    assert!(!r.ok, "one page could not be converted");
    assert!(r.message.contains("4 Blattvorlage(n) umgewandelt") && r.message.contains("1 fehlgeschlagen") && r.message.contains("Alt/Kaputt") && r.message.contains("bleiben"), "{}", r.message);
    for (_, name) in SHEETS {
        assert!(firma.join(format!("Vorlagen/Alt/{name}.kxt")).is_file() && firma.join(format!("Vorlagen/Alt/{name}.ewd")).is_file(), "{name}: both files");
    }
    // the tree shows the kloxy templates in place of the old pages of the same name
    let kinds: Vec<(String, bool)> = kxcore::templates::tree()[0].children.iter().map(|n| (n.name.clone(), n.kloxy)).collect();
    assert!(kinds.iter().filter(|(n, _)| n != "Kaputt").all(|(_, k)| *k), "{kinds:?}");
    assert!(kinds.contains(&("Kaputt".to_string(), false)));

    // the converted templates give the same sheets
    let (_, mut after, _q) = pair("tpl-convert-b");
    for (i, (_, name)) in SHEETS.iter().enumerate() {
        let page = 300 + i as i64;
        let file = kxcore::templates::tree()[0].children.iter().find(|n| n.name == *name).map(|n| PathBuf::from(&n.path)).unwrap();
        assert!(file.extension().is_some_and(|e| e == "kxt"), "{file:?}");
        after.page_from_template(page, &file, "X").unwrap();
        assert_eq!((signature(&after, page), listed(&after, page)), was[i], "{name}: the same sheet after converting");
    }

    // a second run leaves what is there
    let again = exec(&mut before, "tpl.convert");
    assert!(again.message.contains("0 Blattvorlage(n) umgewandelt") && again.message.contains("4 schon im kloxy-Format"), "{}", again.message);
    // works without a schematic
    let mut none = Workspace::default();
    assert!(exec(&mut none, "tpl.convert").message.contains("schon im kloxy-Format"));
}

#[test]
fn kloxy_templates_are_exported_as_macschema_pages_that_give_the_same_sheets() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (ewf, mut w, p) = pair("tpl-export");
    let firma = p.firma();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firma);
    let olds = old_templates(&ewf, &firma);
    assert!(exec(&mut w, "tpl.convert").ok);
    // what the templates give as they are
    let mut was = Vec::new();
    for (i, old) in olds.iter().enumerate() {
        let page = 300 + i as i64;
        w.page_from_template(page, old, "X").unwrap();
        was.push((signature(&w, page), listed(&w, page)));
    }

    let target = p.dir().join("Fuer MacSchema");
    let arg = format!("ziel={}", target.display());
    let r = exec_arg(&mut w, "tpl.export", Some(&arg));
    assert!(r.ok && r.message.starts_with("4 Blattvorlage(n) exportiert"), "{}", r.message);
    for (_, name) in SHEETS {
        assert!(target.join(format!("Alt/{name}.ewd")).is_file(), "{name}");
    }
    // the exported pages give the same sheets, on a project of their own as the first ones were
    let (_, mut after, _q) = pair("tpl-export-b");
    for (i, (_, name)) in SHEETS.iter().enumerate() {
        let page = 300 + i as i64;
        after.page_from_template(page, &target.join(format!("Alt/{name}.ewd")), "X").unwrap();
        let now = (signature(&after, page), listed(&after, page));
        assert_eq!(now, was[i], "{name}: the same sheet after the export");
    }

    // a page that is there stays, unless it is to be replaced; one template by its name; an unknown one fails
    let again = exec_arg(&mut w, "tpl.export", Some(&arg));
    assert!(again.ok && again.message.starts_with("0 Blattvorlage(n) exportiert") && again.message.contains("4 gab es schon"), "{}", again.message);
    let one = exec_arg(&mut w, "tpl.export", Some(&format!("{arg};name=Alt/Feld;ersetzen=ja")));
    assert!(one.ok && one.message.starts_with("1 Blattvorlage(n) exportiert"), "{}", one.message);
    let unknown = exec_arg(&mut w, "tpl.export", Some(&format!("{arg};name=Gibt/es/nicht")));
    assert!(!unknown.ok && unknown.message.contains("Gibt/es/nicht"), "{}", unknown.message);
    let no_target = exec(&mut w, "tpl.export");
    assert!(!no_target.ok && no_target.message.contains("Zielordner"), "{}", no_target.message);
    // works without a schematic
    let mut none = Workspace::default();
    assert!(exec_arg(&mut none, "tpl.export", Some(&format!("ziel={};ersetzen=ja", target.display()))).ok);
}
