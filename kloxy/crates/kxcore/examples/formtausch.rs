//! Eigenes Blattformular (Band, Pfade 1–8) als `.ewp` schreiben und optional auf allen Blättern eines Schemas einsetzen.
//! Für das Beispielprojekt der Demo-Aufnahmen: Firmenvorlagen bringen ihr Formular mit, danach tragen alle Blätter dasselbe.
//! `cargo run -p kxcore --example formtausch -- <ausgabe.ewp> [<Schema.ewf>]`
use kxsdk::standard::forms::{build, bytes, Division, FormSpec, TitleStyle};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let ewp = PathBuf::from(args.next().expect("Ausgabe .ewp"));
    let spec = FormSpec { title: TitleStyle::Band, division: Division::Eight };
    std::fs::write(&ewp, bytes(spec)).unwrap();
    eprintln!("{}", ewp.display());
    let Some(ewf) = args.next().map(PathBuf::from) else { return };
    let mut w = kxcore::Workspace::open_ewf(&ewf); // needs the EWF form editor (it moves to a kloxy form store)
    let s = w.doc.session.as_mut().expect("Schema");
    let form = build(spec);
    let pages: Vec<i64> = s.page_list().into_iter().map(|p| p.0).collect();
    for n in pages {
        let sw = s.replace_form(n, &form).unwrap();
        eprintln!("Blatt {n}: {} Formularobjekte ersetzt, {} Lagen geändert", sw.old_objects.len(), sw.moved.len());
    }
    s.save().unwrap();
}
