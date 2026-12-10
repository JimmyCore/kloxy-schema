//! Versionen (Revisionsbaum wie Git): festhalten, zurückholen, Zweig, verworfener Vorschlag der KI als Seitenzweig.

use kxagents::agents::Store;
use kxcore::{exec, exec_arg, Workspace};
use kxdocs::versions::VerKind;
use serde_json::json;

/// Kern auf einer Arbeitskopie der Mehrzweckhalle Nord; die Kopie verschwindet mit dem `Projekt`.
fn open_copy(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("versionen-{tag}"));
    let mut w = Workspace::open(p.path());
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
    let fresh = Workspace::open(w.doc.path.as_ref().unwrap());
    assert_eq!(count(&fresh, page), n0, "auf der Platte ohne Vorschlag");
    // der verworfene Vorschlag lässt sich noch holen
    w.ver_restore(&x.id).unwrap();
    assert!(count(&w, page) > n0);
    assert!(exec(&mut w, "file.save").ok);
}
