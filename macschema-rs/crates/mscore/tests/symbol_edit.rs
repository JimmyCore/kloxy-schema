//! Tests des Symbol-Editors (Modul `symbol_edit`, Befehl `sym.edit`): Auswahl als Symbol speichern, Angaben ändern,
//! Symbol löschen, Liste. Die Bibliothek liegt immer in einem Temp-Ordner und wird mit `bibliothek=` genannt (nie die
//! echte Firmenbibliothek); die Befehle laufen auf einer Kopie des Beispielprojekts.

use mscore::symbol_edit::{self as se, DrawShape, EditInput, PinInput, SaveInput};
use mscore::symbols::{library_paths, SymbolBook};
use mscore::{exec_arg, InputEv, Workspace};
use msformat::draw::Prim;
use msformat::library::{Library, SymbolFile};
use msformat::session::default_line_style;
use msformat::symdraw::parse_shapes;
use msformat::symwrite::{read_groups, spec_from_file};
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
    let dir = std::env::temp_dir().join(format!("mscore-se-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    dst
}

/// Firmenbibliothek („Firma HLK.ewl“ mit den mitgelieferten Symbolen) in einem frischen Temp-Ordner; Rückgabe: Ordner der
/// Bibliothek.
fn library(tag: &str) -> PathBuf {
    let company = std::env::temp_dir().join(format!("mscore-se-lib-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&company);
    msproject::fieldsymbols::create_company_library(&company).unwrap()
}

/// Projekt, dessen Symbolbuch die Temp-Bibliothek kennt (und die echten, soweit vorhanden).
fn open(tag: &str, lib: &Path) -> Workspace {
    let mut w = Workspace::open(&work_copy(tag));
    assert!(w.is_open(), "{:?}", w.error);
    let mut paths = library_paths();
    paths.push(lib.to_path_buf());
    w.book = SymbolBook::load(&paths);
    w
}

/// Fügt dem Blatt Formen hinzu und wählt sie (Rechteck, Linie mit Pfeil, Vieleck, Bogen).
fn select_shapes(w: &mut Workspace, page: i64) -> Vec<usize> {
    let st = default_line_style();
    let s = w.session.as_mut().unwrap();
    let ids: Vec<usize> = [
        s.add_shape(page, "Rect", &[[100.0, 100.0], [160.0, 140.0]], &st),
        s.add_shape(page, "Line_arr", &[[130.0, 100.0], [130.0, 80.0]], &st),
        s.add_shape(page, "Poly", &[[100.0, 100.0], [130.0, 120.0], [160.0, 100.0]], &st),
        s.add_shape(page, "Arc", &[[100.0, 100.0], [110.0, 90.0]], &st),
    ]
    .into_iter()
    .map(|i| i.unwrap())
    .collect();
    w.selection = ids.clone();
    w.sel_page = page;
    ids
}

fn load(lib: &Path, id: &str) -> SymbolFile {
    let p = Library::open(lib).find(id).unwrap_or_else(|| panic!("{id} nicht in der Bibliothek"));
    SymbolFile::load(&p).unwrap()
}

fn input(name: &str) -> SaveInput {
    SaveInput { name: name.into(), ..Default::default() }
}

#[test]
fn the_overview_lists_the_library_and_the_selection() {
    let lib = library("overview");
    let mut w = open("overview", &lib);
    let o = se::overview(&w, Some(lib.to_str().unwrap()), "", true);
    assert!(o.editable, "die genannte Bibliothek lässt sich bearbeiten");
    assert_eq!(o.symbols.len(), o.total);
    assert!(o.symbols.iter().any(|s| s.id == "FHB002" && s.pins.len() == 3 && s.pins[0].name == "G"), "mitgelieferte Fühler mit Anschlüssen");
    assert!(o.groups.iter().any(|g| g.code == "B" && g.name.contains("Fühler")));
    assert!(o.libraries.iter().any(|l| l.editable && l.path == lib.display().to_string()));
    assert!(o.libraries.iter().filter(|l| l.editable).count() <= 2, "die Grundbibliotheken sind nur lesbar");
    assert!(o.kinds.iter().any(|k| k.kind == "MGer_*" && k.letter == "B"));
    assert_eq!(o.selection.kind, "nichts");
    // das Fenster nennt die Bibliothek nur zum Anzeigen: bearbeitbar ist dort allein die Firmenbibliothek
    let shown = se::overview(&w, Some(lib.to_str().unwrap()), "", false);
    assert!(!shown.editable && shown.libraries.iter().all(|l| !l.editable || l.path != lib.display().to_string()));
    // Suche: Wörter in Kennung, Name, Gruppe
    let f = se::overview(&w, Some(lib.to_str().unwrap()), "fhb002", true);
    assert_eq!((f.total, f.symbols[0].id.as_str()), (1, "FHB002"));
    assert_eq!(se::overview(&w, Some(lib.to_str().unwrap()), "gibt es nicht", true).total, 0);
    // Auswahl: Formen
    select_shapes(&mut w, 12);
    let s = se::overview(&w, Some(lib.to_str().unwrap()), "", true).selection;
    assert_eq!((s.kind.as_str(), s.shapes, s.skipped), ("formen", 3, 1), "{}", s.text);
}

#[test]
fn saves_the_selected_shapes_as_a_company_symbol() {
    let lib = library("save");
    let mut w = open("save", &lib);
    let before = std::fs::read_dir(lib.join("FH")).unwrap().count();
    // ohne Auswahl und ohne Namen: Fehler, nichts geschrieben
    assert!(se::save_selection(&mut w, &SaveInput { library: lib.display().to_string(), ..input("X") }).unwrap_err().contains("Nichts zum Speichern"));
    select_shapes(&mut w, 12);
    assert!(se::save_selection(&mut w, &SaveInput { library: lib.display().to_string(), ..input("") }).unwrap_err().contains("Namen"));

    let pins = vec![PinInput { name: "1".into(), x: 0.0, y: 0.0, src: None }, PinInput { name: "2".into(), x: 20.0, y: 0.0, src: None }];
    let saved =
        se::save_selection(&mut w, &SaveInput { library: lib.display().to_string(), group: "E".into(), group_name: "Eigene Symbole".into(), pins: Some(pins), fields: true, ..input("Mein Fühler") })
            .unwrap();
    assert_eq!(saved.id, "FHE101");
    let sym = load(&lib, "FHE101");
    assert_eq!((sym.name().as_str(), sym.kind().as_str()), ("Mein Fühler", "MGer_B"), "mit Anschlüssen ein Gerät");
    assert_eq!(sym.pins(), vec![("1".to_string(), [0.0, 0.0]), ("2".to_string(), [20.0, 0.0])]);
    // Zeichnung: Rechteck, Linie, Vieleck (der Bogen wird übersprungen); der Ankerpunkt liegt oben in der Mitte
    let spec = spec_from_file(&sym);
    let shapes = parse_shapes(&spec.raw_stream);
    assert_eq!(shapes.len(), 3, "{:?}", shapes.iter().map(|s| s.describe()).collect::<Vec<_>>());
    let bb = shapes.iter().map(|s| s.bbox()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, c| [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[2]), b[3].max(c[3])]);
    assert_eq!(bb[3], 0.0, "oben liegt bei y = 0");
    assert!(((bb[0] + bb[2]) / 2.0).abs() <= 0.5, "Mitte bei x = 0: {bb:?}");
    assert_eq!(bb[3] - bb[1], 60.0, "Höhe von Rechteck (40) und Linie bis 20 darunter");
    assert!(spec.frame[0] < -100.0 && spec.fields.iter().any(|f| f.kind == "sKen"), "die Textfelder stehen links, der Rahmen schliesst sie ein: {:?}", spec.frame);
    assert!(spec.frame[0] <= bb[0] && spec.frame[0] + spec.frame[2] >= bb[2]);
    // die Gruppe ist angelegt, das Symbolbuch kennt das Symbol sofort
    assert!(read_groups(&lib, "FH").iter().any(|g| g.0 == "E"));
    assert!(w.book.find("FHE101").is_some());
    assert!(msformat::draw::symbol_prims(&sym, [0.0, 0.0]).iter().any(|p| matches!(p, Prim::Path { .. })), "das Symbol lässt sich zeichnen");
    // das Schema bleibt unberührt
    assert_eq!(std::fs::read_dir(lib.join("FH")).unwrap().count(), before + 1);

    // das nächste Symbol: nächste Nummer; Mitte als Anker; ohne Anschlüsse und Felder eine Grafik
    select_shapes(&mut w, 12);
    let second = se::save_selection(&mut w, &SaveInput { library: lib.display().to_string(), group: "E".into(), anchor: "mitte".into(), ..input("Nur Grafik") }).unwrap();
    assert_eq!(second.id, "FHE102");
    let g = load(&lib, "FHE102");
    assert_eq!(g.kind(), "");
    assert!(g.pins().is_empty());
    let b2 =
        parse_shapes(&spec_from_file(&g).raw_stream).iter().map(|s| s.bbox()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, c| [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[2]), b[3].max(c[3])]);
    assert!(((b2[1] + b2[3]) / 2.0).abs() <= 0.5, "Mitte bei y = 0: {b2:?}");
    // schlechte Gruppe
    select_shapes(&mut w, 12);
    assert!(se::save_selection(&mut w, &SaveInput { library: lib.display().to_string(), group: "a b".into(), ..input("X") }).unwrap_err().contains("Gruppe"));
}

#[test]
fn a_selected_device_or_a_template_becomes_a_copy() {
    let lib = library("copy");
    let mut w = open("copy", &lib);
    // Vorlage per Kennung: Kopie des mitgelieferten Fühlers mit eigenem Namen und Gruppe
    let s = se::save_selection(&mut w, &SaveInput { library: lib.display().to_string(), source: "FHB002".into(), group: "B".into(), ..input("Fühler 0-10 V mit Bemerkung") }).unwrap();
    assert_eq!(s.id, "FHB101");
    let (orig, copy) = (spec_from_file(&load(&lib, "FHB002")), spec_from_file(&load(&lib, "FHB101")));
    assert_eq!(copy.name, "Fühler 0-10 V mit Bemerkung");
    assert_eq!((copy.pins.len(), copy.fields.len(), copy.kind.as_str(), copy.typ.as_str()), (orig.pins.len(), orig.fields.len(), orig.kind.as_str(), orig.typ.as_str()));
    assert_eq!(parse_shapes(&copy.raw_stream).len(), parse_shapes(&orig.raw_stream).len());
    assert!(se::save_selection(&mut w, &SaveInput { library: lib.display().to_string(), source: "ZZZ999".into(), ..input("X") }).unwrap_err().contains("in keiner Bibliothek"));

    // ein Gerät im Blatt wählen: die Auswahl nennt dessen Symbol; ist es in einer Bibliothek, wird es kopiert
    let p = {
        let items = w.page_items(12);
        let ok = w.selectable(12);
        items.iter().find_map(|it| match (&it.obj, &it.prim) {
            (Some(o), Prim::Path { pts, closed: true, .. }) if ok(*o) && pts.len() >= 4 => Some(pts[0]),
            _ => None,
        })
    };
    let p = p.expect("ein Gerät im Beispielprojekt");
    let ev = |k: &str| InputEv { kind: k.into(), page: 12, x: p[0], y: p[1], tol: 3.0, shift: false, alt: false, ctrl: false };
    w.input(ev("down"));
    w.input(ev("up"));
    let sel = se::overview(&w, Some(lib.to_str().unwrap()), "", true).selection;
    if sel.kind == "geraet" {
        let id = sel.symbol_id.clone().unwrap();
        let r = se::save_selection(&mut w, &SaveInput { library: lib.display().to_string(), group: "E".into(), ..input("") });
        match w.book.find(&id) {
            Some(_) => {
                let r = r.unwrap_or_else(|e| panic!("{e}"));
                assert!(spec_from_file(&load(&lib, &r.id)).name.ends_with("(Kopie)"), "ohne Namen: Name der Vorlage mit „(Kopie)“");
            }
            None => assert!(r.unwrap_err().contains("in keiner Bibliothek")),
        }
    } else {
        // das gewählte Teil hat kein Symbol aus einer Bibliothek: es zählt als Form oder gar nichts
        assert!(sel.kind == "formen" || sel.kind == "nichts", "{sel:?}");
    }
}

#[test]
fn edits_name_kind_pins_and_group_and_deletes() {
    let lib = library("edit");
    let mut w = open("edit", &lib);
    let lib_s = lib.display().to_string();
    let base = EditInput { library: lib_s.clone(), ..Default::default() };

    // Name, Art und Anschlüsse eines Firmensymbols; die Zeichnung bleibt
    let drawing = parse_shapes(&spec_from_file(&load(&lib, "FHB002")).raw_stream).len();
    let pins = vec![
        PinInput { name: "+".into(), x: 0.0, y: 0.0, src: None },
        PinInput { name: "-".into(), x: 20.0, y: 0.0, src: None },
        PinInput { name: "Y".into(), x: 40.0, y: 0.0, src: None },
        PinInput { name: "X".into(), x: 60.0, y: 0.0, src: None },
    ];
    let r = se::edit_symbol(&mut w, &EditInput { id: "FHB002".into(), name: Some("Fühler neu".into()), kind: Some("MGer_M".into()), pins: Some(pins), ..base.clone() }).unwrap();
    assert_eq!(r.id, "FHB002");
    let s = load(&lib, "FHB002");
    assert_eq!((s.name().as_str(), s.kind().as_str()), ("Fühler neu", "MGer_M"));
    assert_eq!(s.pins().iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["+", "-", "Y", "X"]);
    assert_eq!(s.pins()[3].1, [60.0, 0.0]);
    let spec = spec_from_file(&s);
    assert_eq!(parse_shapes(&spec.raw_stream).len(), drawing, "die Zeichnung bleibt");
    assert!(spec.frame[0] + spec.frame[2] >= 62.0, "der Rahmen schliesst den neuen Anschluss ein: {:?}", spec.frame);
    assert_eq!(spec.fields.len(), 7, "die Felder bleiben");
    assert!(se::edit_symbol(&mut w, &EditInput { id: "FHB002".into(), name: Some("  ".into()), ..base.clone() }).unwrap_err().contains("Name"));

    // andere Gruppe: neue Kennung, die alte entfällt
    let m = se::edit_symbol(&mut w, &EditInput { id: "FHB002".into(), group: Some("Z".into()), group_name: "Meine Gruppe".into(), ..base.clone() }).unwrap();
    assert_eq!(m.id, "FHZ101", "{}", m.message);
    assert!(Library::open(&lib).find("FHB002").is_none());
    assert_eq!(load(&lib, "FHZ101").name(), "Fühler neu");
    assert!(read_groups(&lib, "FH").iter().any(|g| g.0 == "Z" && g.1 == "Meine Gruppe"));
    assert!(w.book.find("FHB002").is_none() && w.book.find("FHZ101").is_some());

    // nicht der Firma: abgelehnt
    assert!(se::edit_symbol(&mut w, &EditInput { id: "KTY001".into(), name: Some("x".into()), ..base.clone() }).unwrap_err().contains("Sektor"));
    assert!(se::edit_symbol(&mut w, &EditInput { id: "FHB999".into(), name: Some("x".into()), ..base.clone() }).unwrap_err().contains("gibt es nicht"));

    // löschen
    let n = Library::open(&lib).sectors.iter().flat_map(|s| &s.groups).map(|g| g.items.len()).sum::<usize>();
    let msg = se::delete_symbol(&mut w, "FHZ101", &lib_s, false).unwrap();
    assert!(msg.contains("gelöscht"), "{msg}");
    assert!(Library::open(&lib).find("FHZ101").is_none());
    assert!(!lib.join("FH").join("Z").join("101.ews").exists());
    assert_eq!(Library::open(&lib).sectors.iter().flat_map(|s| &s.groups).map(|g| g.items.len()).sum::<usize>(), n - 1);
    assert!(w.book.find("FHZ101").is_none());
    assert!(se::delete_symbol(&mut w, "FHZ101", &lib_s, false).unwrap_err().contains("gibt es nicht"));
    assert!(se::delete_symbol(&mut w, "ETB005", &lib_s, false).unwrap_err().contains("Sektor"));
    // die übrigen Symbole sind unberührt
    assert!(Library::open(&lib).find("FHB001").is_some());
}

#[test]
fn the_command_saves_edits_and_deletes_by_text() {
    let lib = library("cmd");
    let mut w = open("cmd", &lib);
    let b = format!("bibliothek={}", lib.display());
    let run = |w: &mut Workspace, a: &str| exec_arg(w, "sym.edit", Some(&format!("{b};{a}")));

    let r = run(&mut w, "aktion=liste;suche=fhb001");
    assert!(r.ok && r.message.contains("FHB001"), "{}", r.message);
    // ohne Auswahl
    let r = run(&mut w, "aktion=speichern;name=Nichts");
    assert!(!r.ok && r.message.contains("Nichts zum Speichern"), "{}", r.message);

    select_shapes(&mut w, 12);
    let r = run(&mut w, "aktion=speichern;name=Ventil;gruppe=E;anschluesse=A:0:0,B:20:0;felder=ja");
    assert!(r.ok && r.message.contains("FHE101"), "{}", r.message);
    assert_eq!(load(&lib, "FHE101").pins().len(), 2);
    let r = run(&mut w, "aktion=speichern;name=Kopie;quelle=FHB001;gruppe=E");
    assert!(r.ok && r.message.contains("FHE102"), "{}", r.message);
    assert!(!run(&mut w, "aktion=speichern;name=Kaputt;quelle=FHB001;anschluesse=A:x:0").ok, "Zahl erwartet");

    let r = run(&mut w, "aktion=aendern;id=FHE101;name=Ventil gross;art=MGer_M;anschluesse=A:0:0,B:20:0,C:40:0");
    assert!(r.ok, "{}", r.message);
    let s = load(&lib, "FHE101");
    assert_eq!((s.name().as_str(), s.kind().as_str(), s.pins().len()), ("Ventil gross", "MGer_M", 3));

    let r = run(&mut w, "aktion=loeschen;id=FHE102");
    assert!(r.ok, "{}", r.message);
    assert!(Library::open(&lib).find("FHE102").is_none());
    assert!(!run(&mut w, "aktion=quatsch").ok);
    assert!(!run(&mut w, "aktion=loeschen;id=FHE102").ok);
    // der Befehl ist im Kern bekannt; Symbole speichern ändert das Schema nicht
    assert!(mscore::commands::IMPLEMENTED.contains(&"sym.edit"));
}

/// Zeichenfläche: Zeichnung lesen, verschieben, ergänzen, löschen, mit Anschlüssen speichern; neues Symbol aus der Leere.
#[test]
fn the_drawing_is_read_edited_and_saved_from_the_canvas() {
    let lib = library("draw");
    let mut w = open("draw", &lib);
    let lib_s = lib.display().to_string();

    let d = se::symbol_draw(&mut w, "FHB002", Some(&lib_s)).unwrap();
    assert_eq!(d.id, "FHB002");
    assert!(!d.shapes.is_empty() && d.shapes.iter().all(|s| s.src.is_some()));
    assert_eq!(d.pins.len(), 3);
    assert!(se::symbol_draw(&mut w, "ZZZ999", Some(&lib_s)).unwrap_err().contains("in keiner Bibliothek"));
    let before = spec_from_file(&load(&lib, "FHB002"));
    let n_before = parse_shapes(&before.raw_stream).len();
    assert_eq!(d.shapes.len(), n_before);

    // unverändert zurückgeben: gleiche Zeichnung (Formen, Zahlen)
    let same = se::edit_symbol(&mut w, &EditInput { id: "FHB002".into(), library: lib_s.clone(), draw: Some(d.shapes.clone()), ..Default::default() }).unwrap();
    assert_eq!(same.id, "FHB002");
    let after = spec_from_file(&load(&lib, "FHB002"));
    let (a, b) = (parse_shapes(&before.raw_stream), parse_shapes(&after.raw_stream));
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert_eq!((x.kind.clone(), x.nums()), (y.kind.clone(), y.nums()), "Form unverändert");
    }

    // erste Linie/Rechteck verschieben, eine Form löschen, eine Linie und einen Text ergänzen, Anschluss versetzen
    let mut shapes = d.shapes.clone();
    let k = shapes.iter().position(|s| s.kind == "line" || s.kind == "rect").expect("eine Linie oder ein Rechteck");
    let moved_from = shapes[k].nums.clone();
    shapes[k].nums[0] += 5.0;
    shapes[k].nums[1] -= 2.5;
    shapes.remove(shapes.len() - 1);
    shapes.push(DrawShape { kind: "line".into(), nums: vec![0.0, 0.0, 30.0, 10.0], width: 2.0, dashed: true, ..Default::default() });
    shapes.push(DrawShape { kind: "text".into(), nums: vec![4.0, 4.0, 20.0, 12.0], text: "ϑ".into(), size: 12.0, ..Default::default() });
    let mut pins = d.pins.clone();
    pins[0].x += 7.5;
    pins.push(PinInput { name: "4".into(), x: 80.0, y: 5.0, src: None });
    se::edit_symbol(&mut w, &EditInput { id: "FHB002".into(), library: lib_s.clone(), draw: Some(shapes), pins: Some(pins), ..Default::default() }).unwrap();
    let s = load(&lib, "FHB002");
    let spec = spec_from_file(&s);
    let now = parse_shapes(&spec.raw_stream);
    assert_eq!(now.len(), n_before - 1 + 2);
    assert_eq!(now[k].nums()[0], moved_from[0] + 5.0);
    assert_eq!(now[k].nums()[1], moved_from[1] - 2.5);
    let line = &now[now.len() - 2];
    assert_eq!((line.nums(), line.pen().dashed, line.pen().width), (vec![0.0, 0.0, 30.0, 10.0], true, 2.0));
    assert_eq!(se::symbol_draw(&mut w, "FHB002", Some(&lib_s)).unwrap().shapes.last().unwrap().text, "ϑ");
    assert_eq!(s.pins().len(), 4);
    assert_eq!(s.pins()[0].1[0], before.pins[0].pt[0] + 7.5);
    assert_eq!(spec.fields.len(), before.fields.len(), "Felder bleiben");
    assert!(spec.frame[0] + spec.frame[2] >= 82.0, "der Rahmen schliesst den neuen Anschluss ein: {:?}", spec.frame);

    // falsche Eingaben
    let bad = vec![DrawShape { src: Some(999), kind: "line".into(), nums: vec![0.0; 4], ..Default::default() }];
    assert!(se::edit_symbol(&mut w, &EditInput { id: "FHB002".into(), library: lib_s.clone(), draw: Some(bad), ..Default::default() }).unwrap_err().contains("999"));
    let bad = vec![DrawShape { kind: "text".into(), nums: vec![0.0; 4], text: " ".into(), ..Default::default() }];
    assert!(se::edit_symbol(&mut w, &EditInput { id: "FHB002".into(), library: lib_s.clone(), draw: Some(bad), ..Default::default() }).unwrap_err().contains("leer"));
    assert!(se::edit_symbol(&mut w, &EditInput { id: "FHB002".into(), library: lib_s.clone(), draw: Some(vec![DrawShape { kind: "x".into(), ..Default::default() }]), ..Default::default() }).is_err());

    // neues Symbol aus der Leere
    let blank = vec![
        DrawShape { kind: "rect".into(), nums: vec![-10.0, -20.0, 20.0, 20.0], width: 1.0, ..Default::default() },
        DrawShape { kind: "oval".into(), nums: vec![-5.0, -15.0, 10.0, 10.0], width: 0.5, filled: true, ..Default::default() },
    ];
    let pins = vec![PinInput { name: "1".into(), x: 0.0, y: 0.0, src: None }, PinInput { name: "2".into(), x: 0.0, y: -20.0, src: None }];
    let r = se::save_selection(&mut w, &SaveInput { library: lib_s.clone(), draw: Some(blank), pins: Some(pins), group: "E".into(), group_name: "Eigene Symbole".into(), ..input("Neu gezeichnet") })
        .unwrap();
    let spec = spec_from_file(&load(&lib, &r.id));
    assert_eq!((spec.name.as_str(), spec.pins.len(), spec.kind.as_str()), ("Neu gezeichnet", 2, "MGer_B"));
    let sh = parse_shapes(&spec.raw_stream);
    assert_eq!((sh.len(), sh[0].nums(), sh[1].pen().filled), (2, vec![-10.0, -20.0, 20.0, 20.0], true));
    assert!(spec.frame[2] >= 20.0 && spec.frame[3] >= 20.0);

    // Kopie einer Vorlage mit geänderter Zeichnung
    let d = se::symbol_draw(&mut w, "FHB002", Some(&lib_s)).unwrap();
    let mut sh = d.shapes.clone();
    sh.truncate(1);
    let r = se::save_selection(&mut w, &SaveInput { library: lib_s.clone(), source: "FHB002".into(), draw: Some(sh), group: "E".into(), ..input("Nur eine Form") }).unwrap();
    let c = spec_from_file(&load(&lib, &r.id));
    assert_eq!((parse_shapes(&c.raw_stream).len(), c.pins.len(), c.fields.len()), (1, 4, before.fields.len()));
}

