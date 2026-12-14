//! The terminal numbering rule as a setting: company standard, project head and both schematic stores.

use super::catalog::NUMBERING_TERMINAL_INSERT;
use super::cx::Cx;
use super::resolver::ResolvedValue;
use crate::commands::CommandOut;
use crate::out::no;
use crate::workspace::{Document, Workspace};
use kxmodel::placing::TerminalInsert;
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

    /// The project's own value of the rule: the head of the project the schematic belongs to.
    pub(crate) fn numbering_project_value(&self) -> Option<TerminalInsert> {
        self.project.as_ref().and_then(|link| link.project.head().terminal_insert)
    }

    /// Resolves the rule and hands it to the open schematic, so what it places from now on follows it.
    pub(crate) fn apply_numbering(&mut self) -> ResolvedValue<TerminalInsert> {
        let rule = NUMBERING_TERMINAL_INSERT.resolve(&Cx::of(self));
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
        if let Some(e) = Cx::of(self).company().error.clone() {
            return Err(e);
        }
        let effective = self.apply_numbering();
        Ok(TerminalNumbering { effective, project: self.numbering_project_file() })
    }

    pub(crate) fn refresh_numbering(&mut self) {
        let rule = super::CHANNELS_AKS.value().rule();
        if let Some(s) = self.session.as_mut() {
            s.set_aks_rule(rule);
        }
        if let Err(error) = self.terminal_numbering() {
            self.notes.push(error);
        }
    }
}

impl Workspace {
    fn change_numbering_project(&mut self, value: Option<TerminalInsert>) -> CommandOut {
        let out = self.project_change(|project| {
            let mut head = project.head().clone();
            if head.terminal_insert == value {
                return Ok((vec![], "Klemmennummerierung bereits eingestellt.".into()));
            }
            head.terminal_insert = value;
            let change = project.apply(&kxproject::Edit::SetHead(head)).map_err(|e| e.to_string())?;
            Ok((vec![change.delta], "Klemmennummerierung für neue Klemmen übernommen.".into()))
        });
        self.doc.apply_numbering();
        out
    }

    /// Sets the rule for the project the open schematic belongs to (`None`: it follows the company).
    pub(crate) fn set_numbering_project_value(&mut self, value: Option<TerminalInsert>) -> Result<String, String> {
        let out = self.change_numbering_project(value);
        if out.ok {
            Ok(out.message)
        } else {
            Err(out.message)
        }
    }

    pub fn set_terminal_numbering(&mut self, file: &Path, value: Option<TerminalInsert>) -> CommandOut {
        let rule = self.doc.apply_numbering();
        if self.doc.numbering_project_file().as_deref() != Some(file) {
            return no(self, "Das angezeigte Projekt ist nicht mehr geöffnet.");
        }
        if rule.locked {
            return no(self, "Die Klemmennummerierung ist im Firmenstandard gesperrt.");
        }
        self.change_numbering_project(value)
    }
}
