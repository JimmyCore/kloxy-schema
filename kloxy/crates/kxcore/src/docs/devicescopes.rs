//! A device keeps its exceptions in the scope split of its plant when its tag changes: whoever renames a device
//! (by hand, by the path rule, or in a list) does not lose who wires it.

use crate::workspace::Workspace;
use kxmodel::DeviceId;
use kxproject::{Edit, Object};
use std::collections::HashMap;

/// The plant code and tag of every device as the last look at the schematic saw them.
pub(crate) struct SeenTags {
    gen: u64,
    navs: u64,
    tags: HashMap<DeviceId, (String, String)>,
}

fn clean(s: &str) -> String {
    s.trim().trim_matches(|c| c == '=' || c == '-').trim().to_string()
}

impl Workspace {
    /// Renames the exceptions of the devices whose tag changed since the last look, in the step of the change.
    /// Undo and redo bring the old and the new tags themselves, so a look after them only takes note.
    pub(crate) fn follow_device_scopes(&mut self) {
        if self.doc.project.is_none() || self.doc.proposal.is_open() {
            self.doc.seen_tags = None;
            return;
        }
        if self.doc.seen_tags.as_ref().is_some_and(|s| s.gen == self.doc.gen) {
            return;
        }
        let Some(book) = self.doc.book() else { return };
        let now: HashMap<DeviceId, (String, String)> = book.devices().devices().iter().map(|d| (d.id, (clean(&d.plant), clean(&d.tag)))).collect();
        let (gen, navs) = (self.doc.gen, self.doc.navs);
        let before = self.doc.seen_tags.replace(SeenTags { gen, navs, tags: now.clone() });
        let Some(before) = before.filter(|b| b.navs == navs) else { return };
        let mut renames: Vec<(String, String, String)> = Vec::new();
        for (id, (plant, tag)) in &now {
            if let Some((old_plant, old_tag)) = before.tags.get(id) {
                if old_plant == plant && old_tag != tag && !old_tag.is_empty() && !tag.is_empty() {
                    renames.push((plant.clone(), old_tag.clone(), tag.clone()));
                }
            }
        }
        if renames.is_empty() {
            return;
        }
        let Some((mut project, open)) = self.doc.project.as_ref().map(|l| (l.project.clone(), l.schematic)) else { return };
        let mut deltas = Vec::new();
        // only the plants this schematic draws: another schematic's plant of the same code keeps its devices
        let plants: Vec<_> = project.objects().plants.iter().filter(|(_, p)| p.belongs_to(Some(open))).map(|(id, p)| (id, p.clone())).collect();
        for (id, mut plant) in plants {
            let mut moved = false;
            for (code, old, new) in &renames {
                if *code != plant.code || plant.devices.iter().any(|d| d.tag == *new) {
                    continue;
                }
                if let Some(d) = plant.devices.iter_mut().find(|d| d.tag == *old) {
                    d.tag = new.clone();
                    moved = true;
                }
            }
            if moved {
                if let Ok(a) = project.apply(&Edit::Set(id.into(), Object::Plant(plant))) {
                    deltas.push(a.delta);
                }
            }
        }
        if deltas.is_empty() {
            return;
        }
        if let Some(link) = self.doc.project.as_mut() {
            link.project = project;
        }
        if let Err(e) = self.doc.save_project() {
            self.doc.notes.push(e);
        }
        self.doc.record_project(deltas);
    }
}
