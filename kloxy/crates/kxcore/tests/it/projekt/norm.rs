//! The check commands run the rules of the catalogue: what they find on the sample is what they found before.

use kxcore::{exec, Workspace};
use kxmodel::norm::{Finding, Group, RuleId, Severity};
use std::collections::BTreeMap;

pub(super) fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    (super::kxs_of(p.path()), p)
}

/// How many findings each rule has.
fn counts(found: &[Finding]) -> BTreeMap<RuleId, usize> {
    let mut m = BTreeMap::new();
    for f in found {
        *m.entry(f.rule).or_default() += 1;
    }
    m
}

fn run(w: &mut Workspace, group: Group) -> Vec<Finding> {
    w.doc.run_group(group).unwrap_or_else(|e| panic!("{group:?}: {e}")).findings
}

#[test]
fn every_group_of_the_catalogue_is_a_check_command_and_the_other_way_round() {
    for g in Group::ALL {
        assert!(kxcore::commands::spec(g.command()).is_some(), "{g:?} has no command {}", g.command());
    }
    let commands: Vec<&str> = kxcore::commands::implemented().into_iter().filter(|c| c.starts_with("check.") && *c != "check.pipeline").collect();
    assert_eq!(commands.len(), Group::ALL.len(), "a check command without a group: {commands:?}");
    for c in commands {
        assert!(Group::ALL.iter().any(|g| g.command() == c), "{c} runs no group");
    }
}

#[test]
fn the_sample_gives_the_findings_it_gave_before() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("norm-sample");
    let expect: [(Group, &[(RuleId, usize)]); 5] = [
        (Group::Connections, &[(RuleId::ConnOpenWireEnd, 6), (RuleId::ConnPinOpen, 8), (RuleId::ConnBreakUnpaired, 7)]),
        (Group::Texts, &[]),
        (Group::Pipes, &[(RuleId::PipeOpenEnd, 6)]),
        (Group::Devices, &[(RuleId::DevLoose, 4)]),
        (Group::Designations, &[(RuleId::DesignationLetters, 1)]),
    ];
    for (group, rules) in expect {
        let a = run(&mut k, group);
        let want: BTreeMap<RuleId, usize> = rules.iter().copied().collect();
        assert_eq!(counts(&a), want, "{group:?}");
        assert!(a.iter().all(|f| f.rule.rule().group == group), "{group:?} lists a finding of another group");
        assert_eq!(a, run(&mut k, group), "{group:?}: a second run lists the same in the same order");
    }
    assert!(run(&mut k, Group::Attributes).is_empty());
    assert!(!k.info().dirty, "checking changes nothing");
}

#[test]
fn the_commands_answer_with_what_the_rules_found() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("norm-commands");
    let w = &mut k;
    let answers: Vec<(&str, String)> = ["check.connections", "check.pipes", "check.devices", "check.texts"].iter().map(|c| (*c, exec(w, c).message)).collect();
    assert!(answers[0].1.starts_with("Verbindungen geprüft: 0 Fehler, 13 Warnungen, 8 Hinweise: Blatt 102: Unterbrechungsstelle L1 ohne Gegenstück"), "{}", answers[0].1);
    assert_eq!(answers[1].1, "Rohrnetz: 6 Befunde (0 Fehler, 6 Warnungen).");
    assert_eq!(answers[2].1, "Geräte: 4 Befunde (0 Fehler, 4 Warnungen).");
    assert_eq!(answers[3].1, "Kanaltexte: Keine E/A-Boxen (Kanäle) und keine Verweise ins Prinzipschema.");
    assert_eq!(exec(&mut k, "check.attributes").message, "Attribute geprüft: keine Befunde.");
    // the list the UI shows names each finding by the label of its rule, numbered in the order of the run
    let listed = k.doc.device_check().unwrap();
    assert_eq!(listed.items.iter().map(|f| (f.idx, f.rule.as_str(), f.severity)).collect::<Vec<_>>(), (0..4).map(|i| (i, "Teilsymbol lose", "warnung")).collect::<Vec<_>>());
    let pipes = k.doc.pipe_check().unwrap();
    assert!(pipes.items.iter().all(|f| f.rule == "Rohrnetz" && f.severity == "warnung" && f.fix.is_none()));
}

