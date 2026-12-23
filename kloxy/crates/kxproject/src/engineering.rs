//! Objects of the project that no sheet has to draw: articles the project needs besides its devices (spare parts,
//! glands, small material) and the data points of its plants.

use crate::kinds::{Linked, ObjectId};
use crate::{Cabinet, Id, Plant};

choice! {
    /// What a project article is for.
    ArticlePurpose {
        #[default]
        SparePart = "spare-part", "Ersatzteil";
        Gland = "gland", "Verschraubung";
        SmallMaterial = "small-material", "Kleinmaterial";
        Other = "other", "Sonstiges";
    }
}

/// An article the project needs besides the devices of its schematics: a spare part, glands, small material. It is
/// counted in the bill of materials and the offer like a device with that article.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ProjectArticle {
    /// article number of the article master
    pub article: String,
    #[serde(skip_serializing_if = "kxcatalog::identity::ArticleKey::is_empty")]
    pub article_key: kxcatalog::identity::ArticleKey,
    pub quantity: f64,
    /// unit of the quantity (`Stk`, `m`); empty: pieces
    pub unit: String,
    pub text: String,
    pub purpose: ArticlePurpose,
    pub plant: Option<Id<Plant>>,
    pub cabinet: Option<Id<Cabinet>>,
}

/// The unit of what is counted in pieces, as a device is.
pub const PIECES: &str = "St";

/// A unit that counts pieces (`St`, `Stk`, none).
pub fn in_pieces(unit: &str) -> bool {
    matches!(unit.trim().to_lowercase().as_str(), "" | "st" | "stk" | "stück" | "pce" | "pcs")
}

impl ProjectArticle {
    pub fn bind_article(&mut self, source: &dyn kxcatalog::repository::Articles) {
        if !self.article_key.is_empty() || self.article.trim().is_empty() {
            return;
        }
        if let Some(p) = source.unique_article(&self.article) {
            let key = p.article_key();
            if !key.is_empty() {
                self.article_key = key;
            }
        }
    }

    /// The unit as lists and offers show it: `St` for pieces, else its own (`m`).
    pub fn unit_shown(&self) -> &str {
        if in_pieces(&self.unit) {
            PIECES
        } else {
            self.unit.trim()
        }
    }
}

impl Linked for ProjectArticle {
    fn refs(&self) -> Vec<ObjectId> {
        self.plant.map(ObjectId::from).into_iter().chain(self.cabinet.map(ObjectId::from)).collect()
    }

    fn name(&self) -> String {
        let what = if self.article.is_empty() { self.text.as_str() } else { self.article.as_str() };
        format!("{} {what}", self.purpose.label())
    }
}

choice! {
    /// The function of a data point after AKS (VDI 3814).
    PointFunction {
        #[default]
        Alarm = "A", "Alarm / Störung";
        State = "B", "Betriebsmeldung";
        Feedback = "R", "Rückmeldung";
        Switch = "S", "Schaltbefehl";
        Measure = "X", "Messwert";
        Setpoint = "Y", "Stellbefehl";
    }
}

impl PointFunction {
    /// The class of hardware channel the function needs when it is wired.
    pub fn io(self) -> IoKind {
        match self {
            PointFunction::Alarm | PointFunction::State | PointFunction::Feedback => IoKind::Di,
            PointFunction::Switch => IoKind::Do,
            PointFunction::Measure => IoKind::Ai,
            PointFunction::Setpoint => IoKind::Ao,
        }
    }
}

choice! {
    /// How a data point reaches the automation station: a hardware channel of a class, or a value of a bus device.
    IoKind {
        #[default]
        Di = "DI", "Digitaler Eingang";
        Do = "DO", "Digitaler Ausgang";
        Ai = "AI", "Analoger Eingang";
        Ao = "AO", "Analoger Ausgang";
        Bus = "BUS", "Buswert";
    }
}

impl IoKind {
    /// The channel class of a wired data point; none for a bus value.
    pub fn class(self) -> Option<kxmodel::IoClass> {
        match self {
            IoKind::Di => Some(kxmodel::IoClass::Di),
            IoKind::Do => Some(kxmodel::IoClass::Do),
            IoKind::Ai => Some(kxmodel::IoClass::Ai),
            IoKind::Ao => Some(kxmodel::IoClass::Ao),
            IoKind::Bus => None,
        }
    }
}

