//! Running a check pipeline on the open project. The steps run the rules of the catalogue through `run_group`, so a
//! project of either store gives the same report. A run is kept with the project: in `checks.json` of a kloxy
//! project, in the project file beside an EWF project.

use crate::check::layers::{self, Dirs, PipelineView};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxmodel::norm::Group;
use kxmodel::pipeline::{Counts, Layer, Pipeline, Report, Step, StepReport, StepStatus, Trigger, KEEP_FINDINGS};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// The name of a pipeline file, beside the project and in the company folder.
pub const FILE: &str = "pipeline.json";

/// Reads a pipeline file; the message names the file and, for a fault in the text, the place.
pub fn read(path: &Path) -> Result<Pipeline, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let bytes = kxkxp::io::read_limited(path).map_err(|e| format!("{name}: {e}"))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{name}: keine gültige Textdatei (UTF-8)."))?;
    kxkxp::io::check_text(&text, "Pipeline-Datei").map_err(|e| format!("{name}: {e}"))?;
    let pipeline: Pipeline = serde_json::from_str(&text).map_err(|e| format!("{name}, Zeile {}: {e}", e.line()))?;
    pipeline.validate().map_err(|e| format!("{name}: {e}"))?;
    Ok(pipeline)
}

/// The JSON schema of the pipeline file, generated from the types.
pub fn schema() -> String {
    let mut out = serde_json::to_string_pretty(&schemars::schema_for!(Pipeline)).expect("schema serializes");
    out.push('\n');
    out
}

/// The last check result as the status bar shows it: the result and the counts, without the findings.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct CheckState {
    pub pipeline: String,
    pub trigger: Trigger,
    pub red: bool,
    /// the reason a red gate was passed; none = nothing overridden
    pub overridden: Option<String>,
    pub counts: Counts,
    /// seconds since 1970
    pub at: u64,
}

/// What a report says in one sentence.
pub fn summary(r: &Report) -> String {
    let c = &r.counts;
    let result = if r.red { "rot" } else { "grün" };
    let mut s = format!("Prüfablauf «{}»: {result}, {} Fehler, {} Warnungen, {} Hinweise.", r.pipeline, c.error, c.warning, c.info);
    for step in r.steps.iter().filter(|s| s.status == StepStatus::NotRun) {
        s.push_str(&format!(" «{}» lief nicht: {}", step.name, step.note));
    }
    s
}

impl Document {
    /// The folder the project's own pipeline file lies in: the project folder of a kloxy schematic, `<Name>.kx/` beside an
    /// EWF project and for the twin of one, so the twin and the EWF project use the same file.
    pub fn pipeline_dir(&self) -> Option<PathBuf> {
        match (&self.twin, &self.kloxy, &self.path) {
            (Some(t), ..) => Some(kxsdk::api::files::companion_dir(&t.ewf)),
            (None, Some(k), _) => Some(k.folder.dir().to_path_buf()),
            (None, None, Some(p)) => Some(kxsdk::api::files::companion_dir(p)),
            _ => None,
        }
    }

    /// Where the files of the layers lie for this project.
    pub fn pipeline_dirs(&self) -> Dirs {
        Dirs { project: self.pipeline_dir(), company: crate::docs::projdata::company_dir() }
    }

    /// The pipeline of the project: the profile, the company file and the project file put together, with the topmost
    /// layer that has a file; `None` when neither the company nor the project has a file.
    pub fn pipeline(&self) -> Result<Option<(Layer, Pipeline)>, String> {
        let resolved = layers::resolve_all(&layers::load(&self.pipeline_dirs())?)?;
        Ok(resolved.and_then(|r| r.top.map(|top| (top, r.pipeline()))))
    }

    /// The pipeline of one layer for the editor.
    pub fn pipeline_view(&self, scope: Layer) -> Result<PipelineView, String> {
        layers::view(&self.pipeline_dirs(), scope)
    }

    /// Runs the pipeline of one layer over the open project as a trial: the steps are those of the files as they lie on
    /// disk, the report is returned and neither kept with the project nor counted as a change of it.
    pub fn pipeline_trial(&mut self, scope: Layer) -> Result<Report, String> {
        if !self.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        let resolved = layers::resolve_to(&layers::load(&self.pipeline_dirs())?, scope)?;
        Ok(self.run_pipeline(&resolved.pipeline(), scope, Trigger::Manual))
    }

    /// The runs kept with the project, the newest last.
    pub fn check_runs(&self) -> &[Report] {
        match &self.kloxy {
            Some(k) => &k.checks().runs,
            None => &[],
        }
    }

    /// The newest run kept with the project, for the status bar; `None` before the first run.
    pub fn check_state(&self) -> Option<CheckState> {
        self.check_runs().last().map(|r| CheckState { pipeline: r.pipeline.clone(), trigger: r.trigger, red: r.red, overridden: r.overridden.clone(), counts: r.counts, at: r.at })
    }

    /// Keeps a run with the project; the project counts as unsaved until it is written.
    fn keep_run(&mut self, report: Report) {
        if let Some(k) = self.kloxy.as_mut() {
            k.record_check(report);
            self.kloxy_changed();
        }
    }