#[test]
fn the_standard_gives_the_findings_it_gave_before() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, p) = open("norm-standard");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    assert_eq!(k.doc.run_group(Group::Standard).unwrap().note, "Noch kein Firmenstandard im Firmenordner.");
    let mut edit = k.doc.std_get();
    let std = &mut edit.standard;
    std.check_symbols = false;
    std.check_tags = true;
    std.tag_profile = "81346-2009".into();
    std.wire_width = 2.5;
    std.grid = 7.0;
    k.doc.std_save(std.clone(), "rules").expect("saved");
    let a = run(&mut k, Group::Standard);
    assert_eq!(counts(&a), BTreeMap::from([(RuleId::StdWire, 4), (RuleId::StdGrid, 4), (RuleId::StdTag, 13)]));
    assert!(a.iter().all(|f| f.severity == Severity::Warning && f.rule.rule().group == Group::Standard));
    let fix_of = |rule: RuleId| a.iter().filter(|f| f.rule == rule).map(|f| f.fix.clone()).collect::<Vec<_>>();
    assert!(fix_of(RuleId::StdWire).iter().chain(&fix_of(RuleId::StdGrid)).all(|f| f.as_deref() == Some("Korrigieren")));
    assert!(fix_of(RuleId::StdTag).iter().all(|f| f.as_deref() == Some("Umstellen …")));
    // the run behind the standard window lists the same findings with the same labels
    let listed = k.doc.std_run().unwrap();
    assert_eq!(listed.findings.iter().map(|f| f.text.clone()).collect::<Vec<_>>(), a.iter().map(|f| f.text.clone()).collect::<Vec<_>>());
    assert_eq!(listed.by_rule, vec![("Leitungen".to_string(), 4), ("Raster".to_string(), 4), ("Kennzeichnung".to_string(), 13)]);
    assert_eq!(listed.fixable, 8);
}

#[test]
fn the_kinds_of_each_check_are_rules_of_its_group_with_the_labels_the_lists_showed() {
    use kxmodel::chantext::ChanKind;
    use kxsdk::api::checks::attributes::AttrRule;
    use kxsdk::api::principle::xrefs::XrefKind;
    use kxsdk::api::rules::wiring::WiringRule;
    use kxsdk::api::standard::drawing::StdRule;
    let label_of = |id: RuleId| (id.rule().group, id.label());
    let chan = [
        (ChanKind::WrongDevice, "Falsches Gerät"),
        (ChanKind::Duplicate, "Doppelt"),
        (ChanKind::NoDevice, "Kein Gerät"),
        (ChanKind::CodeMismatch, "Kürzel passt nicht"),
        (ChanKind::DeviceWithoutAks, "Gerät ohne AKS"),
        (ChanKind::Missing, "Text fehlt"),
    ];
    for (kind, label) in chan {
        assert_eq!(label_of(kind.rule()), (Group::Texts, label));
    }
    let xref = [
        (XrefKind::TypedOver, "Verweis geändert", Severity::Warning),
        (XrefKind::Orphan, "Verweis ohne Gegenstück", Severity::Warning),
        (XrefKind::DeviceGone, "Verknüpftes Gerät fehlt", Severity::Error),
        (XrefKind::Suggest, "Verknüpfung vorgeschlagen", Severity::Info),
    ];
    for (kind, label, severity) in xref {
        assert_eq!((label_of(kind.rule()), kind.rule().severity()), ((Group::Texts, label), severity));
    }
    for (rule, label) in [(AttrRule::PotentialClash, "Potentiale"), (AttrRule::VoltageMix, "Spannungen"), (AttrRule::SignalMismatch, "Signale")] {
        assert_eq!(label_of(rule.rule()), (Group::Attributes, label));
    }
    for (rule, label) in
        [(WiringRule::Voltage, "Spannung"), (WiringRule::Role, "Anschlussrolle"), (WiringRule::Signal, "Signal"), (WiringRule::Contacts, "Kontakte"), (WiringRule::Overload, "Überlast")]
    {
        assert_eq!(label_of(rule.rule()), (Group::Devices, label));
    }
    let std = [
        (StdRule::Band, "Feldabgänge"),
        (StdRule::Symbol, "Symbolstil"),
        (StdRule::Text, "Texte"),
        (StdRule::Wire, "Leitungen"),
        (StdRule::Grid, "Raster"),
        (StdRule::Terminal, "Klemmen"),
        (StdRule::Tag, "Kennzeichnung"),
    ];
    for (rule, label) in std {
        assert_eq!((label_of(rule.rule()), rule.name()), ((Group::Standard, label), label));
    }
    let seat_and_twin = [
        (RuleId::DevSeat, "Steckplatz", Severity::Error),
        (RuleId::TwinOnlyHere, "Nur in KXS", Severity::Info),
        (RuleId::TwinDiffers, "Anders im EWF-Schema", Severity::Info),
        (RuleId::TwinRefused, "Vom EWF-Schema abgelehnt", Severity::Info),
    ];
    for (id, label, severity) in seat_and_twin {
        assert_eq!((label_of(id), id.severity()), ((Group::Devices, label), severity));
    }
}
