//! Plants of the project and the schematics that draw them.

use crate::kinds::{Linked, ObjectId};
use crate::structure::join;
use crate::{Cabinet, Id, Party, Space, Trade};

choice! {
    /// How far the work on a plant is, as the planner sets it. Whether it is offered or ordered follows from offers and
    /// orders ([`PlantStatus`]).
    Progress {
        #[default]
        Planned = "planned", "Geplant";
        InProgress = "in-progress", "In Ausführung";
        Commissioned = "commissioned", "In Betrieb";
    }
}

choice! {
    /// Status of a plant: its progress, or what offers and orders say about it.
    PlantStatus {
        #[default]
        Planned = "planned", "Geplant";
        Offered = "offered", "Offeriert";
        Ordered = "ordered", "Beauftragt";
        InProgress = "in-progress", "In Ausführung";
        Commissioned = "commissioned", "In Betrieb";
    }
}

choice! {
    /// A part of the work on a plant that one party takes.
    Scope {
        Planning = "planning", "Planung";
        #[default]
        Supply = "supply", "Lieferung";
        Mounting = "mounting", "Montage";
        Wiring = "wiring", "Verdrahtung";
        Commissioning = "commissioning", "Inbetriebnahme";
    }
}

/// Who takes a part of the work.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Assignment {
    pub scope: Scope,
    pub party: Id<Party>,
}

/// A plant (`=H12 Heizgruppe Nord`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Plant {
    #[serde(skip_serializing_if = "crate::functions::Description::is_empty")]
    pub description: crate::functions::Description,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub commissioning: crate::commissioning::Records,
    /// AKS code without prefix (`H12`), unique in its schematic or, by the project's rule, in the project
    pub code: String,
    /// the schematic that draws it; none: a plant of the whole project, seen by every schematic
    pub schematic: Option<Id<Schematic>>,
    pub name: String,
    /// the higher-level function it belongs to, without prefix (`0100`, printed `==0100`)
    pub function: String,
    pub trade: Option<Id<Trade>>,
    /// key of the plant type in the company catalog
    pub plant_type: String,
    /// the options chosen for the plant type (`pump` → `bus`), by the keys the type names them
    pub options: std::collections::BTreeMap<String, String>,
    /// rooms, zones or buildings it serves
    pub serves: Vec<Id<Space>>,
    pub cabinet: Option<Id<Cabinet>>,
    /// the automation station that reads and writes its data points
    pub station: Option<Id<crate::Station>>,
    pub progress: Progress,
    /// who plans, supplies, mounts, wires and commissions it; each scope at most once
    pub scopes: Vec<Assignment>,
    /// devices of the plant where another party takes a part of the work (the valve the heating installer supplies)
    pub devices: Vec<DeviceScopes>,
}

/// The parts of the work on one device of a plant that differ from the plant's.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DeviceScopes {
    /// the device tag without prefix (`M1`), as in the schematic; unique in the plant
    pub tag: String,
    /// each scope at most once
    pub scopes: Vec<Assignment>,
}

impl Plant {
    /// Does the plant belong to `schematic`: drawn there, or a plant of the whole project? Every plant belongs to none
    /// (the own objects of a schematic without a project).
    pub fn belongs_to(&self, schematic: Option<Id<Schematic>>) -> bool {
        self.schematic.is_none() || schematic.is_none() || self.schematic == schematic
    }

    /// Who takes `scope` on the device `tag` of this plant: its own assignment, else the plant's.
    pub fn party_for(&self, tag: &str, scope: Scope) -> Option<Id<Party>> {
        let tag = tag.trim().trim_start_matches('-');
        let own = self.devices.iter().find(|d| d.tag == tag).and_then(|d| d.scopes.iter().find(|a| a.scope == scope));
        own.or_else(|| self.scopes.iter().find(|a| a.scope == scope)).map(|a| a.party)
    }
}

impl Linked for Plant {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> = self.trade.map(ObjectId::from).into_iter().collect();
        out.extend(self.serves.iter().map(|s| ObjectId::from(*s)));
        out.extend(self.cabinet.map(ObjectId::from));
        out.extend(self.station.map(ObjectId::from));
        out.extend(self.schematic.map(ObjectId::from));
        out.extend(self.scopes.iter().chain(self.devices.iter().flat_map(|d| &d.scopes)).map(|a| ObjectId::from(a.party)));
        out
    }

    fn name(&self) -> String {
        let code = if self.code.is_empty() { String::new() } else { format!("={}", self.code) };
        join(&code, &self.name)
    }
}

choice! {
    /// Where a plant code must be unique.
    PlantScope {
        #[default]
        Schematic = "schema", "Je Schema";
        Project = "projekt", "Im ganzen Projekt";
    }
}

