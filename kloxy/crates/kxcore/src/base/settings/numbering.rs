//! Bind the numbering rule to the company standard, the linked project and both schematic stores.

use super::resolver::{resolve, CompanyValue, ResolvedValue};
use super::CHOICES;
use crate::commands::CommandOut;
use crate::out::no;
use crate::workspace::{Document, Workspace};
use kxmodel::placing::TerminalInsert;
use kxsdk::standard::drawing::Standard;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
pub struct TerminalNumbering {
    pub effective: ResolvedValue<TerminalInsert>,
    pub project: Option<PathBuf>,
}

impl Document {
    /// Stable across reopening the same project through a short Windows path or its full name.
    fn numbering_project_file(&self) -> Option<PathBuf> {
        let file = &self.project.as_ref()?.file;
        Some(file.canonicalize().unwrap_or_else(|_| file.clone()))
    }

    fn resolved_numbering(&self, standard: Option<&Standard>) -> ResolvedValue<TerminalInsert> {
        let company = standard.and_then(|s| {
            let value = s.terminal_insert.or_else(|| s.terminal_insert_locked.then_some(CHOICES.terminal_insert.default))?;
            Some(CompanyValue { value, locked: s.terminal_insert_locked })
        });
        let project = self.project.as_ref().and_then(|link| link.project.head().terminal_insert);
        resolve(CHOICES.terminal_insert.default, company, project)
    }

    pub(crate) fn apply_numbering(&mut self, standard: Option<&Standard>) -> ResolvedValue<TerminalInsert> {
        let rule = self.resolved_numbering(standard);
        if let Some(s) = self.session.as_mut() {
            s.terminal_insert = rule.value;
        }
        if let Some(k) = self.kloxy.as_mut() {
            k.terminal_insert = rule.value;
        }
        rule
    }

    /// Read the current company policy before displaying or editing the project setting.
    pub fn terminal_numbering(&mut self) -> Result<TerminalNumbering, String> {
        let standard = Standard::try_load(&super::company_dir()).map_err(|e| format!("Der Firmenstandard ist nicht lesbar: {e}"))?;
        let effective = self.apply_numbering(standard.as_ref());
        Ok(TerminalNumbering { effective, project: self.numbering_project_file() })
    }

    pub(crate) fn refresh_numbering(&mut self) {
        if let Err(error) = self.terminal_numbering() {
            self.notes.push(error);
        }
    }
}

impl Workspace {
    pub fn set_terminal_numbering(&mut self, file: &Path, value: Option<TerminalInsert>) -> CommandOut {
        let standard = match Standard::try_load(&super::company_dir()) {
            Ok(standard) => standard,
            Err(e) => return no(self, format!("Der Firmenstandard ist nicht lesbar: {e}")),
        };
        let rule = self.doc.apply_numbering(standard.as_ref());
        if self.doc.numbering_project_file().as_deref() != Some(file) {
            return no(self, "Das angezeigte Projekt ist nicht mehr geöffnet.");
        }
        if rule.locked {
            return no(self, "Die Klemmennummerierung ist im Firmenstandard gesperrt.");
        }
        let out = self.project_change(|project| {
            let mut head = project.head().clone();
            if head.terminal_insert == value {
                return Ok((vec![], "Klemmennummerierung bereits eingestellt.".into()));
            }
            head.terminal_insert = value;
            let change = project.apply(&kxproject::Edit::SetHead(head)).map_err(|e| e.to_string())?;
            Ok((vec![change.delta], "Klemmennummerierung für neue Klemmen übernommen.".into()))
        });
        self.doc.apply_numbering(standard.as_ref());
        out
    }
}
