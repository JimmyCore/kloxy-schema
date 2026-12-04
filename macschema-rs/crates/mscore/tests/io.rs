//! Tests der SPS-E/A-Befehle (Modul `io`), nur auf einer Kopie des Beispielprojekts. Das Beispiel hat kein Steuergerät
//! mit freien Kanälen: die Tests nehmen Schütze (Spulenanschlüsse A1/A2 zählen als DO-Kanäle) und lösen Leitungen.

use mscore::io;
use mscore::Workspace;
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
    let dir = std::env::temp_dir().join(format!("mscore-io-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    dst
}

fn open(tag: &str) -> Workspace {
    let w = Workspace::open(&work_copy(tag));
    assert!(w.is_open(), "{:?}", w.error);
    w
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
    nums.into_iter().map(|n| w.page_bytes(n).0).collect()
}

fn sidecar(w: &Workspace) -> PathBuf {
    msproject::kproject::sidecar_path(w.path.as_ref().unwrap())
}

/// Löst alle Leitungen am Anschluss `pin` des Geräts `tag` auf Blatt `page` (der Kanal ist danach frei).
fn free_pin(w: &mut Workspace, page: i64, tag: &str, pin: &str) {
    let want = tag.trim_start_matches('-').to_lowercase();
    let (pt, wires) = {
        let s = w.session.as_ref().unwrap();
        let doc = s.doc(page).unwrap();
        let mut pt = None;
        for o in &doc.objects {
            if o.kind() == "sAns" && o.text().unwrap_or_default().trim().eq_ignore_ascii_case(pin) {
                if let (Some(sym), Some(p)) = (o.int("sym").filter(|x| *x > 0), o.nums("pt")) {
                    if s.tag_of_sym(sym, page).trim_start_matches('-').to_lowercase() == want {
                        pt = Some([p[0], p[1]]);
                    }
                }
            }
        }
        let pt = pt.unwrap_or_else(|| panic!("Anschluss {pin} von {tag} fehlt"));
        let wires: Vec<usize> = doc
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.kind() == "Line")
            .filter(|(_, o)| o.nums("line").map(|v| v.len() >= 4 && (((v[0] - pt[0]).abs() < 0.2 && (v[1] - pt[1]).abs() < 0.2) || ((v[2] - pt[0]).abs() < 0.2 && (v[3] - pt[1]).abs() < 0.2))).unwrap_or(false))
            .map(|(i, _)| i)
            .collect();
        (pt, wires)
    };
    assert!(!wires.is_empty(), "keine Leitung an {tag}:{pin} bei {pt:?}");
    w.session.as_mut().unwrap().delete_objects(page, &wires);
    w.touch(page);
}