/// Haarlinie (`lsize 0`) bleibt beim Speichern 0; ein unverändertes Symbol bleibt byte-gleich.
#[test]
fn a_hairline_stays_zero_and_an_unchanged_symbol_stays_byte_equal() {
    let lib = library("hair");
    let mut w = open("hair", &lib);
    let lib_s = lib.display().to_string();
    // eine Linie des Symbols FHB002 auf Breite 0 setzen (gleiche Länge: `lsize 1` → `lsize 0`)
    let path = Library::open(&lib).find("FHB002").unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    let pos = bytes.windows(8).position(|b| b == b"lsize 1\n").or_else(|| bytes.windows(9).position(|b| b == b"lsize 1\r\n")).expect("lsize 1 im Symbol");
    bytes[pos + 6] = b'0';
    std::fs::write(&path, &bytes).unwrap();
    let shapes = parse_shapes(&spec_from_file(&load(&lib, "FHB002")).raw_stream);
    assert!(shapes.iter().any(|s| s.pen().width == 0.0), "Haarlinie vorhanden");

    let d = se::symbol_draw(&mut w, "FHB002", Some(&lib_s)).unwrap();
    assert!(d.shapes.iter().any(|s| s.width == 0.0));
    se::edit_symbol(&mut w, &EditInput { id: "FHB002".into(), library: lib_s.clone(), draw: Some(d.shapes.clone()), ..Default::default() }).unwrap();
    let after = parse_shapes(&spec_from_file(&load(&lib, "FHB002")).raw_stream);
    assert_eq!(shapes.iter().map(|s| s.pen().width).collect::<Vec<_>>(), after.iter().map(|s| s.pen().width).collect::<Vec<_>>(), "Breiten (auch 0) bleiben");
    assert_eq!(shapes.iter().map(|s| s.lines.clone()).collect::<Vec<_>>(), after.iter().map(|s| s.lines.clone()).collect::<Vec<_>>(), "Formen byte-gleich");
}

