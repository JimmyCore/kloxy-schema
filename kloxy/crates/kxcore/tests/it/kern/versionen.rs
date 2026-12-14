//! Versionen (Revisionsbaum wie Git): festhalten, zurückholen, Zweig, verworfener Vorschlag der KI als Seitenzweig.

use kxagents::agents::Store;
use kxcore::{exec, exec_arg, Workspace};
use kxdocs::versions::VerKind;
use serde_json::json;

/// Kern auf einer Arbeitskopie der Mehrzweckhalle Nord; die Kopie verschwindet mit dem `Projekt`.
fn open_copy(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("versionen-{tag}"));
    let mut w = Workspace::open_ewf(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    (w, p)
}

fn free_page(w: &Workspace) -> i64 {
    let pages: Vec<i64> = w.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).collect();
    pages.into_iter().find(|p| w.doc.session.as_ref().unwrap().model(*p).map(|m| kxsdk::wiring::kits::rails_of(&m).is_empty()).unwrap_or(false)).expect("ein Blatt ohne Schienen")
}

fn count(w: &Workspace, page: i64) -> usize {
    w.doc.session.as_ref().unwrap().doc(page).unwrap().objects.len()
}

fn put_kit(w: &mut Workspace, page: i64, x: i32) {
    w.set_view_page(page);
    let o = exec_arg(w, "insert.kit", Some(&format!("Abgang 1~@{x}")));
    assert!(o.ok, "{}", o.message);
}

#[test]
fn festhalten_zurueckholen_und_zweig() {
    let (mut w, _p) = open_copy("baum");
    assert!(w.doc.versions().available);
    assert!(w.doc.versions().rows.is_empty());
    let page = free_page(&w);
    let n0 = count(&w, page);

    // ohne Änderung: der Ausgangsstand wird die erste Version, mit dem Text des Nutzers
    let o = exec_arg(&mut w, "ver.save", Some("Übernahme vom Kunden"));
    assert!(o.ok, "{}", o.message);
    let info = w.doc.versions();
    assert_eq!(info.rows.len(), 1);
    assert_eq!(info.rows[0].message, "Übernahme vom Kunden");
    let root = info.rows[0].id.clone();

    // ändern und festhalten: das Blatt steht in der Version, das Schema ist gespeichert
    put_kit(&mut w, page, 300);
    let n1 = count(&w, page);
    assert!(n1 > n0);
    w.ver_save("Abgang gesetzt").unwrap();
    assert!(!w.doc.session.as_ref().unwrap().is_dirty(), "festhalten speichert");
    let info = w.doc.versions();
    assert_eq!(info.rows.len(), 2);
    let a = info.rows[0].clone();
    assert_eq!(a.message, "Abgang gesetzt");
    assert!(a.pages.contains(&page), "{:?}", a.pages);
    assert!(a.head);
    // nichts Neues: keine Version
    assert!(w.ver_save("nochmal").unwrap().message.contains("Keine Änderungen"));
    assert_eq!(w.doc.versions().rows.len(), 2);

    // zurück zum Ausgangsstand: das Paket ist weg, der Kopf steht dort
    let o = w.ver_restore(&root).unwrap();
    assert!(o.message.contains("zurückgeholt"), "{}", o.message);
    assert_eq!(count(&w, page), n0);
    assert_eq!(w.doc.versions().head.as_deref(), Some(root.as_str()));
    assert_eq!(w.doc.versions().rows.len(), 2, "nichts Ungesichertes: keine Sicherungsversion");

    // weiterarbeiten: ein Zweig, der Baum hat zwei Spuren
    put_kit(&mut w, page, 700);
    w.ver_save("Variante rechts").unwrap();
    let info = w.doc.versions();
    assert_eq!(info.rows.len(), 3);
    assert_eq!(info.lanes, 2);
    assert_eq!(info.rows[0].message, "Variante rechts");
    let root_row = info.rows.iter().find(|r| r.id == root).unwrap();
    assert_eq!(root_row.joins.len(), 1, "beide Zweige münden in den Ausgangsstand");

    // ungesicherte Arbeit geht beim Zurückholen nicht verloren
    put_kit(&mut w, page, 1100);
    let n_dirty = count(&w, page);
    w.ver_restore(&a.id).unwrap();
    assert_eq!(count(&w, page), n1);
    let auto = w.doc.versions().rows.into_iter().find(|r| r.kind == VerKind::Auto).expect("Sicherungsversion");
    w.ver_restore(&auto.id).unwrap();
    assert_eq!(count(&w, page), n_dirty);
}

#[test]
fn verworfener_vorschlag_bleibt_als_zweig() {
    let (mut w, _p) = open_copy("ki");
    let page = free_page(&w);
    let n0 = count(&w, page);
    let sid = w.ai_new_task(1).unwrap();
    {
        let s = w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap();
        s.ctx_page = page;
        s.title = "Setze links einen Abgang 1~ unter die Sch…".into();
        s.push(kxagents::agents::Who::User, "Setze links einen Abgang 1~ unter die Schienen. Prüfe danach alles.", vec![]);
    }
    w.ai_tool(sid, "run_command", &json!({"id": "insert.kit", "target": "Abgang 1~", "x": 300})).unwrap();
    assert!(count(&w, page) > n0);
    w.discard_proposal().unwrap();
    assert_eq!(count(&w, page), n0);
    // Ausgangsstand und ein Seitenzweig, der Kopf bleibt; die Platte hat wieder den Stand ohne Vorschlag
    let info = w.doc.versions();
    assert_eq!(info.rows.len(), 2, "{:?}", info.rows.iter().map(|r| &r.message).collect::<Vec<_>>());
    let x = info.rows.iter().find(|r| r.kind == VerKind::Verworfen).expect("verworfener Vorschlag").clone();
    assert!(x.ai && !x.head);
    assert_eq!(x.message, "Setze links einen Abgang 1~ unter die Schienen", "erster Satz des Auftrags");
    assert!(x.pages.contains(&page), "{:?}", x.pages);
    let fresh = Workspace::open_ewf(w.doc.path.as_ref().unwrap());
    assert_eq!(count(&fresh, page), n0, "auf der Platte ohne Vorschlag");
    // der verworfene Vorschlag lässt sich noch holen
    w.ver_restore(&x.id).unwrap();
    assert!(count(&w, page) > n0);
    assert!(exec(&mut w, "file.save").ok);
}

