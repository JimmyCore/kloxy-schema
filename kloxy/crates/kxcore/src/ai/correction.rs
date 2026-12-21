//! A correction changes one proposed object or adds one explicitly requested placement.
use super::evidence::Status;
use crate::workspace::Workspace;
use kxagents::intent::{Origin, Requirement};
use kxmodel::{
    edit::{Edit, Wires},
    ElementId, Sheet, P,
};
use kxsdk::api::tools::{registry::ToolResult, ExpectedDevice};
use serde_json::json;
use std::collections::HashSet;

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Repair {
    pub reference: String,
    pub revision: String,
}

#[derive(Clone, Copy)]
enum Change {
    Add(P),
    Wire(ElementId, P, P),
    Label(ElementId, P),
    Group(ElementId, P),
}

fn unique<T>(mut items: impl Iterator<Item = T>) -> Result<T, String> {
    let first = items.next().ok_or("Kein eindeutiges Ziel.")?;
    if items.next().is_some() {
        return Err("Mehrere mögliche Ziele.".into());
    }
    Ok(first)
}

fn pin(sheet: &Sheet, tag: &str, name: &str) -> Result<kxmodel::Pin, String> {
    let device = unique(sheet.devices.iter().chain(&sheet.locked_devices).filter(|d| d.tag() == tag))?;
    unique(device.pins.iter().filter(|p| super::proposal::pin_key(&p.name, p.id) == name).cloned())
}

fn reroute(sheet: &Sheet, e: &ExpectedDevice) -> Result<Change, String> {
    let (key, targets) = unique(e.links.iter())?;
    let [target] = targets.as_slice() else { return Err("Mehrere Anschlussziele.".into()) };
    if target.page != e.page {
        return Err("Blattübergreifend manuell prüfen.".into());
    }
    let start = pin(sheet, &e.tag, key)?;
    let end = pin(sheet, &target.tag, &target.pin)?;
    let net = sheet.net_index.get(&start.id).and_then(|i| sheet.nets.get(*i)).ok_or("Leitung fehlt.")?;
    if !net.junctions.is_empty() || net.pins.len() != 2 || net.pins.contains(&end.id) || net.potential.is_some() {
        return Err("Verzweigte oder bereits verbundene Leitung.".into());
    }
    if sheet.net_index.get(&end.id).and_then(|i| sheet.nets.get(*i)).is_some_and(|n| !n.wires.is_empty() || n.pins.len() > 1 || n.potential.is_some()) {
        return Err("Zielanschluss ist bereits belegt.".into());
    }
    let id = unique(net.wires.iter().copied())?;
    let wire = unique(sheet.wires.iter().filter(|w| w.id == id))?;
    if start.at == end.at || (start.at[0] != end.at[0] && start.at[1] != end.at[1]) {
        return Err("Keine eindeutige direkte Verbindung.".into());
    }
    if wire.a == start.at {
        Ok(Change::Wire(id, start.at, end.at))
    } else if wire.b == start.at {
        Ok(Change::Wire(id, end.at, start.at))
    } else {
        Err("Verdrahtung manuell prüfen.".into())
    }
}

impl Workspace {
    pub(super) fn repair_revision(&self, task: u64) -> String {
        format!("{task}/{}/{}", self.doc.project_revision(), self.doc.gen)
    }

