//! Tests der Artikel am Gerät (Modul `articles`) und der Makros (Modul `macros`): Typ und Artikel am Gerät,
//! Hilfskontakte, Makros speichern und löschen. Der Artikelstamm selbst: `artikelstamm.rs`. Alles Schreiben geht in
//! Temp-Ordner (Katalog, Makros); die Geräte-Befehle laufen auf einer Kopie des Beispielprojekts.

use kxcore::articles::ArtSources;
use kxcore::catalog_edit::{self as ce, ProductInput};
use kxcore::macros;
use kxcore::{exec_arg, Workspace};
use kxdocs::articles::{self, ArtField, ArtOrigin};
use std::path::PathBuf;

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("articles-{tag}"))
}

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kxcore-art-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

/// Schütz `-102Q4` auf Blatt 102 der Mehrzweckhalle: Hauptgerät mit Anschlüssen.
const PAGE: i64 = 102;
const DEV: &str = "102Q4";

/// Wählt das Symbol des Geräts mit Kennzeichen `tag` auf dem Blatt.
fn select(w: &mut Workspace, page: i64, tag: &str) {
    let id = w.doc.model(page).unwrap().devices.iter().find(|d| d.tag().trim_start_matches('-') == tag).unwrap_or_else(|| panic!("{tag} auf Blatt {page}")).symbol;
    w.select_ids(page, [id]);
}

/// Gerätenummer (Sym) des Geräts mit Kennzeichen `tag` auf dem Blatt.
fn sym_of(w: &Workspace, page: i64, tag: &str) -> i64 {
    w.doc.model(page).unwrap().devices.iter().find(|d| d.tag().trim_start_matches('-') == tag).and_then(|d| d.placement).unwrap_or_else(|| panic!("{tag} auf Blatt {page}")).as_i64()
}

fn sym_typ(w: &Workspace, sym: i64) -> String {
    w.doc.devices().placement(kxmodel::PlacementId::from_i64(sym)).map(|p| p.article.trim().to_string()).unwrap_or_default()
}

fn sym_master(w: &Workspace, sym: i64) -> Option<kxmodel::PlacementId> {
    w.doc.devices().placement(kxmodel::PlacementId::from_i64(sym)).and_then(|p| p.master)
}

// ================================================================== Gerät

fn catalog_with_product(tag: &str, terminals: &str) -> (PathBuf, String) {
    let dir = temp(tag).join("Katalog");
    assert_eq!(kxcatalog::Catalog::init_with_seed(&dir, &kxcatalog::Author("Test".into())).unwrap(), 18);
    let input = ProductInput {
        maker: "Schneider".into(),
        typ: "GV2-TEST9".into(),
        aggregate_type: "aggr.pu".into(),
        article_no: "A-1".into(),
        price: Some(99.0),
        signal: "Kontakt".into(),
        terminals: terminals.into(),
        ..Default::default()
    };
    let s = ce::save_product(Some(&dir), &input).unwrap();
    (dir, s.id)
}

#[test]
fn the_type_of_the_selected_device_is_set_in_one_undo_step() {
    let (mut w, _p) = open("type");
    // ohne Auswahl
    let r = exec_arg(&mut w, "dev.type", Some("typ=X1"));
    assert!(!r.ok && r.message.contains("Kein Gerät"), "{}", r.message);
    assert!(!w.flags().can_undo);
    select(&mut w, PAGE, DEV);
    let sym = sym_of(&w, PAGE, DEV);
    let d = w.device_detail().expect("Gerät gewählt");
    let typ0 = d.typ.clone();
    assert_eq!((d.page, d.sym.as_i64(), d.aux), (PAGE, sym, false));
    // the inspector shows the kind of the device: its class in words
    let class = w.doc.model(PAGE).unwrap().devices.iter().find(|x| x.placement.map(|p| p.as_i64()) == Some(sym)).unwrap().class;
    assert!(!d.kind.is_empty() && d.kind == class.word(), "{:?} for {class:?}", d.kind);
    let (cat, _) = catalog_with_product("type-cat", "1, 2");
    let r = exec_arg(&mut w, "dev.type", Some(&format!("typ=NEUTYP 1;katalog={}", cat.display())));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("NEUTYP 1") && !r.changed.is_empty());
    assert_eq!(sym_typ(&w, sym), "NEUTYP 1");
    assert_eq!(w.device_detail().unwrap().typ, "NEUTYP 1");
    assert!(w.undo());
    assert_eq!(sym_typ(&w, sym), typ0);
    assert!(!w.flags().can_undo, "genau ein Rückgängig-Schritt");
    select(&mut w, PAGE, DEV);
    // leerer Typ entfernt den Typ
    let r = exec_arg(&mut w, "dev.type", Some(&format!("typ=;katalog={}", cat.display())));
    assert!(r.ok && r.message.contains("entfernt"), "{}", r.message);
    assert_eq!(sym_typ(&w, sym), "");
}

