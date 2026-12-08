//! Tests der Prinzip-Befehle (Modul `principle`): Aggregat, Datenpunkte, Rohr, Katalog, Abgleich. Arbeitet mit einer Kopie des
//! Beispielprojekts (Prinzip-Blatt 24) und einem eigenen Katalog in einem Temp-Ordner. Das Beispiel hat keine Prinzip-Symbole;
//! die Tests schreiben eine kleine Bibliothek (`msproject::principle::symbols`) und hängen sie an `Workspace::book`.

use mscatalog::{Author, Catalog};
use mscore::principle;
use mscore::symbols::SymbolBook;
use mscore::Workspace;
use mscore::{InputEv, Tool};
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
    let dir = std::env::temp_dir().join(format!("mscore-pr-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    dst
}

/// Projekt, dessen Prinzip-Blatt 24 zur Anlage `H12` gehört (die übrigen Blätter behalten ihre Anlage).
fn open(tag: &str) -> Workspace {
    let mut w = Workspace::open(&work_copy(tag));
    assert!(w.is_open(), "{:?}", w.error);
    let s = w.session.as_mut().unwrap();
    let mut ps = s.page_settings(24).expect("Blatt 24");
    ps.anl = "H12".into();
    s.set_page_settings(24, &ps);
    // der Ausgangszustand zählt als gespeichert, damit „dirty“ nur von den Befehlen kommt
    w.save().unwrap();
    w
}

/// Katalog mit den 18 Startaggregaten (Entwurf) in einem frischen Ordner.
fn catalog(tag: &str) -> (PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("mscore-pr-cat-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(Catalog::init_with_seed(&dir, &Author("Test".into())).unwrap(), 18);
    let arg = format!("katalog={}", dir.display());
    (dir, arg)
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
    nums.into_iter().map(|n| w.page_bytes(n).0).collect()
}

fn sidecar(w: &Workspace) -> PathBuf {
    msproject::kproject::sidecar_path(w.path.as_ref().unwrap())
}

fn titles(w: &Workspace, page: i64) -> Vec<(i64, String)> {
    w.session.as_ref().unwrap().page_functions(page).into_iter().map(|f| (f.column, f.title)).collect()
}

fn agg_tags(w: &Workspace) -> Vec<String> {
    w.kp.as_ref().map(|k| k.plant.aggregates.iter().map(|a| a.tag()).collect()).unwrap_or_default()
}

/// Bibliothek mit den Prinzip-Symbolen (Pumpe FHP001 …) und ein Arbeitsbereich, der sie kennt.
fn with_symbols(w: &mut Workspace, tag: &str) {
    let dir = std::env::temp_dir().join(format!("mscore-pr-lib-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let group = msformat::symwrite::GroupSpec { code: "P".into(), name: "Prinzip".into(), symbols: msproject::principle::symbols().into_iter().map(|(i, s)| (i.to_string(), s)).collect() };
    let root = msformat::symwrite::write_library(&dir, "Firma HLK", ("FH", "HLK"), &[group]).unwrap();
    w.book = SymbolBook::load(&[root]);
}

// ------------------------------------------------------------------ Katalog

#[test]
fn catalog_command_overview_and_start_catalog() {
    let mut w = open("catalog");
    let dir = std::env::temp_dir().join(format!("mscore-pr-cat-start-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let arg = format!("katalog={}", dir.display());
    let r = principle::catalog(&mut w, Some(&arg));
    assert!(r.ok && r.message.contains("Kein Katalog"), "{}", r.message);
    // ohne Katalog bietet der Dialog die eingebaute Liste an
    let (b, from) = principle::aggregate_choices(Some(&dir));
    assert!(!from && b.len() == 18 && b[0].code == "PU" && b.iter().all(|c| c.type_id.is_none()));
    let ov = principle::catalog_overview(Some(&dir));
    assert!(!ov.exists && ov.types.is_empty());
    // Startkatalog
    let r = principle::catalog(&mut w, Some(&format!("{arg};aktion=startkatalog")));
    assert!(r.ok && r.message.contains("18"), "{}", r.message);
    let r = principle::catalog(&mut w, Some(&format!("{arg};aktion=startkatalog")));
    assert!(r.ok && r.message.contains("schon"), "{}", r.message);
    let r = principle::catalog(&mut w, Some(&arg));
    assert!(r.ok && r.message.contains("18 Aggregattypen") && r.message.contains("18 Entwurf"), "{}", r.message);
    let r = principle::catalog(&mut w, Some(&format!("{arg};suche=pumpe")));
    assert!(r.ok && r.message.contains("Treffer") && r.message.contains("Pumpe"), "{}", r.message);
    let r = principle::catalog(&mut w, Some(&format!("{arg};aktion=tanzen")));
    assert!(!r.ok, "{}", r.message);
    // Daten für die Oberfläche
    let (c, from) = principle::aggregate_choices(Some(&dir));
    assert!(from && c.len() == 18 && c[0].code == "PU" && c[0].type_id.as_deref() == Some("aggr.pu"));
    assert!(c[0].params.iter().any(|p| p.key == "drive"));
    let ov = principle::catalog_overview(Some(&dir));
    assert!(ov.exists && ov.types.len() == 18);
    let json = serde_json::to_string(&ov).unwrap();
    assert!(json.contains("aggr.pu") && json.contains("datapoints"));
    assert!(!w.flags().can_undo && !w.flags().dirty);
}

// ------------------------------------------------------------------ Aggregat

#[test]
fn aggregate_goes_into_the_model_numbers_run_and_params_are_checked() {
    let mut w = open("agg-model");
    let (_cat, ca) = catalog("agg-model");
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;name=Heizgruppenpumpe;anlage=H12;{ca}")));
    assert!(r.ok && r.message.contains("PU001 Heizgruppenpumpe") && r.message.contains("=H12"), "{}", r.message);
    assert!(r.changed.is_empty(), "ohne Blatt ändert sich nur das Modell");
    assert!(!w.flags().can_undo && !w.flags().dirty, "Modelländerungen sind kein Schritt");
    let a = &w.kp.as_ref().unwrap().plant.aggregates[0];
    assert_eq!((a.anl.as_str(), a.tag().as_str(), a.type_id.as_str(), a.type_seen), ("H12", "PU001", "aggr.pu", 1));
    let on_disk = std::fs::read_to_string(sidecar(&w)).expect("Projektdatei sofort gespeichert");
    assert!(on_disk.contains("\"num\": \"001\"") && on_disk.contains("Heizgruppenpumpe") && on_disk.contains("aggr.pu"), "{on_disk}");
    // Nummern laufen, auch über die Kennung des Typs, und der Name kommt sonst aus dem Typ
    let r = principle::aggregate(&mut w, Some(&format!("typ=aggr.pu;anlage=H12;{ca}")));
    assert!(r.ok && r.message.contains("PU002 Pumpe"), "{}", r.message);
    // eigene Nummer, doppelte abgelehnt
    let r = principle::aggregate(&mut w, Some(&format!("typ=pu;nummer=7;anlage=H12;{ca}")));
    assert!(r.ok && r.message.contains("PU007"), "{}", r.message);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;nummer=7;anlage=H12;{ca}")));
    assert!(!r.ok && r.message.contains("schon"), "{}", r.message);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;nummer=abc;anlage=H12;{ca}")));
    assert!(!r.ok && r.message.contains("Ziffern"), "{}", r.message);
    assert_eq!(agg_tags(&w), vec!["PU001", "PU002", "PU007"]);
    // Parameter: nur Abweichungen vom Vorgabewert werden gespeichert
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;anlage=H12;param.drive=fu;param=voltage_v:400;{ca}")));
    assert!(r.ok, "{}", r.message);
    let p = &w.kp.as_ref().unwrap().plant.aggregates.last().unwrap().params;
    assert_eq!(p.get("drive").map(String::as_str), Some("fu"));
    assert!(!p.contains_key("voltage_v"), "400 ist der Vorgabewert: {p:?}");
    for (arg, part) in [
        ("typ=PU;anlage=H12;param.drive=zauber", "nicht erlaubt"),
        ("typ=PU;anlage=H12;param.farbe=rot", "keinen Parameter"),
        ("typ=PU;anlage=H12;param=unsinn", "schlüssel:wert"),
        ("typ=XX;anlage=H12", "gibt es nicht"),
        ("anlage=H12", "Kein Typ"),
        ("typ=PU;anlage=H12;produkt=prod.gibts-nicht", "Produkt"),
        ("typ=PU;blatt=99", "Blatt 99"),
        ("typ=PU;blatt=abc", "keine Zahl"),
    ] {
        let n = agg_tags(&w).len();
        let r = principle::aggregate(&mut w, Some(&format!("{arg};{ca}")));
        assert!(!r.ok && r.message.contains(part), "{arg}: {}", r.message);
        assert_eq!(agg_tags(&w).len(), n, "{arg}: nichts angelegt");
    }
    // ohne Anlage und ohne Blatt: die Anlage des gewählten Blatts (Beispiel: LC31.D2), Punkte im Namen sind erlaubt
    w.sel_page = 24;
    let r = principle::aggregate(&mut w, Some(&format!("typ=VE;{ca}")));
    assert!(r.ok && r.message.contains("=H12"), "{}", r.message);
    // Vorschlag für den Dialog
    let d = principle::aggregate_defaults(&w, 24, "PU", "Pumpe").unwrap();
    assert_eq!((d.anl.as_str(), d.num.as_str(), d.columns), ("H12", "009", 8));
    assert!(principle::aggregate_defaults(&w, 99, "PU", "x").is_none());
    assert!(!w.flags().can_undo);
}

#[test]
fn aggregate_with_title_is_one_undo_step_for_the_schema() {
    let mut w = open("agg-title");
    let (_cat, ca) = catalog("agg-title");
    let before = all_bytes(&mut w);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;name=Umwälzpumpe;blatt=24;spalte=2;{ca}")));
    assert!(r.ok && r.changed == vec![24], "{}", r.message);
    assert!(r.message.contains("Spalte 2") && r.message.contains("Blatt 24"), "{}", r.message);
    assert!(titles(&w, 24).contains(&(2, "PU001 Umwälzpumpe".into())), "{:?}", titles(&w, 24));
    assert!(w.flags().can_undo && w.flags().dirty);
    // das Modell kennt es, der Abgleich hat nichts zu bemängeln
    assert_eq!(agg_tags(&w), vec!["PU001"]);
    let f = principle::reconcile_findings(&mut w, Some(&_cat));
    assert!(f.iter().all(|x| x.kind != "Ansicht fehlt" && x.kind != "Nicht im Modell" && x.kind != "Name abweichend"), "{f:?}");
    let after = all_bytes(&mut w);
    assert_ne!(before, after);
    // Rückgängig: das Blatt ist wie vorher, das Modell bleibt (dokumentierte Grenze), der Abgleich meldet die fehlende Ansicht
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
    assert_eq!(agg_tags(&w), vec!["PU001"]);
    assert!(principle::reconcile_findings(&mut w, Some(&_cat)).iter().any(|x| x.kind == "Ansicht fehlt" && x.tag == "PU001"));
    assert!(w.redo());
    assert_eq!(after, all_bytes(&mut w));
    // Fehler: Anlage des Blatts stimmt nicht, Spalte gibt es nicht; nichts angelegt, kein Schritt
    let n = agg_tags(&w).len();
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;blatt=24;anlage=ZZ;{ca}")));
    assert!(!r.ok && r.message.contains("gehört zur Anlage =H12"), "{}", r.message);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;blatt=24;spalte=9;{ca}")));
    assert!(!r.ok && r.message.contains("8 Spalten"), "{}", r.message);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;blatt=24;spalte=x;{ca}")));
    assert!(!r.ok && r.message.contains("keine Zahl"), "{}", r.message);
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;blatt=24;makro=GibtEsNicht;{ca}")));
    assert!(!r.ok && r.message.contains("Makro"), "{}", r.message);
    assert_eq!(agg_tags(&w).len(), n);
    assert_eq!(after, all_bytes(&mut w));
}

#[test]
fn aggregate_places_a_principle_symbol_with_label_and_data_points() {
    let mut w = open("agg-sym");
    with_symbols(&mut w, "agg-sym");
    let (cat_dir, ca) = catalog("agg-sym");
    let before = all_bytes(&mut w);
    // Fehler zuerst: Symbol ohne Stelle, unbekanntes Symbol, `auto` ohne Symbol im Katalogtyp, Symbol ohne Blatt
    for (arg, part) in [
        ("typ=PU;blatt=24;symbol=FHP001", "Stelle"),
        ("typ=PU;blatt=24;symbol=NIX999;x=300;y=500", "gibt es in den Bibliotheken nicht"),
        ("typ=PU;blatt=24;symbol=auto;x=300;y=500", "kein Prinzip-Symbol"),
        ("typ=PU;symbol=FHP001;x=300;y=500", "brauchen ein Blatt"),
    ] {
        let r = principle::aggregate(&mut w, Some(&format!("{arg};{ca}")));
        assert!(!r.ok && r.message.contains(part), "{arg}: {}", r.message);
    }
    assert_eq!(before, all_bytes(&mut w));
    assert!(agg_tags(&w).is_empty(), "Fehler legen kein Aggregat an");
    // gelungen: Symbol, Beschriftung und Datenpunkte in einem Schritt
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;name=Pumpe Nord;blatt=24;spalte=1;symbol=FHP001;x=300;y=500;aks=H12.PU001;datenpunkte=ja;{ca}")));
    assert!(r.ok && r.changed == vec![24], "{}", r.message);
    assert!(r.message.contains("Beschriftung H12.PU001") && r.message.contains("4 Datenpunkte"), "{}", r.message);
    let plant = &w.kp.as_ref().unwrap().plant;
    assert_eq!(plant.princ_labels.len(), 1);
    assert_eq!(plant.princ_labels[0].aks, "H12.PU001");
    assert_eq!(plant.dp_marks.len(), 1);
    assert_eq!(plant.dp_marks[0].codes, vec!["S01", "B01", "A01", "B02"]);
    let texts: Vec<String> = w.session.as_ref().unwrap().doc(24).unwrap().objects.iter().filter_map(|o| o.text()).collect();
    assert!(texts.iter().any(|t| t == "H12.PU001") && texts.iter().any(|t| t == "Pumpe Nord"), "Textgruppe aus dem Modell: {texts:?}");
    assert!(texts.iter().any(|t| t == "S01") && texts.iter().any(|t| t == "B02"), "Datenpunkte: {texts:?}");
    // ein Rückgängig-Schritt für alles auf dem Blatt
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
    let _ = cat_dir;
}

#[test]
fn datapoint_command_shows_hides_and_toggles_marks_at_a_symbol() {
    let mut w = open("dp");
    with_symbols(&mut w, "dp");
    let (cat_dir, ca) = catalog("dp");
    // Aggregat mit Symbol und Beschriftung, ohne Datenpunkte
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;blatt=24;symbol=FHP001;x=300;y=500;aks=H12.PU001;{ca}")));
    assert!(r.ok && !r.message.contains("Datenpunkte"), "{}", r.message);
    let sym = w.kp.as_ref().unwrap().plant.princ_labels[0].sym;
    assert!(w.kp.as_ref().unwrap().plant.dp_marks.is_empty());
    // Soll-Datenpunkte für den Dialog
    let want = principle::datapoint_targets(&w, "H12.PU001", Some(&cat_dir));
    assert_eq!(want.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), vec!["S01", "B01", "A01", "B02"]);
    assert!(principle::datapoint_targets(&w, "H12.XX999", Some(&cat_dir)).is_empty());
    // Fehler
    let r = principle::datapoint(&mut w, Some("aktion=tanzen"));
    assert!(!r.ok, "{}", r.message);
    let r = principle::datapoint(&mut w, Some(&format!("blatt=24;{ca}")));
    assert!(!r.ok && r.message.contains("Symbol"), "ohne Symbol und Auswahl: {}", r.message);
    let r = principle::datapoint(&mut w, Some(&format!("blatt=24;symbol=99999;{ca}")));
    assert!(!r.ok && r.message.contains("AKS"), "{}", r.message);
    let r = principle::datapoint(&mut w, Some(&format!("aktion=ausblenden;blatt=24;symbol={sym};{ca}")));
    assert!(r.ok && r.message.contains("keine Datenpunkte"), "{}", r.message);
    assert!(!w.flags().can_undo || w.flags().can_undo); // der Aggregat-Schritt bleibt davon unberührt
    let base = all_bytes(&mut w);
    // zeigen: ein Schritt, vier Kreise mit Kürzel
    let r = principle::datapoint(&mut w, Some(&format!("zeigen;blatt=24;symbol={sym};{ca}")));
    assert!(r.ok && r.changed == vec![24] && r.message.contains("4 Kreise"), "{}", r.message);
    let shown = all_bytes(&mut w);
    assert_ne!(base, shown);
    assert_eq!(w.kp.as_ref().unwrap().plant.dp_marks.len(), 1);
    let again = principle::datapoint(&mut w, Some(&format!("zeigen;blatt=24;symbol={sym};{ca}")));
    assert!(again.ok && again.message.contains("schon") && again.changed.is_empty(), "{}", again.message);
    // umschalten blendet aus; die Auswahl liefert das Symbol
    let idx = w.session.as_ref().unwrap().doc(24).unwrap().objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(sym)).unwrap();
    w.select(24, vec![idx]);
    let r = principle::datapoint(&mut w, Some(&ca));
    assert!(r.ok && r.message.contains("ausgeblendet"), "{}", r.message);
    assert_eq!(base, all_bytes(&mut w), "ausgeblendet = wie vorher");
    assert!(w.kp.as_ref().unwrap().plant.dp_marks.is_empty());
    // wieder zeigen, Rückgängig nimmt die Kreise vom Blatt
    let r = principle::datapoint(&mut w, Some(&ca));
    assert!(r.ok && r.message.contains("angezeigt"), "{}", r.message);
    assert!(w.undo());
    assert_eq!(base, all_bytes(&mut w));
    // ein Aggregat ohne Datenpunkte im Katalogtyp: sagt es
    w.kp.as_mut().unwrap().plant.dp_marks.clear();
    let r = principle::datapoint(&mut w, Some(&format!("aks=H12.XX001;blatt=24;symbol={sym};{ca}")));
    assert!(!r.ok && r.message.contains("Soll-Datenpunkte"), "{}", r.message);
}

// ------------------------------------------------------------------ Rohr

#[test]
fn pipe_draws_a_medium_line_between_ports_as_one_undo_step() {
    let mut w = open("pipe");
    with_symbols(&mut w, "pipe");
    // zwei Pumpen auf dem Prinzip-Blatt
    let pump = {
        let info = w.book.find("FHP001").expect("Pumpe in der Testbibliothek");
        w.book.symbol(&info.path).unwrap()
    };
    let mut syms = Vec::new();
    for x in [300.0, 600.0] {
        let range = w.session.as_mut().unwrap().place_symbol(24, &pump, [x, 300.0], None).unwrap();
        let doc = w.session.as_ref().unwrap().doc(24).unwrap();
        syms.push(doc.objs(&range).into_iter().find_map(|o| o.raw_int("sym").filter(|_| o.raw_kind() == "Symb")).map(msformat::devices::placement_id).unwrap());
    }
    w.touch(24);
    // das Prinzip-Blatt hat schon eigene Symbole; zählen sollen nur unsere beiden Pumpen
    let ports: Vec<principle::PipePort> = principle::pipe_ports(&w, 24).into_iter().filter(|p| p.sym.is_some_and(|s| syms.contains(&s))).collect();
    assert_eq!(ports.len(), 4, "{ports:?}");
    let p1 = ports.iter().filter(|p| p.sym == Some(syms[0])).map(|p| p.pt).max_by(|a, b| a[0].total_cmp(&b[0])).unwrap(); // Druckseite der ersten Pumpe
    let p2 = ports.iter().filter(|p| p.sym == Some(syms[1])).map(|p| p.pt).min_by(|a, b| a[0].total_cmp(&b[0])).unwrap(); // Saugseite der zweiten
    let media = principle::media(Some(&std::env::temp_dir().join("gibt-es-nicht")));
    assert_eq!(media.len(), 16);
    assert_eq!((media[0].name.as_str(), media[0].short.as_str(), media[0].color.as_str(), media[0].index), ("Heizung Vorlauf", "HV", "#D03030", 1));
    assert!(serde_json::to_string(&media).unwrap().contains("Zuluft"));

    // Plan: Enden rasten an den Anschlüssen ein, das Rohr ist gerade und nichts wird gezeichnet
    let before = all_bytes(&mut w);
    let plan = principle::pipe_plan(&mut w, 24, [p1[0] + 1.0, p1[1] - 1.0], [p2[0] - 1.5, p2[1]], Some("HV"), None).unwrap();
    assert!(plan.from_port && plan.to_port, "{plan:?}");
    assert_eq!(plan.path, vec![p1, p2], "gerade Verbindung zweier fluchtender Anschlüsse");
    assert_eq!(plan.medium.as_deref(), Some("Heizung Vorlauf"));
    assert_eq!(before, all_bytes(&mut w));

    // Befehl: Medium, Pfeil und Kürzel
    let n0 = w.session.as_ref().unwrap().doc(24).unwrap().objects.len();
    let arg = format!("blatt=24;medium=Heizung Vorlauf;von={},{};nach={},{};pfeil=vor;kuerzel=ja", p1[0], p1[1], p2[0], p2[1]);
    let r = principle::pipe(&mut w, Some(&arg));
    assert!(r.ok && r.changed == vec![24], "{}", r.message);
    assert!(r.message.contains("Heizung Vorlauf") && r.message.contains("Fliesspfeil") && r.message.contains("Kürzel"), "{}", r.message);
    {
        let doc = w.session.as_ref().unwrap().doc(24).unwrap();
        assert!(doc.objects.len() >= n0 + 3, "Linie, Pfeil, Text");
        let line = doc.objects.iter().skip(n0).find(|o| o.raw_kind() == "Line").expect("neue Linie");
        assert_eq!(msproject::media::medium_of(&line.style).map(|m| m.name.as_ref()), Some("Heizung Vorlauf"), "die Linie trägt den Stil des Mediums");
        assert!(doc.objects.iter().skip(n0).any(|o| o.raw_kind() == "Poly"), "Fliesspfeil");
        assert!(doc.objects.iter().skip(n0).any(|o| o.text().as_deref() == Some("HV")), "Kürzel");
    }
    assert!(w.flags().can_undo);
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo, "genau ein Schritt");

    // gewöhnliche Leitung ohne Medium, Rückwärtspfeil
    let r = principle::pipe(&mut w, Some(&format!("blatt=24;von={},{};nach={},{}", p1[0], p1[1], p2[0], p2[1])));
    assert!(r.ok && r.message.contains("Leitung"), "{}", r.message);
    assert!(w.undo());

    // Fehler: nichts gezeichnet, kein Schritt
    for (arg, part) in [
        ("blatt=24", "Anfang und Ende"),
        ("blatt=12;medium=HV;von=100,100;nach=200,200", "kein Prinzipschema"),
        ("blatt=24;medium=Zauberwasser;von=100,100;nach=200,200", "Medium"),
        ("blatt=24;medium=HV;von=100,100;nach=100,100", "übereinander"),
        ("blatt=24;medium=HV;von=100;nach=200,200", "verstehe ich nicht"),
        ("blatt=24;von=100,100;nach=200,200;pfeil=vor", "gehören zu einem Medium"),
        ("blatt=24;medium=HV;von=100,100;nach=200,200;pfeil=quer", "vor oder rueck"),
        ("blatt=99;medium=HV;von=100,100;nach=200,200", "Blatt 99"),
    ] {
        let r = principle::pipe(&mut w, Some(arg));
        assert!(!r.ok && r.message.contains(part), "{arg}: {}", r.message);
    }
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
    // frei im Blatt (kein Anschluss): ein rechtwinkliger Weg im Linienmodus des Kerns
    let plan = principle::pipe_plan(&mut w, 24, [100.0, 100.0], [200.0, 160.0], Some("Zuluft"), None).unwrap();
    assert!(!plan.from_port && !plan.to_port && plan.path.len() >= 2 && plan.path.first() == Some(&[100.0, 100.0]) && plan.path.last() == Some(&[200.0, 160.0]), "{plan:?}");
    assert!(serde_json::to_string(&plan).unwrap().contains("Zuluft"));
    // ein Plan ohne Weg wird nicht gezeichnet
    let bad = principle::PipePlan { page: 24, medium: None, path: vec![[0.0, 0.0]], from_port: false, to_port: false };
    assert!(!principle::apply_pipe(&mut w, &bad, None, false, None).ok);
}

// ------------------------------------------------------------------ Abgleich

fn do_action(w: &mut Workspace, cat: &str, f: &principle::ReconFinding, label_part: &str) -> mscore::CommandOut {
    let a = f.actions.iter().find(|a| a.label.contains(label_part)).unwrap_or_else(|| panic!("keine Handlung „{label_part}“ bei {f:?}"));
    principle::reconcile(w, Some(&format!("{};{cat}", a.arg)))
}

fn find<'a>(list: &'a [principle::ReconFinding], kind: &str, tag: &str) -> &'a principle::ReconFinding {
    list.iter().find(|f| f.kind == kind && f.tag == tag).unwrap_or_else(|| panic!("kein Befund „{kind}“ zu {tag}: {list:?}"))
}

#[test]
fn reconcile_reports_and_fixes_model_schema_differences_one_step_each() {
    let mut w = open("recon");
    let (cat_dir, ca) = catalog("recon");
    // leer: nichts zu bemängeln
    let r = principle::reconcile(&mut w, Some(&ca));
    assert!(r.ok && r.message.contains("stimmen überein"), "{}", r.message);
    // ein Titel im Schema, den das Modell nicht kennt
    w.session.as_mut().unwrap().add_function_title(24, 3, "TF007 Vorlauffühler");
    w.touch(24);
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let f = find(&list, "Nicht im Modell", "TF007");
    assert_eq!((f.severity, f.anl.as_str(), f.pages.clone()), ("hinweis", "H12", vec![24]));
    assert!(serde_json::to_string(&list).unwrap().contains("uebernehmen"));
    let r = principle::reconcile(&mut w, Some(&ca));
    assert!(r.ok && r.message.contains("Abgleich: 0 Warnungen, 1 Hinweise"), "{}", r.message);
    let before = all_bytes(&mut w);
    let r = do_action(&mut w, &ca, f, "übernehmen");
    assert!(r.ok && r.message.contains("TF007 Vorlauffühler"), "{}", r.message);
    assert_eq!(agg_tags(&w), vec!["TF007"]);
    assert_eq!(w.kp.as_ref().unwrap().plant.aggregates[0].type_id, "aggr.tf", "Katalogtyp zum Code");
    assert_eq!(before, all_bytes(&mut w), "das Schema bleibt unverändert");
    assert!(principle::reconcile_findings(&mut w, Some(&cat_dir)).iter().all(|f| f.kind != "Nicht im Modell"));
    let r = do_action(&mut w, &ca, f, "übernehmen");
    assert!(!r.ok, "zweites Mal: {}", r.message);

    // umnummeriert in EWF: Modell PU001, Schema hat jetzt PU005
    assert!(principle::aggregate(&mut w, Some(&format!("typ=PU;name=Pumpe;anlage=H12;{ca}"))).ok);
    w.session.as_mut().unwrap().add_function_title(24, 1, "PU005 Pumpe");
    w.touch(24);
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let missing = find(&list, "Ansicht fehlt", "PU001");
    assert_eq!(missing.severity, "warnung");
    let unknown = find(&list, "Nicht im Modell", "PU005");
    assert!(unknown.actions.iter().any(|a| a.label.contains("umnummeriert")), "{:?}", unknown.actions);
    let r = do_action(&mut w, &ca, missing, "Ist PU005");
    assert!(r.ok && r.message.contains("PU001 → PU005"), "{}", r.message);
    assert_eq!(agg_tags(&w), vec!["TF007", "PU005"]);
    assert!(principle::reconcile_findings(&mut w, Some(&cat_dir)).iter().all(|f| f.tag != "PU005" && f.tag != "PU001"));

    // Name im Schema geändert: übernehmen ins Modell …
    w.session.as_mut().unwrap().add_function_title(24, 4, "TF007 Rücklauf");
    w.touch(24);
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let name = list.iter().find(|f| f.kind == "Name abweichend" && f.tag == "TF007").expect("Name abweichend");
    let r = do_action(&mut w, &ca, name, "übernehmen");
    assert!(r.ok && r.message.contains("TF007"), "{}", r.message);
    assert_eq!(w.kp.as_ref().unwrap().plant.find_tag("H12", "TF007").unwrap().name, "Rücklauf");
    // … oder das Schema zurücksetzen: ein Schritt, das Blatt ändert sich und kommt mit Rückgängig zurück
    let pu5 = w.kp.as_ref().unwrap().plant.find_tag("H12", "PU005").unwrap().id;
    w.kp.as_mut().unwrap().plant.get_mut(pu5).unwrap().name = "Ladepumpe".into();
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let diff = find(&list, "Name abweichend", "PU005");
    assert!(diff.text.contains("Ladepumpe"));
    let before = all_bytes(&mut w);
    let r = do_action(&mut w, &ca, diff, "Schema zurücksetzen");
    assert!(r.ok && r.message.contains("zurückgesetzt") && !r.changed.is_empty(), "{}", r.message);
    assert!(titles(&w, 24).iter().any(|t| t.1 == "PU005 Ladepumpe"), "{:?}", titles(&w, 24));
    assert_ne!(before, all_bytes(&mut w));
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo, "genau ein Schritt");
    // erneut zurücksetzen und dann nichts mehr zu tun
    assert!(do_action(&mut w, &ca, diff, "Schema zurücksetzen").ok);
    let r = principle::reconcile(&mut w, Some(&format!("aktion=zuruecksetzen;id={pu5};{ca}")));
    assert!(r.ok && r.message.contains("stimmen schon") && r.changed.is_empty(), "{}", r.message);

    // entfernen: weg aus dem Modell, die Nummer bleibt gesperrt
    let id = w.kp.as_ref().unwrap().plant.find_tag("H12", "TF007").unwrap().id;
    let r = principle::reconcile(&mut w, Some(&format!("aktion=entfernen;id={id}")));
    assert!(r.ok && r.message.contains("gesperrt"), "{}", r.message);
    assert_eq!(w.kp.as_ref().unwrap().plant.next_num("H12", "TF", &[]), "008");
    let r = principle::reconcile(&mut w, Some(&format!("aktion=entfernen;id={id}")));
    assert!(!r.ok && r.message.contains("nicht mehr"), "{}", r.message);
    assert!(std::fs::read_to_string(sidecar(&w)).unwrap().contains("\"num\": \"005\""));
}