    pub(super) fn correct_proposal(&mut self, si: usize, a: Repair) -> ToolResult {
        let task = self.ai.sessions[si].id;
        if self.owner_of(si) != task || self.repair_revision(task) != a.revision {
            return Err("Auftrag oder Projekt geändert.".into());
        }
        let intent = self.ai.sessions[si].intent.clone().ok_or("Freigabe fehlt.")?;
        let clause = unique(intent.clauses.iter().filter(|c| c.reference == a.reference))?;
        if matches!(clause.origin, Origin::Protected) {
            return Err("Geschützte Vorgabe.".into());
        }
        let before = self.check_clauses(&intent.clauses);
        let failed = unique(before.iter().filter(|r| r.reference == a.reference))?;
        match failed.status {
            Status::Verified => return Ok((json!({"changed":false}), "Bereits erfüllt.".into())),
            Status::Unverified => return Err("Nachweis fehlt.".into()),
            Status::Failed => {}
        }
        if matches!(clause.requirement, Requirement::Binding { bus: Some(_), .. }) {
            let revision = self.doc.project_revision();
            let remaining = self.repair_binding_inner(task, &a.reference, revision, true)?;
            return Ok((json!({"changed":true,"remaining":remaining}), "Buszuordnung korrigiert.".into()));
        }
        let e = match &clause.requirement {
            Requirement::Circuit(e) | Requirement::Placement(e) => e,
            _ => return Err("Manuell prüfen.".into()),
        };
        if self.ai.sessions[si].repair_revision.as_ref() != Some(&self.requirement_revision(&intent.clauses)?) {
            return Err("Geänderte Quellen erneut prüfen.".into());
        }
        let page = e.page;
        let proposal = self.doc.proposal.current.as_ref().filter(|p| p.session_id == task).ok_or("Eigener Vorschlag fehlt.")?;
        let new: HashSet<_> = self.doc.proposal_new_ids(proposal, page).into_iter().collect();
        let sheet = self.doc.model(page).ok_or("Blatt fehlt.")?;
        let displaced = e.at.and_then(|want| sheet.devices.iter().find(|d| d.tag() == e.tag).map(|d| [want[0] - d.at[0], want[1] - d.at[1]])).filter(|by| by.iter().any(|v| v.abs() > 0.01));
        let missing = !sheet.devices.iter().chain(&sheet.locked_devices).any(|d| d.tag() == e.tag);
        let change = if missing
            && matches!(clause.origin, Origin::Request)
            && matches!(clause.requirement, Requirement::Placement(_))
            && !new.is_empty()
            && e.links.is_empty()
            && e.assignments.is_empty()
            && e.label.is_none()
        {
            Change::Add(e.at.ok_or("Platzierung fehlt.")?)
        } else if let Some(by) = displaced {
            let device = unique(sheet.devices.iter().filter(|d| d.tag() == e.tag))?;
            let locked = self.doc.locked_set(page);
            if device.symbol_name != e.symbol
                || device.members.is_empty()
                || device.members.iter().any(|id| !new.contains(id) || locked.contains(id))
                || device.pins.iter().any(|pin| sheet.net_index.get(&pin.id).and_then(|i| sheet.nets.get(*i)).is_some_and(|n| !n.wires.is_empty() || n.pins.len() > 1))
            {
                return Err("Gruppe geschützt, verbunden oder uneindeutig.".into());
            }
            Change::Group(device.id, by)
        } else if e.label.is_some() && e.links.is_empty() {
            let device = unique(sheet.devices.iter().filter(|d| d.tag() == e.tag))?;
            let label = unique(device.texts.iter().filter(|t| Some(&t.text) == e.label.as_ref()))?;
            let items = self.doc.page_items(page);
            let by = super::readability::offset(&sheet, page, &items, label.id).ok_or("Keine sichere Beschriftungsposition.")?;
            Change::Label(label.id, by)
        } else {
            reroute(&sheet, e)?
        };
        let id = match change {
            Change::Add(_) => None,
            Change::Group(id, _) | Change::Label(id, _) | Change::Wire(id, _, _) => Some(id),
        };
        if intent.clauses.iter().any(|other| matches!((&other.origin, &other.requirement), (Origin::Protected,Requirement::Circuit(d)|Requirement::Placement(d)) if d.page == page && (d.tag == e.tag || e.links.values().flatten().any(|t| t.tag == d.tag)))) {
            return Err("Geschütztes Gerät.".into());
        }
        if let Change::Wire(id, _, _) = change {
            let locked = self.doc.locked_set(page);
            let involved = sheet.net_index.get(&id).and_then(|index| sheet.nets.get(*index)).ok_or("Netz fehlt.")?;
            for device in
                sheet.devices.iter().chain(&sheet.locked_devices).filter(|d| d.pins.iter().any(|pin| involved.pins.contains(&pin.id)) || e.links.values().flatten().any(|target| target.tag == d.tag()))
            {
                let protected = intent.clauses.iter().any(|other| {
                    matches!((&other.origin, &other.requirement),
                    (Origin::Protected,Requirement::Circuit(d)|Requirement::Placement(d)) if d.page == page && d.tag == device.tag())
                });
                if protected || device.members.iter().any(|member| locked.contains(member)) {
                    return Err("Geschützter Anschluss.".into());
                }
            }
        }
        if id.is_some_and(|id| !new.contains(&id) || self.doc.locked_set(page).contains(&id)) {
            return Err("Nur neue, ungeschützte Elemente des Vorschlags dürfen korrigiert werden.".into());
        }
        let original = sheet;
        let previous = super::readability::print_warnings(&original, &self.doc.page_items(page), 1., 4.);
        let attempts = &mut self.ai.sessions[si].repair_attempts;
        if attempts.len() >= 3 || !attempts.insert(a.reference.clone()) {
            return Err("Wiederholte Korrektur oder Aufgabenlimit erreicht.".into());
        }
        let remaining = self.ai_in_proposal(si, "Korrektur", |w| {
            if let Change::Add(at) = change {
                let symbol = unique(w.doc.book.index().iter().filter(|candidate| candidate.id == e.symbol))?.id.clone();
                let def = w.doc.book.named_definition(&symbol).ok_or("Symbol fehlt.")?;
                w.doc.edit_proposal_geometry(page, |s| kxsdk::api::ops::place(s, page, &def, at, Some(&e.tag))).map_err(|err| err.to_string())?;
            } else {
                w.doc
                    .edit_proposal_geometry(page, |s| {
                        kxsdk::api::ops::apply(s, page, |sheet| match change {
                            Change::Add(_) => unreachable!(),
                            Change::Wire(id, a, b) => Edit::Rewire { sheet, plan: kxmodel::follow::WireEdit { change: vec![(id, [a[0], a[1], b[0], b[1]])], ..Default::default() }, junctions: false },
                            Change::Group(id, by) => Edit::MoveParts { sheet, ids: original.devices.iter().find(|d| d.id == id).expect("checked group").members.clone(), by, wires: Wires::Stay },
                            Change::Label(id, by) => Edit::MoveParts { sheet, ids: vec![id], by, wires: Wires::Stay },
                        })
                    })
                    .map_err(|e| e.to_string())?;
            }
            let now = w.doc.model(page).ok_or("Blatt fehlt.")?;
            if !same_neighbours(&original, &now, &change) {
                return Err("Nachbarobjekte würden verändert.".into());
            }
            if let Some(reason) = super::readability::print_warnings(&now, &w.doc.page_items(page), 1., 4.).iter().find(|warning| previous.binary_search(warning).is_err()) {
                return Err(format!("Neue Layoutwarnung nach Korrektur. {reason}"));
            }
            let after = w.check_clauses(&intent.clauses);
            for (old, row) in before.iter().zip(&after) {
                if row.reference == a.reference {
                    if row.status != Status::Verified {
                        return Err(format!("Korrektur nicht nachgewiesen · {}", row.reasons.join(" · ")));
                    }
                } else if old.status != row.status || old.observed != row.observed {
                    return Err("Nachbarprüfung verändert.".into());
                }
            }
            Ok(after)
        })?;
        self.ai.sessions[si].repair_revision = self.requirement_revision(&intent.clauses).ok();
        self.ai.sessions[si].draft.repair();
        Ok((json!({"changed":true,"findings":remaining}), "Vorschlag korrigiert und erneut geprüft.".into()))
    }
}