#[test]
fn type_candidates_come_from_the_manufacturer_data_and_the_article_master() {
    let (cat, _) = catalog_with_product("cand-cat", "1,2");
    let src = ArtSources { company_dir: Some(temp("cand-firma")), catalog_dir: Some(cat), ..Default::default() };
    // ein Elektroartikel der Firma mit Artikelgruppe
    let it = articles::article_add(&src.paths(), "Eigen", "ZZ-FIRMA-1").unwrap();
    articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, 0, ArtField::Name, "Firmenschütz").unwrap();
    articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, 0, ArtField::Price, "7").unwrap();
    let (mut w, _p) = open("cand");
    select(&mut w, PAGE, DEV);
    let all = kxcore::articles::type_candidates("gv2", None, 500, &src);
    assert!(all.iter().any(|c| c.source == "artikeldaten"), "Artikeldaten der Hersteller");
    assert!(all.iter().any(|c| c.typ == "GV2-TEST9" && c.source == "katalog"));
    assert!(all.iter().all(|c| format!("{} {} {} {}", c.typ, c.name, c.maker, c.group).to_lowercase().contains("gv2")));
    let f = kxcore::articles::type_candidates("firmen zz-firma", None, 10, &src);
    assert_eq!(f.len(), 1);
    assert_eq!((f[0].source, f[0].price), ("katalog", Some(7.0)));
    let any = kxcore::articles::type_candidates("", None, 5, &src);
    assert_eq!(any.len(), 5);
    // nur die Gruppe des Symbols: aus beiden Quellen
    let g = all.iter().find(|c| c.source == "artikeldaten" && !c.group.is_empty()).map(|c| c.group.clone());
    if let Some(g) = g {
        articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, 0, ArtField::Group, &g).unwrap();
        let only = kxcore::articles::type_candidates("", Some(&g), 1000, &src);
        assert!(!only.is_empty() && only.iter().all(|c| c.group == g));
        assert!(only.iter().any(|c| c.typ == "ZZ-FIRMA-1" && c.source == "katalog"), "der Artikel der Firma mit dieser Gruppe");
    }
}

#[test]
fn an_article_of_the_catalog_gives_the_device_its_type_and_terminal_labels() {
    let (cat, id) = catalog_with_product("assign-cat", "A1, A2");
    let src = ArtSources { catalog_dir: Some(cat.clone()), ..Default::default() };
    let (mut w, _p) = open("assign");
    let r = exec_arg(&mut w, "dev.article", Some(&format!("produkt={id}")));
    assert!(!r.ok, "ohne Auswahl");
    assert_eq!(w.doc.article_products("schneider", 10, &src).len(), 1);
    assert!(w.doc.article_products("gibtsnicht", 10, &src).is_empty());
    select(&mut w, PAGE, DEV);
    let plan = w.article_plan(&id, &src).unwrap();
    assert!(plan.rows.iter().any(|r| r.0 == "Artikel" && r.2.contains("GV2-TEST9")), "{:?}", plan.rows);
    assert!(plan.pins.iter().any(|p| p.2 == "A1"), "{:?}", plan.pins);
    let sym = sym_of(&w, PAGE, DEV);
    let before = sym_typ(&w, sym);
    let r = exec_arg(&mut w, "dev.article", Some(&format!("produkt={id};katalog={}", cat.display())));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("GV2-TEST9") && r.message.contains("beschriftet"), "{}", r.message);
    assert_eq!(sym_typ(&w, sym), "GV2-TEST9");
    assert!(w.undo());
    assert_eq!(sym_typ(&w, sym), before);
    assert!(!w.flags().can_undo);
    select(&mut w, PAGE, DEV);
    // Typ statt Kennung geht ebenfalls; unbekannte Produkte sind ein Fehler ohne Schritt
    let r = exec_arg(&mut w, "dev.article", Some(&format!("produkt=gv2-test9;katalog={}", cat.display())));
    assert!(r.ok, "{}", r.message);
    assert!(w.undo());
    select(&mut w, PAGE, DEV);
    let r = exec_arg(&mut w, "dev.article", Some(&format!("produkt=gibtsnicht;katalog={}", cat.display())));
    assert!(!r.ok && !w.flags().can_undo);
}

