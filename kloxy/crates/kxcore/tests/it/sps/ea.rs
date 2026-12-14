//! PLC I/O commands (module `io`), only on a copy of a project. The project has no controller with free channels: the
//! tests take contactors (coil pins A1/A2 count as DO channels) and remove lines.

use kxcore::io;
use kxcore::Workspace;
use std::path::PathBuf;

/// Working copy of Schema_A3 (foreign: the Mehrzweckhalle cannot express these tests yet); hold it as `proj`, it is deleted on drop.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("io-{tag}"))
}

fn open_a3(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy_a3(tag);
    let w = Workspace::open_ewf(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.doc.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
    nums.into_iter().map(|n| w.doc.page_bytes(n).0).collect()
}

fn sidecar(w: &Workspace) -> PathBuf {
    kxsdk::project::sidecar::sidecar_path(w.doc.path.as_ref().unwrap())
}

/// Removes all lines at pin `pin` of device `tag` on sheet `page` (the channel is free afterwards).
fn free_pin(w: &mut Workspace, page: i64, tag: &str, pin: &str) {
    let want = tag.trim_start_matches('-').to_lowercase();
    let (pt, wires) = {
        let s = w.doc.session.as_ref().unwrap();
        let doc = s.doc(page).unwrap();
        let mut pt = None;
        for o in &doc.objects {
            if o.raw_kind() == "sAns" && o.text().unwrap_or_default().trim().eq_ignore_ascii_case(pin) {
                if let (Some(sym), Some(p)) = (o.raw_int("sym").filter(|x| *x > 0), o.raw_nums("pt")) {
                    if s.tag_of(kxewf::devices::placement_id(sym), page).trim_start_matches('-').to_lowercase() == want {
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
            .filter(|(_, o)| o.raw_kind() == "Line")
            .filter(|(_, o)| {
                o.raw_nums("line").map(|v| v.len() >= 4 && (((v[0] - pt[0]).abs() < 0.2 && (v[1] - pt[1]).abs() < 0.2) || ((v[2] - pt[0]).abs() < 0.2 && (v[3] - pt[1]).abs() < 0.2))).unwrap_or(false)
            })
            .map(|(i, _)| i)
            .collect();
        (pt, wires)
    };
    assert!(!wires.is_empty(), "keine Leitung an {tag}:{pin} bei {pt:?}");
    w.doc.session.as_mut().unwrap().delete_objects_slots(page, &wires);
    w.doc.touch(page);
}

#[test]
fn module_patterns_are_kept_in_the_sidecar_without_an_undo_step() {
    let (mut w, _p) = open_a3("module");
    // without own patterns the defaults apply; the project has no controller
    let r = io::io_module(&mut w, None);
    assert!(r.ok && r.message.contains("Vorgaben"), "{}", r.message);
    assert!(w.doc.io_rows().is_empty());
    // add
    let r = io::io_module(&mut w, Some("-K11"));
    assert!(r.ok && r.message.contains("-K11") && r.message.contains("Blatt 12"), "{}", r.message);
    assert!(r.message.contains("nur noch die eigenen"), "{}", r.message);
    assert_eq!(w.doc.kp.as_ref().unwrap().controllers, vec!["-K11".to_string()]);
    assert!(!w.doc.io_rows().is_empty(), "die E/A-Liste kennt das neue Steuergerät sofort (Zwischenspeicher verworfen)");
    assert!(!sidecar(&w).exists(), "die Projektdatei entsteht beim Speichern");
    assert!(!w.flags().can_undo && w.flags().dirty, "Projektdatei-Änderungen sind kein Rückgängig-Schritt, aber ungespeichert");
    w.save().unwrap();
    let on_disk = std::fs::read_to_string(sidecar(&w)).expect("Sidecar beim Speichern geschrieben");
    assert!(on_disk.contains("-K11"));
    assert!(!w.flags().dirty);
    // twice: nothing to do
    let r = io::io_module(&mut w, Some("name=-k11"));
    assert!(r.ok && r.message.contains("schon"), "{}", r.message);
    assert_eq!(w.doc.kp.as_ref().unwrap().controllers.len(), 1);
    // a second pattern without a hit: ok, but with a note
    let r = io::io_module(&mut w, Some("aktion=anlegen;name=-A9"));
    assert!(r.ok && r.message.contains("noch kein Gerät"), "{}", r.message);
    // change
    let r = io::io_module(&mut w, Some("aktion=aendern;name=-A9;neu=-K12"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.doc.kp.as_ref().unwrap().controllers, vec!["-K11".to_string(), "-K12".to_string()]);
    let rows = w.doc.io_rows().len();
    let r = io::io_module(&mut w, Some("aktion=aendern;name=-A9;neu=-K13"));
    assert!(!r.ok && r.message.contains("kein festgelegtes"), "{}", r.message);
    let r = io::io_module(&mut w, Some("aktion=aendern;name=-K12;neu=-K11"));
    assert!(!r.ok && r.message.contains("schon festgelegt"), "{}", r.message);
    // remove: the list shrinks, at the end the defaults apply again
    let r = io::io_module(&mut w, Some("aktion=entfernen;name=-K12"));
    assert!(r.ok, "{}", r.message);
    assert!(w.doc.io_rows().len() < rows);
    let r = io::io_module(&mut w, Some("aktion=entfernen;name=-K11"));
    assert!(r.ok && r.message.contains("Vorgaben"), "{}", r.message);
    assert!(w.doc.io_rows().is_empty());
    let r = io::io_module(&mut w, Some("aktion=entfernen;name=-K11"));
    assert!(!r.ok, "{}", r.message);
    let r = io::io_module(&mut w, Some("aktion=anlegen"));
    assert!(!r.ok, "{}", r.message);
    let r = io::io_module(&mut w, Some("aktion=tanzen;name=x"));
    assert!(!r.ok, "{}", r.message);
    assert!(!w.flags().can_undo);
    // a project opened again reads the patterns again (empty now)
    w.save().unwrap();
    let again = Workspace::open_ewf(w.doc.path.as_ref().unwrap());
    assert!(again.doc.kp.as_ref().map(|k| k.controllers.is_empty()).unwrap_or(false));
}

#[test]
fn controllers_list_channels_with_their_use() {
    let (mut w, _p) = open_a3("ctrl");
    let list = io::controllers(&mut w);
    assert!(list.iter().any(|c| c.tag == "-K2"), "{:?}", list.iter().map(|c| &c.tag).collect::<Vec<_>>());
    let k2 = list.iter().find(|c| c.tag == "-K2").unwrap();
    assert_eq!(k2.page, 12);
    assert!(!k2.matched, "Schütze sind keine Steuergeräte, solange kein Muster sie nennt");
    assert_eq!(k2.channels.len(), 2);
    assert!(k2.channels.iter().all(|c| c.kind == "DO" && c.used));
    assert_eq!((k2.counts[0].kind, k2.counts[0].used, k2.counts[0].total), ("DO", 2, 2));
    // a pattern catches it
    assert!(io::io_module(&mut w, Some("-K2")).ok);
    assert!(io::controllers(&mut w).iter().find(|c| c.tag == "-K2").unwrap().matched);
    // data structures for the UI serialize
    assert!(serde_json::to_string(&io::controllers(&mut w)).unwrap().contains("\"pin\""));
    assert_eq!(kxplant::io::channel_kind("AI3"), "AI");
    assert_eq!(kxplant::io::channel_kind("24V"), "");
}

#[test]
fn assign_draws_the_wire_as_one_undo_step_and_refuses_taken_channels() {
    let (mut w, _p) = open_a3("assign");
    // used channel: rejected, naming the device on it
    let r = io::io_assign(&mut w, Some("kanal=-K2:A1;geraet=-K3;anschluss=A2"));
    assert!(!r.ok && r.message.contains("belegt"), "{}", r.message);
    assert!(!w.flags().can_undo);
    // free channel and device
    free_pin(&mut w, 12, "-K2", "A1");
    free_pin(&mut w, 12, "-K3", "A2");
    let c = io::controllers(&mut w).into_iter().find(|c| c.tag == "-K2").unwrap();
    assert!(c.channels.iter().any(|k| k.pin == "A1" && !k.used), "{:?}", c.channels);
    // wrong inputs without a step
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
    // the channel is used, the device is on it
    let c = io::controllers(&mut w).into_iter().find(|c| c.tag == "-K2").unwrap();
    let k = c.channels.iter().find(|k| k.pin == "A1").unwrap();
    assert!(k.used && k.device.contains("-K3"), "{k:?}");
    // second try: rejected, names the device on it
    let r = io::io_assign(&mut w, Some("-K2:A1;geraet=-K3"));
    assert!(!r.ok && r.message.contains("belegt") && r.message.contains("-K3"), "{}", r.message);
    // one undo step takes the line back
    assert!(w.undo());
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo, "genau ein Schritt");
    assert!(w.redo());
    assert_eq!(after, all_bytes(&mut w));
}

#[test]
fn assign_to_a_device_on_another_sheet_draws_nothing() {
    let (mut w, _p) = open_a3("assign-other");
    free_pin(&mut w, 12, "-K2", "A1");
    // a device only on another sheet (a device can have symbols on several sheets)
    let (tag, page) = {
        let s = w.doc.session.as_mut().unwrap();
        let pot = s.potentials().unwrap();
        let mut syms: Vec<kxmodel::PlacementId> = pot.sym_pins.keys().copied().collect();
        syms.sort();
        let tags_of = |s: &kxewf::session::Session, only: Option<i64>| -> Vec<(String, i64)> {
            syms.iter()
                .filter_map(|sym| {
                    let pg = pot.sym_pins[sym][0].0;
                    let t = s.tag_of(*sym, pg);
                    let skipped = pot.fact(*sym).is_some_and(|f| f.is_terminal() || f.class.is_reference());
                    (!t.starts_with("Sym ") && !skipped && only.map(|o| o == pg).unwrap_or(true)).then_some((t, pg))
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
    let (mut w, _p) = open_a3("sheets");
    // without a controller no data points: rejected, nothing written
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
    let listed = w.doc.kp.as_ref().unwrap().table_pages.get("io").cloned().unwrap();
    assert!(listed.contains(&first_new));
    w.save().unwrap();
    let on_disk = std::fs::read_to_string(sidecar(&w)).unwrap();
    assert!(on_disk.contains("table_pages") && on_disk.contains("\"io\""), "Blattnummern in der Projektdatei");
    // the new sheet carries the header and rows of the I/O list
    let texts: Vec<String> = w.doc.session.as_ref().unwrap().doc(listed[0]).unwrap().objects.iter().filter_map(|o| o.text()).collect();
    assert!(texts.iter().any(|t| t == "Datenpunkt"), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("-K11")), "Steuergerät in der Kanalspalte");
    // again: replaced, no further sheets
    let r2 = io::io_sheets(&mut w, None);
    assert!(r2.ok, "{}", r2.message);
    assert_eq!(w.info().pages.len(), pages_now.len());
    assert_eq!(w.doc.kp.as_ref().unwrap().table_pages.get("io"), Some(&listed));
    // two steps back: as at the start
    assert!(w.undo() && w.undo());
    assert_eq!(before, all_bytes(&mut w));
    // wrong inputs
    let r = io::io_sheets(&mut w, Some("erstes=abc"));
    assert!(!r.ok && r.message.contains("keine Zahl"), "{}", r.message);
    let r = io::io_sheets(&mut w, Some("form=C:/gibt/es/nicht.ewp"));
    assert!(!r.ok && r.message.contains("gibt es nicht"), "{}", r.message);
    assert!(!w.flags().can_undo);
    // own sheet number
    let r = io::io_sheets(&mut w, Some("erstes=90"));
    assert!(r.ok, "{}", r.message);
    assert!(w.info().pages.iter().any(|p| p.num == 90));
}

#[test]
fn excel_export_writes_a_csv_next_to_the_project() {
    let (mut w, _p) = open_a3("excel");
    // without data points: no file
    let r = io::io_excel(&mut w, None);
    assert!(!r.ok && r.message.contains("Keine Datenpunkte"), "{}", r.message);
    assert!(io::io_module(&mut w, Some("-K11")).ok);
    w.save().unwrap();
    let r = io::io_excel(&mut w, None);
    assert!(r.ok && r.message.contains("Zeilen"), "{}", r.message);
    let dir = w.doc.path.as_ref().unwrap().parent().unwrap().to_path_buf();
    let f = dir.join("Schema_A3_E-A-Liste.csv");
    let s = std::fs::read_to_string(&f).expect("Datei neben dem Schema");
    assert!(s.starts_with('\u{feff}') && s.contains("Datenpunkt") && s.contains("\r\n") && s.contains(';'));
    assert_eq!(s.lines().count() - 1, w.doc.io_rows().len());
    // a folder as target, .xlsx becomes .csv
    let sub = dir.join("aus");
    std::fs::create_dir_all(&sub).unwrap();
    let r = io::io_excel(&mut w, Some(&sub.display().to_string()));
    assert!(r.ok, "{}", r.message);
    assert!(sub.join("Schema_A3_E-A-Liste.csv").is_file());
    let x = dir.join("liste.xlsx");
    let r = io::io_excel(&mut w, Some(&format!("pfad={}", x.display())));
    assert!(r.ok && r.message.contains("statt .xlsx"), "{}", r.message);
    assert!(dir.join("liste.csv").is_file() && !x.exists());
    // target not writable: error, no change to the schema
    let r = io::io_excel(&mut w, Some(&dir.join("gibt").join("es").join("nicht.csv").display().to_string()));
    assert!(!r.ok && r.message.contains("fehlgeschlagen"), "{}", r.message);
    assert!(!w.flags().can_undo && !w.flags().dirty);
}
