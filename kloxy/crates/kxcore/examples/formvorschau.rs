//! Vorschau der eigenen Blattformulare: setzt jede Variante auf eine Kopie des Lüftungs-Demos und schreibt
//! je Variante ein PDF der Blätter 100 und 101, dazu die Formulare selbst als `.ewp`.
//! `cargo run -p kxcore --example formvorschau -- <Ausgabeordner>`
use kxsdk::standard::forms::{build, bytes, Division, FormSpec, TitleStyle};
use std::path::{Path, PathBuf};

fn copy_demo(dst: &Path) {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Lueftung_Buero.ewf");
    let _ = std::fs::remove_dir_all(dst);
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(&src).unwrap().flatten() {
        std::fs::copy(e.path(), dst.join(e.file_name())).unwrap();
    }
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("Ausgabeordner"));
    std::fs::create_dir_all(&out).unwrap();
    for title in TitleStyle::ALL {
        let spec = FormSpec { title, division: Division::Ten };
        std::fs::write(out.join(spec.file_name()), bytes(spec)).unwrap();
        let ewf = out.join(format!("demo-{}", title.name())).join("Lueftung_Buero.ewf");
        copy_demo(&ewf);
        let mut w = kxcore::Workspace::open_ewf(&ewf); // needs the EWF form editor (it moves to a kloxy form store)
        {
            let s = w.doc.session.as_mut().unwrap();
            // neutrale Projektdaten für die Vorschau
            s.set_project_header(0, "Lüftung Büro 2. OG").unwrap();
            s.set_project_header(1, "Musterbau AG, Bahnhofstrasse 1, 8000 Zürich").unwrap();
            s.set_project_header(2, "Elektroschema Lüftung").unwrap();
            let form = build(spec);
            for n in [100, 101] {
                let sw = s.replace_form(n, &form).unwrap();
                eprintln!("{}: Blatt {n}: {} Formularobjekte ersetzt, {} Lagen geändert", title.name(), sw.old_objects.len(), sw.moved.len());
            }
        }
        let pdf = out.join(format!("Formular {}.pdf", title.name()));
        let bytes = w.doc.pdf_bytes(&[100, 101]).unwrap();
        std::fs::write(&pdf, bytes).unwrap();
        eprintln!("{}", pdf.display());
    }
}
