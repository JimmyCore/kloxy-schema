//! Tests der Artikel (Modul `articles`) und der Makros (Modul `macros`): Artikelliste der Firma (lesen, prüfen, speichern,
//! Preisliste einlesen, ausgeben, Typen des Projekts), Typ und Artikel am Gerät, Hilfskontakte, Makros speichern und löschen.
//! Alles Schreiben geht in Temp-Ordner (Firmenliste, Katalog, Makros); die Geräte-Befehle laufen auf einer Kopie des
//! Beispielprojekts.

use mscore::articles::{self, ArtRow, ArtSources};
use mscore::catalog_edit::{self as ce, ProductInput};
use mscore::macros;
use mscore::{exec_arg, Workspace};
use std::path::{Path, PathBuf};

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

/// Arbeitskopie von Schema_A3.ewf in einem frischen Ordner.
fn work_copy(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    assert!(src.is_dir(), "Beispielprojekt fehlt: {}", src.display());
    let dir = std::env::temp_dir().join(format!("mscore-art-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    dst
}

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mscore-art-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn open(tag: &str) -> Workspace {
    let w = Workspace::open(&work_copy(tag));
    assert!(w.is_open(), "{:?}", w.error);
    w
}

fn row(typ: &str, price: &str) -> ArtRow {
    ArtRow { typ: typ.into(), price: price.into(), ..Default::default() }
}

/// Wählt das Objekt (Symbol des Geräts) auf dem Blatt.
fn select(w: &mut Workspace, page: i64, obj: usize) {
    w.sel_page = page;
    w.set_sel(vec![obj]);
}

fn sym_typ(w: &Workspace, sym: i64) -> String {
    w.session.as_ref().unwrap().project().and_then(|p| p.sym(sym)).and_then(|r| r.get_str("typ")).unwrap_or_default().trim().to_string()
}

fn sym_master(w: &Workspace, sym: i64) -> Option<kxmodel::PlacementId> {
    w.session.as_ref().unwrap().project().and_then(|p| p.sym(sym)).and_then(msformat::session::xref::master_of).map(msformat::devices::placement_id)
}

// ================================================================== Artikelliste der Firma

#[test]
fn the_company_list_is_saved_checked_and_kept_with_a_backup() {
    let dir = temp("list");
    let l = articles::article_list(Some(&dir));
    assert!(!l.exists && l.rows.is_empty() && l.problems.is_empty());
    assert!(l.file.ends_with("schemagpt-preise.csv"));
    // speichern: leere Typen fallen weg, ETIM wird ordentlich geschrieben
    let mut r1 = row("GV2P05", "12,50");
    r1.etim = "ec42".into();
    r1.supplier = "Elektro AG".into();
    let l = articles::article_save(Some(&dir), &[r1, row("  ", "9"), row("LRD32", "1'250.50")]).unwrap();
    assert!(l.exists && l.rows.len() == 2 && l.problems.is_empty(), "{:?}", l.problems);
    assert_eq!(l.rows[0].etim, "EC000042");
    let text = std::fs::read_to_string(&l.file).unwrap();
    assert!(text.starts_with('\u{feff}') && text.contains("GV2P05;12.50;Elektro AG;EC000042"), "{text}");
    assert!(!dir.join("schemagpt-preise.csv.bak").exists(), "beim ersten Speichern gibt es noch nichts zu sichern");
    // nochmals speichern: die Sicherung liegt daneben; Befunde stehen in der Antwort, verhindern das Speichern nicht
    let l = articles::article_save(Some(&dir), &[row("A1", "x"), row("A1", "-3"), row("A2", "5")]).unwrap();
    assert!(dir.join("schemagpt-preise.csv.bak").is_file());
    assert_eq!(l.rows.len(), 3);
    assert!(l.problems.iter().any(|p| p.text.contains("mehrfach")) && l.problems.iter().any(|p| p.text.contains("nicht lesbar")), "{:?}", l.problems);
    assert_eq!(articles::article_list(Some(&dir)).rows.len(), 3);
    // die Prüfung ohne Speichern
    assert!(articles::article_check(&[row("B", "1"), row("B", "2")]).iter().any(|p| p.row == 1));
    assert!(articles::article_check(&[row("B", "1")]).is_empty());
}

#[test]
fn a_price_list_is_merged_and_exported() {
    let dir = temp("import");
    articles::article_save(Some(&dir), &[ArtRow { supplier: "Alt AG".into(), ..row("GV2P05", "10") }, row("LRD32", "20")]).unwrap();
    // eine fremde Preisliste: andere Spaltennamen, Komma-Preise, Windows-Zeichensatz
    let f = dir.join("fremd.csv");
    std::fs::write(&f, "Artikel;Preis netto;Hersteller\r\nGV2P05;11,00;\r\nNEU1;5,5;Schneider\r\nLRD32;;\r\n").unwrap();
    let r = articles::article_import(Some(&dir), &f).unwrap();
    assert_eq!((r.added, r.updated, r.list.rows.len()), (1, 1, 3), "{}", r.message);
    let get = |t: &str| r.list.rows.iter().find(|x| x.typ == t).cloned().unwrap();
    assert_eq!(get("GV2P05").price, "11.00");
    assert_eq!(get("GV2P05").supplier, "Alt AG", "leere Zellen löschen nichts");
    assert_eq!(get("LRD32").price, "20.00");
    assert_eq!(get("NEU1").maker, "Schneider");
    // ohne Typspalte oder ohne Artikel: Fehler, die Liste bleibt
    let bad = dir.join("kaputt.csv");
    std::fs::write(&bad, "Name;Wert\r\na;1\r\n").unwrap();
    assert!(articles::article_import(Some(&dir), &bad).is_err());
    std::fs::write(&bad, "Typ;Preis\r\n").unwrap();
    assert!(articles::article_import(Some(&dir), &bad).unwrap_err().contains("keine Artikel"));
    assert!(articles::article_import(Some(&dir), &dir.join("gibtsnicht.csv")).is_err());
    assert_eq!(articles::article_list(Some(&dir)).rows.len(), 3);
    // ausgeben
    let to = dir.join("aus.csv");
    assert_eq!(articles::article_export(Some(&dir), &to).unwrap(), 3);
    let t = std::fs::read_to_string(&to).unwrap();
    assert!(t.contains("Typ;Preis;Lieferant;ETIM") && t.contains("NEU1;5.50"), "{t}");
}

#[test]
fn types_of_the_project_come_into_the_list_once() {
    let dir = temp("types-firma");
    let w = open("types");
    let src = ArtSources { company_dir: Some(dir.clone()), ..Default::default() };
    let add = articles::article_project_types(&w, &[], &src).unwrap();
    assert!(add.iter().any(|r| r.typ == "GV2P05"), "{:?}", add.iter().map(|r| &r.typ).collect::<Vec<_>>());
    assert!(add.iter().all(|r| !r.typ.trim().is_empty()));
    let saved = articles::article_save(Some(&dir), &add).unwrap();
    let again = articles::article_project_types(&w, &saved.rows, &src).unwrap();
    assert!(again.is_empty(), "alles ist schon in der Liste: {:?}", again.iter().map(|r| &r.typ).collect::<Vec<_>>());
}

// ================================================================== Gerät

fn catalog_with_product(tag: &str, terminals: &str) -> (PathBuf, String) {
    let dir = temp(tag).join("Katalog");
    assert_eq!(mscatalog::Catalog::init_with_seed(&dir, &mscatalog::Author("Test".into())).unwrap(), 18);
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
    let mut w = open("type");
    // ohne Auswahl
    let r = exec_arg(&mut w, "dev.type", Some("typ=X1"));
    assert!(!r.ok && r.message.contains("Kein Gerät"), "{}", r.message);
    assert!(!w.flags().can_undo);
    // Schütz auf Blatt 12 (Sym 76, Typ CA2KN31P7)
    select(&mut w, 12, 154);
    let d = w.device_detail().expect("Gerät gewählt");
    assert_eq!((d.page, d.sym.as_i64(), d.typ.as_str(), d.aux), (12, 76, "CA2KN31P7", false));
    assert!(d.kind.starts_with("MKon"));
    let (cat, _) = catalog_with_product("type-cat", "1, 2");
    let r = exec_arg(&mut w, "dev.type", Some(&format!("typ=NEUTYP 1;katalog={}", cat.display())));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("NEUTYP 1") && !r.changed.is_empty());
    assert_eq!(sym_typ(&w, 76), "NEUTYP 1");
    assert_eq!(w.device_detail().unwrap().typ, "NEUTYP 1");
    assert!(w.undo());
    assert_eq!(sym_typ(&w, 76), "CA2KN31P7");
    assert!(!w.flags().can_undo, "genau ein Rückgängig-Schritt");
    select(&mut w, 12, 154);
    // leerer Typ entfernt den Typ
    let r = exec_arg(&mut w, "dev.type", Some(&format!("typ=;katalog={}", cat.display())));
    assert!(r.ok && r.message.contains("entfernt"), "{}", r.message);
    assert_eq!(sym_typ(&w, 76), "");
}

#[test]
fn type_candidates_come_from_the_manufacturer_data_the_company_list_and_the_catalog() {
    let dir = temp("cand-firma");
    articles::article_save(Some(&dir), &[ArtRow { name: "Firmenschütz".into(), maker: "Eigen".into(), ..row("ZZ-FIRMA-1", "7") }]).unwrap();
    let (cat, _) = catalog_with_product("cand-cat", "1,2");
    let src = ArtSources { company_dir: Some(dir), catalog_dir: Some(cat), ..Default::default() };
    let mut w = open("cand");
    select(&mut w, 12, 154);
    let all = w.type_candidates("gv2", None, 500, &src);
    assert!(all.iter().any(|c| c.source == "artikeldaten"), "Artikeldaten der Hersteller");
    assert!(all.iter().any(|c| c.typ == "GV2-TEST9" && c.source == "katalog"));
    assert!(all.iter().all(|c| format!("{} {} {} {}", c.typ, c.name, c.maker, c.group).to_lowercase().contains("gv2")));
    let f = w.type_candidates("firmen zz-firma", None, 10, &src);
    assert_eq!(f.len(), 1);
    assert_eq!((f[0].source, f[0].price), ("firma", Some(7.0)));
    // nur die Gruppe des Symbols: die Gruppe stammt aus der Artikeldaten-Auswahl
    let any = w.type_candidates("", None, 5, &src);
    assert_eq!(any.len(), 5);
    let g = all.iter().find(|c| c.source == "artikeldaten" && !c.group.is_empty()).map(|c| c.group.clone());
    if let Some(g) = g {
        let only = w.type_candidates("", Some(&g), 1000, &src);
        assert!(!only.is_empty() && only.iter().all(|c| c.group == g && c.source == "artikeldaten"));
    }
}

#[test]
fn an_article_of_the_catalog_gives_the_device_its_type_and_terminal_labels() {
    let (cat, id) = catalog_with_product("assign-cat", "A1, A2");
    let src = ArtSources { catalog_dir: Some(cat.clone()), ..Default::default() };
    let mut w = open("assign");
    let r = exec_arg(&mut w, "dev.article", Some(&format!("produkt={id}")));
    assert!(!r.ok, "ohne Auswahl");
    assert_eq!(w.article_products("schneider", 10, &src).len(), 1);
    assert!(w.article_products("gibtsnicht", 10, &src).is_empty());
    select(&mut w, 12, 154);
    let plan = w.article_plan(&id, &src).unwrap();
    assert!(plan.rows.iter().any(|r| r.0 == "Artikel" && r.2.contains("GV2-TEST9")), "{:?}", plan.rows);
    assert!(plan.pins.iter().any(|p| p.2 == "A1"), "{:?}", plan.pins);
    let before = sym_typ(&w, 76);
    let r = exec_arg(&mut w, "dev.article", Some(&format!("produkt={id};katalog={}", cat.display())));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("GV2-TEST9") && r.message.contains("beschriftet"), "{}", r.message);
    assert_eq!(sym_typ(&w, 76), "GV2-TEST9");
    assert!(w.undo());
    assert_eq!(sym_typ(&w, 76), before);
    assert!(!w.flags().can_undo);
    select(&mut w, 12, 154);
    // Typ statt Kennung geht ebenfalls; unbekannte Produkte sind ein Fehler ohne Schritt
    let r = exec_arg(&mut w, "dev.article", Some(&format!("produkt=gv2-test9;katalog={}", cat.display())));
    assert!(r.ok, "{}", r.message);
    assert!(w.undo());
    select(&mut w, 12, 154);
    let r = exec_arg(&mut w, "dev.article", Some(&format!("produkt=gibtsnicht;katalog={}", cat.display())));
    assert!(!r.ok && !w.flags().can_undo);
}

