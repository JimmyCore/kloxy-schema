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
    if revision.workshop_digest.as_ref().is_some_and(|digest| *digest != crate::versions::digest(bytes)) {
        return Err("Werkstattpaket stimmt nicht mit der Revision überein".into());
    }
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
    if manifest["format"] != 2 && manifest["format"] != 3 {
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
        if manifest["format"] == 3 {
            if name.ends_with(".json") {
                serde_json::from_slice::<Value>(&data).map_err(|_| format!("Ungültiges JSON in {name}"))?;
            }
            if name == "Schema.pdf" && !data.starts_with(b"%PDF-") {
                return Err("Ungültiges Schema-PDF".into());
            }
        }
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
    let mut lists = BTreeSet::from(["klemmen", "kabel", "datenpunkte", "stueck"]);
    for table in manifest["lists"].as_array().ok_or("Listen fehlen")? {
        let kind = table["kind"].as_str().ok_or("Listenart fehlt")?;
        if !lists.remove(kind) {
            return Err(format!("Unbekannte oder doppelte Liste {kind}"));
        }
        let rows = table["references"].as_array().ok_or("Quellen fehlen")?.len();
        let csv = archive.text(&format!("{kind}.csv"))?.ok_or("Liste fehlt")?;
        if table["rows"] != rows || records(&csv) != Some(rows + 1) {
            return Err(format!("Zeilen oder Quellen stimmen nicht für {kind}"));
        }
    }
    if !lists.is_empty() {
        return Err("Unvollständige Listen".into());
    }
    let mut numbers = BTreeSet::new();
    let mut pages = BTreeSet::new();
    for page in manifest["sheets"].as_array().ok_or("Blattliste fehlt")? {
        let id = page["id"].as_u64().ok_or("Blatt-ID fehlt")?;
        let number = page["number"].as_i64().ok_or("Blattnummer fehlt")?;
        let file = format!("Blaetter/{number}.svg");
        if !pages.insert(id) || !numbers.insert(number) || page["file"] != file || !names.contains(file.as_str()) {
            return Err(format!("Blatt {id} fehlt oder doppelt"));
        }
    }
    if pages.is_empty() || names.iter().filter(|n| n.starts_with("Blaetter/")).count() != pages.len() {
        return Err("Keine Blätter".into());
    }
    if manifest["format"] == 3 {
        verify_scope(&manifest, &names, pages.len())?;
    }
    Ok(if exception {
        Evidence::Exception
    } else if manifest["format"] == 2 {
        Evidence::Legacy
    } else {
        Evidence::Checked
    })
}

fn verify_scope(manifest: &Value, names: &BTreeSet<&str>, pages: usize) -> Result<(), String> {
    // Six mandatory files, the manifest itself and one drawing per recorded sheet.
    let mut count = 7 + pages;
    let scope = manifest.get("plants").ok_or("Anlagenumfang fehlt")?;
    if !scope.is_null() {
        for name in ["EDE.csv", "EDE-Offen.csv", "Register.json"] {
            if !names.contains(name) {
                return Err(format!("Projektdatei fehlt: {name}"));
            }
            count += 1;
        }
        let mut ids = BTreeSet::new();
        for plant in scope.as_array().ok_or("Ungültige Anlagenliste")? {
            let id = plant["id"].as_u64().ok_or("Anlagen-ID fehlt")?;
            if !ids.insert(id) || plant["code"].as_str().is_none_or(|c| c.trim().is_empty()) {
                return Err("Unklare Anlagenzuordnung".into());
            }
            for name in ["Funktionen.json", "Pruefungen.json"] {
                let file = format!("Anlagen/{id}/{name}");
                if !names.contains(file.as_str()) {
                    return Err(format!("Anlagennachweis fehlt: {file}"));
                }
                count += 1;
            }
        }
    }
    if names.len() != count {
        return Err("Ausgabe ohne zugehörige Quelle".into());
    }
    Ok(())
}

// Escaped quotes toggle twice. Embedded line breaks inside quoted cells are data.
fn records(csv: &str) -> Option<usize> {
    let mut quoted = false;
    let mut count = 0;
    for b in csv.bytes() {
        match b {
            b'"' => quoted = !quoted,
            b'\n' if !quoted => count += 1,
            _ => {}
        }
    }
    (!quoted && csv.ends_with('\n')).then_some(count)
}
#[test]
fn multiline_records() {
    assert_eq!(records("header\r\n\"a\n\"\"b\"\r\n"), Some(2));
    assert_eq!(records("header\n\"a\n"), None);
}