#[test]
fn module_patterns_are_kept_in_the_sidecar_without_an_undo_step() {
    let mut w = open("module");
    // ohne eigene Muster gelten die Vorgaben; das Beispiel hat kein Steuergerät
    let r = io::io_module(&mut w, None);
    assert!(r.ok && r.message.contains("Vorgaben"), "{}", r.message);
    assert!(w.io_rows().is_empty());
    // anlegen
    let r = io::io_module(&mut w, Some("-K11"));
    assert!(r.ok && r.message.contains("-K11") && r.message.contains("Blatt 12"), "{}", r.message);
    assert!(r.message.contains("nur noch die eigenen"), "{}", r.message);
    assert_eq!(w.kp.as_ref().unwrap().controllers, vec!["-K11".to_string()]);
    assert!(!w.io_rows().is_empty(), "die E/A-Liste kennt das neue Steuergerät sofort (Zwischenspeicher verworfen)");
    let on_disk = std::fs::read_to_string(sidecar(&w)).expect("Sidecar sofort gespeichert");
    assert!(on_disk.contains("-K11"));
    assert!(!w.flags().can_undo, "Projektdatei-Änderungen sind kein Rückgängig-Schritt");
    // doppelt: nichts zu tun
    let r = io::io_module(&mut w, Some("name=-k11"));
    assert!(r.ok && r.message.contains("schon"), "{}", r.message);
    assert_eq!(w.kp.as_ref().unwrap().controllers.len(), 1);
    // ein zweites Muster ohne Treffer: ok, aber mit Hinweis
    let r = io::io_module(&mut w, Some("aktion=anlegen;name=-A9"));
    assert!(r.ok && r.message.contains("noch kein Gerät"), "{}", r.message);
    // ändern
    let r = io::io_module(&mut w, Some("aktion=aendern;name=-A9;neu=-K12"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.kp.as_ref().unwrap().controllers, vec!["-K11".to_string(), "-K12".to_string()]);
    let rows = w.io_rows().len();
    let r = io::io_module(&mut w, Some("aktion=aendern;name=-A9;neu=-K13"));
    assert!(!r.ok && r.message.contains("kein festgelegtes"), "{}", r.message);
    let r = io::io_module(&mut w, Some("aktion=aendern;name=-K12;neu=-K11"));
    assert!(!r.ok && r.message.contains("schon festgelegt"), "{}", r.message);
    // entfernen: die Liste schrumpft, am Ende gelten wieder die Vorgaben
    let r = io::io_module(&mut w, Some("aktion=entfernen;name=-K12"));
    assert!(r.ok, "{}", r.message);
    assert!(w.io_rows().len() < rows);
    let r = io::io_module(&mut w, Some("aktion=entfernen;name=-K11"));
    assert!(r.ok && r.message.contains("Vorgaben"), "{}", r.message);
    assert!(w.io_rows().is_empty());
    let r = io::io_module(&mut w, Some("aktion=entfernen;name=-K11"));
    assert!(!r.ok, "{}", r.message);
    let r = io::io_module(&mut w, Some("aktion=anlegen"));
    assert!(!r.ok, "{}", r.message);
    let r = io::io_module(&mut w, Some("aktion=tanzen;name=x"));
    assert!(!r.ok, "{}", r.message);
    assert!(!w.flags().can_undo);
    // ein neu geöffnetes Projekt liest die Muster wieder (jetzt leer)
    let again = Workspace::open(w.path.as_ref().unwrap());
    assert!(again.kp.as_ref().map(|k| k.controllers.is_empty()).unwrap_or(false));
}

#[test]
fn controllers_list_channels_with_their_use() {
    let mut w = open("ctrl");
    let list = io::controllers(&mut w);
    assert!(list.iter().any(|c| c.tag == "-K2"), "{:?}", list.iter().map(|c| &c.tag).collect::<Vec<_>>());
    let k2 = list.iter().find(|c| c.tag == "-K2").unwrap();
    assert_eq!(k2.page, 12);
    assert!(!k2.matched, "Schütze sind keine Steuergeräte, solange kein Muster sie nennt");
    assert_eq!(k2.channels.len(), 2);
    assert!(k2.channels.iter().all(|c| c.kind == "DO" && c.used));
    assert_eq!((k2.counts[0].kind, k2.counts[0].used, k2.counts[0].total), ("DO", 2, 2));
    // ein Muster erfasst es
    assert!(io::io_module(&mut w, Some("-K2")).ok);
    assert!(io::controllers(&mut w).iter().find(|c| c.tag == "-K2").unwrap().matched);
    // Datenstrukturen für die Oberfläche sind serialisierbar
    assert!(serde_json::to_string(&io::controllers(&mut w)).unwrap().contains("\"pin\""));
    assert_eq!(io::channel_kind("AI3"), "AI");
    assert_eq!(io::channel_kind("24V"), "");
}

#[test]
fn assign_draws_the_wire_as_one_undo_step_and_refuses_taken_channels() {
    let mut w = open("assign");
    // belegter Kanal: abgelehnt, mit dem Gerät das daran hängt
    let r = io::io_assign(&mut w, Some("kanal=-K2:A1;geraet=-K3;anschluss=A2"));
    assert!(!r.ok && r.message.contains("belegt"), "{}", r.message);
    assert!(!w.flags().can_undo);
    // Kanal und Gerät frei machen
    free_pin(&mut w, 12, "-K2", "A1");
    free_pin(&mut w, 12, "-K3", "A2");
    let c = io::controllers(&mut w).into_iter().find(|c| c.tag == "-K2").unwrap();
    assert!(c.channels.iter().any(|k| k.pin == "A1" && !k.used), "{:?}", c.channels);
    // Fehleingaben ohne Schritt
    for (arg, part) in [
        ("kanal=-K2:A1", "Gerät angeben"),
        ("geraet=-K3", "Kanal angeben"),
        ("kanal=-K2:XY;geraet=-K3", "kein Kanal-Anschluss"),
        ("kanal=-K2:DI9;geraet=-K3", "keinen Kanal"),
        ("kanal=-Z9:A1;geraet=-K3", "gibt es nicht"),
        ("kanal=-K2:A1;geraet=-Q99", "gibt es nicht"),
        ("kanal=-K2:A1;geraet=-K2", "mit sich selbst"),
        ("kanal=-K2:A1;geraet=-K3;anschluss=ZZ", "keinen Anschluss"),
    ] {
        let r = io::io_assign(&mut w, Some(arg));
        assert!(!r.ok && r.message.contains(part), "{arg}: {}", r.message);
    }
    assert!(!w.flags().can_undo);
    let before = all_bytes(&mut w);
    let r = io::io_assign(&mut w, Some("kanal=-K2:A1;geraet=-K3;anschluss=A2"));
    assert!(r.ok && r.changed == vec![12], "{}", r.message);
    assert!(r.message.contains("verbunden"), "{}", r.message);
    let after = all_bytes(&mut w);
    assert_ne!(before, after);
    // der Kanal ist belegt, das Gerät steht dran
    let c = io::controllers(&mut w).into_iter().find(|c| c.tag == "-K2").unwrap();
    let k = c.channels.iter().find(|k| k.pin == "A1").unwrap();
    assert!(k.used && k.device.contains("-K3"), "{k:?}");
    // zweiter Versuch: abgelehnt, nennt das belegte Gerät
    let r = io::io_assign(&mut w, Some("-K2:A1;geraet=-K3"));
    assert!(!r.ok && r.message.contains("belegt") && r.message.contains("-K3"), "{}", r.message);
    // ein Rückgängig-Schritt nimmt die Leitung zurück
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo, "genau ein Schritt");
    assert!(w.redo());
    assert_eq!(after, all_bytes(&mut w));
}

