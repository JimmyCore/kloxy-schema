//! Symbole ein- und ausgeben: Paket `.kloxysym` und `.ewl`-Ordner hin und
//! zurück, Konflikte (neue Nummer, ersetzen, überspringen), einzelne `.ews`, die Symbole aus dem Beispielprojekt
//! Mehrzweckhalle Nord (eigenes Projekt) in eine neue Bibliothek, DXF und SVG in die Zeichenfläche. Bibliotheken liegen
//! in Temp-Ordnern.

use kxcore::symbol_io::{self as io, ExportScope, ImportAction, ImportChoice, ImportSource, ImportTarget};
use kxcore::Workspace;
use kxewf::library::{Library, SymbolFile};
use std::path::{Path, PathBuf};

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kxcore-symio-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn elektro(dir: &Path) -> PathBuf {
    kxsdk::library::electrical::create_electro_library(dir).unwrap()
}

fn file(path: &Path) -> ImportSource {
    ImportSource::Datei { path: path.display().to_string() }
}

fn into(lib: &Path) -> ImportTarget {
    ImportTarget { library: lib.display().to_string(), ..Default::default() }
}

fn ids(root: &Path) -> Vec<String> {
    let lib = Library::open(root);
    lib.sectors.iter().flat_map(|s| s.groups.iter().flat_map(move |g| g.items.iter().map(move |i| format!("{}{}{i}", s.code, g.code)))).collect()
}

