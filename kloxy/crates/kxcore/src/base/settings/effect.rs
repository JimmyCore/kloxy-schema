//! What a change of a setting does to the sheets that exist: shown before it is made, then applied as one undo step or
//! left out so that only new work follows the value.
//!
//! The change itself is the one the setting makes anyway (the tag rule, the letter profile); a look at it runs that
//! change and takes it back (`Workspace::trial`), so the count and the list are what the change really does.

use super::def::{Scope, Touch};
use super::view::find;
use crate::commands::CommandOut;
use crate::out::{no, out};
use crate::workspace::{Workspace, PROPOSAL_OPEN};
use kxmodel::{ElementId, Role, TagId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// What happens to the sheets that exist when the value is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Existing {
    /// they follow the new value, in one undo step
    Follow,
    /// they stay as they are; only what is made from now on follows
    Keep,
}

/// One thing a change touches: where it is and what it was and becomes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Touched {
    pub object: String,
    pub page: i64,
    /// the elements on that sheet to select
    pub objs: Vec<ElementId>,
    pub from: String,
    pub to: String,
}

/// What a value of a setting would change in the open project.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EffectPreview {
    pub touches: Touch,
    /// what is touched, singular and plural
    pub noun: [&'static str; 2],
    pub count: usize,
    /// the sheets with something touched, in order
    pub sheets: Vec<i64>,
    /// every thing touched, by sheet and name
    pub items: Vec<Touched>,
}

/// A device or cable as the sheets show it.
struct Look {
    number: i64,
    tag: String,
    page: i64,
    objs: Vec<ElementId>,
}

/// The tags of the project with the sheet and element of their main symbol.
fn looks(w: &Workspace) -> HashMap<TagId, Look> {
    let devices = w.doc.devices();
    devices
        .tagged()
        .map(|t| {
            let number = match t.id() {
                TagId::Device(d) => d.as_i64(),
                TagId::Cable(c) => c.as_i64(),
            };
            let infos = t.placements().iter().filter_map(|p| devices.placement(*p));
            let main = infos.clone().find(|p| p.role == Role::Main && p.page > 0).or_else(|| infos.clone().find(|p| p.page > 0));
            let (page, objs) = match main {
                Some(p) => (p.page, w.doc.model(p.page).and_then(|m| m.element_of(p.id)).into_iter().collect()),
                None => (0, vec![]),
            };
            (t.id(), Look { number, tag: t.tag().to_string(), page, objs })
        })
        .collect()
}

/// What a change touches, each with the number of its device or cable.
type Changes = Vec<(i64, Touched)>;

/// What changed between two looks: the tags that are the same thing under another name.
fn touched(before: &HashMap<TagId, Look>, after: &HashMap<TagId, Look>) -> Changes {
    let mut out: Changes = before
        .iter()
        .filter_map(|(id, b)| {
            let a = after.get(id).filter(|a| a.tag != b.tag)?;
            let object = match id {
                TagId::Device(_) => format!("device-{}", b.number),
                TagId::Cable(_) => format!("cable-{}", b.number),
            };
            Some((b.number, Touched { object, page: b.page, objs: b.objs.clone(), from: format!("-{}", b.tag), to: format!("-{}", a.tag) }))
        })
        .collect();
    out.sort_by(|a, b| (a.1.page, a.1.from.as_str(), a.0).cmp(&(b.1.page, b.1.from.as_str(), b.0)));
    out
}

impl Workspace {
    /// Why a value of `key` cannot be set in the project now, `None` when it can.
    fn project_refusal(&self, key: &str) -> Option<String> {
        let d = find(key)?;
        if self.doc.proposal.is_open() {
            return Some(PROPOSAL_OPEN.to_string());
        }
        if super::Cx::of(&self.doc).company().locks(key) && d.meta().lockable {
            return Some(format!("{} ist von der Firma festgelegt.", d.meta().label));
        }
        None
    }

    /// What the project value `value` of `key` would touch, by number of the device or cable; nothing is changed.
    fn trial_touches(&mut self, key: &str, value: Option<Value>) -> Result<Option<(Touch, Changes)>, String> {
        let d = find(key).ok_or_else(|| format!("Einstellung „{key}“ gibt es nicht."))?;
        let Some(touches) = d.meta().touches else { return Ok(None) };
        if self.doc.kloxy.is_none() {
            return Ok(None);
        }
        if let Some(why) = self.project_refusal(key) {
            return Err(why);
        }
        let before = looks(self);
        let (done, after) = self.trial(|w| {
            let done = w.setting_set(key, Scope::Project, value, "");
            let after = looks(w);
            (done, after)
        });
        if !done.ok {
            return Err(done.message);
        }
        Ok(Some((touches, touched(&before, &after))))
    }

    /// What `value` of the project setting `key` would touch in the open project, without changing anything. `None` when
    /// the setting touches no sheets that exist, or no project is open. The reason when the value cannot be set.
    pub fn setting_effect(&mut self, key: &str, value: Option<Value>) -> Result<Option<EffectPreview>, String> {
        let Some((touches, list)) = self.trial_touches(key, value)? else { return Ok(None) };
        let mut sheets: Vec<i64> = list.iter().map(|(_, t)| t.page).filter(|p| *p > 0).collect();
        sheets.sort_unstable();
        sheets.dedup();
        Ok(Some(EffectPreview { touches, noun: touches.noun(), count: list.len(), sheets, items: list.into_iter().map(|(_, t)| t).collect() }))
    }

    /// Sets the project value of `key`. With `Follow` the sheets that exist follow it in one undo step, with `Keep` they stay
    /// as they are and only new work follows.
    pub fn setting_apply(&mut self, key: &str, value: Option<Value>, existing: Existing) -> CommandOut {
        let Some(d) = find(key) else { return no(self, format!("Einstellung „{key}“ gibt es nicht.")) };
        let Some(touches) = d.meta().touches.filter(|_| existing == Existing::Keep) else { return self.setting_set(key, Scope::Project, value, "") };
        let label = d.meta().label;
        let done = match touches {
            Touch::Tags => {
                let keep = match self.trial_touches(key, value.clone()) {
                    Ok(list) => list.map(|(_, l)| l.into_iter().map(|(number, _)| number).collect()).unwrap_or_default(),
                    Err(e) => return no(self, e),
                };
                self.keeping_tags(keep, |w| w.setting_set(key, Scope::Project, value, ""))
            }
            Touch::Letters => match self.project_refusal(key) {
                Some(why) => return no(self, why),
                None => self.designation_keep(value.as_ref().and_then(Value::as_str).unwrap_or_default()),
            },
        };
        if done.ok {
            return out(self, true, format!("{label} im Projekt gesetzt, die Kennzeichen bleiben."), vec![]);
        }
        done
    }
}
