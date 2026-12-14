//! Nichts neben dem Blatt, schon in der Vorschau (`draw::bounds`): was die Regel `OffSheet` nach dem Loslassen ablehnte,
//! meldet die Vorschau vorher (`InputOut::off_sheet`). Am Beispielprojekt Mehrzweckhalle Nord (eigenes Projekt).

use kxcore::{InputEv, Workspace};
use std::path::PathBuf;

fn demo() -> (Workspace, PathBuf) {
    let dir = std::env::temp_dir().join(format!("kxcore-vorschau-blatt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    kxtest::copy_dir(&kxtest::mehrzweckhalle(), &dir.join("Mehrzweckhalle_Nord.ewf"));
    let w = Workspace::open_ewf(&dir.join("Mehrzweckhalle_Nord.ewf"));
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, dir)
}

fn ev(kind: &str, page: i64, p: [f64; 2]) -> InputEv {
    InputEv { kind: kind.into(), page, x: p[0], y: p[1], tol: 3.0, shift: false, alt: false, ctrl: false }
}

#[test]
fn the_preview_shows_what_the_rule_would_refuse() {
    let (mut w, dir) = demo();
    // ein Blatt mit einem Gerät mit Kennzeichen und Anschlüssen (Elektroblatt)
    let (page, dev) = {
        let s = w.doc.session.as_mut().unwrap();
        let pages: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
        pages
            .into_iter()
            .find_map(|pg| {
                s.ensure_loaded(pg).ok()?;
                let m = s.model(pg)?;
                let d = m.devices.iter().find(|d| d.bbox.is_some() && !d.tag().is_empty() && !d.pins.is_empty())?;
                Some((pg, d.clone()))
            })
            .expect("ein Blatt mit Gerät")
    };
    let area = w.doc.session.as_ref().unwrap().model(page).unwrap().header.page_area().expect("Seite");
    let b = dev.bbox.unwrap();

    // Verschieben (wie Ziehen mit der Maus, derselbe Weg): Basispunkt am Einfügepunkt
    w.select_ids(page, dev.members.iter().copied());
    w.start_move().expect("Verschieben");
    let base = dev.at;
    w.input_answer(ev("down", page, base));
    let out = w.input_answer(ev("move", page, [base[0] + 20.0, base[1]]));
    assert!(out.drag.is_some(), "das Gerät folgt dem Zeiger");
    assert!(!out.off_sheet, "auf dem Blatt ist die Vorschau frei");
    // so weit nach rechts, dass der Umriss über die Seite ragt
    let target = [base[0] + (area[2] - b[0]) + 40.0, base[1]];
    let out = w.input_answer(ev("move", page, target));
    assert!(out.off_sheet, "über den Rand ist die Vorschau gesperrt");
    // der zweite Klick dort: die Regel lehnt ab, das Gerät steht wie vorher
    let out = w.input_answer(ev("down", page, target));
    assert!(out.message.contains("ausserhalb des Blatts"), "{}", out.message);
    assert!(!out.off_sheet && out.drag.is_none() && out.hover_marks.is_empty(), "nach der Ablehnung keine Vorschau und kein Hover des abgelehnten Stands");
    assert!(!out.grips.is_empty() && out.grips.iter().all(|(p, _)| kxmodel::fits(area, [p[0], p[1], p[0], p[1]])), "Anhaltspunkte wieder an der alten Stelle: {:?}", out.grips);
    let m = w.doc.session.as_ref().unwrap().model(page).unwrap();
    assert_eq!(m.extent(dev.id), Some(b), "das Gerät steht wie vorher");

    // Symbol setzen: in der Mitte frei, am rechten Rand ragt es hinaus
    let id = w.doc.book.search("schütz -11", false, 3).first().expect("Schütz").id.clone();
    w.start_place(&id).expect("Symbol setzen");
    let mid = [(area[0] + area[2]) / 2.0, (area[1] + area[3]) / 2.0];
    let out = w.input_answer(ev("move", page, mid));
    assert!(out.place_plan.is_some() && !out.off_sheet, "in der Mitte frei");
    let out = w.input_answer(ev("move", page, [area[2] - 1.0, mid[1]]));
    assert!(out.place_plan.is_some() && out.off_sheet, "am rechten Rand ragt das Symbol hinaus");
    // der Klick dort: abgelehnt, auf dem Blatt kommt kein Gerät dazu
    let count = |w: &Workspace| w.doc.session.as_ref().unwrap().model(page).unwrap().devices.len();
    let n = count(&w);
    let out = w.input_answer(ev("down", page, [area[2] - 1.0, mid[1]]));
    assert!(out.message.contains("ausserhalb des Blatts"), "{}", out.message);
    assert_eq!(count(&w), n, "kein Gerät neben dem Blatt");
    let _ = std::fs::remove_dir_all(dir);
}
