//! Retain restrictive facts from studies for the current task. A study grants no write rights.
use super::*;

#[derive(Default, Serialize)]
pub(crate) struct Guard {
    #[serde(skip)]
    pub(crate) last: Option<(u64, u64, Value)>,
    incomplete: bool,
    unresolved: bool,
    groups: BTreeMap<String, Group>,
}

#[derive(Default, Serialize)]
struct Group {
    roles: Vec<Kind>,
    design: Option<(String, bool)>,
    conflicts: BTreeSet<String>,
    incomplete: bool,
}

impl Guard {
    pub(crate) fn study(&mut self, p: &Project, request: Request) -> Result<Value, String> {
        let key = request.key.clone();
        let roles = request.required.clone();
        let result = advise(p, request)?;
        if result["state"] == "incomplete" {
            if let Some(root) = key {
                self.groups.entry(root).or_default().incomplete = true;
            } else {
                self.incomplete = true;
            }
            return Ok(result);
        }
        let Some(root) = key else {
            self.unresolved = true;
            return Ok(result);
        };
        self.incomplete = false;
        self.unresolved = false;
        let group = self.groups.entry(root).or_default();
        group.incomplete = false;
        // Repeating a smaller request must not silently remove a required role.
        for (i, &role) in roles.iter().enumerate() {
            if group.roles.iter().filter(|r| **r == role).count() <= roles[..i].iter().filter(|r| **r == role).count() {
                group.roles.push(role);
            }
        }
        if !result["preflight"].is_null() {
            group.design = Some((p.planning_revision(), result["preflight"]["matches"] == true));
        }
        if let Some(state) = result["screening"]["state"].as_str() {
            if let Some(id) = result["delegated"].as_str() {
                if matches!(state, "installedConflict" | "conflict" | "uncovered") {
                    group.conflicts.insert(id.into());
                } else if matches!(state, "candidate" | "alternatives" | "rated") {
                    group.conflicts.remove(id);
                }
            }
        }
        Ok(result)
    }

    pub(crate) fn check_plant(&self, p: &Project, id: kxproject::Id<kxproject::Plant>, code: &str) -> Result<(), String> {
        let key = p.planning().items().iter().find(|(_, item)| item.binding == Some(kxproject::ObjectId::Plant(id))).map_or(code, |(id, _)| id.as_str());
        self.check(p, key)?;
        if key != code {
            self.check(p, code)?;
        }
        Ok(())
    }

    pub(crate) fn check(&self, p: &Project, root: &str) -> Result<(), String> {
        if self.incomplete || self.unresolved {
            return Err("Umfang und Leserechte zuerst klären.".into());
        }
        let Some(group) = self.groups.get(root) else { return Ok(()) };
        if group.incomplete {
            return Err(format!("{root}: Leserechte und Quellen prüfen."));
        }
        if !group.conflicts.is_empty() {
            return Err(format!("{root}: Geräteauswahl widersprüchlich oder unbelegt."));
        }
        if let Some((base, matched)) = &group.design {
            if !matched || base != &p.planning_revision() {
                return Err(format!("{root}: Funktionspfade erneut prüfen."));
            }
        }
        let request = Query::Intake { key: Some(root.into()), target: Target::Principle, required: group.roles.clone(), offset: 0 };
        let result = context::query(p, "", request, |_| true, None).map_err(|_| "Planungsumfang geändert.")?;
        if !result.intake.is_some_and(|i| matches!(i.scope, Scope::Selected) && i.missing_roles.is_empty()) {
            return Err(format!("{root}: Erforderliche Geräte fehlen."));
        }
        Ok(())
    }
}
