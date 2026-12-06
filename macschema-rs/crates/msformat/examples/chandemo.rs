//! Demo sheet for the check "Kanaltexte" (C3a): adds sheet 50 with four sensors L01.TF21…TF24, each
//! wired to an I/O box that was copied with the text of TF21, plus one box without a device.
//!
//! `cargo run -p msformat --example chandemo -- <project.ewf (a copy!)> <Elektrotechnik.ewl>`

use msformat::library::{Library, SymbolFile};
use msformat::session::chantext::AksRule;
use msformat::session::Session;
use std::path::Path;

fn place(s: &mut Session, lib: &Library, id: &str, at: [f64; 2]) -> (Vec<[f64; 2]>, Option<kxmodel::ElementId>, Option<kxmodel::ElementId>) {
    let sym = SymbolFile::load(&lib.find(id).expect("symbol")).unwrap();
    let r = s.place_symbol(50, &sym, at, None).unwrap();
    let doc = s.doc(50).unwrap();
    let pins = doc.objs(&r).into_iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt")).map(|v| [v[0], v[1]]).collect();
    let tx1 = r.iter().copied().find(|i| doc.obj(*i).unwrap().raw_kind() == "sTx1");
    let bez = r.iter().copied().find(|i| doc.obj(*i).unwrap().raw_kind() == "sBez");
    (pins, tx1, bez)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (dir, lib) = (Path::new(&a[1]), Library::open(Path::new(&a[2])));
    let mut s = Session::open(dir).unwrap();
    let first = s.page_list().iter().map(|p| p.0).find(|n| *n > 1).unwrap();
    s.ensure_loaded(first).unwrap();
    let mut doc = s.doc(first).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(50, doc, "Fühler und Kanäle").unwrap();
    let st = msformat::session::default_line_style();
    for k in 0..5 {
        let x = 180.0 + 200.0 * k as f64;
        let (bp, btx, bez) = place(&mut s, &lib, "ETD013", [x, 300.0]);
        s.set_object_text(50, bez.unwrap(), &format!("AE1.{}", k + 1));
        s.set_object_text(50, btx.unwrap(), "L01.TF21.MW01");
        if k == 4 {
            continue; // a copied box without a device
        }
        let (sp, stx, _) = place(&mut s, &lib, "ETR016", [x, 700.0]);
        s.set_object_text(50, stx.unwrap(), &format!("L01.TF2{}", k + 1));
        let top = sp.iter().copied().fold(sp[0], |a, b| if b[1] > a[1] { b } else { a });
        s.add_line(50, bp[0], [bp[0][0], 500.0], &st).unwrap();
        s.add_line(50, [bp[0][0], 500.0], [top[0], 500.0], &st).unwrap();
        s.add_line(50, [top[0], 500.0], top, &st).unwrap();
    }
    for f in s.check_channel_texts(&AksRule::default()).unwrap() {
        println!("{:?} {}", f.severity, f.text);
    }
    s.save().unwrap();
}
