//! Bild eines Blatts neben dem Kern: auf einer Lese-Kopie in einem anderen Thread gerechnet, gleich wie
//! im Kern, und die Zeichenliste kommt nur in den Zwischenspeicher, solange sie zum Stand passt. Am Beispielprojekt.

use crate::workspace::Workspace;
use std::sync::Arc;

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("bild-{tag}"));
    let w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, p)
}

fn pages(w: &Workspace) -> Vec<i64> {
    w.doc.book_pages().iter().map(|(n, _)| *n).collect()
}

/// Ein Schaltplan-Blatt und, falls es eines gibt, ein Listenblatt (braucht Projektlisten und Symbolsuche).
fn samples(w: &Workspace) -> Vec<i64> {
    let all = pages(w);
    let mut out = vec![all[0]];
    out.extend(all.iter().copied().find(|n| w.doc.model(*n).is_some_and(|m| !m.tables.is_empty())));
    out.push(101);
    out
}

#[test]
fn bild_im_anderen_thread_wie_im_kern() {
    let (mut w, _p) = open("gleich");
    for n in samples(&w) {
        let job = w.doc.page_job(n);
        assert!(job.items.is_none(), "Blatt {n}: noch nicht gerechnet");
        let out = std::thread::spawn(move || job.run()).join().expect("Bild im Thread");
        let built = out.built.clone().expect("neu gerechnet");
        assert!(!built.is_empty(), "Blatt {n}: Zeichenliste leer");
        w.doc.take_page(&out);
        // jetzt aus dem Zwischenspeicher, gleiches Bild wie im Kern
        let again = w.doc.page_job(n);
        assert!(again.items.as_ref().is_some_and(|it| Arc::ptr_eq(it, &built)), "Blatt {n}: Zeichenliste abgelegt");
        assert_eq!(w.doc.page_bytes(n).0, out.bytes, "Blatt {n}: Bild gleich");
        assert!(Arc::ptr_eq(&w.doc.page_items(n), &built));
    }
}

#[test]
fn veraltetes_bild_bleibt_draussen() {
    let (mut w, _p) = open("alt");
    let n = 101;
    // das Blatt ändert sich, während das Bild gerechnet wird
    let out = w.doc.page_job(n).run();
    super::testkit::put_line(&mut w, n, [10.0, 10.0], [50.0, 10.0]);
    w.doc.take_page(&out);
    assert!(w.doc.page_job(n).items.is_none(), "Bild vom alten Stand nicht abgelegt");
    assert_ne!(w.doc.page_bytes(n).0, out.bytes, "neues Bild mit der Leitung");

    // ein anderes geöffnetes Projekt (gleiche Blattnummern, Zähler wieder bei 0) nimmt kein Bild des vorigen
    let (first, _p1) = open("vorher");
    let (mut other, _p2) = open("anderes");
    let out = first.doc.page_job(n).run();
    other.doc.take_page(&out);
    assert!(other.doc.page_job(n).items.is_none(), "Bild eines anderen Arbeitsbereichs nicht abgelegt");
}
