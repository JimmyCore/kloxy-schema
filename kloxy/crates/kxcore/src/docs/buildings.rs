//! The building structure and the plants of the open project: read for the window «Gebäude und Anlagen», changed one
//! undo step at a time with the project file, the structure imported from an IFC model and rooms taken as locations.

use crate::commands::CommandOut;
use crate::workspace::Workspace;
use kxproject::{ifc, Address, Assignment, DeviceScopes, Edit, Id, Object, ObjectId, Party, Plant, Progress, Scope, Space, SpaceKind, Trade};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A part of the building structure, for the tree.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SpaceRow {
    pub id: ObjectId,
    pub kind: SpaceKind,
    pub kind_label: &'static str,
    pub parent: Option<ObjectId>,
    pub code: String,
    pub name: String,
    pub usage: String,
    pub address: Address,
    pub register_id: String,
    /// net floor area in m² and clear height in m; from the IFC model when it is linked
    pub area_m2: Option<f64>,
    pub height_m: Option<f64>,
    /// what a room lacks of its measures (`Höhe fehlt`), none when complete or no room
    pub missing: Option<&'static str>,
    /// imported from an IFC model
    pub from_ifc: bool,
    /// the location of the reference designation it is (`++MZH.UG.U.01`), empty when none
    pub location: String,
}

/// A plant, for the table.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PlantRow {
    pub id: ObjectId,
    pub code: String,
    pub name: String,
    pub function: String,
    pub trade: Option<ObjectId>,
    pub progress: Progress,
    /// what offers and orders say, else the progress (German)
    pub status: String,
    pub serves: Vec<ObjectId>,
    /// who takes which part of the work on the plant
    pub scopes: Vec<ScopeIn>,
    /// devices where another party takes a part of the work
    pub devices: Vec<DeviceScopesIn>,
    /// the tags of the open schematic's devices of this plant (`M1`), sorted; none for a plant of another schematic
    pub device_tags: Vec<String>,
    /// the schematic that draws it, or «ganzes Projekt»
    pub schematic: String,
    /// a plant of the open schematic or of the whole project
    pub here: bool,
}

/// A part of the work and the party that takes it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ScopeIn {
    pub scope: Scope,
    pub party: ObjectId,
}

/// A device of a plant with its own parties for some parts of the work.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct DeviceScopesIn {
    /// the device tag without prefix (`Y1`)
    pub tag: String,
    pub scopes: Vec<ScopeIn>,
}

/// The structure and plants of the open project.
#[derive(Serialize, Clone, Debug, Default)]
pub struct StructureOut {
    /// the schematic belongs to a project
    pub has_project: bool,
    pub spaces: Vec<SpaceRow>,
    pub plants: Vec<PlantRow>,
    /// the trades of the project: id and name
    pub trades: Vec<(ObjectId, String)>,
    /// the parties of the project: id and `role: company`
    pub parties: Vec<(ObjectId, String)>,
    /// the parts of the work: code and German name
    pub scope_kinds: Vec<(Scope, &'static str)>,
}

/// A part of the structure as the window edits it.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SpaceIn {
    pub kind: SpaceKind,
    pub parent: Option<ObjectId>,
    pub code: String,
    pub name: String,
    pub usage: String,
    pub address: Address,
    pub register_id: String,
    /// taken only for a part not linked to an IFC model; a linked one follows the model
    pub area_m2: Option<f64>,
    pub height_m: Option<f64>,
}

/// A plant as the window edits it; cabinet and plant type stay as they are.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct PlantIn {
    pub code: String,
    pub name: String,
    pub function: String,
    pub trade: Option<ObjectId>,
    pub progress: Progress,
    pub serves: Vec<ObjectId>,
    pub scopes: Vec<ScopeIn>,
    pub devices: Vec<DeviceScopesIn>,
}

fn scopes_out(a: &[Assignment]) -> Vec<ScopeIn> {
    a.iter().map(|a| ScopeIn { scope: a.scope, party: a.party.into() }).collect()
}

fn scopes_in(a: &[ScopeIn]) -> Result<Vec<Assignment>, String> {
    a.iter()
        .map(|x| match x.party {
            ObjectId::Party(party) => Ok(Assignment { scope: x.scope, party }),
            _ => Err("Eine Leistung übernimmt ein Beteiligter des Projekts.".to_string()),
        })
        .collect()
}

fn space_id(id: ObjectId) -> Result<Id<Space>, String> {
    match id {
        ObjectId::Space(s) => Ok(s),
        _ => Err(format!("{} ist kein Teil der Gebäudestruktur.", id.code())),
    }
}