#[test]
fn assign_to_a_device_on_another_sheet_draws_nothing() {
    let mut w = open("assign-other");
    free_pin(&mut w, 12, "-K2", "A1");
    // ein Gerät, das nur auf einem anderen Blatt steht (ein Gerät kann Symbole auf mehreren Blättern haben)
    let (tag, page) = {
        let s = w.session.as_mut().unwrap();
        let pot = s.potentials().unwrap();
        let mut syms: Vec<i64> = pot.sym_pins.keys().copied().collect();
        syms.sort();
        let tags_of = |s: &msformat::session::Session, only: Option<i64>| -> Vec<(String, i64)> {
            syms.iter()
                .filter_map(|sym| {
                    let pg = pot.sym_pins[sym][0].0;
                    let t = s.tag_of_sym(*sym, pg);
                    let kind = pot.kinds.get(sym).map(|k| k.as_str()).unwrap_or("");
                    (!t.starts_with("Sym ") && !kind.contains("Kle") && !kind.contains("Abb") && only.map(|o| o == pg).unwrap_or(true)).then_some((t, pg))
                })
                .collect()
        };
        let here: Vec<String> = tags_of(s, Some(12)).into_iter().map(|t| t.0).collect();
        tags_of(s, None).into_iter().find(|(t, pg)| *pg != 12 && !here.contains(t)).expect("ein Gerät nur auf einem anderen Blatt")
    };
    let before = all_bytes(&mut w);
    let r = io::io_assign(&mut w, Some(&format!("kanal=-K2:A1;geraet={tag}")));
    assert!(!r.ok && r.message.contains(&format!("Blatt {page}")) && r.message.contains("Abbruchstellen"), "{}", r.message);
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
}