    /// Runs the steps of `pipeline` over the open project and returns the report; nothing is kept. A group that several
    /// steps ask for runs once.
    pub fn run_pipeline(&mut self, pipeline: &Pipeline, layer: Layer, trigger: Trigger) -> Report {
        let start = Instant::now();
        let mut ran: HashMap<Group, Result<crate::check::catalogue::Run, String>> = HashMap::new();
        let mut steps = Vec::with_capacity(pipeline.steps.len());
        for step in &pipeline.steps {
            let at = Instant::now();
            let mut report = if step.enabled { self.run_step(step, &pipeline.profile, &mut ran) } else { StepReport { status: StepStatus::Off, ..empty_step(step) } };
            report.ms = at.elapsed().as_millis() as u64;
            steps.push(report);
        }
        let (counts, red) = Report::judge(pipeline.gate, &steps);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        Report { pipeline: pipeline.name.clone(), layer, trigger, at: now, ms: start.elapsed().as_millis() as u64, gate: pipeline.gate, red, counts, steps, overridden: None }
    }

    fn run_step(&mut self, step: &Step, profile: &str, ran: &mut HashMap<Group, Result<crate::check::catalogue::Run, String>>) -> StepReport {
        if step.run == kxmodel::pipeline::Target::Rule(kxmodel::norm::RuleId::CompanyScript) {
            return match self.script_findings(&step.name) {
                Ok(findings) => completed_step(step, &findings, String::new()),
                Err(note) => StepReport { status: StepStatus::NotRun, note, ..empty_step(step) },
            };
        }
        let group = step.run.group();
        match ran.entry(group).or_insert_with(|| if group == Group::Texts { self.texts_run(profile) } else { self.run_group(group) }) {
            Ok(run) => completed_step(step, &run.findings, run.note.clone()),
            Err(e) => StepReport { status: StepStatus::NotRun, note: e.clone(), ..empty_step(step) },
        }
    }

    /// Runs the pipeline of the project when it starts on `trigger` and keeps the report. `None`: there is no pipeline or
    /// it does not start on the trigger. A pipeline file that cannot be read is an error.
    pub fn run_triggered(&mut self, trigger: Trigger) -> Option<Result<Report, String>> {
        self.run_triggered_with(trigger, None)
    }

    /// [`Document::run_triggered`] with the reason a red gate is passed: the kept report carries it.
    fn run_triggered_with(&mut self, trigger: Trigger, reason: Option<&str>) -> Option<Result<Report, String>> {
        let (layer, pipeline) = match self.pipeline() {
            Ok(Some(found)) => found,
            Ok(None) => return None,
            Err(e) => return Some(Err(e)),
        };
        if !pipeline.starts_on(trigger) {
            return None;
        }
        let mut report = self.run_pipeline(&pipeline, layer, trigger);
        if report.red && trigger.is_gate() {
            report.overridden = reason.map(str::trim).filter(|r| !r.is_empty()).map(str::to_string);
        }
        self.keep_run(report.clone());
        Some(Ok(report))
    }

    /// The gate in front of a step that hands the project on (`trigger` is [`Trigger::Pdf`], `Print`, `Release` or
    /// `WriteBack`). Runs the pipeline when it lists the trigger, keeps the report and lets the step go when the run is
    /// green or `reason` says why a red run is passed; the report then carries the reason. `Ok(None)`: no pipeline
    /// guards this step. The error of a red run starts with [`GATE_MARK`], so the UI can ask for a reason.
    pub fn check_gate(&mut self, trigger: Trigger, reason: Option<&str>) -> Result<Option<Report>, String> {
        match self.run_triggered_with(trigger, reason) {
            None => Ok(None),
            Some(Err(e)) => Err(format!("Der Prüfablauf lief nicht: {e}")),
            Some(Ok(r)) if r.red && r.overridden.is_none() => Err(format!("{GATE_MARK}Das Prüftor vor {} ist rot. {} Mit einer Begründung geht es trotzdem weiter.", trigger.what(), summary(&r))),
            Some(Ok(r)) => Ok(Some(r)),
        }
    }
}

/// The start of the message of a red gate; the rest is the text for the planner.
pub const GATE_MARK: &str = "[Prüftor] ";

/// A message without the mark of a gate.
pub fn plain_message(message: &str) -> &str {
    message.strip_prefix(GATE_MARK).unwrap_or(message)
}

fn completed_step(step: &Step, findings: &[kxmodel::norm::Finding], note: String) -> StepReport {
    let all = step.matching(findings);
    let counts = Counts::of(&all);
    let found = all.into_iter().take(KEEP_FINDINGS).collect();
    StepReport { status: StepStatus::Ran, note, found, counts, ..empty_step(step) }
}
fn empty_step(step: &Step) -> StepReport {
    StepReport { name: step.label(), run: step.run, status: StepStatus::Ran, note: String::new(), ms: 0, found: Vec::new(), counts: Counts::default() }
}

impl Workspace {
    /// Saving runs the pipeline that starts on saving and keeps its report, so the report is written with the project.
    /// What it finds never stops the save; the notes of the save tell the result.
    pub(crate) fn run_pipeline_on_save(&mut self) {
        let note = match self.doc.run_triggered(Trigger::Save) {
            None => return,
            Some(Ok(report)) => summary(&report),
            Some(Err(e)) => format!("Der Prüfablauf lief nicht: {e}"),
        };
        self.doc.notes.push(note);
    }
}

/// `check.pipeline`: runs the pipeline of the project by hand and keeps its report with the project.
pub fn check_pipeline_cmd(w: &mut Workspace) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    match w.doc.run_triggered(Trigger::Manual) {
        None => out(w, false, format!("Kein Prüfablauf: weder beim Projekt noch im Firmenordner liegt eine Datei {FILE}."), vec![]),
        Some(Err(e)) => out(w, false, format!("Der Prüfablauf lief nicht: {e}"), vec![]),
        Some(Ok(report)) => out(w, true, summary(&report), vec![]),
    }
}
