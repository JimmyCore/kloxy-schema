//! What a step can be and what a person can set on it: the catalogue of step kinds (every rule and every group) with the
//! parameters of each as a schema, so a window draws its form from here and knows nothing about single rules.

use kxmodel::norm::{Group, Scope, Severity, RULES};
use kxmodel::pipeline::Target;
use serde::Serialize;

/// The field of a step a parameter sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Name,
    Enabled,
    Severity,
    Sheets,
}

/// One choice of a parameter. `value` is the word the field takes; empty = the field is not set.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// The kind of value of a parameter, and with it its control.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParamKind {
    Switch,
    Text,
    Choice {
        options: Vec<Choice>,
    },
    /// sheet numbers, empty = all sheets
    Numbers,
}

/// A parameter of a step: the field, how it is called and what its control is.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Param {
    pub field: Field,
    pub label: String,
    pub help: String,
    pub kind: ParamKind,
}

/// A kind of step: a rule or a group of rules, with what it checks and the parameters it takes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StepKind {
    pub run: Target,
    pub label: String,
    pub group: Group,
    pub group_label: String,
    /// what is checked, as a sentence
    pub what: String,
    /// the document and clause the rule comes from; empty for a group
    pub clause: String,
    /// the severity of its findings without a parameter; empty for a group (each rule has its own)
    pub severity: Option<Severity>,
    pub params: Vec<Param>,
}

/// The name of a group in the lists.
pub fn group_label(g: Group) -> &'static str {
    match g {
        Group::Connections => "Verbindungen",
        Group::Designations => "Kennzeichnung",
        Group::Standard => "Firmenstandard",
        Group::Texts => "Texte und Verweise",
        Group::Pipes => "Rohrnetz",
        Group::Attributes => "Attribute",
        Group::Devices => "Geräte",
        Group::Forms => "Formulare",
    }
}

fn severity_word(s: Severity) -> &'static str {
    match s {
        Severity::Error => "Fehler",
        Severity::Warning => "Warnung",
        Severity::Info => "Hinweis",
    }
}

/// The parameters of a step that runs `target`. Every step can be named, switched off, given a severity and kept to some
/// sheets; what the severity falls back to depends on what runs.
pub fn params(target: Target) -> Vec<Param> {
    let (name_label, name_help) = if target == Target::Rule(kxmodel::norm::RuleId::CompanyScript) {
        ("Prüfskript", "Dateiname ohne .ts im Firmenordner Automationen. Das Skript darf nur lesen.")
    } else {
        ("Name", "So heisst der Schritt im Bericht. Leer übernimmt den Namen der Regel.")
    };
    let keep = match target {
        Target::Rule(r) => format!("Wie die Regel ({})", severity_word(r.severity()).to_lowercase()),
        Target::Group(_) => "Wie die jeweilige Regel".to_string(),
    };
    let choice = |value: &str, label: &str| Choice { value: value.to_string(), label: label.to_string() };
    let sheets_help = match target {
        Target::Rule(r) if r.rule().scope == Scope::Project => "Nur Befunde auf diesen Blättern zählen; die Regel prüft das ganze Projekt und nennt das Blatt je Befund",
        _ => "Nur Befunde auf diesen Blättern zählen; leer: alle Blätter",
    };
    vec![
        Param { field: Field::Enabled, label: "Aktiv".into(), help: "Ein ausgeschalteter Schritt bleibt im Ablauf und im Bericht und prüft nichts".into(), kind: ParamKind::Switch },
        Param { field: Field::Name, label: name_label.into(), help: name_help.into(), kind: ParamKind::Text },
        Param {
            field: Field::Severity,
            label: "Schwere".into(),
            help: "Jeder Befund des Schritts bekommt diese Schwere statt der der Regel".into(),
            kind: ParamKind::Choice { options: vec![choice("", &keep), choice("error", "Fehler"), choice("warning", "Warnung"), choice("info", "Hinweis")] },
        },
        Param { field: Field::Sheets, label: "Blätter".into(), help: sheets_help.into(), kind: ParamKind::Numbers },
    ]
}

/// The kind of step that runs `target`.
pub fn kind(target: Target) -> StepKind {
    match target {
        Target::Rule(id) => {
            let r = id.rule();
            let clause = format!("{}, {}", r.clause.document, r.clause.clause);
            StepKind {
                run: target,
                label: r.label.to_string(),
                group: r.group,
                group_label: group_label(r.group).into(),
                what: r.what.to_string(),
                clause,
                severity: Some(r.severity),
                params: params(target),
            }
        }
        Target::Group(g) => {
            let what = format!("Alle Regeln der Gruppe, {} Regeln", g.rules().count());
            StepKind { run: target, label: group_label(g).to_string(), group: g, group_label: group_label(g).into(), what, clause: String::new(), severity: None, params: params(target) }
        }
    }
}

/// Every kind of step: first each group, then its rules, in the order of the catalogue.
pub fn all() -> Vec<StepKind> {
    let mut out = Vec::new();
    for g in Group::ALL {
        out.push(kind(Target::Group(g)));
        out.extend(RULES.iter().filter(|r| r.group == g).map(|r| kind(Target::Rule(r.id))));
    }
    out
}