choice! {
    /// The BACnet object type a data point is shown as towards the building management.
    BacnetObject {
        #[default]
        None = "none", "Kein";
        AnalogInput = "AI", "Analog Input";
        AnalogOutput = "AO", "Analog Output";
        AnalogValue = "AV", "Analog Value";
        BinaryInput = "BI", "Binary Input";
        BinaryOutput = "BO", "Binary Output";
        BinaryValue = "BV", "Binary Value";
        MultiStateInput = "MI", "Multi-state Input";
        MultiStateOutput = "MO", "Multi-state Output";
        MultiStateValue = "MV", "Multi-state Value";
    }
}

/// A data point of a plant (`H12.PU001.S01`): what the automation station reads or writes of an aggregate. Its hardware
/// channel is kept by the PLC project of the schematic under [`DataPoint::key`].
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DataPoint {
    pub plant: Id<Plant>,
    /// AKS code and number of the aggregate (`PU001`)
    pub aggregate: String,
    pub function: PointFunction,
    /// running number per aggregate and function (`S01` → 1)
    pub number: u32,
    pub io: IoKind,
    /// signal of the field device (`Pt1000`, `0-10V`); empty: the article of the device says it
    pub signal: String,
    pub text: String,
    /// alarm class of the building management (`A`, `B`, `C`)
    pub alarm_class: String,
    pub bacnet: BacnetObject,
    /// BACnet instance; 0: none given
    pub bacnet_instance: u32,
    /// the bus device whose value it is; set only for a bus value
    pub device: Option<Id<crate::BusDevice>>,
    /// the value on that device as its profile names it (register, object, group object)
    pub address: String,
}

impl DataPoint {
    /// Function letter and number (`S01`).
    pub fn code(&self) -> String {
        format!("{}{:02}", self.function.code(), self.number)
    }

    /// The key the PLC project binds a channel to (`H12.PU001.S01`), given the code of its plant.
    pub fn key(&self, plant_code: &str) -> String {
        format!("{plant_code}.{}.{}", self.aggregate.trim(), self.code())
    }
}

impl Linked for DataPoint {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out = vec![ObjectId::from(self.plant)];
        out.extend(self.device.map(ObjectId::from));
        out
    }

    fn name(&self) -> String {
        format!("{}.{} {}", self.aggregate.trim(), self.code(), self.text).trim().to_string()
    }

    fn unique_key(&self) -> Option<String> {
        (!self.aggregate.trim().is_empty()).then(|| format!("{}.{}.{}", self.plant.as_u32(), self.aggregate.trim(), self.code()))
    }
}

/// A number as a person types it: `2,5` as well as `2.5`.
fn number(v: &str) -> Result<f64, String> {
    v.replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("«{v}» ist keine Zahl."))
}

/// The value of a choice by its code or its label.
fn choose<T: Copy>(all: &[T], code: impl Fn(T) -> &'static str, label: impl Fn(T) -> &'static str, v: &str, what: &str) -> Result<T, String> {
    all.iter().copied().find(|x| code(*x).eq_ignore_ascii_case(v) || label(*x).eq_ignore_ascii_case(v)).ok_or_else(|| {
        let names: Vec<&str> = all.iter().map(|x| label(*x)).collect();
        format!("«{v}» ist kein {what}: {}.", names.join(", "))
    })
}

impl ProjectArticle {
    /// Sets the field `key` (as the catalog names it) from what a person typed.
    pub fn set(&mut self, key: &str, input: &str) -> Result<(), String> {
        let v = input.trim();
        match key {
            "article" => {
                if self.article != v {
                    self.article = v.to_string();
                    self.article_key = Default::default();
                }
            }
            "quantity" => self.quantity = number(v)?,
            "unit" => self.unit = v.to_string(),
            "text" => self.text = v.to_string(),
            "purpose" => self.purpose = choose(ArticlePurpose::ALL, ArticlePurpose::code, ArticlePurpose::label, v, "Zweck")?,
            _ => return Err(format!("«{key}» ist keine Angabe eines Projektartikels.")),
        }
        Ok(())
    }
}

