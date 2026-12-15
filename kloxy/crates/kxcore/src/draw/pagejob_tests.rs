//! Bild eines Blatts neben dem Kern: auf einer Lese-Kopie in einem anderen Thread gerechnet, gleich wie
//! im Kern, und die Zeichenliste kommt nur in den Zwischenspeicher, solange sie zum Stand passt. Am Beispielprojekt.

use crate::workspace::Workspace;
use std::path::Path;
use std::sync::Arc;

fn open(tag: &str) -> Option<Workspace> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    if !src.exists() {
        return None;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/bild-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Mehrzweckhalle_Nord.ewf");
    copy_dir(&src, &dst);
    let _ = std::fs::copy(src.with_extension("kx.json"), dst.with_extension("kx.json"));
    Some(Workspace::open_ewf(&dst)) // needs the EWF read copy of the session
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

fn pages(w: &Workspace) -> Vec<i64> {
    w.doc.book_pages().iter().map(|(n, _)| *n).collect()
}

/// Ein Schaltplan-Blatt und, falls es eines gibt, ein Listenblatt (braucht Projektlisten und Symbolsuche).
fn samples(w: &Workspace) -> Vec<i64> {
    let s = w.doc.session.as_ref().unwrap();
    let all = pages(w);
    let mut out = vec![all[0]];
    out.extend(all.iter().copied().find(|n| s.model(*n).is_some_and(|m| !m.tables.is_empty())));
    out.push(101);
    out
}

#[test]
fn bild_im_anderen_thread_wie_im_kern() {
    let Some(mut w) = open("gleich") else { return };
    assert!(w.doc.session.as_ref().unwrap().read_view().symbol_lookup.is_some(), "die Lese-Kopie teilt die Symbolsuche");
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
    let Some(mut w) = open("alt") else { return };
    let n = 101;
    // das Blatt ändert sich, während das Bild gerechnet wird
    let out = w.doc.page_job(n).run();
    let st = kxewf::session::default_line_style();
    w.doc.session.as_mut().unwrap().add_line(n, [10.0, 10.0], [50.0, 10.0], &st).expect("Leitung");
    w.doc.touch(n);
    w.doc.take_page(&out);
    assert!(w.doc.page_job(n).items.is_none(), "Bild vom alten Stand nicht abgelegt");
    assert_ne!(w.doc.page_bytes(n).0, out.bytes, "neues Bild mit der Leitung");

    // ein anderes geöffnetes Projekt (gleiche Blattnummern, Zähler wieder bei 0) nimmt kein Bild des vorigen
    let Some(first) = open("vorher") else { return };
    let Some(mut other) = open("anderes") else { return };
    let out = first.doc.page_job(n).run();
    other.doc.take_page(&out);
    assert!(other.doc.page_job(n).items.is_none(), "Bild eines anderen Arbeitsbereichs nicht abgelegt");
}
