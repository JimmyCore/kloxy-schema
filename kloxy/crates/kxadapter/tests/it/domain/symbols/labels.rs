//! Label templates on an EWF sheet: the text follows the template, a typed text stays.

use crate::domain::sample;
use kxewf::library::SymbolFile;
use kxewf::session::Session;
use kxmodel::articles::Article;
use kxmodel::chantext::{AksRule, ChanReport};
use kxmodel::library::Library;
use kxmodel::Potentials;
use kxsdk::api::symbols::labels::*;

/// The label check of an EWF session.
fn label_report(s: &Session, pot: &Potentials, chan: &ChanReport, templates: &[LabelTemplate], articles: &[Article]) -> LabelReport {
    let texts = s.sym_texts();
    label_report_with(&LabelSources { store: s, texts: &texts, pot, chan, templates, articles, prinzip: &|_| String::new() })
}

fn report(s: &mut Session, t: &[LabelTemplate]) -> LabelReport {
    let pot = s.potentials().unwrap();
    let chan = s.channel_report_with(&pot, &AksRule::default());
    label_report(s, &pot, &chan, t, &[])
}

#[test]
fn templates_fill_follow_and_respect_typing() {
    let (_scratch, dir) = sample("labels");
    let lib = crate::domain::library();
    let elib = Library::open(&crate::domain::vendor().join("MacSchema_Data/Bibliotheken/Elektrotechnik.ewl"));
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(102).unwrap();
    let mut doc = s.doc(102).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(50, doc, "Beschriftung").unwrap();
    let templates = vec![
        LabelTemplate { name: "Netzteil".into(), applies: vec!["=D".into()], fields: vec![LabelField { field: "sBez".into(), text: "{bmk} {anlage}".into() }] },
        LabelTemplate { name: "Fühler".into(), applies: vec!["Fühler".into()], fields: vec![LabelField { field: "sBez".into(), text: "{aggregat.name}".into() }] },
    ];
    let place = |s: &mut Session, l: &Library, id: &str, at: [f64; 2]| {
        let sym = SymbolFile::load(&l.find(id).unwrap()).unwrap();
        let r = s.place_symbol(50, &sym, at, None).unwrap();
        let d = s.doc(50).unwrap();
        r.iter().copied().find(|i| d.obj(*i).unwrap().raw_kind() == "sBez")
    };
    let baseline = LabelBaseline::new(&report(&mut s, &templates));

    // placing: the new device gets its text
    let bez = place(&mut s, &lib, "ETD012", [300.0, 600.0]).expect("SPS Power has a Bezeichnung");
    place(&mut s, &elib, "ETR016", [600.0, 600.0]);
    let r = report(&mut s, &templates);
    assert!(r.findings.iter().any(|f| f.kind == LabelKind::NoField && f.text.contains("Fühler NTC")), "{:#?}", r.findings);
    let fixes = baseline.auto(&r);
    assert_eq!(fixes.len(), 1, "{fixes:?} {:#?} {:#?}", r.values, r.findings);
    kxmodel::chantext::apply_text_fixes(&mut s, &fixes);
    let text = |s: &Session| s.doc(50).unwrap().obj(bez).unwrap().text().unwrap_or_default();
    let first = text(&s);
    assert!(first.starts_with('-'), "BMK first: {first}");
    let baseline = LabelBaseline::new(&report(&mut s, &templates));

    // the template changes what the field should say (here: another pattern) → the generated text follows
    let templates2 = vec![LabelTemplate { fields: vec![LabelField { field: "sBez".into(), text: "Speisung {bmk}".into() }], ..templates[0].clone() }];
    let fixes = baseline.auto(&report(&mut s, &templates2));
    assert_eq!(fixes.len(), 1);
    kxmodel::chantext::apply_text_fixes(&mut s, &fixes);
    assert!(text(&s).starts_with("Speisung -"));
    let baseline = LabelBaseline::new(&report(&mut s, &templates2));

    // typed over: never overwritten, but a finding with a repair
    s.set_object_text(50, bez, "Netzteil Lüftung");
    let r = report(&mut s, &templates2);
    assert!(baseline.auto(&r).is_empty());
    let f = r.findings.iter().find(|f| f.kind == LabelKind::Differs).expect("finding");
    assert!(f.fix.as_ref().unwrap().1[0].text.starts_with("Speisung -"));
}
