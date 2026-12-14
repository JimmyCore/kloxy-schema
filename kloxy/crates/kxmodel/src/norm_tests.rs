use super::*;
use std::collections::HashSet;

#[test]
fn every_rule_names_the_clause_it_comes_from() {
    let without: Vec<RuleId> = RULES.iter().filter(|r| !r.has_clause()).map(|r| r.id).collect();
    assert!(without.is_empty(), "rules without a clause: {without:?}");
    for r in RULES {
        let (Source::Secondary(s) | Source::Company(s) | Source::Own(s)) = r.clause.source else { continue };
        assert!(!s.trim().is_empty(), "{:?} names no source", r.id);
    }
}

#[test]
fn the_catalogue_lists_each_rule_once_and_finds_it_by_its_id() {
    let mut seen = HashSet::new();
    for r in RULES {
        assert!(seen.insert(r.id), "{:?} is listed twice", r.id);
        assert_eq!(r.id.rule().id, r.id);
        assert!(!r.label.is_empty() && !r.what.is_empty(), "{:?} has no label or sentence", r.id);
    }
    let mut ids: Vec<RuleId> = RULES.iter().map(|r| r.id).collect();
    let listed = ids.clone();
    ids.sort();
    assert_eq!(ids, listed, "the catalogue lists the rules in the order of their ids");
}

#[test]
fn a_rule_offers_a_fix_only_where_its_group_can_repair() {
    for r in RULES.iter().filter(|r| r.fix.is_some()) {
        assert!(matches!(r.group, Group::Designations | Group::Standard | Group::Texts), "{:?} offers a fix in {:?}", r.id, r.group);
    }
}

#[test]
fn every_group_has_rules_and_its_own_command() {
    let mut commands = HashSet::new();
    for g in Group::ALL {
        assert!(g.rules().next().is_some(), "{g:?} has no rule");
        assert!(g.command().starts_with("check.") && commands.insert(g.command()), "{g:?} has no command of its own");
    }
    assert!(RULES.iter().all(|r| Group::ALL.contains(&r.group)));
}

#[test]
fn a_finding_takes_the_severity_of_its_rule_unless_told_otherwise() {
    let f = Finding::new(RuleId::ConnBranchNoJunction, 3, vec![], None, "x");
    assert_eq!((f.severity, f.fix.as_deref()), (Severity::Error, None));
    let f = Finding::new(RuleId::WireContacts, 3, vec![], None, "x").with_severity(Severity::Error).with_fix("Korrigieren");
    assert_eq!((f.severity, f.fix.as_deref()), (Severity::Error, Some("Korrigieren")));
    assert_eq!(Severity::Warning.word(), "warnung");
}
