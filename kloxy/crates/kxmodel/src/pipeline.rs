//! The check pipeline: an ordered list of steps over the rule catalogue with the triggers that start it and a gate that
//! says which findings make a run red, and the report a run leaves. Everything here is data: the runner that applies
//! it to a project lives where the project is open, and the files are read and written above this crate.

use crate::norm::{Finding, Group, RuleId, Severity};

/// The `format` of a pipeline file.
pub const FORMAT: &str = "kloxy-pipeline";

/// The newest version of the pipeline file this program reads.
pub const VERSION: u32 = 1;

/// How many runs a project keeps.
pub const KEEP_RUNS: usize = 20;

/// How many findings of one step a report keeps; the rest is only counted.
pub const KEEP_FINDINGS: usize = 500;

/// What starts a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Trigger {
    /// the planner starts it
    Manual,
    /// saving the project
    Save,
    /// a gate in front of the PDF export
    Pdf,
    /// a gate in front of printing
    Print,
    /// a gate in front of releasing a revision
    Release,
    /// a gate in front of writing the EWF project back from its kloxy twin
    WriteBack,
}

impl Trigger {
    /// Does a red run of this trigger stop what follows? Only the gates do; a run by hand or on saving never stops anything.
    pub fn is_gate(self) -> bool {
        !matches!(self, Trigger::Manual | Trigger::Save)
    }

    /// What the gate stands in front of, for messages.
    pub fn what(self) -> &'static str {
        match self {
            Trigger::Manual => "der Prüfung",
            Trigger::Save => "dem Speichern",
            Trigger::Pdf => "dem PDF",
            Trigger::Print => "dem Drucken",
            Trigger::Release => "der Freigabe",
            Trigger::WriteBack => "dem Zurückschreiben ins EWF-Schema",
        }
    }
}

/// Which findings make a run red.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Gate {
    /// a finding of this severity or a worse one makes the run red; none = the run is never red because of findings
    #[cfg_attr(feature = "serde", serde(default = "Gate::default_red_from"))]
    pub red_from: Option<Severity>,
}

impl Gate {
    #[cfg(feature = "serde")]
    fn default_red_from() -> Option<Severity> {
        Some(Severity::Error)
    }

    /// Is a run with these counts red?
    pub fn is_red(&self, counts: &Counts) -> bool {
        match self.red_from {
            None => false,
            Some(Severity::Error) => counts.error > 0,
            Some(Severity::Warning) => counts.error + counts.warning > 0,
            Some(Severity::Info) => counts.total() > 0,
        }
    }
}

impl Default for Gate {
    fn default() -> Gate {
        Gate { red_from: Some(Severity::Error) }
    }
}

/// What a step runs: one rule, or all rules of a check group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Target {
    Rule(RuleId),
    Group(Group),
}

impl Target {
    /// The group whose run finds the faults of the target.
    pub fn group(self) -> Group {
        match self {
            Target::Rule(r) => r.rule().group,
            Target::Group(g) => g,
        }
    }

    /// The name a layer file calls the target by: `rule:<rule id>` or `group:<group>`, in the spelling of the file.
    pub fn key(self) -> String {
        match self {
            Target::Rule(r) => format!("rule:{}", snake(&format!("{r:?}"))),
            Target::Group(g) => format!("group:{}", snake(&format!("{g:?}"))),
        }
    }

    /// The name lists show for the target.
    pub fn label(self) -> String {
        match self {
            Target::Rule(r) => r.label().to_string(),
            Target::Group(g) => g.command().trim_start_matches("check.").to_string(),
        }
    }
}