/// Anschlüsse behalten ihre Daten über die Identität (`src`), nicht über die Position.
#[test]
fn pins_keep_their_data_by_identity_after_a_middle_one_is_deleted() {
    let lib = library("pins");
    let mut w = open("pins", &lib);
    let lib_s = lib.display().to_string();
    let d = se::symbol_draw(&mut w, "FHB002", Some(&lib_s)).unwrap();
    assert_eq!(d.pins.len(), 3);
    let old = spec_from_file(&load(&lib, "FHB002")).pins;
    // mittleren löschen: der dritte behält sein Etikett-Rechteck (relativ zum Punkt)
    let mut pins = d.pins.clone();
    pins.remove(1);
    se::edit_symbol(&mut w, &EditInput { id: "FHB002".into(), library: lib_s.clone(), pins: Some(pins.clone()), ..Default::default() }).unwrap();
    let now = spec_from_file(&load(&lib, "FHB002")).pins;
    assert_eq!(now.len(), 2);
    for (n, o) in now.iter().zip([&old[0], &old[2]]) {
        assert_eq!(n.name, o.name);
        assert_eq!((n.rect[0] - n.pt[0], n.rect[1] - n.pt[1]), (o.rect[0] - o.pt[0], o.rect[1] - o.pt[1]), "Etikett-Offset von {}", o.name);
    }
    // ohne `src`: Zuordnung über den Namen, nicht über die Position
    let by_name: Vec<PinInput> = pins.iter().rev().map(|p| PinInput { src: None, ..p.clone() }).collect();
    se::edit_symbol(&mut w, &EditInput { id: "FHB002".into(), library: lib_s.clone(), pins: Some(by_name), ..Default::default() }).unwrap();
    let now = spec_from_file(&load(&lib, "FHB002")).pins;
    let o = &old[2];
    assert_eq!(now[0].name, o.name);
    assert_eq!((now[0].rect[0] - now[0].pt[0], now[0].rect[1] - now[0].pt[1]), (o.rect[0] - o.pt[0], o.rect[1] - o.pt[1]));
}

