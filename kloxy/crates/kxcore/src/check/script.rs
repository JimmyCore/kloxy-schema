//! Company checks run in the bounded script engine with a read-only SDK surface.
use crate::base::script_file::{file, read};
use crate::workspace::Document;
use kxmodel::norm::{Finding, RuleId, Severity};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Issue {
    page: i64,
    text: String,
    severity: Option<Severity>,
}

impl Document {
    pub(super) fn script_findings(&self, name: &str) -> Result<Vec<Finding>, String> {
        let folder = self.pipeline_dirs().company.join("Automationen");
        if folder.is_symlink() {
            return Err("Keine Verknüpfung als Automationsordner verwenden.".into());
        }
        let code = read(&file(&folder, name, "ts")?)?;
        let sheets = self.book().ok_or("Kein Schema geöffnet.")?.sheets();
        let limits = kxscript::Limits { time: std::time::Duration::from_secs(2), calls: 32, ..Default::default() };
        let output = kxscript::host::application(&code, "declare const kx:{list_pages():{page:number,title:string}[]};", &["list_pages"], &limits, |tool, _| match tool {
            "list_pages" => Ok(serde_json::Value::Array(sheets.iter().map(|p| json!({"page":p.number,"title":p.title})).collect())),
            _ => Err("Unbekannte Prüffunktion.".into()),
        })
        .map_err(|e| format!("Prüfskript {name}: {e}"))?;
        let issues: Vec<Issue> = serde_json::from_value(output.value).map_err(|e| format!("Ungültige Befundliste von {name}: {e}"))?;
        let pages: std::collections::HashSet<_> = sheets.iter().map(|s| s.number).collect();
        issues
            .into_iter()
            .map(|issue| {
                if !pages.contains(&issue.page) || issue.text.trim().is_empty() {
                    return Err(format!("Ungültiges Blatt oder leerer Befund in {name}."));
                }
                let finding = Finding::new(RuleId::CompanyScript, issue.page, vec![], None, issue.text);
                Ok(finding.with_severity(issue.severity.unwrap_or(Severity::Error)))
            })
            .collect()
    }
}