/// `DevLoose` as `dev_loose`, the spelling of the files.
fn snake(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// One step of a pipeline.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Step {
    /// what the layers call the step by: a layer that carries a step of the same id changes that step instead of adding
    /// one; empty = the name of what it runs ([`Target::key`])
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub id: String,
    /// how the report calls the step; empty = the name of what it runs
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub name: String,
    pub run: Target,
    /// a step switched off stays in the pipeline and in the report, and runs nothing
    #[cfg_attr(feature = "serde", serde(default = "Step::on", skip_serializing_if = "Step::is_on"))]
    pub enabled: bool,
    /// every finding of the step gets this severity instead of the one of its rule
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub severity: Option<Severity>,
    /// only the findings on these sheets (by number) count; empty = all sheets
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub sheets: Vec<i64>,
}

impl Step {
    /// A step that runs `run` with no parameters.
    pub fn new(run: Target) -> Step {
        Step { id: String::new(), name: String::new(), run, enabled: true, severity: None, sheets: Vec::new() }
    }

    #[cfg(feature = "serde")]
    fn on() -> bool {
        true
    }

    #[cfg(feature = "serde")]
    fn is_on(on: &bool) -> bool {
        *on
    }

    /// The name of the step in the report.
    pub fn label(&self) -> String {
        if self.name.trim().is_empty() {
            self.run.label()
        } else {
            self.name.trim().to_string()
        }
    }

    /// What the step keeps of the findings of the group run: those of its rule and sheets, with its severity.
    pub fn matching(&self, found: &[Finding]) -> Vec<Finding> {
        found
            .iter()
            .filter(|f| match self.run {
                Target::Rule(r) => f.rule == r,
                Target::Group(g) => f.rule.rule().group == g,
            })
            .filter(|f| self.sheets.is_empty() || self.sheets.contains(&f.page))
            .map(|f| match self.severity {
                Some(s) => f.clone().with_severity(s),
                None => f.clone(),
            })
            .collect()
    }
}

/// A pipeline: what a file of it holds.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Pipeline {
    /// always `kloxy-pipeline`
    pub format: String,
    pub version: u32,
    pub name: String,
    /// what starts it; none = it never starts by itself and runs only by hand
    #[cfg_attr(feature = "serde", serde(default = "Pipeline::default_triggers"))]
    pub triggers: Vec<Trigger>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub gate: Gate,
    /// the shipped profile whose steps this file builds on; empty = the layer below decides
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub profile: String,
    /// ids of steps of the layers below that this file takes out of the pipeline
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub removed: Vec<String>,
    /// the sequence of the steps by id, first to last; steps it does not name follow in the order they have
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub order: Vec<String>,
    /// the steps of this file: new ones, and those of the layers below that it changes (same id)
    pub steps: Vec<Step>,
}

impl Pipeline {
    /// A new pipeline that runs by hand.
    pub fn new(name: &str, steps: Vec<Step>) -> Pipeline {
        Pipeline {
            format: FORMAT.to_string(),
            version: VERSION,
            name: name.to_string(),
            triggers: vec![Trigger::Manual],
            gate: Gate::default(),
            profile: String::new(),
            removed: Vec::new(),
            order: Vec::new(),
            steps,
        }
    }

    /// The id of every step: its own, else the key of what it runs, with `#2`, `#3` … for a second step that runs the same.
    pub fn step_ids(&self) -> Vec<String> {
        let mut used = std::collections::HashSet::new();
        self.steps
            .iter()
            .map(|s| {
                let base = if s.id.trim().is_empty() { s.run.key() } else { s.id.trim().to_string() };
                let (mut id, mut n) = (base.clone(), 1);
                while !used.insert(id.clone()) {
                    n += 1;
                    id = format!("{base}#{n}");
                }
                id
            })
            .collect()
    }

    #[cfg(feature = "serde")]
    fn default_triggers() -> Vec<Trigger> {
        vec![Trigger::Manual]
    }

    /// Does it start on `trigger`? A run by hand is always possible.
    pub fn starts_on(&self, trigger: Trigger) -> bool {
        trigger == Trigger::Manual || self.triggers.contains(&trigger)
    }