/// Pfadprüfung: bei einem Aufruf der KI sind Bibliotheken ausserhalb der erlaubten Ordner gesperrt.
#[test]
fn the_ai_may_not_use_libraries_outside_the_allowed_folders() {
    let lib = library("guard");
    let mut w = open("guard", &lib);
    let lib_s = lib.display().to_string();
    {
        let _ki = mscore::projdata::AiOrigin::enter();
        let r = exec_arg(&mut w, "sym.edit", Some(&format!("aktion=liste;bibliothek={lib_s}")));
        assert!(!r.ok && r.message.contains("nicht erlaubt"), "{}", r.message);
        let r = exec_arg(&mut w, "sym.edit", Some(&format!("aktion=loeschen;id=FHB002;bibliothek={lib_s}")));
        assert!(!r.ok && r.message.contains("nicht erlaubt"), "{}", r.message);
        assert!(se::save_selection(&mut w, &SaveInput { library: lib_s.clone(), source: "FHB002".into(), ..input("X") }).unwrap_err().contains("nicht erlaubt"));
        assert!(se::symbol_draw(&mut w, "FHB002", Some(&lib_s)).unwrap_err().contains("nicht erlaubt"));
    }
    // ohne KI geht es durch
    let r = exec_arg(&mut w, "sym.edit", Some(&format!("aktion=liste;bibliothek={lib_s}")));
    assert!(r.ok, "{}", r.message);
}

