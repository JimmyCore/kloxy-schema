//! Running a check pipeline on the open project. The steps run the rules of the catalogue through `run_group`, so a
//! project of either store gives the same report. A run is kept with the project: in `checks.json` of a kloxy
//! project, in the project file beside an EWF project.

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

/// The pipeline file to use: the one beside the project, otherwise the one in the company folder.
pub fn locate(project_dir: Option<&Path>, company_dir: &Path) -> Option<(Layer, PathBuf)> {
    let project = project_dir.map(|d| d.join(FILE)).filter(|p| p.is_file()).map(|p| (Layer::Project, p));
    project.or_else(|| Some(company_dir.join(FILE)).filter(|p| p.is_file()).map(|p| (Layer::Company, p)))
}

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
            (Some(t), ..) => Some(kxsdk::files::companion_dir(&t.ewf)),
            (None, Some(k), _) => Some(k.folder.dir().to_path_buf()),
            (None, None, Some(p)) => Some(kxsdk::files::companion_dir(p)),
            _ => None,
        }
    }

    /// The pipeline of the project: its own file first, then the company folder's; `None` when there is none.
    pub fn pipeline(&self) -> Result<Option<(Layer, Pipeline)>, String> {
        let Some((layer, path)) = locate(self.pipeline_dir().as_deref(), &crate::docs::projdata::company_dir()) else { return Ok(None) };
        Ok(Some((layer, read(&path)?)))
    }

    /// The runs kept with the project, the newest last.
    pub fn check_runs(&self) -> &[Report] {
        match (&self.kloxy, &self.kp) {
            (Some(k), _) => &k.checks().runs,
            (None, Some(kp)) => &kp.checks.runs,
            _ => &[],
        }
    }

    /// Keeps a run with the project; the project counts as unsaved until it is written.
    fn keep_run(&mut self, report: Report) {
        if self.session.is_some() {
            if let Some(kp) = self.ensure_kp() {
                kp.checks.push(report);
                self.kp_changed();
            }
        } else if let Some(k) = self.kloxy.as_mut() {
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
            let mut report = if step.enabled { self.run_step(step, &mut ran) } else { StepReport { status: StepStatus::Off, ..empty_step(step) } };
            report.ms = at.elapsed().as_millis() as u64;
            steps.push(report);
        }
        let (counts, red) = Report::judge(pipeline.gate, &steps);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        Report { pipeline: pipeline.name.clone(), layer, trigger, at: now, ms: start.elapsed().as_millis() as u64, gate: pipeline.gate, red, counts, steps }
    }

    fn run_step(&mut self, step: &Step, ran: &mut HashMap<Group, Result<crate::check::catalogue::Run, String>>) -> StepReport {
        let group = step.run.group();
        match ran.entry(group).or_insert_with(|| self.run_group(group)) {
            Ok(run) => {
                let all = step.select(&run.findings);
                let counts = Counts::of(&all);
                let found = all.into_iter().take(KEEP_FINDINGS).collect();
                StepReport { status: StepStatus::Ran, note: run.note.clone(), found, counts, ..empty_step(step) }
            }
            Err(e) => StepReport { status: StepStatus::NotRun, note: e.clone(), ..empty_step(step) },
        }
    }

    /// Runs the pipeline of the project when it starts on `trigger` and keeps the report. `None`: there is no pipeline or
    /// it does not start on the trigger. A pipeline file that cannot be read is an error.
    pub fn run_triggered(&mut self, trigger: Trigger) -> Option<Result<Report, String>> {
        let (layer, pipeline) = match self.pipeline() {
            Ok(Some(found)) => found,
            Ok(None) => return None,
            Err(e) => return Some(Err(e)),
        };
        if !pipeline.starts_on(trigger) {
            return None;
        }
        let report = self.run_pipeline(&pipeline, layer, trigger);
        self.keep_run(report.clone());
        Some(Ok(report))
    }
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
