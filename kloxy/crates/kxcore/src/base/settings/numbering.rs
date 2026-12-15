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
    /// The file the project's value belongs to: the project file the schematic is part of, else the schematic itself.
    /// Stable across reopening through a short Windows path or its full name.
    fn numbering_project_file(&self) -> Option<PathBuf> {
        let file = match &self.project {
            Some(link) => &link.file,
            None => self.path.as_ref().filter(|_| self.keeps_settings())?,
        };
        Some(file.canonicalize().unwrap_or_else(|_| file.clone()))
    }

    /// The value a project file written earlier keeps in its head.
    fn numbering_head_value(&self) -> Option<TerminalInsert> {
        self.project.as_ref().and_then(|link| link.project.head().terminal_insert)
    }

    /// The project's own value of the rule: the record of the project settings, else what an older project file keeps.
    pub(crate) fn numbering_project_value(&self) -> Option<TerminalInsert> {
        self.project_setting(NUMBERING_TERMINAL_INSERT.meta.key).and_then(|v| serde_json::from_value(v).ok()).or_else(|| self.numbering_head_value())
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
        // a kloxy schematic reads the rule when it builds the channel texts: what was built with another is dropped
        self.chk.chan = None;
        if let Err(error) = self.terminal_numbering() {
            self.notes.push(error);
        }
    }
}

impl Workspace {
    /// Writes the project's value into the project settings and takes the value of an older project file away, so only
    /// the record decides from now on.
    fn change_numbering_project(&mut self, value: Option<TerminalInsert>) -> CommandOut {
        if self.doc.numbering_project_value() == value {
            return crate::out::out(self, true, "Klemmennummerierung bereits eingestellt.", vec![]);
        }
        let json = value.and_then(|v| serde_json::to_value(v).ok());
        if let Err(e) = self.doc.put_project_setting(NUMBERING_TERMINAL_INSERT.meta.key, json) {
            return no(self, e);
        }
        if self.doc.numbering_head_value().is_some() {
            let out = self.project_change(|project| {
                let mut head = project.head().clone();
                head.terminal_insert = None;
                let change = project.apply(&kxproject::Edit::SetHead(head)).map_err(|e| e.to_string())?;
                Ok((vec![change.delta], String::new()))
            });
            if !out.ok {
                return out;
            }
        }
        self.doc.apply_numbering();
        crate::out::out(self, true, "Klemmennummerierung für neue Klemmen übernommen.", vec![])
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
