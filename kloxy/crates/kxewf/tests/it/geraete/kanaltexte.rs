//! Channel texts: the text of an I/O box against the device wired to it.

use crate::common::*;
use kxewf::library::{Library, SymbolFile};
use kxewf::session::chantext::{AksRule, ChanKind};
use kxewf::session::Session;

/// An empty sheet 50 (form only) in a copy of the sample project.
fn sheet(name: &str) -> Option<(std::path::PathBuf, Session, Library)> {
    let (base, dir) = setup(name)?;
    let lib = vendor().join("MacSchema_Data/Bibliotheken/Elektrotechnik.ewl");
    assert!(lib.exists(), "Testdaten fehlen: {}", lib.display());
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(12).unwrap();
    let mut doc = s.doc(12).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(50, doc, "Kanäle").unwrap();
    Some((base, s, Library::open(&lib)))
}

/// Places a symbol and returns (object range, pin positions, index of field `kind`).
fn place(s: &mut Session, lib: &Library, id: &str, at: [f64; 2]) -> (Vec<[f64; 2]>, Option<kxmodel::ElementId>, Option<kxmodel::ElementId>) {
    let sym = SymbolFile::load(&lib.find(id).unwrap()).unwrap();
    let r = s.place_symbol(50, &sym, at, None).unwrap();
    let doc = s.doc(50).unwrap();
    let pins = doc.objs(&r).into_iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt")).map(|v| [v[0], v[1]]).collect();
    let tx1 = r.iter().copied().find(|i| doc.obj(*i).unwrap().raw_kind() == "sTx1");
    let bez = r.iter().copied().find(|i| doc.obj(*i).unwrap().raw_kind() == "sBez");
    (pins, tx1, bez)
}

