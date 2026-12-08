//! Tests der Struktur im Kern: neue Anlage, Anlage/Ort ändern, Ebenen, Blatt-Eigenschaften, Blattart, Vorlage sichern,
//! zuletzt geöffnete Projekte. Arbeitet nur mit einer Kopie des Beispielprojekts Schema_A3.

use mscore::structure::{recent_add_to, recent_read, recent_remove_from, PagePatch, PlaceLevel, PlantLevel, PlantNew};
use mscore::{exec_arg, Workspace};
use std::path::Path;

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("structure-{tag}"))
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open(proj.path());
    assert!(w.info().error.is_none(), "{:?}", w.info().error);
    (w, proj)
}

/// Fremd (Schema_A3): für die Tests, die die Mehrzweckhalle noch nicht abbildet (Testplan T4).
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("structure-{tag}"))
}

/// Fremd (Schema_A3): für die Tests, die die Mehrzweckhalle noch nicht abbildet (Testplan T4).
fn open_a3(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy_a3(tag);
    let w = Workspace::open(proj.path());
    assert!(w.info().error.is_none(), "{:?}", w.info().error);
    (w, proj)
}

/// Fassung mit den Blättern von Schema_A3 (für die Tests dort, Testplan T4).
fn form_from_page_fremd(w: &Workspace, tag: &str) -> String {
    let f = std::env::temp_dir().join(format!("mscore-form-{tag}-{}.ewd", std::process::id()));
    let _ = std::fs::remove_file(&f);
    w.save_template(12, &f).expect("Vorlage sichern");
    f.display().to_string()
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
    nums.into_iter().map(|n| w.page_bytes(n).0).collect()
}

/// Ein Formular für neue Blätter: Blatt 12 als Vorlage gesichert (so unabhängig von den Bibliotheken des Rechners).
fn form_from_page(w: &Workspace, tag: &str) -> String {
    let f = std::env::temp_dir().join(format!("mscore-form-{tag}-{}.ewd", std::process::id()));
    let _ = std::fs::remove_file(&f);
    w.save_template(102, &f).expect("Vorlage sichern");
    f.display().to_string()
}

fn plant(anl: &str, ort: &str, first: i64, titles: &[&str], form: &str) -> PlantNew {
    PlantNew { anl: anl.into(), ort: ort.into(), name: "Heizgruppe Nord".into(), first, titles: titles.iter().map(|t| t.to_string()).collect(), form: form.into() }
}

#[test]
fn new_plant_creates_the_sheets_with_plant_and_place_as_one_undo_step() {
    let (mut w, _p) = open_a3("plant-new");
    let form = form_from_page_fremd(&w, "plant-new");
    let before_pages = w.info().pages.len();
    let before = all_bytes(&mut w);
    let info = w.structure_info();
    assert!(info.is_project && info.suggest_first >= 100 && !info.suggest_anl.is_empty());

    let r = w.plant_new(plant("=H12", "+SGK01", 100, &["Prinzipschema", "Steuerung", "DDC"], &form)).expect("Anlage anlegen");
    assert_eq!(r.pages, vec![100, 101, 102]);
    assert_eq!(r.info.pages.len(), before_pages + 3);
    let groups = w.structure_info().groups;
    let g = groups.iter().find(|g| g.anl == "H12" && g.ort == "SGK01").expect("Gruppe =H12 +SGK01");
    assert_eq!(g.pages.iter().map(|p| p.num).collect::<Vec<_>>(), vec![100, 101, 102]);
    assert_eq!(g.name, "Heizgruppe Nord");
    assert_eq!(g.pages[1].title, "Steuerung");
    assert!(w.info().dirty && w.info().can_undo);
    // Bezeichnung liegt im Sidecar
    assert_eq!(w.kp.as_ref().unwrap().anlagen.get("H12").map(String::as_str), Some("Heizgruppe Nord"));

    // genau ein Schritt zurück
    assert!(w.undo());
    assert_eq!(w.info().pages.len(), before_pages);
    assert!(w.structure_info().groups.iter().all(|g| g.anl != "H12"));
    assert_eq!(all_bytes(&mut w), before);
}