impl PlantScope {
    pub fn is_default(&self) -> bool {
        *self == PlantScope::Schematic
    }
}

impl crate::Project {
    /// Does the object belong to `schematic`: one of a plant of it, or one without a plant (of the whole project)? Only
    /// project articles and data points have a plant here; every other object belongs.
    pub fn belongs_to(&self, id: crate::ObjectId, schematic: Option<Id<Schematic>>) -> bool {
        let t = self.objects();
        let plant = match t.get(id) {
            Some(crate::ObjectRef::ProjectArticle(a)) => a.plant,
            Some(crate::ObjectRef::DataPoint(d)) => Some(d.plant),
            Some(crate::ObjectRef::Aggregate(a)) => Some(a.plant),
            _ => None,
        };
        plant.and_then(|p| t.plants.get(p)).is_none_or(|p| p.belongs_to(schematic))
    }

    /// The schematic a plant drawn in `schematic` belongs to: that one when codes are unique per schematic, none (the
    /// whole project) when they are unique in the project.
    pub fn plant_home(&self, schematic: Option<Id<Schematic>>) -> Option<Id<Schematic>> {
        match self.head().plant_scope {
            PlantScope::Schematic => schematic,
            PlantScope::Project => None,
        }
    }

    /// The engineering records a plant release depends on. Follow direct references
    /// and owned records, including peers on a shared segment or network. Do not
    /// walk back from shared infrastructure into other plants.
    pub fn plant_release_inputs(&self, plant: Id<Plant>) -> std::collections::BTreeMap<ObjectId, crate::ObjectRef<'_>> {
        use ObjectId::*;
        let all = self.objects().all();
        let mut children = std::collections::BTreeMap::<ObjectId, Vec<ObjectId>>::new();
        for &(id, obj) in &all {
            for parent in obj.refs() {
                if matches!(
                    (parent, id),
                    (Plant(_), Aggregate(_) | DataPoint(_))
                        | (Aggregate(_), Consumer(_) | BusDevice(_))
                        | (BusSegment(_) | Network(_), BusDevice(_))
                        | (BusDevice(_), BusSegment(_))
                        | (_, FieldCable(_))
                ) {
                    children.entry(parent).or_default().push(id);
                }
            }
        }
        let mut result = std::collections::BTreeMap::new();
        let mut pending = vec![Plant(plant)];
        while let Some(id) = pending.pop() {
            if result.contains_key(&id) {
                continue;
            }
            let Some(obj) = self.get(id) else { continue };
            result.insert(id, obj);
            pending.extend(children.get(&id).into_iter().flatten().copied());
            pending.extend(obj.refs().into_iter().filter(|r| match *r {
                Plant(other) => other == plant,
                Aggregate(a) => self.objects().aggregates.get(a).is_some_and(|x| x.plant == plant),
                _ => true,
            }));
        }
        result
    }

    pub fn aggregate_ids(&self, plant: Id<Plant>) -> Vec<ObjectId> {
        self.objects().aggregates.iter().filter(|(_, a)| a.plant == plant).map(|(id, _)| ObjectId::from(id)).collect()
    }

    /// The aggregates of the plants with code `code` (any schematic), by id.
    pub fn aggregates_of_plant(&self, code: &str) -> Vec<ObjectId> {
        let code = code.trim().trim_start_matches('=');
        let t = self.objects();
        t.aggregates.iter().filter(|(_, a)| t.plants.get(a.plant).is_some_and(|p| p.code == code)).map(|(i, _)| ObjectId::from(i)).collect()
    }

    /// The plant with `code` a schematic sees: its own, else one of the whole project; with codes unique in the
    /// project, the one plant with that code. Without a schematic: the one of the whole project, else the only plant
    /// with that code.
    pub fn plant_of(&self, code: &str, schematic: Option<Id<Schematic>>) -> Option<Id<Plant>> {
        let code = code.trim().trim_start_matches('=');
        if code.is_empty() {
            return None;
        }
        let t = self.objects();
        let schematic = schematic.filter(|_| self.head().plant_scope == PlantScope::Schematic);
        let with = |s: Option<Id<Schematic>>| t.plants.iter().find(|(_, p)| p.code == code && p.schematic == s).map(|(id, _)| id);
        let found = schematic.and_then(|s| with(Some(s))).or_else(|| with(None));
        if found.is_some() || schematic.is_some() {
            return found;
        }
        let mut all = t.plants.iter().filter(|(_, p)| p.code == code);
        match (all.next(), all.next()) {
            (Some((id, _)), None) => Some(id),
            _ => None,
        }
    }

    /// The plants a schematic sees: its own and those of the whole project; with codes unique in the project, all.
    pub fn plants_of(&self, schematic: Option<Id<Schematic>>) -> impl Iterator<Item = (Id<Plant>, &Plant)> {
        let schematic = schematic.filter(|_| self.head().plant_scope == PlantScope::Schematic);
        self.objects().plants.iter().filter(move |(_, p)| p.belongs_to(schematic))
    }

    /// The plant codes used twice under `scope`, each with the plants that share it (German, for the user). Per
    /// schematic, a plant of the whole project clashes with every plant of its code.
    pub fn plant_clashes(&self, scope: PlantScope) -> Vec<String> {
        let plants: Vec<&Plant> = self.objects().plants.iter().map(|(_, p)| p).filter(|p| !p.code.is_empty()).collect();
        let mut out = Vec::new();
        for (i, pa) in plants.iter().enumerate() {
            let twins: Vec<&Plant> = plants[i + 1..]
                .iter()
                .copied()
                .filter(|pb| pb.code == pa.code && (scope == PlantScope::Project || pa.schematic.is_none() || pb.schematic.is_none() || pa.schematic == pb.schematic))
                .collect();
            // each code once, at its first plant
            if twins.is_empty() || plants[..i].iter().any(|p| p.code == pa.code) {
                continue;
            }
            let mut where_: Vec<String> = std::iter::once(*pa).chain(twins).map(|p| self.schematic_name(p.schematic)).collect();
            where_.sort();
            where_.dedup();
            out.push(format!("={} ({})", pa.code, where_.join(", ")));
        }
        out
    }

    /// The name of a schematic for the user; none: the whole project.
    pub fn schematic_name(&self, schematic: Option<Id<Schematic>>) -> String {
        match schematic.and_then(|s| self.objects().schematics.get(s)) {
            Some(s) => s.name.clone(),
            None => "ganzes Projekt".into(),
        }
    }
}