fn same_neighbours(old: &Sheet, new: &Sheet, change: &Change) -> bool {
    let untouched = |sheet: &Sheet| {
        let mut nets = sheet
            .nets
            .iter()
            .filter(|n| match change {
                Change::Wire(id, _, _) => !n.wires.contains(id),
                _ => true,
            })
            .filter(|n| !n.wires.is_empty() || n.pins.len() > 1)
            .map(|n| (n.wires.clone(), n.pins.clone(), n.junctions.clone()))
            .collect::<Vec<_>>();
        nets.sort();
        nets
    };
    if untouched(old) != untouched(new) {
        return false;
    }
    match change {
        Change::Add(_) => old.wires == new.wires && old.locked_devices == new.locked_devices && new.devices.len() == old.devices.len() + 1 && old.devices.iter().all(|d| new.devices.contains(d)),
        Change::Wire(id, _, _) => new.net_index.get(id).and_then(|i| new.nets.get(*i)).is_some_and(|n| n.pins.len() == 2 && n.wires.len() == 1 && n.junctions.is_empty()),
        Change::Group(id, _) => {
            old.wires == new.wires
                && old.locked_devices == new.locked_devices
                && old.texts == new.texts
                && old.loose_texts == new.loose_texts
                && old.devices.iter().filter(|v| v.id != *id).eq(new.devices.iter().filter(|v| v.id != *id))
        }
        Change::Label(id, _) => {
            old.wires == new.wires
                && old.locked_devices == new.locked_devices
                && old.texts == new.texts
                && old.loose_texts == new.loose_texts
                && old.devices.len() == new.devices.len()
                && old
                    .devices
                    .iter()
                    .zip(&new.devices)
                    .all(|(a, b)| a.id == b.id && a.at == b.at && a.pins == b.pins && a.texts.iter().filter(|t| t.id != *id).eq(b.texts.iter().filter(|t| t.id != *id)))
        }
    }
}