#[test]
fn an_auxiliary_block_is_handed_to_another_master_in_one_undo_step() {
    let mut w = open("aux");
    // ein Hauptgerät ist kein Teilsymbol
    select(&mut w, 12, 154);
    let r = exec_arg(&mut w, "dev.aux", Some("master=1"));
    assert!(!r.ok && r.message.contains("kein Teilsymbol"), "{}", r.message);
    // Teilsymbol mKon_S (Sym 78 auf Blatt 12), Hauptgeräte MKon_S: 77 (Blatt 12) und 66 (Blatt 11)
    select(&mut w, 12, 176);
    let d = w.device_detail().unwrap();
    assert_eq!((d.sym.as_i64(), d.aux), (78, true), "{d:?}");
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
    assert_eq!(sym_master(&w, 78), Some(other.sym));
    assert!(w.undo());
    assert_eq!(sym_master(&w, 78), Some(master0));
    assert!(!w.flags().can_undo);
    select(&mut w, 12, 176);
    // nach Kennzeichen
    let r = exec_arg(&mut w, "dev.aux", Some(&format!("master={}", other.tag.trim())));
    assert!(r.ok, "{}", r.message);
    assert_eq!(sym_master(&w, 78), Some(other.sym));
    // unbekanntes Gerät
    assert!(w.undo());
    select(&mut w, 12, 176);
    let r = exec_arg(&mut w, "dev.aux", Some("master=gibtsnicht"));
    assert!(!r.ok && !w.flags().can_undo);
}