#[test]
fn sheets_write_the_io_list_and_replace_it_on_rerun() {
    let mut w = open("sheets");
    // ohne Steuergerät keine Datenpunkte: abgelehnt, nichts geschrieben
    let r = io::io_sheets(&mut w, None);
    assert!(!r.ok && r.message.contains("Keine Datenpunkte"), "{}", r.message);
    assert!(!w.flags().can_undo);
    assert!(io::io_module(&mut w, Some("-K11")).ok);
    let n_pages = w.info().pages.len();
    let before = all_bytes(&mut w);
    let r = io::io_sheets(&mut w, None);
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("E/A-Liste auf Blatt") && r.message.contains("Zeilen"), "{}", r.message);
    assert!(w.flags().can_undo);
    let pages_now = w.info().pages;
    assert!(pages_now.len() > n_pages, "neues Listenblatt");
    let first_new = pages_now.iter().map(|p| p.num).max().unwrap();
    assert!(r.changed.contains(&first_new));
    let listed = w.kp.as_ref().unwrap().table_pages.get("io").cloned().unwrap();
    assert!(listed.contains(&first_new));
    let on_disk = std::fs::read_to_string(sidecar(&w)).unwrap();
    assert!(on_disk.contains("table_pages") && on_disk.contains("\"io\""), "Blattnummern in der Projektdatei");
    // das neue Blatt trägt die Kopfzeile und Zeilen aus der E/A-Liste
    let texts: Vec<String> = w.session.as_ref().unwrap().doc(listed[0]).unwrap().objects.iter().filter_map(|o| o.text()).collect();
    assert!(texts.iter().any(|t| t == "Datenpunkt"), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("-K11")), "Steuergerät in der Kanalspalte");
    // erneut: ersetzt, keine weiteren Blätter
    let r2 = io::io_sheets(&mut w, None);
    assert!(r2.ok, "{}", r2.message);
    assert_eq!(w.info().pages.len(), pages_now.len());
    assert_eq!(w.kp.as_ref().unwrap().table_pages.get("io"), Some(&listed));
    // zwei Schritte zurück: wie am Anfang
    assert!(w.undo() && w.undo());
    assert_eq!(before, all_bytes(&mut w));
    // Fehleingaben
    let r = io::io_sheets(&mut w, Some("erstes=abc"));
    assert!(!r.ok && r.message.contains("keine Zahl"), "{}", r.message);
    let r = io::io_sheets(&mut w, Some("form=C:/gibt/es/nicht.ewp"));
    assert!(!r.ok && r.message.contains("gibt es nicht"), "{}", r.message);
    assert!(!w.flags().can_undo);
    // eigene Blattnummer
    let r = io::io_sheets(&mut w, Some("erstes=90"));
    assert!(r.ok, "{}", r.message);
    assert!(w.info().pages.iter().any(|p| p.num == 90));
}

#[test]
fn excel_export_writes_a_csv_next_to_the_project() {
    let mut w = open("excel");
    // ohne Datenpunkte: keine Datei
    let r = io::io_excel(&mut w, None);
    assert!(!r.ok && r.message.contains("Keine Datenpunkte"), "{}", r.message);
    assert!(io::io_module(&mut w, Some("-K11")).ok);
    let r = io::io_excel(&mut w, None);
    assert!(r.ok && r.message.contains("Zeilen"), "{}", r.message);
    let dir = w.path.as_ref().unwrap().parent().unwrap().to_path_buf();
    let f = dir.join("Schema_A3_E-A-Liste.csv");
    let s = std::fs::read_to_string(&f).expect("Datei neben dem Schema");
    assert!(s.starts_with('\u{feff}') && s.contains("Datenpunkt") && s.contains("\r\n") && s.contains(';'));
    assert_eq!(s.lines().count() - 1, w.io_rows().len());
    // Ordner als Ziel, .xlsx wird .csv
    let sub = dir.join("aus");
    std::fs::create_dir_all(&sub).unwrap();
    let r = io::io_excel(&mut w, Some(&sub.display().to_string()));
    assert!(r.ok, "{}", r.message);
    assert!(sub.join("Schema_A3_E-A-Liste.csv").is_file());
    let x = dir.join("liste.xlsx");
    let r = io::io_excel(&mut w, Some(&format!("pfad={}", x.display())));
    assert!(r.ok && r.message.contains("statt .xlsx"), "{}", r.message);
    assert!(dir.join("liste.csv").is_file() && !x.exists());
    // unbeschreibbares Ziel: Fehler, keine Änderung am Schema
    let r = io::io_excel(&mut w, Some(&dir.join("gibt").join("es").join("nicht.csv").display().to_string()));
    assert!(!r.ok && r.message.contains("fehlgeschlagen"), "{}", r.message);
    assert!(!w.flags().can_undo && !w.flags().dirty);
}
