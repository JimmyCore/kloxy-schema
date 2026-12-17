//! Demo sheet for the principle symbols: all of them in a row with pipes and their port names.
//! `cargo run -p kxadapter --example princdemo -- <project.ewf (a copy!)> <company folder (scratch)>`

use kxewf::library::SymbolFile;

use kxewf::session::Session;
use kxmodel::library::Library;
use kxsdk::api::library::field::create_company_library;
use kxsdk::api::principle::ports::PortTable;
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (dir, company) = (Path::new(&a[1]), Path::new(&a[2]));
    let lib = Library::open(&create_company_library(company, kxadapter::ewf::write_library).unwrap());
    let table = PortTable::load(&company.join("Symbole"));
    let mut s = Session::open(dir).unwrap();
    let first = s.page_list().iter().map(|p| p.0).find(|n| *n > 1).unwrap();
    s.ensure_loaded(first).unwrap();
    let mut doc = s.doc(first).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(52, doc, "Prinzip-Symbole").unwrap();
    let mut style = kxewf::session::default_line_style();
    style.set(kxewf::style::Attr::Lsize, "2");
    let ids = ["FHP001", "FHP002", "FHP003", "FHP004", "FHP005", "FHP006", "FHP007", "FHP008", "FHP009", "FHP010", "FHP011", "FHP012", "FHP013", "FHP014", "FHP015"];
    for (k, id) in ids.iter().enumerate() {
        let sym = SymbolFile::load(&lib.find(id).unwrap()).unwrap();
        let at = [170.0 + 200.0 * (k % 4) as f64, 1000.0 - 215.0 * (k / 4) as f64];
        s.place_symbol(52, &sym, at, None).unwrap();
        let name = sym.name();
        s.add_text(52, [at[0] - 60.0, at[1] - 70.0], &name, 9.0);
        for p in table.ports_of(&kxewf::symdef::definition_of(&sym).unwrap()) {
            // a short pipe beyond every port and its name
            let (x, y) = (at[0] + p.pt[0], at[1] + p.pt[1]);
            let out = if p.pt[0] < -1.0 {
                [-25.0, 0.0]
            } else if p.pt[0] > 1.0 {
                [25.0, 0.0]
            } else if p.pt[1] < 0.0 {
                [0.0, -25.0]
            } else {
                [0.0, 25.0]
            };
            let out = if p.pt[0].abs() > 1.0 { [out[0], 0.0] } else { out };
            s.add_line(52, [x, y], [x + out[0], y + out[1]], &style).unwrap();
            s.add_text(52, [x + out[0] * 0.5 - 8.0, y + out[1] * 0.5 + if out[1] == 0.0 { 6.0 } else { 0.0 }], &p.name, 9.0);
        }
    }
    s.save().unwrap();
    println!("ok");
}
