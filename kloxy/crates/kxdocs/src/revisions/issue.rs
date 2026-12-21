//! Reconcile the released files with the separately stored revision, never the live drawing.
use super::Revision;
use kxmodel::pipeline::{Report, StepStatus, Trigger};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Debug, PartialEq)]
pub enum Evidence {
    Legacy,
    Exception,
    Checked,
}

pub fn verify(bytes: &[u8], revision: &Revision) -> Result<Evidence, String> {
    let archive = kxcatalog::zip::Archive::open(bytes, "Werkstattpaket")?;
    let text = archive.text("Freigabe.json")?.ok_or("Freigabeprotokoll fehlt")?;
    let manifest: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let mut expected = revision.clone();
    expected.workshop_digest = None;
    if !expected.frozen || manifest["revision"] != serde_json::to_value(&expected).map_err(|e| e.to_string())? {
        return Err("Falsche oder veraltete Freigabe".into());
    }
    if manifest["format"] == 1 {
        return Ok(Evidence::Legacy);
    }
    if manifest["format"] != 2 {
        return Err("Unbekanntes Werkstattformat".into());
    }
    let report = revision.check.as_ref().ok_or("Prüfung fehlt")?;
    let (counts, red) = Report::judge(report.gate, &report.steps);
    if report.trigger != Trigger::Release
        || counts != report.counts
        || report.red != red
        || !report.steps.iter().any(|s| s.status == StepStatus::Ran)
        || report.steps.iter().any(|s| s.status == StepStatus::NotRun)
    {
        return Err("Prüfbericht unvollständig oder widersprüchlich".into());
    }
    let exception = red || report.overridden.is_some();
    if manifest["exception"] != exception || (exception && report.overridden.as_ref().is_none_or(|v| v.trim().is_empty())) {
        return Err("Ausnahme nicht belegt".into());
    }
    let mut names = BTreeSet::from(["Freigabe.json"]);
    for file in manifest["outputs"].as_array().ok_or("Ausgaben fehlen")? {
        let name = file["file"].as_str().ok_or("Dateiname fehlt")?;
        if name.is_empty() || !names.insert(name) || file["revision"] != revision.id {
            return Err(format!("Doppelte oder veraltete Ausgabe {name}"));
        }
        let data = archive.bytes(name)?.ok_or_else(|| format!("Ausgabe fehlt: {name}"))?;
        if file["digest"] != crate::versions::digest(&data) {
            return Err(format!("Ausgabe verändert: {name}"));
        }
    }
    if archive.names().count() != names.len() || archive.names().any(|s| !names.contains(s)) {
        return Err("Unbelegte Ausgaben".into());
    }
    for name in ["Schema.pdf", "Schaltschrank.json", "klemmen.csv", "kabel.csv", "stueck.csv", "datenpunkte.csv"] {
        if !names.contains(name) {
            return Err(format!("Pflichtausgabe fehlt: {name}"));
        }
    }
    let mut pages = BTreeSet::new();
    for page in manifest["sheets"].as_array().ok_or("Blattliste fehlt")? {
        let id = page["id"].as_u64().ok_or("Blatt-ID fehlt")?;
        if !pages.insert(id) || !names.contains(page["file"].as_str().unwrap_or_default()) {
            return Err(format!("Blatt {id} fehlt oder doppelt"));
        }
    }
    if pages.is_empty() {
        return Err("Keine Blätter".into());
    }
    Ok(if exception { Evidence::Exception } else { Evidence::Checked })
}