#[test]
fn a_discarded_proposal_stays_as_a_branch_on_a_kloxy_schematic_too() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("versionen-kloxy");
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut w = Workspace::open_ewf(&p.path().with_extension("kxs"));
    assert!(w.doc.kloxy.is_some(), "{:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    let page = 102;
    w.set_view_page(page);
    let devices = |w: &Workspace| w.doc.model(page).unwrap().devices.len();
    let n0 = devices(&w);
    let sid = w.ai_new_task(1).unwrap();
    {
        let s = w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap();
        s.ctx_page = page;
        s.title = "Setze rechts einen Abgang 1~".into();
        s.push(kxagents::agents::Who::User, "Setze rechts einen Abgang 1~ unter die Schienen.", vec![]);
    }
    w.ai_tool(sid, "run_command", &json!({"id": "insert.kit", "target": "Abgang 1~", "x": 300})).unwrap();
    assert!(devices(&w) > n0);
    w.discard_proposal().unwrap();
    assert_eq!(devices(&w), n0);
    let info = w.doc.versions();
    let x = info.rows.iter().find(|r| r.kind == VerKind::Verworfen).expect("the discarded proposal is a branch");
    assert!(x.ai && !x.head, "{:?}", info.rows.iter().map(|r| &r.message).collect::<Vec<_>>());
    let id = x.id.clone();
    // the proposal can be fetched again
    w.ver_restore(&id).unwrap();
    assert!(devices(&w) > n0, "the restored state has the proposal");
}

/// The bytes of a sheet as the session would save them.
fn sheet_bytes(w: &Workspace, page: i64) -> Vec<u8> {
    w.doc.session.as_ref().unwrap().doc(page).unwrap().to_bytes()
}

/// Deletes the first device with several pins that turns without breaking a rule; gives its sheet.
fn delete_a_device(w: &mut Workspace) -> i64 {
    let sheets: Vec<(i64, std::sync::Arc<kxmodel::Sheet>)> = w.doc.page_nums().into_iter().filter_map(|n| w.doc.model(n).map(|m| (n, m))).collect();
    for (num, m) in sheets {
        for d in m.devices.iter().filter(|d| d.pins.len() > 1) {
            w.select_ids(num, d.members.iter().copied());
            if exec(w, "mod.rotate").ok && exec(w, "edit.undo").ok {
                w.select_ids(num, d.members.iter().copied());
                assert!(exec(w, "mod.delete").ok);
                return num;
            }
        }
    }
    panic!("a device that turns");
}

#[test]
fn restoring_with_unsaved_work_gives_the_sheet_of_that_version_and_keeps_the_work() {
    let (mut w, _p) = open_copy("unsaved");
    let page = delete_a_device(&mut w);
    assert!(exec_arg(&mut w, "ver.save", Some("Gerät gelöscht")).ok);
    let first = w.doc.versions().rows.iter().find(|r| r.message == "Gerät gelöscht").unwrap().id.clone();
    let saved = sheet_bytes(&w, page);
    assert!(!w.flags().dirty, "recording a version leaves nothing unsaved");
    let rows = w.doc.versions().rows.len();

    // more work, not recorded
    let free = free_page(&w);
    put_kit(&mut w, free, 700);
    assert!(w.flags().dirty);
    let n_dirty = count(&w, free);

    w.ver_restore(&first).unwrap();
    assert_eq!(sheet_bytes(&w, page), saved, "the sheet is the one of the version");
    assert!(!w.flags().dirty);
    assert_eq!(w.doc.versions().head.as_deref(), Some(first.as_str()));
    let autos: Vec<_> = w.doc.versions().rows.into_iter().filter(|r| r.kind == VerKind::Auto).collect();
    assert_eq!(autos.len(), 1, "the unsaved work is one automatic version");
    assert_eq!(w.doc.versions().rows.len(), rows + 1);
    w.ver_restore(&autos[0].id).unwrap();
    assert_eq!(count(&w, free), n_dirty, "the unsaved work comes back");
}

#[test]
fn recording_twice_without_a_change_records_one_version() {
    let (mut w, _p) = open_copy("twice");
    delete_a_device(&mut w);
    assert!(exec_arg(&mut w, "ver.save", Some("Gerät gelöscht")).ok);
    assert!(!w.flags().dirty);
    let rows = w.doc.versions().rows.len();
    let m = exec_arg(&mut w, "ver.save", Some("nochmal")).message;
    assert!(m.contains("Keine Änderungen"), "{m}");
    assert_eq!(w.doc.versions().rows.len(), rows);
    assert!(!w.flags().dirty);
}