fn plant_id(id: ObjectId) -> Result<Id<Plant>, String> {
    match id {
        ObjectId::Plant(p) => Ok(p),
        _ => Err(format!("{} ist keine Anlage.", id.code())),
    }
}

fn trade_id(id: ObjectId) -> Result<Id<Trade>, String> {
    match id {
        ObjectId::Trade(t) => Ok(t),
        _ => Err(format!("{} ist kein Gewerk.", id.code())),
    }
}

impl Workspace {
    /// The building structure, plants and trades of the open project; empty without a project.
    pub fn project_structure(&self) -> StructureOut {
        let Some(p) = self.doc.project.as_ref().map(|l| &l.project) else { return StructureOut::default() };
        let o = p.objects();
        let spaces = o
            .spaces
            .iter()
            .map(|(id, s)| SpaceRow {
                id: id.into(),
                kind: s.kind,
                kind_label: s.kind.label(),
                parent: s.parent.map(ObjectId::from),
                code: s.code.clone(),
                name: s.name.clone(),
                usage: s.usage.clone(),
                address: s.address.clone(),
                register_id: s.register_id.clone(),
                area_m2: s.area_m2,
                height_m: s.height_m,
                missing: if s.ifc_guid.is_empty() { None } else { kxproject::ifc::missing_measures(s) },
                from_ifc: !s.ifc_guid.is_empty(),
                location: o.locations.iter().find(|(_, l)| l.space == Some(id)).map(|(_, l)| l.designation()).unwrap_or_default(),
            })
            .collect();
        let devices = self.doc.book().map(|b| b.devices()).unwrap_or_default();
        let open = self.doc.project.as_ref().map(|l| l.schematic);
        let plants = o
            .plants
            .iter()
            .map(|(id, x)| PlantRow {
                schematic: p.schematic_name(x.schematic),
                here: x.belongs_to(open),
                id: id.into(),
                code: x.code.clone(),
                name: x.name.clone(),
                function: x.function.clone(),
                trade: x.trade.map(ObjectId::from),
                progress: x.progress,
                status: p.plant_status(id).map(|s| s.label().to_string()).unwrap_or_default(),
                serves: x.serves.iter().map(|s| ObjectId::from(*s)).collect(),
                scopes: scopes_out(&x.scopes),
                devices: x.devices.iter().map(|d| DeviceScopesIn { tag: d.tag.clone(), scopes: scopes_out(&d.scopes) }).collect(),
                device_tags: if x.belongs_to(open) { tags_of(&devices, &x.code) } else { Vec::new() },
            })
            .collect();
        let trades = o.trades.iter().map(|(id, _)| (ObjectId::from(id), p.label(id.into()).trim().to_string())).collect();
        let parties = o.parties.iter().map(|(id, x)| (ObjectId::from(id), party_label(p, x))).collect();
        StructureOut { has_project: true, spaces, plants, trades, parties, scope_kinds: Scope::ALL.iter().map(|s| (*s, s.label())).collect() }
    }