    /// The file is a pipeline of a version this program reads.
    pub fn validate(&self) -> Result<(), String> {
        if self.format != FORMAT {
            return Err(format!("Das ist kein Prüfablauf: das Format heisst «{}», erwartet ist «{FORMAT}».", self.format));
        }
        if self.version == 0 || self.version > VERSION {
            return Err(format!("Der Prüfablauf hat die Version {}, dieses Programm liest bis {VERSION}.", self.version));
        }
        let mut named = std::collections::HashSet::new();
        for id in self.steps.iter().map(|s| s.id.trim()).filter(|id| !id.is_empty()) {
            if !named.insert(id) {
                return Err(format!("Der Schritt «{id}» kommt zweimal vor."));
            }
        }
        Ok(())
    }
}

/// Where a pipeline, or one of its steps, comes from. A pipeline is put together from the layers, the lowest first:
/// a shipped profile, the company folder, the project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Layer {
    /// the file beside the project
    Project,
    /// the file in the company folder
    Company,
    /// a pipeline that comes with the program
    Profile,
}

/// How many findings of each severity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Counts {
    pub error: u32,
    pub warning: u32,
    pub info: u32,
}

impl Counts {
    pub fn of(found: &[Finding]) -> Counts {
        let mut c = Counts::default();
        for f in found {
            match f.severity {
                Severity::Error => c.error += 1,
                Severity::Warning => c.warning += 1,
                Severity::Info => c.info += 1,
            }
        }
        c
    }

    pub fn total(&self) -> u32 {
        self.error + self.warning + self.info
    }

    pub fn add(&mut self, other: &Counts) {
        self.error += other.error;
        self.warning += other.warning;
        self.info += other.info;
    }
}

/// What became of a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum StepStatus {
    /// it ran; its findings are listed
    Ran,
    /// it was switched off
    Off,
    /// it could not run (nothing open, a check this store does not have): the run is red, as nothing says the step is clean
    NotRun,
}

/// The report of one step.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct StepReport {
    pub name: String,
    pub run: Target,
    pub status: StepStatus,
    /// what the check said besides its findings (nothing to check, the reason it did not run)
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub note: String,
    pub ms: u64,
    /// the findings in the order the run found them, as many as [`KEEP_FINDINGS`]
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub found: Vec<Finding>,
    /// all findings of the step, also those not kept
    pub counts: Counts,
}

/// The report of one run.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Report {
    pub pipeline: String,
    pub layer: Layer,
    pub trigger: Trigger,
    /// seconds since 1970
    pub at: u64,
    pub ms: u64,
    pub gate: Gate,
    pub red: bool,
    pub counts: Counts,
    pub steps: Vec<StepReport>,
    /// the reason a red gate was passed anyway; none = nothing was overridden
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub overridden: Option<String>,
}

impl Report {
    /// The gate applied to the steps: red when the findings say so or a step did not run.
    pub fn judge(gate: Gate, steps: &[StepReport]) -> (Counts, bool) {
        let mut counts = Counts::default();
        for s in steps {
            counts.add(&s.counts);
        }
        (counts, gate.is_red(&counts) || steps.iter().any(|s| s.status == StepStatus::NotRun))
    }

    /// The findings of all steps, in the order of the steps.
    pub fn findings(&self) -> impl Iterator<Item = &Finding> {
        self.steps.iter().flat_map(|s| s.found.iter())
    }
}

/// The runs a project keeps, the newest last.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CheckHistory {
    pub runs: Vec<Report>,
}

impl CheckHistory {
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    /// Adds a run; the oldest ones beyond [`KEEP_RUNS`] go.
    pub fn push(&mut self, report: Report) {
        self.runs.push(report);
        let over = self.runs.len().saturating_sub(KEEP_RUNS);
        self.runs.drain(..over);
    }

    pub fn last(&self) -> Option<&Report> {
        self.runs.last()
    }
}

#[cfg(test)]
#[path = "pipeline_tests.rs"]
mod tests;