impl DataPoint {
    /// Sets the field `key` (as the catalog names it) from what a person typed. The plant is an object and is not set
    /// this way; aggregate, function and number change the key, and the caller lets a channel bound to it follow.
    pub fn set(&mut self, key: &str, input: &str) -> Result<(), String> {
        let v = input.trim();
        match key {
            "aggregate" if v.is_empty() => return Err("Das Aggregat darf nicht leer sein (z. B. PU001).".into()),
            "aggregate" => self.aggregate = v.to_uppercase(),
            "function" => {
                self.function = choose(PointFunction::ALL, PointFunction::code, PointFunction::label, v, "Funktion")?;
                if self.io != IoKind::Bus {
                    self.io = self.function.io();
                }
            }
            "number" => self.number = v.parse().ok().filter(|n| *n > 0).ok_or_else(|| format!("«{v}» ist keine Nummer (ganze Zahl ab 1)."))?,
            // function letter and number (`S01`); the letter alone leaves the number to the caller (0)
            "code" => {
                let digits = v.find(|c: char| c.is_ascii_digit()).unwrap_or(v.len());
                let (letter, number) = v.split_at(digits);
                self.function = choose(PointFunction::ALL, PointFunction::code, PointFunction::label, letter, "Funktion").map_err(|_| format!("«{v}» ist kein Datenpunkt wie S01."))?;
                if self.io != IoKind::Bus {
                    self.io = self.function.io();
                }
                self.number = if number.is_empty() { 0 } else { number.parse().ok().filter(|n| *n > 0).ok_or_else(|| format!("«{v}» ist kein Datenpunkt wie S01."))? };
            }
            "text" => self.text = v.to_string(),
            "signal" => self.signal = v.to_string(),
            "alarm_class" => self.alarm_class = v.to_string(),
            "bacnet" if v.is_empty() => self.bacnet = BacnetObject::None,
            "bacnet" => self.bacnet = choose(BacnetObject::ALL, BacnetObject::code, BacnetObject::label, v, "BACnet-Objekt")?,
            "bacnet_instance" if v.is_empty() => self.bacnet_instance = 0,
            "bacnet_instance" => self.bacnet_instance = v.parse().map_err(|_| format!("«{v}» ist keine BACnet-Instanz (ganze Zahl ab 0)."))?,
            _ => return Err(format!("«{key}» ist keine Angabe eines Datenpunkts, die sich in der Liste setzen lässt.")),
        }
        Ok(())
    }
}

/// What [`crate::Project::take_objects`] did.
#[derive(Debug, Default)]
pub struct TakenObjects {
    /// the changes of the project file, in order
    pub deltas: Vec<crate::Delta>,
    pub articles: usize,
    pub points: usize,
    /// data points the project file already held the same way
    pub same: usize,
    /// what stays with the schematic: the data points the project file holds differently, with their plants
    pub left: crate::Project,
}

impl crate::Project {
    /// A generated drawing carries IDs in its geometry. Reusing a retired ID would
    /// reconnect it to unrelated history, so preserve the entire graph or decline.
    fn take_graph(&mut self, own: &Self, schematic: Id<crate::Schematic>) -> Result<TakenObjects, crate::EditError> {
        use crate::{Delta, EditError, Object};
        if !own.objects().schematics.is_empty() || !self.objects().schematics.contains(schematic) {
            return Err(EditError::Broken("Ungültige Schemazuordnung.".into()));
        }
        let mut delta = Delta::default();
        for (id, _) in own.objects().all() {
            if self.objects().allocated(id) {
                return Err(EditError::Broken(format!("{}: Objektkennung im Zielprojekt bereits verwendet. Schema separat übernehmen.", id.code())));
            }
            let mut object = own.objects().object(id).expect("listed object");
            if let Object::Plant(plant) = &mut object {
                plant.schematic = self.plant_home(Some(schematic));
            }
            delta.objects.push((id, None, Some(object)));
        }
        for (key, item) in own.planning.items() {
            if self.planning.items().contains_key(key) {
                return Err(EditError::Broken(format!("{key}: Planung im Zielprojekt bereits vorhanden.")));
            }
            delta.planning.insert(key.clone(), (None, Some(item.clone())));
        }
        for (holder, attribute, value) in own.values() {
            delta.values.push(((holder, attribute), None, Some(value.clone())));
        }
        let mut staged = self.clone();
        if staged.reapply(&delta)?.kept != 0 {
            return Err(EditError::Broken("Objekte konnten nicht vollständig übernommen werden.".into()));
        }
        *self = staged;
        Ok(TakenObjects { articles: own.objects().articles.len(), points: own.objects().data_points.len(), deltas: vec![delta], ..Default::default() })
    }

