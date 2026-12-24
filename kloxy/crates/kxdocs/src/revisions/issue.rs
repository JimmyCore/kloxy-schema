//! Reconcile the released files with the separately stored revision, never the live drawing.
pub mod ede;
use super::Revision;
use kxmodel::pipeline::{Report, StepStatus, Trigger};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Debug, PartialEq)]
pub enum Evidence {
    Legacy,
    Exception,
    Checked,
}

fn row_digest(revision: &str, kind: &str, index: usize, source: &crate::lists::RowRef, record: &str) -> Result<String, String> {
    let encoded = serde_json::to_vec(&(revision, kind, index, source, record)).map_err(|e| e.to_string())?;
    Ok(crate::versions::digest(&encoded))
}

/// Bind ordered source identities to the projected cells before serialising the complete file.
pub fn list_evidence(revision: &str, kind: &str, data: &crate::lists::ListData) -> Result<Value, String> {
    if data.rows.len() != data.refs.len() {
        return Err(format!("Quellen fehlen für {kind}"));
    }
    let rows = data.rows.iter().zip(&data.refs).enumerate().map(|(index, (row, source))| row_digest(revision, kind, index, source, &crate::lists::csv_record(row))).collect::<Result<Vec<_>, _>>()?;
    Ok(serde_json::json!({"kind":kind,"rows":rows.len(),"references":data.refs,"records":rows,"header":crate::lists::csv_record(&data.headers)}))
}

/// Verify an exported list against its ordered source references and revision.
pub fn verify_rows(revision: &str, kind: &str, table: &Value, csv: &str) -> Result<(), String> {
    let refs = table["references"].as_array().ok_or("Quellen fehlen")?;
    let records = table["records"].as_array().ok_or("Zeilenbelege fehlen")?;
    let mut lines = csv.strip_prefix('\u{feff}').ok_or("CSV-Kennung fehlt")?.split_terminator("\r\n");
    if table["kind"] != kind || table["rows"] != refs.len() || records.len() != refs.len() || lines.next() != table["header"].as_str() {
        return Err(format!("Spalten oder Zeilenbelege stimmen nicht für {kind}"));
    }
    for (index, (source, expected)) in refs.iter().zip(records).enumerate() {
        let reference = crate::lists::RowRef::deserialize(source).map_err(|e| e.to_string())?;
        let line = lines.next().ok_or("Zeile fehlt")?;
        if serde_json::to_value(&reference).map_err(|e| e.to_string())? != *source || *expected != row_digest(revision, kind, index, &reference, line)? {
            return Err(format!("{kind} · Zeile {} passt nicht zur Quelle", index + 1));
        }
    }
    if lines.next().is_some() {
        return Err("Zusätzliche Zeile".into());
    }
    Ok(())
}

pub fn change_record(revision: &Revision) -> Value {
    serde_json::json!({"revision":revision.id,"index":revision.index,"changes":revision.changes})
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
    let current = manifest["format"] == 5;
    let traced = current || manifest["format"] == 4;
    if !traced && manifest["format"] != 2 && manifest["format"] != 3 {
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
        if traced || manifest["format"] == 3 {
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
        if traced {
            verify_rows(&revision.id, kind, table, &csv)?;
        }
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
    if traced || manifest["format"] == 3 {
        verify_scope(&manifest, &names, pages.len())?;
    }
    if current {
        if !manifest["plants"].is_null() {
            let rows: Vec<ede::Point> = serde_json::from_value(manifest["ede"].clone()).map_err(|_| "EDE-Quellen fehlen.")?;
            ede::reconcile(&rows, &archive.text("EDE.csv")?.ok_or("EDE fehlt.")?, &archive.text("EDE-Offen.csv")?.ok_or("Offene EDE-Punkte fehlen.")?)?;
        }
        let raw = archive.text("Aenderungen.json")?.ok_or("Änderungsnachweis fehlt.")?;
        if serde_json::from_str::<Value>(&raw).ok().as_ref() != Some(&change_record(revision)) {
            return Err("Änderungsnachweis stimmt nicht mit der Revision überein.".into());
        }
    }
    Ok(if exception {
        Evidence::Exception
    } else if !traced {
        Evidence::Legacy
    } else {
        Evidence::Checked
    })
}

fn verify_scope(manifest: &Value, names: &BTreeSet<&str>, pages: usize) -> Result<(), String> {
    // Six mandatory files, the manifest itself and one drawing per recorded sheet.
    let mut count = 7 + pages + usize::from(manifest["format"] == 5);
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