#[test]
fn new_plant_takes_the_next_free_numbers_and_rejects_bad_input_without_a_trace() {
    let (mut w, _p) = open("plant-bad");
    let form = form_from_page(&w, "plant-bad");
    // Blatt 12 und 13 gibt es schon: die neue Anlage weicht auf freie Nummern aus
    let r = w.plant_new(plant("H20", "", 102, &["A", "B"], &form)).expect("weicht aus");
    assert_eq!(r.pages.len(), 2);
    assert!(r.pages.iter().all(|n| !(100..=105).contains(n)), "nicht auf vorhandenen Blättern: {:?}", r.pages);
    assert!(w.undo());
    let n = w.info().pages.len();
    let bytes = all_bytes(&mut w);
    for (p, why) in [
        (plant("", "", 100, &["A"], &form), "Anlage leer"),
        (plant("H 1", "", 100, &["A"], &form), "Leerzeichen"),
        (plant("H1", "S;1", 100, &["A"], &form), "Semikolon im Ort"),
        (plant("H1", "", 100, &["", "  "], &form), "keine Titel"),
        (plant("H1", "", 0, &["A"], &form), "Blatt 0"),
        (plant("H1", "", 100, &["A"], "gibt-es-nicht.ewd"), "Formular fehlt"),
    ] {
        assert!(w.plant_new(p).is_err(), "{why}");
    }
    assert_eq!(w.info().pages.len(), n);
    assert!(!w.info().can_undo, "kein Schritt bei abgelehnter Eingabe");
    assert_eq!(all_bytes(&mut w), bytes);
}

#[test]
fn change_plant_and_place_follows_the_devices_and_is_one_step() {
    let (mut w, _p) = open_a3("plant-change");
    let before = all_bytes(&mut w);
    let r = w.plant_change(12, 13, Some("=H77".into()), Some("+SGK09".into())).expect("ändern");
    assert_eq!(r.pages, vec![12, 13]);
    for n in [12, 13] {
        let ps = w.session.as_ref().unwrap().page_settings(n).unwrap();
        assert_eq!((ps.anl.as_str(), ps.ort.as_str()), ("H77", "SGK09"));
    }
    // die Kennzeichen der Geräte auf den Blättern folgen
    let p = w.session.as_ref().unwrap().project().unwrap();
    let on_12: Vec<i64> = p.symbols().filter(|s| s.get_str("lage").map(|l| l.trim().starts_with("12.")).unwrap_or(false)).filter_map(|s| s.get_str("ken")?.trim().parse().ok()).collect();
    assert!(!on_12.is_empty());
    assert!(on_12.iter().filter_map(|k| p.ken(*k)).all(|k| k.get_str("anl").as_deref() == Some("H77") && k.get_str("ort").as_deref() == Some("SGK09")));
    assert!(w.undo());
    assert_eq!(all_bytes(&mut w), before);
    assert!(!w.info().can_undo);

    // nichts zu ändern: kein Schritt
    let r = w.plant_change(12, 13, Some("H77".into()), None).unwrap();
    assert!(w.info().can_undo);
    assert!(r.message.contains("geändert"));
    let steps = w.info().can_undo;
    let again = w.plant_change(12, 13, Some("H77".into()), None).unwrap();
    assert!(again.message.contains("schon so"), "{}", again.message);
    assert_eq!(w.info().can_undo, steps);
    assert!(w.undo());
    assert!(!w.info().can_undo, "der zweite Aufruf hat keinen Schritt angelegt");

    // Fehler
    assert!(w.plant_change(13, 12, Some("H1".into()), None).is_err());
    assert!(w.plant_change(900, 999, Some("H1".into()), None).is_err());
    assert!(w.plant_change(12, 13, None, None).is_err());
    assert!(w.plant_change(12, 13, Some("H 1".into()), None).is_err());
    assert!(!w.info().can_undo);
}