choice! {
    /// The format a schematic is stored in.
    SchematicFormat {
        #[default]
        Ewf = "ewf", "EWF";
        Kloxy = "kloxy", "kloxy";
    }
}

/// A linked principle symbol is checked separately from electrical terminals.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrincipleView {
    pub sheet: kxmodel::SheetId,
    pub placement: kxmodel::PlacementId,
    pub symbol: String,
}

/// Exact electrical mapping on a native drawing. This is a snapshot, never
/// authority to approve a changed drawing or a new catalogue revision.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArticleMapping {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principle: Option<PrincipleView>,
    pub sheet: kxmodel::SheetId,
    pub placement: kxmodel::PlacementId,
    pub symbol: String,
    pub article: String,
    pub version: u32,
    pub variant: kxcatalog::equipment::evidence::Variant,
    pub facts: Vec<kxcatalog::equipment::evidence::Fact>,
    pub sources: Vec<kxcatalog::equipment::evidence::Record>,
}

/// Source and output fingerprints for a generated assembly.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssemblyOrigin {
    pub template: String,
    pub version: u32,
    pub title: String,
    pub project: String,
    pub drawing: String,
    pub groups: Vec<AssemblyGroup>,
    /// Last generated values, keyed by the scoped data point, independent of later manual edits.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub labels: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub interfaces: String,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssemblyGroup {
    pub plant: String,
    pub principle: i64,
    pub field: i64,
    pub points: Vec<String>,
    pub devices: Vec<AssemblyDevice>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssemblyDevice {
    pub key: String,
    pub tag: String,
    pub placement: i64,
    pub pins: std::collections::BTreeMap<String, i64>,
}

/// One schematic document of the project (a cabinet, a trade).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Schematic {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product_pack: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assembly: Option<AssemblyOrigin>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub article_mappings: Vec<ArticleMapping>,
    /// unique in the project
    pub name: String,
    /// where the file lies, relative to the project file and with `/` (`Schrank 1/Anlage.ewf`); unique in the project
    pub path: String,
    pub format: SchematicFormat,
    pub cabinet: Option<Id<Cabinet>>,
    pub trade: Option<Id<Trade>>,
}

impl Schematic {
    /// The path with `/` and without surrounding blanks, as it is compared.
    pub fn file(&self) -> String {
        self.path.trim().replace('\\', "/")
    }
}

impl Linked for Schematic {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> = self.cabinet.map(ObjectId::from).into_iter().collect();
        out.extend(self.trade.map(ObjectId::from));
        out
    }

    fn name(&self) -> String {
        self.name.clone()
    }

    fn unique_key(&self) -> Option<String> {
        (!self.name.is_empty()).then(|| self.name.clone())
    }
}