#[test]
fn copied_io_boxes_are_found_and_repaired() {
    let (base, mut s, lib) = sheet("chantext").expect("Testprojekt oder Bibliothek fehlt");
    let style = kxewf::session::default_line_style();
    let rule = AksRule::default();
    // four sensors TF21…TF24, each wired to an I/O box that was copied with the text of TF21
    let mut boxes = Vec::new();
    for k in 0..4 {
        let x = 200.0 + 200.0 * k as f64;
        let (spins, stx, _) = place(&mut s, &lib, "ETR016", [x, 400.0]);
        s.set_object_text(50, stx.expect("sensor has Text 1"), &format!("L01.TF2{}", k + 1));
        let (bpins, btx, bez) = place(&mut s, &lib, "ETD013", [x, 800.0]);
        s.set_object_text(50, bez.unwrap(), &format!("AE1.{}", k + 1));
        s.set_object_text(50, btx.expect("box has Text 1"), "L01.TF21.MW01");
        // wire: box connection → upper sensor connection
        let top = spins.iter().copied().fold(spins[0], |a, b| if b[1] > a[1] { b } else { a });
        s.add_line(50, bpins[0], [bpins[0][0], top[1] + 60.0], &style).unwrap();
        s.add_line(50, [bpins[0][0], top[1] + 60.0], [top[0], top[1] + 60.0], &style).unwrap();
        s.add_line(50, [top[0], top[1] + 60.0], top, &style).unwrap();
        boxes.push(btx.unwrap());
    }
    let f = s.check_channel_texts(&rule).unwrap();
    for x in &f {
        println!("{:?} {:?} {} {:?}", x.severity, x.kind, x.text, x.fix);
    }
    let wrong: Vec<_> = f.iter().filter(|x| x.kind == ChanKind::WrongDevice).collect();
    assert_eq!(wrong.len(), 3, "TF22…TF24 carry the text of TF21");
    assert!(wrong.iter().any(|x| x.text.contains("L01.TF22") && x.fix.as_ref().unwrap().0.contains("L01.TF22.MW01")));
    assert!(!f.iter().any(|x| x.kind == ChanKind::CodeMismatch), "MW on an analog input fits");
    // repair all
    let fixes: Vec<_> = f.iter().filter_map(|x| x.fix.as_ref()).flat_map(|x| x.1.clone()).collect();
    assert_eq!(kxmodel::chantext::apply_text_fixes(&mut s, &fixes).applied, 3);
    let texts: Vec<String> = boxes.iter().map(|i| s.doc(50).unwrap().obj(*i).unwrap().text().unwrap_or_default()).collect();
    assert_eq!(texts, ["L01.TF21.MW01", "L01.TF22.MW01", "L01.TF23.MW01", "L01.TF24.MW01"]);
    let f = s.check_channel_texts(&rule).unwrap();
    assert!(f.iter().all(|x| x.severity != kxewf::session::nets::Severity::Warning), "{f:#?}");
    s.save().unwrap();
    verify(&s.project().unwrap().dir.clone(), 0);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn other_findings() {
    let (base, mut s, lib) = sheet("chantext2").expect("Testprojekt oder Bibliothek fehlt");
    let style = kxewf::session::default_line_style();
    let rule = AksRule::default();
    let wire = |s: &mut Session, a: [f64; 2], b: [f64; 2]| {
        s.add_line(50, a, [a[0], b[1] + 60.0], &style).unwrap();
        s.add_line(50, [a[0], b[1] + 60.0], [b[0], b[1] + 60.0], &style).unwrap();
        s.add_line(50, [b[0], b[1] + 60.0], b, &style).unwrap();
    };
    let top = |p: &[[f64; 2]]| p.iter().copied().fold(p[0], |a, b| if b[1] > a[1] { b } else { a });
    // 1: box with text, nothing wired
    let (_, t1, _) = place(&mut s, &lib, "ETD013", [200.0, 800.0]);
    s.set_object_text(50, t1.unwrap(), "L01.PU01.BM01");
    // 2: MW on a digital input, wired to TF31
    let (sp, st, _) = place(&mut s, &lib, "ETR016", [400.0, 400.0]);
    s.set_object_text(50, st.unwrap(), "L01.TF31");
    let (bp, t2, b2) = place(&mut s, &lib, "ETD013", [400.0, 800.0]);
    s.set_object_text(50, b2.unwrap(), "DE1.1");
    s.set_object_text(50, t2.unwrap(), "L01.TF31.MW01");
    wire(&mut s, bp[0], top(&sp));
    // 3: box without text, wired to TF32 → a text is offered
    let (sp, st, _) = place(&mut s, &lib, "ETR016", [600.0, 400.0]);
    s.set_object_text(50, st.unwrap(), "L01.TF32");
    let (bp, _, b3) = place(&mut s, &lib, "ETD013", [600.0, 800.0]);
    s.set_object_text(50, b3.unwrap(), "AE2.1");
    wire(&mut s, bp[0], top(&sp));
    // 4: sensor without AKS
    let (sp, _, _) = place(&mut s, &lib, "ETR016", [800.0, 400.0]);
    let (bp, t4, _) = place(&mut s, &lib, "ETD013", [800.0, 800.0]);
    s.set_object_text(50, t4.unwrap(), "L01.TF33.MW01");
    wire(&mut s, bp[0], top(&sp));

    let f = s.check_channel_texts(&rule).unwrap();
    for x in &f {
        println!("{:?} {:?} {} {:?}", x.severity, x.kind, x.text, x.fix);
    }
    assert!(f.iter().any(|x| x.kind == ChanKind::NoDevice && x.text.contains("L01.PU01.BM01")));
    assert!(f.iter().any(|x| x.kind == ChanKind::CodeMismatch && x.text.contains("DI")));
    let miss = f.iter().find(|x| x.kind == ChanKind::Missing).expect("missing text");
    assert_eq!(miss.fix.as_ref().unwrap().1[0].text, "L01.TF32.MW01");
    let no_aks = f.iter().find(|x| x.kind == ChanKind::DeviceWithoutAks).expect("device without AKS");
    assert_eq!(no_aks.fix.as_ref().unwrap().1[0].text, "L01.TF33", "the channel's address can go onto the device");
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn texts_follow_edits_but_not_old_errors_or_typing() {
    use kxewf::session::chantext::ChanBaseline;
    let (base, mut s, lib) = sheet("chantext3").expect("Testprojekt oder Bibliothek fehlt");
    let style = kxewf::session::default_line_style();
    let rule = AksRule::default();
    let wire = |s: &mut Session, a: [f64; 2], b: [f64; 2]| {
        s.add_line(50, a, [a[0], b[1] + 60.0], &style).unwrap();
        s.add_line(50, [a[0], b[1] + 60.0], [b[0], b[1] + 60.0], &style).unwrap();
        s.add_line(50, [b[0], b[1] + 60.0], b, &style).unwrap();
    };
    let top = |p: &[[f64; 2]]| p.iter().copied().fold(p[0], |a, b| if b[1] > a[1] { b } else { a });
    let report = |s: &mut Session| {
        let pot = s.potentials().unwrap();
        s.channel_report_with(&pot, &rule)
    };
    // an old copy error: box says TF21, TF22 is wired
    let (sp, st, _) = place(&mut s, &lib, "ETR016", [200.0, 400.0]);
    s.set_object_text(50, st.unwrap(), "L01.TF22");
    let (bp, old_tx, _) = place(&mut s, &lib, "ETD013", [200.0, 800.0]);
    s.set_object_text(50, old_tx.unwrap(), "L01.TF21.MW01");
    wire(&mut s, bp[0], top(&sp));
    let r = report(&mut s);
    let baseline = ChanBaseline::new(&r);
    assert_eq!(r.findings.len(), 1);
    assert!(baseline.auto(&r).is_empty(), "an old error is not changed silently");

    // edit 1: a copied box (same text) wired to a new sensor TF25 → follows
    let (sp, st, _) = place(&mut s, &lib, "ETR016", [400.0, 400.0]);
    let sensor25 = st.unwrap();
    s.set_object_text(50, sensor25, "L01.TF25");
    let (bp, new_tx, _) = place(&mut s, &lib, "ETD013", [400.0, 800.0]);
    s.set_object_text(50, new_tx.unwrap(), "L01.TF21.MW01");
    wire(&mut s, bp[0], top(&sp));
    let r = report(&mut s);
    let auto = baseline.auto(&r);
    assert_eq!(auto.len(), 1, "{:#?}", r.findings);
    let fixes: Vec<_> = auto.iter().flat_map(|i| r.findings[*i].fix.clone().unwrap().1).collect();
    kxmodel::chantext::apply_text_fixes(&mut s, &fixes);
    let text = |s: &Session, i: kxmodel::ElementId| s.doc(50).unwrap().obj(i).unwrap().text().unwrap_or_default();
    assert_eq!(text(&s, new_tx.unwrap()), "L01.TF25.MW01");
    assert_eq!(text(&s, old_tx.unwrap()), "L01.TF21.MW01", "the old error is still there");
    let baseline = ChanBaseline::new(&report(&mut s));

    // edit 2: the AKS of the sensor changes → the box follows
    s.set_object_text(50, sensor25, "L01.TF26");
    let r = report(&mut s);
    let auto = baseline.auto(&r);
    assert_eq!(auto.len(), 1);
    kxmodel::chantext::apply_text_fixes(&mut s, &r.findings[auto[0]].fix.clone().unwrap().1);
    assert_eq!(text(&s, new_tx.unwrap()), "L01.TF26.MW01");
    let baseline = ChanBaseline::new(&report(&mut s));

    // edit 3: someone types another text into the box → left alone, stays a finding
    s.set_object_text(50, new_tx.unwrap(), "L01.TF99.MW01");
    let r = report(&mut s);
    assert!(baseline.auto(&r).is_empty());
    assert!(r.findings.iter().any(|f| f.kind == ChanKind::WrongDevice && f.token.as_deref() == Some("L01.TF99.MW01")));
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn renamed_aks_reaches_free_texts() {
    use kxewf::session::chantext::ChanBaseline;
    let (base, mut s, lib) = sheet("chantext4").expect("Testprojekt oder Bibliothek fehlt");
    let rule = AksRule::default();
    let report = |s: &mut Session| {
        let pot = s.potentials().unwrap();
        s.channel_report_with(&pot, &rule)
    };
    let (_, st, _) = place(&mut s, &lib, "ETR016", [400.0, 400.0]);
    s.set_object_text(50, st.unwrap(), "L01.TF25");
    // a label like in the principle diagram, a note with a data point, an unrelated text
    let label = s.add_text(50, [600.0, 600.0], "L01.TF25", 10.0).unwrap();
    let note = s.add_text(50, [600.0, 650.0], "Fühler L01.TF25.MW01 prüfen", 10.0).unwrap();
    let other = s.add_text(50, [600.0, 700.0], "L01.TF250", 10.0).unwrap();
    let baseline = ChanBaseline::new(&report(&mut s));
    s.set_object_text(50, st.unwrap(), "L01.TF26");
    let r = report(&mut s);
    let ren = baseline.renames(&r);
    assert_eq!(ren, vec![("L01.TF25".to_string(), "L01.TF26".to_string())]);
    let sheet = s.model(50).unwrap();
    let fixes = kxmodel::chantext::aks_text_fixes([(50, sheet.as_ref())], &ren[0].0, &ren[0].1, &rule);
    assert_eq!(fixes.len(), 2, "{fixes:?}");
    kxmodel::chantext::apply_text_fixes(&mut s, &fixes);
    let text = |s: &Session, i: kxmodel::ElementId| s.doc(50).unwrap().obj(i).unwrap().text().unwrap_or_default();
    assert_eq!(text(&s, label), "L01.TF26");
    assert_eq!(text(&s, note), "Fühler L01.TF26.MW01 prüfen");
    assert_eq!(text(&s, other), "L01.TF250");
    // the old AKS still on another device: no rename (ambiguous)
    let (_, st2, _) = place(&mut s, &lib, "ETR016", [800.0, 400.0]);
    s.set_object_text(50, st2.unwrap(), "L01.TF30");
    let (_, st3, _) = place(&mut s, &lib, "ETR016", [1000.0, 400.0]);
    s.set_object_text(50, st3.unwrap(), "L01.TF30");
    let baseline = ChanBaseline::new(&report(&mut s));
    s.set_object_text(50, st2.unwrap(), "L01.TF31");
    assert!(baseline.renames(&report(&mut s)).is_empty());
    let _ = std::fs::remove_dir_all(base);
}