#[test]
fn an_auxiliary_block_is_handed_to_another_master_in_one_undo_step() {
    // fremd (nur hier): die Mehrzweckhalle hat kein Teilsymbol mit Hauptgerät (Hilfsschalterblock am Schütz)
    let p = kxtest::Projekt::mehrzweckhalle("articles-aux");
    let mut w = Workspace::open(p.path());
    // ein Hauptgerät ist kein Teilsymbol
    let m = w.doc.model(102).unwrap();
    let part = m.devices.iter().find(|d| d.role == kxmodel::Role::Part && d.class == kxmodel::Class::Terminal).unwrap();
    let sym = part.placement.unwrap();
    w.select_ids(102, [m.devices.iter().find(|d| d.role == kxmodel::Role::Main).unwrap().symbol]);
    let r = exec_arg(&mut w, "dev.aux", Some("master=1"));
    assert!(!r.ok && r.message.contains("kein Teilsymbol"), "{}", r.message);
    // Move a terminal between strips by id and by tag.
    w.select_ids(102, [part.symbol]);
    let d = w.device_detail().unwrap();
    assert_eq!((d.sym.as_i64(), d.aux), (sym.as_i64(), true), "{d:?}");
    let master0 = d.master.expect("das Teilsymbol gehört zu einem Hauptgerät");
    let cands = w.aux_candidates().unwrap();
    assert!(cands.iter().any(|c| c.sym == master0) && cands.len() >= 2, "{cands:?}");
    let other = cands.iter().find(|c| c.sym != master0).unwrap().clone();
    // ohne Angabe: Kandidaten nennen
    let r = exec_arg(&mut w, "dev.aux", None);
    assert!(!r.ok && r.message.contains("Zu welchem Gerät"), "{}", r.message);
    assert!(!w.flags().can_undo);
    // dasselbe Gerät noch einmal: nichts zu tun, kein Schritt
    let same = cands.iter().find(|c| c.sym == master0).unwrap().sym;
    let r = exec_arg(&mut w, "dev.aux", Some(&format!("master={same}")));
    assert!(r.ok && r.message.contains("gehört schon"), "{}", r.message);
    assert!(!w.flags().can_undo);
    // anderes Hauptgerät
    let r = exec_arg(&mut w, "dev.aux", Some(&format!("master={}", other.sym)));
    assert!(r.ok, "{}", r.message);
    assert_eq!(sym_master(&w, sym.as_i64()), Some(other.sym));
    assert!(w.undo());
    assert_eq!(sym_master(&w, sym.as_i64()), Some(master0));
    assert!(!w.flags().can_undo);
    w.select_ids(102, [part.symbol]);
    // nach Kennzeichen
    let r = exec_arg(&mut w, "dev.aux", Some(&format!("master={}", other.tag.trim())));
    assert!(r.ok, "{}", r.message);
    assert_eq!(sym_master(&w, sym.as_i64()), Some(other.sym));
    // unbekanntes Gerät
    assert!(w.undo());
    w.select_ids(102, [part.symbol]);
    let r = exec_arg(&mut w, "dev.aux", Some("master=gibtsnicht"));
    assert!(!r.ok && !w.flags().can_undo);
}

// ================================================================== Makros

#[test]
fn macros_are_saved_listed_and_deleted_without_touching_the_schema() {
    let macros_dir = temp("macros").join("Makros");
    let nets_dir = temp("macros-n").join("Netze");
    let (mut w, _p) = open("macros");
    // ohne Auswahl: Makro geht nicht
    let r = macros::macro_save(&mut w, "makro", "M1", Some(&macros_dir), None);
    assert!(!r.ok && r.message.contains("wählen"), "{}", r.message);
    assert!(macros::macro_list(Some(&macros_dir), Some(&nets_dir)).is_empty());
    // mit Auswahl: gespeichert, das Schema bleibt unverändert
    select(&mut w, PAGE, DEV);
    let dirty = w.doc.is_dirty();
    let r = macros::macro_save(&mut w, "makro", "Mein Makro", Some(&macros_dir), None);
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.doc.is_dirty(), dirty);
    assert!(!w.flags().can_undo);
    // ein Netz ohne Auswahl nimmt das ganze Blatt
    w.view.clear_selection();
    w.view.set_sel_page(PAGE);
    let r = macros::macro_save(&mut w, "netz", "Mein Netz", None, Some(&nets_dir));
    assert!(r.ok, "{}", r.message);
    let list = macros::macro_list(Some(&macros_dir), Some(&nets_dir));
    assert_eq!(list.iter().map(|m| (m.name.as_str(), m.kind)).collect::<Vec<_>>(), vec![("Mein Makro", "makro"), ("Mein Netz", "netz")]);
    assert!(list.iter().all(|m| m.bytes > 0));
    // Name fehlt, Art unbekannt
    assert!(!macros::macro_save(&mut w, "makro", "  ", Some(&macros_dir), None).ok);
    assert!(!macros::macro_save(&mut w, "quatsch", "X", Some(&macros_dir), None).ok);
    // Befehl mit Ordner
    select(&mut w, PAGE, DEV);
    let r = exec_arg(&mut w, "insert.macro.save", Some(&format!("name=Per Befehl;art=makro;ordner={}", macros_dir.display())));
    assert!(r.ok, "{}", r.message);
    assert_eq!(macros::macro_list(Some(&macros_dir), Some(&nets_dir)).len(), 3);
    let r = exec_arg(&mut w, "insert.macro.save", Some(&format!("loeschen=Per Befehl;art=makro;ordner={}", macros_dir.display())));
    assert!(r.ok, "{}", r.message);
    // löschen: nur was in der Liste steht, kein Pfad
    assert!(macros::macro_delete("makro", "..\\Mein Netz", Some(&macros_dir), None).is_err());
    assert!(macros::macro_delete("makro", "gibtsnicht", Some(&macros_dir), None).is_err());
    assert!(macros::macro_delete("makro", "Mein Makro", Some(&macros_dir), None).is_ok());
    assert!(macros::macro_delete("netz", "Mein Netz", None, Some(&nets_dir)).is_ok());
    assert!(macros::macro_list(Some(&macros_dir), Some(&nets_dir)).is_empty());
}
