//! The own project articles and data points of a schematic when it joins a project: taken into the project file in the
//! step that joins it; a data point the project file holds differently stays with the schematic and is shown with the
//! deviations until the drafter chooses.

use crate::commands::CommandOut;
use crate::docs::engineering::own_text;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxproject::{DataPoint, Delta, Edit, Object, Project};
use kxsdk::api::project::solution::Choice;
use serde::Serialize;

/// An own data point the project file holds differently, for the dialog.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct OwnPointRow {
    /// its key (`H12.PU001.S01`), sent back unchanged with the choice
    pub key: String,
    /// what the schematic has
    pub schematic: String,
    /// what the project file has; `None`: it has no such data point (any more)
    pub project: Option<String>,
}

impl Document {
    /// Takes the own objects into the project file the schematic has just joined, inside the step that joined it: the
    /// project file gets them, the store keeps the data points that differ. Gives the changes of the project file and a
    /// note for the user; nothing without own objects.
    pub(crate) fn take_own_objects(&mut self, page: i64) -> Result<(Vec<Delta>, String), String> {
        if self.kloxy.is_none() {
            return Ok((Vec::new(), String::new()));
        }
        let own = self.own_objects()?;
        if own.planning().empty() && own.objects().articles.is_empty() && own.objects().data_points.is_empty() {
            return Ok((Vec::new(), String::new()));
        }
        let link = self.project.as_ref().ok_or("Das Schema gehört zu keinem Projekt.")?;
        let mut project = link.project.clone();
        let taken = project.take_objects(&own, link.schematic).map_err(|e| format!("Die Projektartikel und Datenpunkte des Schemas passen nicht ins Projekt: {e}"))?;
        let left = own_text(&taken.left);
        let waiting = taken.left.objects().data_points.len();
        self.edit_kloxy(page, true, |k| Ok(k.set_own_objects(left))).map_err(|e| e.to_string())?;
        if let Some(l) = self.project.as_mut() {
            l.project = project;
        }
        let mut parts = Vec::new();
        if !own.planning().empty() {
            parts.push("Anlagenplanung".into());
        }
        if taken.articles > 0 {
            parts.push(format!("{} Projektartikel", taken.articles));
        }
        if taken.points + taken.same > 0 {
            parts.push(format!("{} Datenpunkte", taken.points + taken.same));
        }
        let mut note = if parts.is_empty() { String::new() } else { format!("Ins Projekt übernommen: {}.", parts.join(", ")) };
        if waiting > 0 {
            note = format!("{note} {waiting} Datenpunkte stehen im Projekt anders: bitte wählen.").trim().to_string();
        }
        Ok((taken.deltas, note))
    }

    /// The own data points of a schematic in a project that wait for a choice.
    pub(crate) fn own_point_rows(&self) -> Vec<OwnPointRow> {
        let (Some(link), Ok(own)) = (self.project.as_ref(), self.own_objects()) else { return Vec::new() };
        let t = own.objects();
        let mut out: Vec<OwnPointRow> = t
            .data_points
            .iter()
            .map(|(_, d)| {
                let code = t.plants.get(d.plant).map(|p| p.code.clone()).unwrap_or_default();
                let there = project_point(&link.project, link.schematic, &code, d).map(|(_, x)| summary(x));
                OwnPointRow { key: d.key(&code), schematic: summary(d), project: there }
            })
            .collect();
        out.sort_by(|a, b| a.key.cmp(&b.key));
        out
    }
}

impl Workspace {
    /// Carries out the drafter's choice for an own data point that differs from the project file: into the project (it
    /// replaces the project's, or is added), keep the project's (the own one goes), or later. One undo step.
    pub fn project_own_resolve(&mut self, key: &str, choice: Choice) -> CommandOut {
        if let Some(e) = self.project_guard() {
            return e;
        }
        if choice == Choice::Later {
            return out(self, true, "Später entscheiden.", vec![]);
        }
        match self.doc.own_resolve(key, choice) {
            Ok(m) => out(self, true, m, vec![]),
            Err(e) => out(self, false, e, vec![]),
        }
    }
}

impl Document {
    fn own_resolve(&mut self, key: &str, choice: Choice) -> Result<String, String> {
        let link = self.project.as_ref().ok_or("Das Schema gehört zu keinem Projekt.")?;
        let mut own = self.own_objects()?;
        let t = own.objects();
        let code_of = |d: &DataPoint| t.plants.get(d.plant).map(|p| p.code.clone()).unwrap_or_default();
        let (id, d) = t.data_points.iter().find(|(_, d)| d.key(&code_of(d)) == key).map(|(id, d)| (id, d.clone())).ok_or_else(|| format!("{key} wartet nicht mehr auf eine Wahl."))?;
        let code = code_of(&d);
        own.apply(&Edit::Remove(id.into())).map_err(|e| e.to_string())?;
        let left = own_text(&own);
        let page = self.page_nums().first().copied().unwrap_or(1);
        if choice == Choice::UseProject {
            self.edit_kloxy(page, false, |k| Ok(k.set_own_objects(left))).map_err(|e| e.to_string())?;
            return Ok(format!("{key}: die Angaben des Projekts gelten."));
        }
        let mut project = link.project.clone();
        let plant = project.plant_of(&code, Some(link.schematic)).ok_or_else(|| format!("Die Anlage ={code} steht nicht mehr im Projekt."))?;
        let mine = DataPoint { plant, ..d };
        let edit = match project_point(&project, link.schematic, &code, &mine) {
            Some((there, _)) => Edit::Set(there.into(), Object::DataPoint(mine)),
            None => Edit::Add(Object::DataPoint(mine)),
        };
        let delta = project.apply(&edit).map_err(|e| e.to_string())?.delta;
        self.edit_kloxy(page, false, |k| Ok(k.set_own_objects(left))).map_err(|e| e.to_string())?;
        self.install_project(project, vec![delta], true)?;
        Ok(format!("{key}: die Angaben des Schemas stehen jetzt im Projekt."))
    }
}

/// The data point of the project file with the key of `d` in the plant `code` the schematic sees.
fn project_point<'a>(p: &'a Project, schematic: kxproject::Id<kxproject::Schematic>, code: &str, d: &DataPoint) -> Option<(kxproject::Id<DataPoint>, &'a DataPoint)> {
    let plant = p.plant_of(code, Some(schematic))?;
    let key = d.key(code);
    p.objects().data_points.iter().find(|(_, x)| x.plant == plant && x.key(code) == key)
}

/// What a data point says besides its key, for comparing two of them.
fn summary(d: &DataPoint) -> String {
    let bacnet = match (d.bacnet, d.bacnet_instance) {
        (kxproject::BacnetObject::None, _) => String::new(),
        (b, 0) => b.label().to_string(),
        (b, n) => format!("{} {n}", b.label()),
    };
    let alarm = if d.alarm_class.trim().is_empty() { String::new() } else { format!("Alarmklasse {}", d.alarm_class.trim()) };
    let parts = [d.function.label().to_string(), d.io.label().to_string(), d.text.trim().to_string(), d.signal.trim().to_string(), alarm, bacnet];
    parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
}
