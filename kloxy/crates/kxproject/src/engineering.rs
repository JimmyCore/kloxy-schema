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
    pub quantity: f64,
    /// unit of the quantity (`Stk`, `m`); empty: pieces
    pub unit: String,
    pub text: String,
    pub purpose: ArticlePurpose,
    pub plant: Option<Id<Plant>>,
    pub cabinet: Option<Id<Cabinet>>,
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
        vec![ObjectId::from(self.plant)]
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
            "article" => self.article = v.to_string(),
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
    /// Sets the field `key` (as the catalog names it) from what a person typed. Plant, aggregate, function and number
    /// make its key and are not set this way: a channel is bound to the key.
    pub fn set(&mut self, key: &str, input: &str) -> Result<(), String> {
        let v = input.trim();
        match key {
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
