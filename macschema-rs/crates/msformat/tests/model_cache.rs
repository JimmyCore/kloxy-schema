//! Zwischenspeicher des Modells (`Session::model`): gleiches Blatt, gleiches Modell; jede Änderung, jedes Rückgängig
//! und jedes neue Blatt bekommt das Modell seines eigenen Inhalts.

use msformat::session::Session;
use std::path::Path;

fn sample(tag: &str) -> Session {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    let dst = std::env::temp_dir().join(format!("msformat-modelcache-{tag}-{}", std::process::id())).join("Mehrzweckhalle_Nord.ewf");
    let _ = std::fs::remove_dir_all(dst.parent().unwrap());
    std::fs::create_dir_all(&dst).unwrap();
    for e in std::fs::read_dir(&src).expect("Beispielprojekt Mehrzweckhalle Nord") {
        let e = e.unwrap();
        if e.file_type().unwrap().is_file() {
            std::fs::copy(e.path(), dst.join(e.file_name())).unwrap();
        }
    }
    let mut s = Session::open(&dst).unwrap();
    for n in [102, 104] {
        s.ensure_loaded(n).unwrap();
    }
    s
}

#[test]
fn the_model_follows_every_change_of_its_sheet() {
    let mut s = sample("folgt");
    let a = s.model(102).unwrap();
    // unverändert: derselbe Zwischenspeicher
    assert!(std::sync::Arc::ptr_eq(&a, &s.model(102).unwrap()));
    let wires = a.wires.len();
    // eine Leitung dazu: neues Modell mit ihr
    let snap = s.snapshot();
    s.add_line(102, [700.0, 600.0], [700.0, 500.0], &msformat::session::default_line_style());
    let b = s.model(102).unwrap();
    assert!(!std::sync::Arc::ptr_eq(&a, &b));
    assert_eq!(b.wires.len(), wires + 1);
    // Rückgängig: wieder der alte Inhalt
    s.restore(snap);
    assert_eq!(s.model(102).unwrap().wires.len(), wires);
    // ein anderes Blatt hat sein eigenes Modell
    assert_ne!(s.model(104).unwrap().devices.len(), a.devices.len());
}

#[test]
fn a_new_sheet_made_from_a_copy_has_its_own_model() {
    let mut s = sample("kopie");
    let full = s.model(102).unwrap().devices.len();
    assert!(full > 0);
    // neues Blatt mit nur dem Formular von 102 (so legt die KI ein Blatt an)
    let mut doc = s.doc(102).unwrap().clone();
    doc.objects.retain(|o| o.is_locked());
    s.add_page_doc(190, doc, "Probe").unwrap();
    assert_eq!(s.model(190).unwrap().devices.len(), 0, "die Kopie zeigt nicht die Geräte des Originals");
    assert_eq!(s.model(102).unwrap().devices.len(), full);
}
