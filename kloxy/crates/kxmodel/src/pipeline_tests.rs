use super::*;
use crate::ElementId;

fn finding(rule: RuleId, page: i64, severity: Severity) -> Finding {
    Finding::new(rule, page, vec![ElementId::from_u32(1)], None, "x").with_severity(severity)
}

fn report(counts: Counts, status: StepStatus) -> StepReport {
    StepReport { name: "s".into(), run: Target::Group(Group::Connections), status, note: String::new(), ms: 0, found: vec![], counts }
}

#[test]
fn the_gate_is_red_from_the_severity_it_names() {
    let (e, w, i) = (Counts { error: 1, ..Default::default() }, Counts { warning: 1, ..Default::default() }, Counts { info: 1, ..Default::default() });
    let gate = |red_from| Gate { red_from };
    assert!(gate(Some(Severity::Error)).is_red(&e) && !gate(Some(Severity::Error)).is_red(&w) && !gate(Some(Severity::Error)).is_red(&i));
    assert!(gate(Some(Severity::Warning)).is_red(&e) && gate(Some(Severity::Warning)).is_red(&w) && !gate(Some(Severity::Warning)).is_red(&i));
    assert!(gate(Some(Severity::Info)).is_red(&i));
    assert!(!gate(None).is_red(&e), "a gate without a level is never red");
    assert_eq!(Gate::default(), gate(Some(Severity::Error)));
}

#[test]
fn a_step_that_did_not_run_makes_the_run_red_a_step_switched_off_does_not() {
    let gate = Gate::default();
    let clean = report(Counts::default(), StepStatus::Ran);
    assert_eq!(Report::judge(gate, std::slice::from_ref(&clean)), (Counts::default(), false));
    assert!(!Report::judge(gate, &[clean.clone(), report(Counts::default(), StepStatus::Off)]).1);
    assert!(Report::judge(gate, &[clean.clone(), report(Counts::default(), StepStatus::NotRun)]).1);
    let counts = Report::judge(gate, &[report(Counts { error: 2, warning: 1, info: 0 }, StepStatus::Ran), report(Counts { error: 0, warning: 0, info: 3 }, StepStatus::Ran)]);
    assert_eq!(counts, (Counts { error: 2, warning: 1, info: 3 }, true));
}

#[test]
fn a_step_keeps_the_findings_of_its_rule_and_sheets_with_its_severity() {
    let found = vec![
        finding(RuleId::ConnOpenWireEnd, 101, Severity::Warning),
        finding(RuleId::ConnPinOpen, 101, Severity::Info),
        finding(RuleId::ConnOpenWireEnd, 102, Severity::Warning),
        finding(RuleId::DevLoose, 102, Severity::Warning),
    ];
    assert_eq!(Step::new(Target::Group(Group::Connections)).matching(&found).len(), 3);
    assert_eq!(Step::new(Target::Rule(RuleId::ConnOpenWireEnd)).matching(&found).len(), 2);
    let mut step = Step::new(Target::Rule(RuleId::ConnOpenWireEnd));
    step.sheets = vec![102];
    step.severity = Some(Severity::Error);
    let kept = step.matching(&found);
    assert_eq!(kept.iter().map(|f| (f.page, f.severity)).collect::<Vec<_>>(), vec![(102, Severity::Error)]);
    assert_eq!(found[2].severity, Severity::Warning, "the findings of the run stay as they were");
}

#[test]
fn a_step_is_named_by_its_name_or_by_what_it_runs() {
    let mut step = Step::new(Target::Rule(RuleId::ConnShortCircuit));
    assert_eq!(step.label(), "Kurzschluss");
    assert_eq!(Step::new(Target::Group(Group::Pipes)).label(), "pipes");
    step.name = "  Kurzschlüsse  ".into();
    assert_eq!(step.label(), "Kurzschlüsse");
    assert_eq!(Target::Rule(RuleId::DevLoose).group(), Group::Devices);
}

#[test]
fn a_pipeline_starts_on_its_triggers_and_always_by_hand() {
    let mut p = Pipeline::new("p", vec![]);
    assert!(p.starts_on(Trigger::Manual) && !p.starts_on(Trigger::Save));
    p.triggers = vec![Trigger::Save];
    assert!(p.starts_on(Trigger::Manual) && p.starts_on(Trigger::Save));
    assert!(p.validate().is_ok());
    p.format = "other".into();
    assert!(p.validate().unwrap_err().contains("kein Prüfablauf"));
    p.format = FORMAT.into();
    p.version = VERSION + 1;
    assert!(p.validate().unwrap_err().contains("Version"));
}

#[test]
fn the_history_keeps_the_newest_runs() {
    let mut h = CheckHistory::default();
    assert!(h.is_empty() && h.last().is_none());
    for at in 0..(KEEP_RUNS as u64 + 5) {
        h.push(Report {
            pipeline: "p".into(),
            layer: Layer::Project,
            trigger: Trigger::Manual,
            at,
            ms: 0,
            gate: Gate::default(),
            red: false,
            counts: Counts::default(),
            steps: vec![],
            overridden: None,
        });
    }
    assert_eq!(h.runs.len(), KEEP_RUNS);
    assert_eq!((h.runs[0].at, h.last().unwrap().at), (5, KEEP_RUNS as u64 + 4));
}