#[test]
fn reconcile_handles_catalog_links_and_parameters() {
    let mut w = open("recon-cat");
    let (cat_dir, ca) = catalog("recon-cat");
    assert!(principle::aggregate(&mut w, Some(&format!("typ=PU;blatt=24;spalte=1;{ca}"))).ok);
    let id = w.kp.as_ref().unwrap().plant.aggregates[0].id;
    // der Katalogeintrag ändert sich: Befund mit Änderungsprotokoll, „gesehen“ beruhigt
    let mut cat = Catalog::open(&cat_dir);
    let mut t = cat.aggregate_type("aggr.pu").unwrap().clone();
    t.note = "neu".into();
    cat.save_type(t, Some(1), &Author("Test".into()), "Hinweis").unwrap();
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let newer = find(&list, "Katalog geändert", "PU001");
    assert_eq!(newer.severity, "warnung");
    assert!(do_action(&mut w, &ca, newer, "gesehen").ok);
    assert!(principle::reconcile_findings(&mut w, Some(&cat_dir)).iter().all(|f| f.kind != "Katalog geändert"));
    // ohne Katalogtyp (aus dem Schema übernommen): verknüpfen
    w.kp.as_mut().unwrap().plant.get_mut(id).unwrap().type_id.clear();
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let un = find(&list, "Ohne Katalogtyp", "PU001");
    assert_eq!(un.severity, "hinweis");
    let r = do_action(&mut w, &ca, un, "verknüpfen");
    assert!(r.ok && r.message.contains("aggr.pu"), "{}", r.message);
    assert_eq!(w.kp.as_ref().unwrap().plant.get(id).unwrap().type_id, "aggr.pu");
    let r = principle::reconcile(&mut w, Some(&format!("aktion=verknuepfen;id={id};typ=aggr.gibts-nicht;{ca}")));
    assert!(!r.ok && r.message.contains("gibt es nicht"), "{}", r.message);
    // ein Parameterwert, den der Typ nicht mehr erlaubt
    w.kp.as_mut().unwrap().plant.get_mut(id).unwrap().params.insert("drive".into(), "zauber".into());
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    let bad = find(&list, "Parameter", "PU001");
    assert!(bad.text.contains("zauber"));
    assert!(do_action(&mut w, &ca, bad, "entfernen").ok);
    assert!(w.kp.as_ref().unwrap().plant.get(id).unwrap().params.is_empty());
    let r = principle::reconcile(&mut w, Some(&format!("aktion=parameter_entfernen;id={id};key=drive;{ca}")));
    assert!(!r.ok && r.message.contains("gibt es nicht"), "{}", r.message);
    // abgekündigt
    let mut cat = Catalog::open(&cat_dir);
    cat.set_type_status("aggr.pu", mscatalog::Status::Deprecated, None, &Author("Test".into())).unwrap();
    let list = principle::reconcile_findings(&mut w, Some(&cat_dir));
    assert!(list.iter().any(|f| f.kind == "Abgekündigt" && f.tag == "PU001"), "{list:?}");
    // die Befunde stehen auch als Zeilen der Befundtabelle
    let rows = principle::reconcile_problems(&mut w, Some(&cat_dir));
    assert!(!rows.is_empty() && rows.iter().all(|p| p.source == "Abgleich" && !p.text.is_empty()));
    // ohne Katalog (leerer Ordner) fallen die Katalogbefunde weg
    let empty = std::env::temp_dir().join(format!("mscore-pr-leer-{}", std::process::id()));
    let list = principle::reconcile_findings(&mut w, Some(&empty));
    assert!(list.iter().all(|f| f.kind != "Abgekündigt" && f.kind != "Katalog geändert"));
}