#[test]
fn levels_are_saved_in_the_plant_model_and_survive_reopening() {
    let proj = work_copy_a3("levels");
    let path = proj.path().to_path_buf();
    let mut w = Workspace::open(&path);
    // das Beispielprojekt hat eine Anlage =LC31.D2 am Ort +3E2
    let lv = w.levels();
    assert_eq!(lv.plants.iter().map(|p| p.anl.as_str()).collect::<Vec<_>>(), vec!["LC31.D2"]);
    assert_eq!(lv.places.iter().map(|o| o.ort.as_str()).collect::<Vec<_>>(), vec!["3E2"]);
    assert_eq!(lv.example, "=LC31.D2+3E2-K1");

    let plant = |name: &str, f: &str| PlantLevel { anl: "LC31.D2".into(), name: name.into(), function: f.into() };
    let m = w.levels_set(&[plant("Lüftung", "0100")], &[PlaceLevel { ort: "3E2".into(), parent: "B1.E2".into() }]).unwrap();
    assert!(m.contains("gespeichert"), "{m}");
    assert_eq!(w.levels().example, "==0100=LC31.D2++B1.E2+3E2-K1");
    assert_eq!(w.levels().plants[0].name, "Lüftung");
    // gleiche Werte noch einmal: unverändert
    assert!(w.levels_set(&[plant("Lüftung", "0100")], &[]).unwrap().contains("unverändert"));
    // Ebenen sind kein Rückgängig-Schritt des Schemas
    assert!(!w.info().can_undo && !w.info().dirty);

    // Fehler: Strichpunkt im Text, ungültiges Kennzeichen
    assert!(w.levels_set(&[plant("a;b", "")], &[]).is_err());
    assert!(w.levels_set(&[PlantLevel { anl: "H 12".into(), name: String::new(), function: String::new() }], &[]).is_err());

    // Befehl mit Argument
    let o = exec_arg(&mut w, "proj.levels", Some("fn:LC31.D2=0200;ort:3E2=B2"));
    assert!(o.ok, "{}", o.message);
    assert_eq!(w.levels().example, "==0200=LC31.D2++B2+3E2-K1");
    assert!(!exec_arg(&mut w, "proj.levels", Some("fn:H99=1")).ok, "unbekannte Anlage");
    assert!(exec_arg(&mut w, "proj.levels", None).message.contains("Beispiel"));
    // leere Werte entfernen
    let o = exec_arg(&mut w, "proj.levels", Some("fn:LC31.D2=;ort:3E2="));
    assert!(o.ok);
    assert_eq!(w.levels().example, "=LC31.D2+3E2-K1");
    exec_arg(&mut w, "proj.levels", Some("fn:LC31.D2=0200;ort:3E2=B2"));

    // nach dem Neuladen noch da (Sidecar auf der Platte)
    let w2 = Workspace::open(&path);
    assert_eq!(w2.levels().example, "==0200=LC31.D2++B2+3E2-K1");
}