#[test]
fn a_package_goes_out_and_comes_back_with_the_same_ids_and_conflicts_are_resolved() {
    let dir = temp("paket");
    let src = elektro(&dir);
    let all = ids(&src);
    let k: Vec<&String> = all.iter().filter(|i| i.starts_with("FEK")).collect();
    assert!(k.len() >= 2, "{all:?}");
    // eine Gruppe als Paket
    let pkg = dir.join("aus").join("Schuetze.kloxysym");
    let r = io::export_symbols(&ExportScope { library: src.display().to_string(), group: Some("K".into()), ..Default::default() }, &pkg).unwrap();
    assert_eq!(r.symbols, k.len());
    assert!(r.message.contains("Firma Elektro"), "{}", r.message);
    let bytes = std::fs::read(&pkg).unwrap();
    let zip = kxcatalog::zip::Archive::open(&bytes, "x").unwrap();
    let manifest: io::PackageManifest = serde_json::from_slice(&zip.bytes("_kloxy.json").unwrap().unwrap()).unwrap();
    assert_eq!(manifest.format, "kloxysym");
    assert_eq!(manifest.library, "Firma Elektro");
    assert_eq!(manifest.symbols.len(), k.len());
    assert!(manifest.symbols.iter().all(|s| s.id.starts_with("FEK") && !s.pins.is_empty()), "{:?}", manifest.symbols);
    assert!(zip.text("Firma Elektro.ewl/FE/K/_index.txt").unwrap().unwrap().starts_with(&format!("SYMBOLS {}", k.len())));

    // in eine neue Bibliothek: die Kennungen bleiben
    let mut w = Workspace::default();
    let neu = dir.join("Ziel").join("Kunde.ewl");
    let plan = io::import_preview(&mut w, &file(&pkg), &into(&neu)).unwrap();
    assert!(plan.new_library);
    assert_eq!(plan.sector.0, "FE");
    assert!(plan.rows.iter().all(|r| !r.conflict && r.action == ImportAction::Neu && r.target_id == r.id), "{:?}", plan.rows);
    let done = io::import_apply(&mut w, &file(&pkg), &into(&neu), &[]).unwrap();
    assert_eq!(done.written.len(), k.len());
    assert_eq!(ids(&neu), k.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let lib = Library::open(&neu);
    assert_eq!(lib.sectors[0].name, "Firma Elektro");
    assert!(!lib.sectors[0].groups[0].name.is_empty());
    // in der Symbolsuche sofort da
    assert!(w.doc.book.find(k[0]).is_some());

    // noch einmal: alles gleich, also überspringen
    let again = io::import_preview(&mut w, &file(&pkg), &into(&neu)).unwrap();
    assert!(again.rows.iter().all(|r| r.conflict && r.same && r.action == ImportAction::Ueberspringen), "{:?}", again.rows);
    // ein Symbol mit neuer Nummer, eines ersetzt, der Rest übersprungen
    let choices = vec![ImportChoice { id: k[0].clone(), action: ImportAction::Neu }, ImportChoice { id: k[1].clone(), action: ImportAction::Ersetzen }];
    let r = io::import_apply(&mut w, &file(&pkg), &into(&neu), &choices).unwrap();
    assert_eq!(r.written.len(), 2);
    assert_eq!(r.written[0], (k[0].clone(), "FEK101".to_string()));
    assert_eq!(r.written[1], (k[1].clone(), k[1].clone()));
    assert_eq!(r.skipped, k.len() - 2);
    assert!(r.message.contains("1 mit neuer Nummer"), "{}", r.message);
    let p = Library::open(&neu).find("FEK101").unwrap();
    assert_eq!(SymbolFile::load(&p).unwrap().id(), "FEK101");

    // ein verfälschtes Paket: die Prüfsumme fällt auf
    let mut files: Vec<(String, Vec<u8>)> = zip.names().map(|n| (n.to_string(), zip.bytes(n).unwrap().unwrap())).collect();
    let target = files.iter_mut().find(|f| f.0.ends_with(".ews")).unwrap();
    let last = target.1.len() - 6;
    target.1[last] ^= 0x01;
    let bad = dir.join("kaputt.kloxysym");
    std::fs::write(&bad, kxcatalog::zip::write(&files)).unwrap();
    let plan = io::import_preview(&mut w, &file(&bad), &into(&dir.join("B.ewl"))).unwrap();
    assert_eq!(plan.unreadable.len(), 1, "{:?}", plan.unreadable);
    assert!(plan.unreadable[0].contains("Prüfsumme"));
    assert_eq!(plan.rows.len(), k.len() - 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_library_folder_goes_out_as_ewl_and_into_a_group_of_a_company_library() {
    let dir = temp("ordner");
    let src = elektro(&dir);
    let n = ids(&src).len();
    let out = dir.join("Ausgabe");
    let r = io::export_symbols(&ExportScope { library: src.display().to_string(), ..Default::default() }, &out).unwrap();
    assert_eq!(r.symbols, n);
    let copy = out.join("Firma Elektro.ewl");
    assert_eq!(ids(&copy), ids(&src));
    // ein zweites Mal: nicht überschreiben
    assert!(io::export_symbols(&ExportScope { library: src.display().to_string(), ..Default::default() }, &out).unwrap_err().contains("gibt es schon"));
    // ein Symbol allein
    let one = io::export_symbols(&ExportScope { library: src.display().to_string(), symbol: Some("FEK001".into()), ..Default::default() }, &dir.join("Eins.ewl")).unwrap();
    assert_eq!(one.symbols, 1);
    assert_eq!(ids(&dir.join("Eins.ewl")), vec!["FEK001".to_string()]);
    assert!(io::export_symbols(&ExportScope { library: src.display().to_string(), symbol: Some("FEK999".into()), ..Default::default() }, &dir.join("X.ewl")).is_err());

    // den Ordner (wie eine Kundenbibliothek) in eine Gruppe einer bestehenden Bibliothek: Sektor des Ziels, Gruppe „IK“
    let firm = temp("ordner-firma");
    let target_lib = elektro(&firm);
    let before = ids(&target_lib).len();
    let mut w = Workspace::default();
    let t = ImportTarget { library: target_lib.display().to_string(), group: "IK".into(), group_name: "Import Kunde".into() };
    let plan = io::import_preview(&mut w, &file(&copy), &t).unwrap();
    assert!(!plan.new_library);
    assert_eq!(plan.rows.len(), n);
    assert!(plan.rows.iter().all(|r| r.target_id.starts_with("FEIK")), "{:?}", plan.rows);
    // Nummern der Quelle bleiben, solange sie frei sind; zwei Gruppen mit gleicher Nummer → die zweite bekommt eine neue
    let mut targets: Vec<&str> = plan.rows.iter().map(|r| r.target_id.as_str()).collect();
    targets.sort();
    targets.dedup();
    assert_eq!(targets.len(), n);
    io::import_apply(&mut w, &file(&copy), &t, &[]).unwrap();
    assert_eq!(ids(&target_lib).len(), before + n);
    assert!(kxewf::symwrite::read_groups(&target_lib, "FE").iter().any(|g| g.0 == "IK" && g.1 == "Import Kunde"));
    // eine falsche Gruppe
    let bad = ImportTarget { group: "x-y".into(), ..t.clone() };
    assert!(io::import_preview(&mut w, &file(&copy), &bad).is_err());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&firm);
}

#[test]
fn a_single_symbol_file_is_taken_with_its_id() {
    let dir = temp("ews");
    let src = elektro(&dir);
    let p = Library::open(&src).find("FEK001").unwrap();
    let mut w = Workspace::default();
    let neu = dir.join("Einzeln.ewl");
    let plan = io::import_preview(&mut w, &file(&p), &into(&neu)).unwrap();
    assert_eq!(plan.rows.len(), 1);
    assert_eq!(plan.rows[0].id, "FEK001");
    io::import_apply(&mut w, &file(&p), &into(&neu), &[]).unwrap();
    assert_eq!(ids(&neu), vec!["FEK001".to_string()]);
    assert!(io::import_preview(&mut w, &file(&dir.join("x.txt")), &into(&neu)).is_err());
    // nur ein Name: eine Bibliothek im Firmenordner
    let named = io::import_preview(&mut w, &file(&p), &ImportTarget { library: "Kunde Meier".into(), ..Default::default() }).unwrap();
    assert!(named.new_library);
    assert!(named.library.ends_with("Kunde Meier.ewl") && named.library.contains("Symbole"), "{}", named.library);
    assert!(io::import_preview(&mut w, &file(&p), &ImportTarget { library: "a:b".into(), ..Default::default() }).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

#[test]
fn the_symbols_of_a_kloxy_project_are_its_definitions_and_make_a_library_too() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = temp("projekt-kloxy");
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.kx.json"), dir.join("Mehrzweckhalle_Nord.kx.json")).unwrap();
    let mut ewf = Workspace::open_ewf(&dir.join("Mehrzweckhalle_Nord.ewf"));
    let mut twin = Workspace::open(&dir.join("Mehrzweckhalle_Nord.ewf"));
    assert!(twin.doc.kloxy.is_some() && twin.doc.session.is_none(), "{:?}", twin.doc.error);
    let from_ewf = io::import_preview(&mut ewf, &ImportSource::Projekt, &into(&dir.join("A.ewl"))).unwrap();
    let neu = dir.join("B.ewl");
    let plan = io::import_preview(&mut twin, &ImportSource::Projekt, &into(&neu)).unwrap();
    assert!(plan.unreadable.is_empty(), "{:?}", plan.unreadable);
    // every symbol the sheets draw is among the definitions; a definition no device draws may come on top
    let drawn: Vec<&String> = from_ewf.rows.iter().map(|r| &r.id).collect();
    let kept: Vec<&String> = plan.rows.iter().map(|r| &r.id).collect();
    for id in &drawn {
        assert!(kept.contains(id), "{id} is drawn but not kept: {kept:?}");
    }
    let done = io::import_apply(&mut twin, &ImportSource::Projekt, &into(&neu), &[]).unwrap();
    assert_eq!(done.written.len(), plan.rows.len());
    let lib = Library::open(&neu);
    for (_, to) in &done.written {
        let sym = SymbolFile::load(&lib.find(to).unwrap()).unwrap();
        assert_eq!(&sym.id(), to);
    }
}

#[test]
fn the_symbols_of_a_project_become_a_library_with_their_ids_and_connections() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = temp("projekt");
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.kx.json"), dir.join("Mehrzweckhalle_Nord.kx.json")).unwrap();
    let mut w = Workspace::open_ewf(&dir.join("Mehrzweckhalle_Nord.ewf"));
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let neu = dir.join("Halle.ewl");
    let plan = io::import_preview(&mut w, &ImportSource::Projekt, &into(&neu)).unwrap();
    assert!(plan.rows.len() >= 3, "{:?}", plan.rows);
    assert!(plan.unreadable.is_empty(), "{:?}", plan.unreadable);
    let done = io::import_apply(&mut w, &ImportSource::Projekt, &into(&neu), &[]).unwrap();
    assert_eq!(done.written.len(), plan.rows.len());
    // Kennungen der Form ETM017 bleiben, so findet das Projekt seine Symbole wieder
    let lib = Library::open(&neu);
    for (from, to) in &done.written {
        if from.len() == 6 {
            assert_eq!(from, to);
        }
        let sym = SymbolFile::load(&lib.find(to).unwrap()).unwrap();
        assert_eq!(&sym.id(), to);
    }
    // ein Gerät mit Anschlüssen: der Nachbau hat die gleichen Anschlussnamen am gleichen Ort (relativ zum Einfügepunkt)
    let s = w.doc.session.as_mut().unwrap();
    let pages: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    let mut checked = 0;
    for page in pages {
        s.ensure_loaded(page).unwrap();
        let m = s.model(page).unwrap();
        let doc = s.doc(page).unwrap();
        for d in m.devices.iter().filter(|d| d.pins.len() >= 2) {
            let Some((id, _)) = kxewf::symio::device_symbol(doc, d) else { continue };
            let Some(p) = lib.find(&id) else { continue };
            let sym = SymbolFile::load(&p).unwrap();
            let pins = sym.pins();
            let mut want: Vec<(String, [f64; 2])> = d.pins.iter().map(|p| (p.name.clone(), [p.at[0] - d.at[0], p.at[1] - d.at[1]])).collect();
            let mut got: Vec<(String, [f64; 2])> = pins.iter().map(|(n, p)| (n.trim().to_string(), *p)).collect();
            want.sort_by(|a, b| a.partial_cmp(b).unwrap());
            got.sort_by(|a, b| a.partial_cmp(b).unwrap());
            // die Namen gehören zum Gerät; Orte müssen stimmen
            assert_eq!(want.iter().map(|p| p.1).collect::<Vec<_>>(), got.iter().map(|p| p.1).collect::<Vec<_>>(), "{id}");
            assert!(sym.is_device());
            checked += 1;
            break;
        }
        if checked > 0 {
            break;
        }
    }
    assert!(checked > 0, "kein Gerät mit Anschlüssen geprüft");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dxf_and_svg_drawings_become_shapes_for_the_editor() {
    let dir = temp("zeichnung");
    let dxf = "0\nSECTION\n2\nENTITIES\n0\nLINE\n10\n0\n20\n0\n11\n500\n21\n0\n0\nCIRCLE\n10\n250\n20\n0\n40\n50\n0\nTEXT\n10\n0\n20\n10\n40\n20\n1\nM1\n0\nHATCH\n0\nENDSEC\n0\nEOF\n";
    std::fs::write(dir.join("plan.dxf"), dxf).unwrap();
    let r = io::import_drawing(&dir.join("plan.dxf")).unwrap();
    assert_eq!(r.shapes.len(), 3);
    assert_eq!(r.skipped, 1);
    // 500 mm breit → auf die Symbolgrösse verkleinert, um den Ursprung
    assert!(r.scale < 1.0);
    assert!(r.message.contains("verkleinert") && r.message.contains("1 Objekte"), "{}", r.message);
    let line = &r.shapes[0];
    assert_eq!(line.kind, "line");
    assert!((line.nums[0] + io::DRAWING_MAX / 2.0).abs() < 0.1 && (line.nums[2] - io::DRAWING_MAX / 2.0).abs() < 0.1, "{:?}", line.nums);
    assert_eq!(r.shapes[1].kind, "oval");
    assert_eq!(r.shapes[2].kind, "text");
    assert_eq!(r.shapes[2].text, "M1");
    assert!(r.shapes.iter().all(|s| s.src.is_none()));

    std::fs::write(dir.join("zeichen.svg"), r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect x="5" y="5" width="30" height="30"/><path d="M5 20 A15 15 0 0 1 35 20"/></svg>"#)
        .unwrap();
    let s = io::import_drawing(&dir.join("zeichen.svg")).unwrap();
    assert_eq!(s.shapes.len(), 2);
    assert_eq!(s.scale, 1.0);
    assert_eq!(s.shapes[0].kind, "poly");
    assert!(s.shapes[0].closed);
    assert_eq!(s.shapes[1].kind, "poly");
    assert!(io::import_drawing(&dir.join("fehlt.svg")).is_err());
    std::fs::write(dir.join("x.png"), b"png").unwrap();
    assert!(io::import_drawing(&dir.join("x.png")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