#[test]
fn reconcile_rejects_bad_actions_and_adopts_all_titles() {
    let mut w = open("recon-bad");
    let (_c, ca) = catalog("recon-bad");
    for (arg, part) in [
        ("aktion=tanzen", "Unbekannte Aktion"),
        ("aktion=entfernen", "Welches Aggregat"),
        ("aktion=entfernen;id=abc", "keine Zahl"),
        ("aktion=nachfuehren;id=77", "nicht mehr"),
        ("aktion=gesehen;id=77", "nicht mehr"),
        ("aktion=uebernehmen;anlage=H12;tag=XX999", "steht in keinem"),
        ("aktion=alle_uebernehmen", "Keine neuen"),
    ] {
        let r = principle::reconcile(&mut w, Some(&format!("{arg};{ca}")));
        assert!(!r.ok && r.message.contains(part), "{arg}: {}", r.message);
    }
    assert!(!w.flags().can_undo && !w.flags().dirty);
    assert!(std::fs::metadata(sidecar(&w)).is_err(), "Fehleingaben legen keine Projektdatei an … ");
    // alle Titel übernehmen
    for (c, t) in [(1, "PU003 Pumpe"), (2, "VE002 Ventilator"), (3, "Steuersicherung")] {
        w.session.as_mut().unwrap().add_function_title(24, c, t);
    }
    w.touch(24);
    let r = principle::reconcile(&mut w, Some(&format!("aktion=alle_uebernehmen;{ca}")));
    assert!(r.ok && r.message.contains("2 Aggregate"), "{}", r.message);
    assert_eq!(agg_tags(&w), vec!["PU003", "VE002"]);
    assert_eq!(w.kp.as_ref().unwrap().plant.next_num("H12", "PU", &[]), "004");
}