#[test]
fn a_symbol_is_copied_into_its_group_and_survives_the_refresh() {
    let company = std::env::temp_dir().join(format!("mscore-se-firma-kopie-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&company);
    let elektro = msproject::elektrosymbols::create_electro_library(&company).unwrap();
    let hlk = msproject::fieldsymbols::create_company_library(&company).unwrap();
    let mut w = open("kopie", &hlk);
    let mut paths = library_paths();
    paths.extend([elektro.clone(), hlk.clone()]);
    w.book = SymbolBook::load(&paths);

    // Schütz der Firma Elektro: Kopie in derselben Gruppe, Nummer ab 101, Name mit „(Kopie)“
    let s = se::copy_symbol(&mut w, "FEK001", Some(elektro.to_str().unwrap())).unwrap();
    assert_eq!(s.id, "FEK101");
    let (orig, copy) = (spec_from_file(&load(&elektro, "FEK001")), spec_from_file(&load(&elektro, "FEK101")));
    assert!(copy.name.ends_with("(Kopie)"), "{}", copy.name);
    assert_eq!((copy.kind.as_str(), copy.pins.len()), (orig.kind.as_str(), orig.pins.len()));
    let groups = read_groups(&elektro, "FE");
    assert_eq!(groups.iter().filter(|g| g.0 == "K").count(), 1, "{groups:?}");
    // das Symbolbuch kennt die Kopie sofort
    assert!(w.book.find("FEK101").is_some());

    // der Programmstart erneuert die mitgelieferten Symbole, die Kopie bleibt
    msproject::elektrosymbols::create_electro_library(&company).unwrap();
    assert!(Library::open(&elektro).find("FEK101").is_some(), "Kopie überlebt das Erneuern");

    // über den Befehl, in die HLK-Bibliothek
    let r = exec_arg(&mut w, "sym.edit", Some(&format!("aktion=kopieren;id=FHB002;bibliothek={}", hlk.display())));
    assert!(r.ok, "{}", r.message);
    assert!(Library::open(&hlk).find("FHB101").is_some(), "{}", r.message);
    assert!(se::copy_symbol(&mut w, "ZZZ999", Some(elektro.to_str().unwrap())).unwrap_err().contains("in keiner Bibliothek"));
}

/// Neues Symbol aus der Vorlage einer Art: Kontaktspiegel, Anschlüsse und Felder kommen mit, Artikelgruppe und Felder
/// lassen sich setzen, die Prüfung meldet, was der Art fehlt.
#[test]
fn a_new_symbol_from_a_kind_template_brings_pins_fields_and_the_contact_mirror() {
    let lib = library("vorlage");
    let mut w = open("vorlage", &lib);
    let l = lib.display().to_string();
    let s = se::save_selection(
        &mut w,
        &SaveInput { library: l.clone(), template: "hauptelement".into(), kind: Some("MKon_K".into()), group: "K".into(), typ: Some("K-PROBE".into()), ..input("Schütz Probe") },
    )
    .unwrap();
    let spec = spec_from_file(&load(&lib, &s.id));
    assert_eq!((spec.kind.as_str(), spec.typ.as_str()), ("MKon_K", "<K-PROBE>"));
    assert_eq!(spec.pins.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["A1", "A2"]);
    assert!(!spec.extra.is_empty(), "Kontaktspiegel der Vorlage");
    assert!(s.findings.iter().all(|f| !f.error), "{:?}", s.findings);

    // Felder verschieben, eines dazu, Artikelgruppe leeren; Zeichnung bleibt
    let d = se::symbol_draw(&mut w, &s.id, Some(&l)).unwrap();
    assert_eq!(d.typ, "<K-PROBE>");
    let mut boxes = d.fields.clone();
    boxes[0].rect[0] -= 10.0;
    boxes.push(se::DrawField { kind: "sBez".into(), rect: [-80.0, -70.0, 60.0, 12.0], size: 12.0, just: 2, ..Default::default() });
    let e = se::edit_symbol(&mut w, &EditInput { id: s.id.clone(), library: l.clone(), typ: Some(String::new()), field_boxes: Some(boxes.clone()), ..Default::default() }).unwrap();
    let spec2 = spec_from_file(&load(&lib, &e.id));
    assert_eq!(spec2.fields.len(), spec.fields.len() + 1);
    assert_eq!(spec2.fields[0].rect[0], spec.fields[0].rect[0] - 10.0);
    assert_eq!(spec2.fields[0].style.is_some(), spec.fields[0].style.is_some(), "Stil des alten Felds bleibt");
    assert!(spec2.typ.is_empty());
    assert_eq!(spec2.extra.len(), spec.extra.len());
    // unbekanntes Feld wird abgelehnt
    boxes.push(se::DrawField { kind: "sXyz".into(), rect: [0.0, 0.0, 10.0, 10.0], size: 12.0, ..Default::default() });
    assert!(se::edit_symbol(&mut w, &EditInput { id: s.id.clone(), library: l.clone(), field_boxes: Some(boxes), ..Default::default() }).is_err());

    // Prüfung ohne Speichern: Kontakt mit einem Anschluss neben dem Raster, doppeltem Namen und ohne Lage-Feld
    let draft = SaveInput {
        library: l.clone(),
        template: "schliesser".into(),
        kind: Some("LKon_NC".into()),
        pins: Some(vec![PinInput { name: "13".into(), x: 0.0, y: 0.0, src: None }, PinInput { name: "13".into(), x: 1.0, y: -40.0, src: None }]),
        field_boxes: Some(vec![se::DrawField { kind: "sKen".into(), rect: [-57.0, -32.0, 50.0, 18.0], size: 18.0, just: 2, ..Default::default() }]),
        ..input("Kontakt Probe")
    };
    let before = Library::open(&lib).sectors.iter().flat_map(|s| &s.groups).map(|g| g.items.len()).sum::<usize>();
    let f = se::check_save(&mut w, &draft).unwrap();
    let errs: Vec<&str> = f.iter().filter(|x| x.error).map(|x| x.text.as_str()).collect();
    assert!(errs.iter().any(|t| t.contains("Raster")), "{errs:?}");
    assert!(errs.iter().any(|t| t.contains("mehrmals")), "{errs:?}");
    assert!(errs.iter().any(|t| t.contains("Lage")), "{errs:?}");
    assert_eq!(Library::open(&lib).sectors.iter().flat_map(|s| &s.groups).map(|g| g.items.len()).sum::<usize>(), before, "Prüfen schreibt nichts");
    // Vorlage per Befehl (KI)
    let r = exec_arg(&mut w, "sym.edit", Some(&format!("aktion=speichern;vorlage=klemme.folgende;art=mKle_X;gruppe=X;name=Klemme Probe;bibliothek={l}")));
    assert!(r.ok, "{}", r.message);
}

/// Vieleck und Bogen lassen sich in der Zeichenfläche neu anlegen und ändern.
#[test]
fn polygons_and_arcs_are_drawn_and_read_back() {
    let lib = library("vieleck");
    let mut w = open("vieleck", &lib);
    let l = lib.display().to_string();
    let draw = vec![
        DrawShape { kind: "poly".into(), pts: vec![[0.0, 0.0], [10.0, 0.0], [5.0, 10.0]], closed: true, filled: true, width: 1.0, ..Default::default() },
        DrawShape { kind: "arc".into(), nums: vec![-10.0, -10.0, 20.0, 20.0, 90.0, 180.0], width: 1.0, ..Default::default() },
    ];
    let s = se::save_selection(&mut w, &SaveInput { library: l.clone(), draw: Some(draw), group: "E".into(), ..input("Vieleck und Bogen") }).unwrap();
    let d = se::symbol_draw(&mut w, &s.id, Some(&l)).unwrap();
    assert_eq!(d.shapes.iter().map(|x| x.kind.as_str()).collect::<Vec<_>>(), ["poly", "arc"]);
    assert_eq!(d.shapes[0].pts.len(), 3);
    assert!(d.shapes[0].closed && d.shapes[0].filled);
    assert_eq!(d.shapes[1].nums, [-10.0, -10.0, 20.0, 20.0, 90.0, 180.0]);
    // ändern: Punkt verschieben, Bogen kürzer
    let mut shapes = d.shapes.clone();
    shapes[0].pts[2] = [5.0, 20.0];
    shapes[1].nums[5] = 90.0;
    let e = se::edit_symbol(&mut w, &EditInput { id: s.id.clone(), library: l.clone(), draw: Some(shapes), ..Default::default() }).unwrap();
    let d2 = se::symbol_draw(&mut w, &e.id, Some(&l)).unwrap();
    assert_eq!(d2.shapes[0].pts[2], [5.0, 20.0]);
    assert_eq!(d2.shapes[1].nums[5], 90.0);
    assert!(d2.frame[1] + d2.frame[3] >= 20.0, "Rahmen wächst mit");
    // die Vorlage einer Art liest sich als Zeichnung
    let t = se::template_draw("geraet", "M").unwrap();
    assert_eq!((t.kind.as_str(), t.pins.len()), ("MGer_M", 2));
    assert!(se::template_draw("nichts", "").is_err());
}

/// Im Projekt ersetzen: alle Geräte mit einem Symbol auf ein anderes umstellen, ein Rückgängig-Schritt. Am
/// Beispielprojekt Mehrzweckhalle Nord (Prinzipsymbole der Firma HLK), auch über den Befehl der KI.
#[test]
fn replace_in_project_switches_every_device_in_one_step() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    let tmp = std::env::temp_dir().join(format!("mscore-se-ersetzen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let proj = tmp.join("Mehrzweckhalle_Nord.ewf");
    copy_dir(&src, &proj);
    let lib = msproject::fieldsymbols::create_company_library(&tmp.join("firma")).unwrap();
    let mut w = Workspace::open(&proj);
    assert!(w.is_open(), "{:?}", w.error);
    let mut paths = library_paths();
    paths.push(lib.clone());
    w.book = SymbolBook::load(&paths);
    let l = lib.display().to_string();

    let old = "FHP039";
    let n = se::project_uses(&mut w, old);
    assert!(n >= 1, "das Beispielprojekt benutzt {old}");
    // «Im Projekt suchen»: dieselben Geräte, nach Blatt, jedes ein Gerät mit dem Symbol
    let devs = se::project_devices(&mut w, old);
    assert_eq!(devs.len(), n);
    assert!(devs.windows(2).all(|p| (p[0].page, p[0].sym) < (p[1].page, p[1].sym)), "{devs:?}");
    for d in &devs {
        let s = w.session.as_mut().unwrap();
        let m = s.model(d.page).unwrap();
        let dev = m.devices.iter().find(|x| x.first == d.sym).expect("Handle eines Geräts");
        assert_eq!(dev.tag(), d.tag);
    }
    let fe = se::project_devices(&mut w, "FEM001");
    assert!(fe.iter().all(|d| !d.tag.is_empty()), "Motoren zeigen ihr Kennzeichen: {fe:?}");
    let copy = se::copy_symbol(&mut w, old, Some(&l)).unwrap();
    assert_eq!(se::project_uses(&mut w, &copy.id), 0);
    let linked = |w: &Workspace, sign: &str| {
        let s = w.session.as_ref().unwrap();
        let p = s.project().unwrap();
        p.symbols().filter(|r| r.get_str("sign").map(|x| x.trim() == sign).unwrap_or(false)).filter(|r| s.master_sym(msformat::project::rec_index(r)).is_some()).count()
    };
    let before = linked(&w, old);
    assert!(before >= 1, "im Beispielprojekt ist der Fühler mit seinem Gerät verknüpft");
    let msg = se::replace_in_project(&mut w, old, &copy.id).unwrap();
    assert!(msg.starts_with(&format!("{n} Geräte")), "{msg}");
    assert_eq!(linked(&w, &copy.id), before, "die Verknüpfung zum Gerät bleibt");
    // Kontextmenü „Symbol bearbeiten“: ein umgestelltes Gerät wählen, es nennt die Kopie und die Firmenbibliothek
    let (page, sym) = {
        let s = w.session.as_mut().unwrap();
        let r = s.project().unwrap().symbols().find(|r| r.get_str("sign").map(|x| x.trim() == copy.id).unwrap_or(false)).unwrap();
        let sym = msformat::project::rec_index(r);
        (s.locate_sym(sym).unwrap().0, sym)
    };
    assert!(exec_arg(&mut w, "sel.set", Some(&format!("blatt={page};sym={sym}"))).ok);
    let (id, root) = se::selected_symbol(&w).unwrap();
    assert_eq!((id.as_str(), root.display().to_string()), (copy.id.as_str(), l.clone()));
    assert_eq!((se::project_uses(&mut w, old), se::project_uses(&mut w, &copy.id)), (0, n));
    assert!(w.undo(), "ein Schritt");
    assert_eq!((se::project_uses(&mut w, old), se::project_uses(&mut w, &copy.id)), (n, 0));
    // über den Befehl; ohne Treffer eine klare Absage
    let r = exec_arg(&mut w, "sym.edit", Some(&format!("aktion=ersetzen;alt={old};id={};bibliothek={l}", copy.id)));
    assert!(r.ok, "{}", r.message);
    assert_eq!(se::project_uses(&mut w, &copy.id), n);
    let r = exec_arg(&mut w, "sym.edit", Some(&format!("aktion=ersetzen;alt={old};id={};bibliothek={l}", copy.id)));
    assert!(!r.ok && r.message.contains("Kein Gerät"), "{}", r.message);
}