    /// Adds a part of the structure (`id` none) or changes one; one undo step. A part imported from IFC keeps its
    /// GlobalId, so the next import still finds it.
    pub fn project_space_set(&mut self, id: Option<ObjectId>, s: SpaceIn) -> CommandOut {
        self.project_change(|p| {
            let parent = s.parent.map(space_id).transpose()?;
            let mut space = match id {
                Some(id) => p.objects().spaces.get(space_id(id)?).cloned().ok_or("Diesen Teil gibt es nicht mehr.")?,
                None => Space::default(),
            };
            let what = if id.is_some() { "geändert" } else { "angelegt" };
            space.kind = s.kind;
            space.parent = parent;
            space.code = s.code.trim().to_string();
            space.name = s.name.trim().to_string();
            space.usage = s.usage.trim().to_string();
            space.address = s.address;
            space.register_id = s.register_id.trim().to_string();
            if space.ifc_guid.is_empty() {
                space.area_m2 = s.area_m2.filter(|v| *v > 0.0);
                space.height_m = s.height_m.filter(|v| *v > 0.0);
            }
            let label = label(&space);
            let edit = match id {
                Some(id) => Edit::Set(id, Object::Space(space)),
                None => Edit::Add(Object::Space(space)),
            };
            let d = p.apply(&edit).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("{} «{label}» {what}.", s.kind.label())))
        })
    }

    /// Removes a part of the structure that nothing uses (no part inside, no location, no plant serves it).
    pub fn project_space_remove(&mut self, id: ObjectId) -> CommandOut {
        self.project_remove(id)
    }

    /// Removes an object of the project that nothing refers to; one undo step.
    fn project_remove(&mut self, id: ObjectId) -> CommandOut {
        self.project_change(|p| {
            let label = p.label(id);
            let d = p.apply(&Edit::Remove(id)).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("«{}» entfernt.", label.trim())))
        })
    }

    /// Reads the building structure of an IFC file into the project, matched by GlobalId; one undo step.
    pub fn project_import_ifc(&mut self, file: &Path) -> CommandOut {
        let text = match std::fs::read(file) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) => return crate::out::out(self, false, format!("{}: {e}", file.display()), vec![]),
        };
        self.project_change(|p| {
            let model = ifc::read(&text).map_err(|e| e.to_string())?;
            let (r, deltas) = ifc::import(p, &model).map_err(|e| e.to_string())?;
            let mut message = r.message();
            for n in r.notes.iter().take(3) {
                message.push(' ');
                message.push_str(n);
            }
            Ok((deltas, message))
        })
    }

    /// Makes the buildings, floors and rooms among `spaces` (with the parts above them) locations `++`; one undo step.
    pub fn project_locations_from(&mut self, spaces: &[ObjectId]) -> CommandOut {
        self.project_change(|p| {
            let ids = spaces.iter().map(|s| space_id(*s)).collect::<Result<Vec<_>, _>>()?;
            let (n, deltas) = ifc::locations_from(p, &ids).map_err(|e| e.to_string())?;
            Ok((deltas, if n == 0 { "Alle gewählten Teile sind schon Orte.".to_string() } else { format!("{n} Orte (++) aus der Gebäudestruktur angelegt.") }))
        })
    }

    /// Adds a plant (`id` none) or changes one; one undo step.
    pub fn project_plant_set(&mut self, id: Option<ObjectId>, x: PlantIn) -> CommandOut {
        let open = self.doc.project.as_ref().map(|l| l.schematic);
        self.project_change(|p| {
            // a new plant is the open schematic's, or of the whole project when codes are unique in it
            let mut plant = match id {
                Some(id) => p.objects().plants.get(plant_id(id)?).cloned().ok_or("Diese Anlage gibt es nicht mehr.")?,
                None => Plant { schematic: p.plant_home(open), ..Plant::default() },
            };
            plant.code = x.code.trim().trim_start_matches('=').to_string();
            plant.name = x.name.trim().to_string();
            plant.function = x.function.trim().trim_start_matches('=').to_string();
            plant.trade = x.trade.map(trade_id).transpose()?;
            plant.progress = x.progress;
            plant.serves = x.serves.iter().map(|s| space_id(*s)).collect::<Result<Vec<_>, _>>()?;
            plant.scopes = scopes_in(&x.scopes)?;
            plant.devices = x
                .devices
                .iter()
                .filter(|d| !d.scopes.is_empty())
                .map(|d| Ok(DeviceScopes { tag: d.tag.trim().trim_start_matches('-').to_string(), scopes: scopes_in(&d.scopes)? }))
                .collect::<Result<Vec<_>, String>>()?;
            let label = kxproject::Linked::name(&plant);
            let edit = match id {
                Some(id) => Edit::Set(id, Object::Plant(plant)),
                None => Edit::Add(Object::Plant(plant)),
            };
            let d = p.apply(&edit).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("Anlage «{label}» {}.", if id.is_some() { "geändert" } else { "angelegt" })))
        })
    }

    /// Removes a plant that nothing refers to.
    pub fn project_plant_remove(&mut self, id: ObjectId) -> CommandOut {
        self.project_remove(id)
    }
}

/// The tags of the devices of plant `code` in the schematic, without prefix, in natural order.
fn tags_of(devices: &kxmodel::Devices, code: &str) -> Vec<String> {
    if code.is_empty() {
        return Vec::new();
    }
    let mut tags: Vec<String> =
        devices.devices().iter().filter(|d| d.plant.trim().trim_start_matches('=') == code && !d.tag.trim().is_empty()).map(|d| d.tag.trim().trim_start_matches('-').to_string()).collect();
    tags.sort_by_key(|t| kxewf::session::listrows::natural_key(t));
    tags.dedup();
    tags
}

/// `Rolle: Firma` of a party.
fn party_label(p: &kxproject::Project, x: &Party) -> String {
    let company = p.objects().companies.get(x.company).map(|c| c.name.as_str()).unwrap_or_default();
    format!("{}: {company}", x.role.label())
}

/// `code name` of a part.
fn label(s: &Space) -> String {
    match (s.code.is_empty(), s.name.is_empty()) {
        (false, false) => format!("{} {}", s.code, s.name),
        (false, true) => s.code.clone(),
        _ => s.name.clone(),
    }
}