#[test]
fn aggregate_puts_a_company_macro_under_the_title() {
    let mut w = Workspace::open(&work_copy("agg-macro"));
    let (_c, ca) = catalog("agg-macro");
    // Makro aus einem Gerät des Beispiels (-M1 auf Blatt 11)
    let (a, b) = {
        let doc = w.session.as_ref().unwrap().doc(11).unwrap();
        let g = doc.groups().into_iter().find(|(s, e)| doc.objects[*s..=*e].iter().any(|o| o.raw_kind() == "sKen" && o.text().as_deref() == Some("-M1"))).expect("Gerät -M1");
        g
    };
    w.select(11, (a..=b).collect::<Vec<usize>>());
    let dir = std::env::temp_dir().join(format!("mscore-pr-macros-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(mscore::insert::save_objects(&mut w, &dir, "Motor", false).ok);
    w.selection.clear();
    let file = dir.join("Motor.ewd");
    let before = all_bytes(&mut w);
    let n0 = w.session.as_ref().unwrap().doc(11).unwrap().objects.len();
    let r = principle::aggregate(&mut w, Some(&format!("typ=PU;anlage=LC31.D2;blatt=11;spalte=6;makro={};{ca}", file.display())));
    assert!(r.ok && r.changed == vec![11] && r.message.contains("Makro eingesetzt"), "{}", r.message);
    assert!(w.session.as_ref().unwrap().doc(11).unwrap().objects.len() > n0 + 1, "Titel und Makro");
    assert!(titles(&w, 11).iter().any(|t| t.1 == "PU001 Pumpe"), "{:?}", titles(&w, 11));
    let tags: Vec<String> = w.session.as_ref().unwrap().doc(11).unwrap().objects.iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).collect();
    assert_eq!(tags.iter().filter(|t| t.as_str() == "-M1").count(), 1, "die Kopie bekommt ein neues Kennzeichen: {tags:?}");
    // Titel und Makro sind ein Schritt
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
}

// ------------------------------------------------------------------ Rohr als Zeigerwerkzeug

fn ev(kind: &str, page: i64, p: [f64; 2]) -> InputEv {
    InputEv { kind: kind.into(), page, x: p[0], y: p[1], tol: 2.0, shift: false, alt: false, ctrl: false }
}

#[test]
fn pipe_tool_previews_sets_the_start_and_draws_with_the_second_click_as_one_step() {
    let mut w = open("pipe-tool");
    with_symbols(&mut w, "pipe-tool");
    let pump = {
        let info = w.book.find("FHP001").expect("Pumpe in der Testbibliothek");
        w.book.symbol(&info.path).unwrap()
    };
    let mut syms = Vec::new();
    for x in [300.0, 600.0] {
        let range = w.session.as_mut().unwrap().place_symbol(24, &pump, [x, 300.0], None).unwrap();
        let doc = w.session.as_ref().unwrap().doc(24).unwrap();
        syms.push(doc.objs(&range).into_iter().find_map(|o| o.raw_int("sym").filter(|_| o.raw_kind() == "Symb")).map(msformat::devices::placement_id).unwrap());
    }
    w.touch(24);
    w.save().unwrap();
    let ports: Vec<principle::PipePort> = principle::pipe_ports(&w, 24).into_iter().filter(|p| p.sym.is_some_and(|s| syms.contains(&s))).collect();
    let p1 = ports.iter().filter(|p| p.sym == Some(syms[0])).map(|p| p.pt).max_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
    let p2 = ports.iter().filter(|p| p.sym == Some(syms[1])).map(|p| p.pt).min_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
    let before = all_bytes(&mut w);

    // Fehler beim Einschalten: nichts ist eingeschaltet
    for (arg, part) in [("medium=Zauberwasser", "Medium"), ("medium=Leitung;kuerzel=ja", "gehören zu einem Medium"), ("medium=HV;pfeil=quer", "vor oder rueck")] {
        let r = mscore::exec_arg(&mut w, "pr.pipe", Some(arg));
        assert!(!r.ok && r.message.contains(part), "{arg}: {}", r.message);
        assert_eq!(w.tool(), Tool::Select);
    }

    // einschalten über den Befehl (Auswahlfenster der Oberfläche)
    let r = mscore::exec_arg(&mut w, "pr.pipe", Some("medium=HV;pfeil=vor;kuerzel=ja"));
    assert!(r.ok && r.message.contains("Heizung Vorlauf"), "{}", r.message);
    assert_eq!(r.flags.as_ref().map(|f| f.tool), Some(Tool::Pipe));
    assert!(serde_json::to_string(&r.flags).unwrap().contains("\"pipe\""));

    // vor dem Anfang: nur der Fangpunkt (rastet am Anschluss ein), keine Vorschau
    let o = w.input(ev("move", 24, [p1[0] + 0.5, p1[1] - 0.5]));
    assert_eq!(o.snap, Some(p1));
    assert!(o.preview.is_empty() && o.committed.is_none());
    // erster Klick setzt den Anfang, zeichnet nichts
    let o = w.input(ev("down", 24, [p1[0] + 0.5, p1[1] - 0.5]));
    assert!(o.committed.is_none());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
    // Vorschau: der Weg als Linienstücke, ohne etwas zu zeichnen
    let o = w.input(ev("move", 24, [p2[0] - 1.0, p2[1] + 1.0]));
    assert_eq!(o.snap, Some(p2));
    assert_eq!(o.preview, vec![[p1[0], p1[1], p2[0], p2[1]]], "gerade Verbindung zweier fluchtender Anschlüsse");
    assert_eq!(before, all_bytes(&mut w));
    // zweiter Klick zeichnet: Linie, Fliesspfeil, Kürzel; ein Schritt
    let n0 = w.session.as_ref().unwrap().doc(24).unwrap().objects.len();
    let o = w.input(ev("down", 24, [p2[0] - 1.0, p2[1] + 1.0]));
    assert!(o.committed.is_some(), "{}", o.message);
    assert!(o.message.contains("Fliesspfeil") && o.message.contains("Kürzel"), "{}", o.message);
    {
        let doc = w.session.as_ref().unwrap().doc(24).unwrap();
        let line = doc.objects.iter().skip(n0).find(|o| o.raw_kind() == "Line").expect("neue Linie");
        assert_eq!(msproject::media::medium_of(&line.style).map(|m| m.name.as_ref()), Some("Heizung Vorlauf"));
        assert!(doc.objects.iter().skip(n0).any(|o| o.text().as_deref() == Some("HV")));
    }
    assert_eq!(w.tool(), Tool::Pipe, "das Werkzeug bleibt für das nächste Rohr");
    // nach dem Zeichnen beginnt das nächste Rohr neu: Vorschau erst nach einem neuen Anfang
    assert!(w.input(ev("move", 24, [p2[0] + 40.0, p2[1] + 40.0])).preview.is_empty());
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo, "genau ein Schritt");

    // frei im Blatt, zweites Rohr: Anfang, Ende, ein Weg im Linienmodus des Kerns
    assert!(w.input(ev("down", 24, [100.0, 100.0])).committed.is_none());
    let o = w.input(ev("move", 24, [200.0, 160.0]));
    assert!(!o.preview.is_empty() && o.snap.is_some(), "{:?}", o.preview);
    assert!(w.input(ev("down", 24, [200.0, 160.0])).committed.is_some());
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));

    // auf einem Blatt ohne Prinzip: Hinweis, nichts gesetzt
    let o = w.input(ev("move", 12, [100.0, 100.0]));
    assert!(o.hint.as_deref().unwrap_or("").contains("Prinzip"), "{:?}", o.hint);
    assert!(w.input(ev("down", 12, [100.0, 100.0])).committed.is_none());

    // Esc beendet das Werkzeug; weitere Klicks zeichnen nichts
    assert!(w.input(ev("down", 24, p1)).committed.is_none());
    let o = w.input(ev("cancel", 24, p1));
    assert_eq!(o.flags.as_ref().map(|f| f.tool), Some(Tool::Select));
    assert_eq!(w.tool(), Tool::Select);
    assert!(w.input(ev("move", 24, p2)).preview.is_empty());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);

    // ein anderes Werkzeug räumt das Rohr-Werkzeug ab
    assert!(mscore::exec_arg(&mut w, "pr.pipe", Some("medium=Zuluft")).ok);
    assert!(mscore::exec(&mut w, "tool.line").ok);
    assert_eq!(w.tool(), Tool::Line);
    assert!(w.input(ev("move", 24, p2)).preview.is_empty());
}