#[test]
fn page_properties_change_title_index_plant_and_place_in_one_step() {
    let (mut w, _p) = open_a3("page-props");
    let before = all_bytes(&mut w);
    let p = w.page_props(12).unwrap();
    assert_eq!(p.num, 12);
    assert!(p.is_project && !p.title.is_empty());
    assert_eq!(p.kind, "auto");
    assert_eq!(p.shown, "elektro");

    let r = w.page_props_set(12, &PagePatch { title: Some("Neuer Titel".into()), idx: Some("b".into()), anl: Some("H5".into()), ort: Some("E1".into()) }).unwrap();
    assert!(r.message.contains("geändert"));
    let q = w.page_props(12).unwrap();
    assert_eq!((q.title.as_str(), q.idx.as_str(), q.anl.as_str(), q.ort.as_str()), ("Neuer Titel", "b", "H5", "E1"));
    assert_eq!(r.info.pages.iter().find(|p| p.num == 12).unwrap().title, "Neuer Titel");
    assert!(w.undo());
    assert_eq!(all_bytes(&mut w), before);
    assert!(!w.info().can_undo);

    // leeren: Anlage und Ort entfernen
    w.page_props_set(12, &PagePatch { anl: Some("H5".into()), ..Default::default() }).unwrap();
    w.page_props_set(12, &PagePatch { anl: Some("".into()), ..Default::default() }).unwrap();
    assert_eq!(w.page_props(12).unwrap().anl, "");
    assert!(w.undo() && w.undo());

    // unverändert: kein Schritt; ungültig: Fehler ohne Spur
    let same = w.page_props_set(12, &PagePatch { title: Some(p.title.clone()), ..Default::default() }).unwrap();
    assert!(same.message.contains("unverändert"));
    assert!(!w.info().can_undo);
    assert!(w.page_props_set(12, &PagePatch { title: Some("  ".into()), ..Default::default() }).is_err());
    assert!(w.page_props_set(12, &PagePatch { anl: Some("H 5".into()), ..Default::default() }).is_err());
    assert!(w.page_props_set(999, &PagePatch { title: Some("x".into()), ..Default::default() }).is_err());
    assert!(!w.info().can_undo);

    // als Befehl
    let o = exec_arg(&mut w, "sheet.props", Some("blatt=12;titel=Per Befehl"));
    assert!(o.ok && w.page_props(12).unwrap().title == "Per Befehl", "{}", o.message);
    let o = exec_arg(&mut w, "sheet.props", Some("blatt=12"));
    assert!(o.ok && o.message.contains("Per Befehl"));
}

#[test]
fn sheet_kind_is_chosen_saved_and_follows_the_page() {
    let proj = work_copy("sheet-kind");
    let path = proj.path().to_path_buf();
    let mut w = Workspace::open(&path);
    assert_eq!(w.info().pages.iter().find(|p| p.num == 102).unwrap().kind, "elektro");
    let r = w.sheet_kind_set(102, "prinzip").unwrap();
    assert_eq!(r.info.pages.iter().find(|p| p.num == 102).unwrap().kind, "prinzip");
    assert_eq!(w.page_props(102).unwrap().kind, "prinzip");
    // erneut dasselbe: nichts zu tun
    assert!(w.sheet_kind_set(102, "prinzip").unwrap().message.contains("schon"));
    // Blatt verschieben: die Wahl wandert mit
    w.page_move(102, 60).unwrap();
    assert_eq!(w.page_props(60).unwrap().kind, "prinzip");
    assert!(!w.kp.as_ref().unwrap().sheet_kinds.contains_key(&12));
    // gespeichert und beim Öffnen angewendet
    w.save().unwrap();
    let w2 = Workspace::open(&path);
    assert_eq!(w2.info().pages.iter().find(|p| p.num == 60).unwrap().kind, "prinzip");
    // zurück auf Automatisch
    let mut w = w2;
    w.sheet_kind_set(60, "auto").unwrap();
    assert_eq!(w.info().pages.iter().find(|p| p.num == 60).unwrap().kind, "elektro");
    // Fehler
    assert!(w.sheet_kind_set(60, "quatsch").is_err());
    assert!(w.sheet_kind_set(999, "auto").is_err());
    // Befehl
    let o = exec_arg(&mut w, "sheet.kind", Some("blatt=60;art=prinzip"));
    assert!(o.ok, "{}", o.message);
    // Entfernen löscht die Wahl
    w.page_remove(60).unwrap();
    assert!(!w.kp.as_ref().unwrap().sheet_kinds.contains_key(&60));
}