    /// Takes the project articles and data points of `own` (the objects of a schematic without a project) into this
    /// project file, which the schematic joins as `schematic`. A plant goes by its code; one the project lacks is added.
    /// A data point whose key the project already has is dropped when it is the same, and stays in `left` when it
    /// differs: the drafter chooses.
    pub fn take_objects(&mut self, own: &crate::Project, schematic: Id<crate::Schematic>) -> Result<TakenObjects, crate::EditError> {
        use crate::{Edit, Object};
        if own.objects().all().iter().any(|(id, _)| !matches!(id, ObjectId::Plant(_) | ObjectId::ProjectArticle(_) | ObjectId::DataPoint(_))) {
            return self.take_graph(own, schematic);
        }
        let mut out = TakenObjects { left: own.clone(), ..TakenObjects::default() };
        if !own.planning.empty() {
            let delta = self.adopt_planning(own)?;
            out.left.planning = Default::default();
            if !delta.is_empty() {
                out.deltas.push(delta);
            }
        }
        let t = own.objects();
        let mut plants: std::collections::HashMap<Id<Plant>, Id<Plant>> = std::collections::HashMap::new();
        let mut plant_here = |p: &mut crate::Project, deltas: &mut Vec<crate::Delta>, id: Id<Plant>| -> Result<Option<Id<Plant>>, crate::EditError> {
            if let Some(x) = plants.get(&id) {
                return Ok(Some(*x));
            }
            let Some(plant) = t.plants.get(id) else { return Ok(None) };
            let here = match p.plant_of(&plant.code, Some(schematic)) {
                Some(x) => x,
                None => {
                    let new = Plant { schematic: p.plant_home(Some(schematic)), devices: Vec::new(), scopes: Vec::new(), serves: Vec::new(), cabinet: None, trade: None, ..plant.clone() };
                    let a = p.apply(&Edit::Add(Object::Plant(new)))?;
                    deltas.push(a.delta);
                    match a.new {
                        Some(ObjectId::Plant(x)) => x,
                        _ => return Ok(None),
                    }
                }
            };
            plants.insert(id, here);
            Ok(Some(here))
        };
        let mut gone: Vec<ObjectId> = Vec::new();
        for (id, a) in t.articles.iter() {
            let plant = match a.plant {
                Some(x) => plant_here(self, &mut out.deltas, x)?,
                None => None,
            };
            out.deltas.push(self.apply(&Edit::Add(Object::ProjectArticle(ProjectArticle { plant, cabinet: None, ..a.clone() })))?.delta);
            out.articles += 1;
            gone.push(id.into());
        }
        for (id, d) in t.data_points.iter() {
            let Some(plant) = plant_here(self, &mut out.deltas, d.plant)? else { continue };
            let mine = DataPoint { plant, ..d.clone() };
            let code = self.objects().plants.get(plant).map(|x| x.code.clone()).unwrap_or_default();
            let there = self.objects().data_points.iter().find(|(_, x)| x.plant == plant && x.key(&code) == mine.key(&code)).map(|(_, x)| x.clone());
            match there {
                None => {
                    out.deltas.push(self.apply(&Edit::Add(Object::DataPoint(mine)))?.delta);
                    out.points += 1;
                }
                Some(x) if x == mine => out.same += 1,
                Some(_) => continue,
            }
            gone.push(id.into());
        }
        for id in gone {
            out.left.apply(&Edit::Remove(id))?;
        }
        Ok(out)
    }
}
