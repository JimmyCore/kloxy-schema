//! Demo sheet for the company field symbols with linked texts: writes the company
//! library into `<company>`, adds sheet 51 to a project copy with an active sensor, an actuator,
//! a switch and two I/O boxes, wires them, and lets channel texts and labels follow like the editor.
//!
//! `cargo run -p kxadapter --example fielddemo -- <project.ewf (a copy!)> <company folder (scratch)>`

use kxewf::library::SymbolFile;

use kxewf::session::Session;
use kxmodel::chantext::{AksRule, ChanBaseline};
use kxmodel::library::Library;
use kxsdk::api::library::field::create_company_library;
use kxsdk::api::symbols::labels::{label_report_with, starter_templates, LabelBaseline, LabelReport, LabelSources, LabelTemplate};
use std::path::Path;

/// The label check of an EWF session.
fn label_report(s: &Session, pot: &kxmodel::Potentials, chan: &kxmodel::chantext::ChanReport, templates: &[LabelTemplate], articles: &[kxmodel::articles::Article]) -> LabelReport {
    let texts = s.sym_texts();
    label_report_with(&LabelSources { store: s, texts: &texts, pot, chan, templates, articles, prinzip: &|_| String::new() })
}

/// Pins des gesetzten Symbols und die Objektbereiche seiner Texte.
type PlacedPins = (Vec<(String, [f64; 2])>, Option<kxmodel::ElementId>, Option<kxmodel::ElementId>);

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (dir, company) = (Path::new(&a[1]), Path::new(&a[2]));
    let lib = Library::open(&create_company_library(company, kxadapter::ewf::write_library).unwrap());
    let mut s = Session::open(dir).unwrap();
    let first = s.page_list().iter().map(|p| p.0).find(|n| *n > 1).unwrap();
    s.ensure_loaded(first).unwrap();
    let mut doc = s.doc(first).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(51, doc, "Firmensymbole").unwrap();
    // column titles, so {aggregat.name} has something to show
    for (x, t) in [(180.0, "TF21 Vorlauffühler"), (380.0, "RV21 Mischventil"), (580.0, "DW21 Druckwächter")] {
        s.add_text(51, [x - 40.0, 1082.0], t, 10.0);
    }
    let rule = AksRule::default();
    let templates = starter_templates();
    let reports = |s: &mut Session| {
        let pot = s.potentials().unwrap();
        let chan = s.channel_report_with(&pot, &rule);
        let labels = label_report(s, &pot, &chan, &templates, &[]);
        (chan, labels)
    };
    let (c0, l0) = reports(&mut s);
    let (cb, lb) = (ChanBaseline::new(&c0), LabelBaseline::new(&l0));

    let st = kxewf::session::default_line_style();
    let place = |s: &mut Session, id: &str, at: [f64; 2]| -> PlacedPins {
        let sym = SymbolFile::load(&lib.find(id).unwrap()).unwrap();
        let r = s.place_symbol(51, &sym, at, None).unwrap();
        let d = s.doc(51).unwrap();
        let pins = sym.pins().into_iter().map(|(n, p)| (n, [at[0] + p[0], at[1] + p[1]])).collect();
        (pins, r.iter().copied().find(|i| d.obj(*i).unwrap().raw_kind() == "sTx1"), r.iter().copied().find(|i| d.obj(*i).unwrap().raw_kind() == "sBez"))
    };
    let pin = |p: &[(String, [f64; 2])], n: &str| p.iter().find(|x| x.0 == n).unwrap().1;
    // sensor TF21 (active), its signal U to an I/O box; actuator RV21 control 3 to a second box; switch
    let (sp, stx, _) = place(&mut s, "FHB002", [200.0, 700.0]);
    s.set_object_text(51, stx.unwrap(), "L01.TF21");
    let (mp, mtx, _) = place(&mut s, "FHM001", [400.0, 700.0]);
    s.set_object_text(51, mtx.unwrap(), "L01.RV21");
    let (wp, wtx, _) = place(&mut s, "FHB004", [640.0, 700.0]);
    s.set_object_text(51, wtx.unwrap(), "L01.DW21");
    let (b1, _, a1) = place(&mut s, "FHD001", [180.0, 960.0]);
    let (b2, _, a2) = place(&mut s, "FHD001", [380.0, 900.0]);
    let (b3, _, a3) = place(&mut s, "FHD001", [600.0, 960.0]);
    // channel addresses (sBez of the boxes)
    for (i, t) in [(a1, "AE1.1"), (a2, "AA1.1"), (a3, "DE1.1")] {
        s.set_object_text(51, i.unwrap(), t);
    }
    let wire = |s: &mut Session, a: [f64; 2], b: [f64; 2], y: f64| {
        s.add_line(51, a, [a[0] - 20.0, a[1]], &st).unwrap();
        s.add_line(51, [a[0] - 20.0, a[1]], [a[0] - 20.0, y], &st).unwrap();
        s.add_line(51, [a[0] - 20.0, y], [b[0], y], &st).unwrap();
        s.add_line(51, [b[0], y], b, &st).unwrap();
    };
    wire(&mut s, pin(&b1, "-"), pin(&sp, "U"), 780.0);
    wire(&mut s, pin(&b2, "-"), pin(&mp, "3"), 760.0);
    wire(&mut s, pin(&b3, "-"), pin(&wp, "1"), 780.0);
    // what the editor does after the edit
    let (c1, l1) = reports(&mut s);
    let mut fixes: Vec<_> = cb.auto(&c1).iter().filter_map(|i| c1.findings[*i].fix.clone()).flat_map(|f| f.1).collect();
    fixes.extend(lb.auto(&l1));
    for f in &fixes {
        println!("folgt: {}", f.text);
    }
    kxmodel::chantext::apply_text_fixes(&mut s, &fixes);
    let (c2, l2) = reports(&mut s);
    for f in &c2.findings {
        println!("Kanal: {}", f.text);
    }
    for f in &l2.findings {
        println!("Beschriftung: {}", f.text);
    }
    s.save().unwrap();
}