#[test]
fn page_as_template_writes_a_document_and_refuses_bad_targets() {
    let (w, _p) = open("template");
    let dir = std::env::temp_dir().join(format!("mscore-tpl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // ohne Endung wird .ewd ergänzt
    let p = w.save_template(102, &dir.join("Vorlage_12")).unwrap();
    assert!(p.extension().unwrap() == "ewd" && p.is_file());
    let doc = msformat::doc::Doc::load(&p).expect("die Vorlage lässt sich wieder lesen");
    assert_eq!(doc.objects.len(), w.session.as_ref().unwrap().doc(102).unwrap().objects.len());
    assert!(w.save_template(102, &dir.join("gibt-es-nicht").join("x.ewd")).is_err());
    assert!(w.save_template(999, &dir.join("y.ewd")).is_err());

    // als Befehl: ein vorhandenes Ziel wird nicht überschrieben
    let mut w = w;
    let o = exec_arg(&mut w, "sheet.template", Some(&p.display().to_string()));
    assert!(!o.ok && o.message.contains("schon"), "{}", o.message);
    let o = exec_arg(&mut w, "sheet.template", Some(&dir.join("zwei.ewd").display().to_string()));
    assert!(o.ok, "{}", o.message);
    assert!(!w.info().can_undo, "Vorlage sichern ändert das Schema nicht");
}

#[test]
fn new_plant_runs_as_command_with_trade_defaults() {
    let (mut w, _p) = open("plant-cmd");
    let form = form_from_page(&w, "plant-cmd");
    let n = w.info().pages.len();
    let o = exec_arg(&mut w, "proj.plant.new", Some(&format!("anl=L03;ort=SGK02;name=Lüftung Ost;gewerk=L;erstes=200;formular={form}")));
    assert!(o.ok, "{}", o.message);
    assert_eq!(w.info().pages.len(), n + 5, "Lüftung hat fünf Blätter");
    assert!(w.structure_info().groups.iter().any(|g| g.anl == "L03" && g.ort == "SGK02" && g.pages.len() == 5 && g.name == "Lüftung Ost"));
    // das Gewerk folgt dem ersten Buchstaben, wenn nichts anderes steht
    let o = exec_arg(&mut w, "proj.plant.new", Some(&format!("anl=S01;formular={form}")));
    assert!(o.ok, "{}", o.message);
    assert_eq!(w.info().pages.len(), n + 5 + 3);
    // ohne Gewerk und Blätter: Fehler
    let o = exec_arg(&mut w, "proj.plant.new", Some(&format!("anl=X01;formular={form}")));
    assert!(!o.ok);
    assert!(w.undo() && w.undo());
    assert_eq!(w.info().pages.len(), n);
}

#[test]
fn recent_projects_list_is_kept_without_duplicates_and_limited() {
    let dir = std::env::temp_dir().join(format!("mscore-recent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("sub").join("zuletzt.json");
    assert!(recent_read(&file).is_empty(), "fehlende Datei = leere Liste");
    let proj = work_copy_a3("recent");
    let real = proj.path().to_path_buf();
    recent_add_to(&file, &real, 100).unwrap();
    recent_add_to(&file, Path::new("C:\\gibt\\es\\nicht.ewf"), 200).unwrap();
    let l = recent_read(&file);
    assert_eq!(l.len(), 2);
    assert_eq!(l[0].name, "nicht");
    assert!(!l[0].exists && l[1].exists);
    assert_eq!(l[1].name, "Schema_A3");
    // wieder öffnen: nach vorn, nicht doppelt (auch bei anderer Schreibweise)
    recent_add_to(&file, Path::new(&real.display().to_string().to_uppercase()), 300).unwrap();
    let l = recent_read(&file);
    assert_eq!(l.len(), 2);
    assert_eq!(l[0].when, 300);
    // höchstens zwölf
    for i in 0..20 {
        recent_add_to(&file, Path::new(&format!("C:\\p{i}.ewf")), 1000 + i).unwrap();
    }
    let l = recent_read(&file);
    assert_eq!(l.len(), 12);
    assert_eq!(l[0].name, "p19");
    // entfernen und leeren
    recent_remove_from(&file, Some("c:/p19.ewf")).unwrap();
    assert_eq!(recent_read(&file)[0].name, "p18");
    recent_remove_from(&file, None).unwrap();
    assert!(recent_read(&file).is_empty());
    // kaputte Datei: leere Liste statt Fehler
    std::fs::write(&file, b"{kaputt").unwrap();
    assert!(recent_read(&file).is_empty());
    recent_add_to(&file, &real, 1).unwrap();
    assert_eq!(recent_read(&file).len(), 1);
}