// ================================================================== Makros

#[test]
fn macros_are_saved_listed_and_deleted_without_touching_the_schema() {
    let macros_dir = temp("macros").join("Makros");
    let nets_dir = temp("macros-n").join("Netze");
    let mut w = open("macros");
    // ohne Auswahl: Makro geht nicht
    let r = macros::macro_save(&mut w, "makro", "M1", Some(&macros_dir), None);
    assert!(!r.ok && r.message.contains("wählen"), "{}", r.message);
    assert!(macros::macro_list(Some(&macros_dir), Some(&nets_dir)).is_empty());
    // mit Auswahl: gespeichert, das Schema bleibt unverändert
    select(&mut w, 12, 154);
    let dirty = w.session.as_ref().unwrap().is_dirty();
    let r = macros::macro_save(&mut w, "makro", "Mein Makro", Some(&macros_dir), None);
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.session.as_ref().unwrap().is_dirty(), dirty);
    assert!(!w.flags().can_undo);
    // ein Netz ohne Auswahl nimmt das ganze Blatt
    w.selection.clear();
    w.sel_page = 12;
    let r = macros::macro_save(&mut w, "netz", "Mein Netz", None, Some(&nets_dir));
    assert!(r.ok, "{}", r.message);
    let list = macros::macro_list(Some(&macros_dir), Some(&nets_dir));
    assert_eq!(list.iter().map(|m| (m.name.as_str(), m.kind)).collect::<Vec<_>>(), vec![("Mein Makro", "makro"), ("Mein Netz", "netz")]);
    assert!(list.iter().all(|m| m.bytes > 0));
    // Name fehlt, Art unbekannt
    assert!(!macros::macro_save(&mut w, "makro", "  ", Some(&macros_dir), None).ok);
    assert!(!macros::macro_save(&mut w, "quatsch", "X", Some(&macros_dir), None).ok);
    // Befehl mit Ordner
    select(&mut w, 12, 154);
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
