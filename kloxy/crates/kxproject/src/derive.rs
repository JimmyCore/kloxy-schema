//! Making a plant from a plant type, and deriving what follows from its aggregates: the data points (from the
//! template of the aggregate type, or from the device profile when the aggregate is on a bus), the bus device of an
//! aggregate on a bus, its consumer data and the BACnet objects. Nothing is guessed: what is not known stays empty and
//! is listed by [`Project::missing`]. What the planner set stays when deriving again.

use crate::{Aggregate, BacnetObject, BusDevice, Connection, Consumer, Current, DataPoint, Delta, Edit, Id, IoKind, Linked, Object, ObjectId, Plant, PointFunction, Project, StartKind, Voltage};
use kxcatalog::{repository::EngineeringCatalog, Channel, DeviceProfile, Function};
use serde::Serialize;
use std::collections::BTreeMap;

/// What the company decided about deriving.
#[derive(Clone, Copy, Debug, Default)]
pub struct DeriveRules {
    /// first BACnet instance of every object type; none: data points get no BACnet object
    pub bacnet_first: Option<u32>,
}

/// What deriving did.
#[derive(Debug, Default)]
pub struct Derived {
    pub deltas: Vec<Delta>,
    pub points: usize,
    pub devices: usize,
    pub consumers: usize,
}

impl Derived {
    pub fn message(&self) -> String {
        let mut parts = Vec::new();
        if self.points > 0 {
            parts.push(format!("{} Datenpunkte", self.points));
        }
        if self.devices > 0 {
            parts.push(format!("{} Busgeräte", self.devices));
        }
        if self.consumers > 0 {
            parts.push(format!("{} Verbraucher", self.consumers));
        }
        if parts.is_empty() {
            "Nichts abzuleiten: alles ist schon da.".into()
        } else {
            format!("Abgeleitet: {}.", parts.join(", "))
        }
    }
}

/// What to make a plant of.
pub struct NewPlant<'a> {
    /// the schematic that draws it
    pub schematic: Option<Id<crate::Schematic>>,
    /// the id of the plant type in the catalog
    pub plant_type: &'a str,
    pub code: &'a str,
    /// empty: the name of the plant type
    pub name: &'a str,
    pub options: &'a BTreeMap<String, String>,
}

/// What a plant made from a type holds.
#[derive(Debug)]
pub struct PlantMade {
    pub plant: Id<Plant>,
    pub aggregates: usize,
    pub derived: Derived,
}

/// What kind of gap a [`Missing`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MissingKind {
    Type,
    Parameter,
    Article,
    Profile,
    Bus,
    Address,
    Point,
    Consumer,
    Bacnet,
    Station,
}

/// A value the plant lacks.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Missing {
    pub object: ObjectId,
    pub kind: MissingKind,
    /// a sentence for the list, German
    pub text: String,
}

fn point_function(f: Function) -> PointFunction {
    PointFunction::from_code(&f.letter().to_string()).unwrap_or_default()
}

fn io_of(c: Channel) -> IoKind {
    IoKind::from_code(c.code()).unwrap_or_default()
}

/// The BACnet object a data point is shown as towards the building management.
fn bacnet_of(f: PointFunction) -> BacnetObject {
    match f {
        PointFunction::Alarm | PointFunction::State | PointFunction::Feedback => BacnetObject::BinaryInput,
        PointFunction::Switch => BacnetObject::BinaryOutput,
        PointFunction::Measure => BacnetObject::AnalogInput,
        PointFunction::Setpoint => BacnetObject::AnalogOutput,
    }
}

fn number(v: &str) -> Option<f64> {
    v.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite())
}

/// The value of a parameter of an aggregate: its own, else the data of its article, else the default of its type.
pub(crate) fn value_of(cat: &dyn EngineeringCatalog, a: &Aggregate, key: &str) -> Option<String> {
    let own = a.params.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let article = || product_of(cat, a).and_then(|p| p.data.get(key)).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let default = || cat.aggregate_type(&a.aggregate_type).and_then(|t| t.params.iter().find(|p| p.key == key)).and_then(|p| p.default.clone()).filter(|v| !v.is_empty());
    own.or_else(article).or_else(default)
}

/// The data of the article of an aggregate in the catalog.
pub(crate) fn product_of<'c>(cat: &'c dyn EngineeringCatalog, a: &Aggregate) -> Option<&'c kxcatalog::Product> {
    cat.resolve_article(&a.article, &a.article_key).product()
}

fn verify_version(cat: &dyn EngineeringCatalog, a: &Aggregate) -> Result<(), String> {
    if let Some(pin) = &a.interface {
        if cat.aggregate_type(&a.aggregate_type).is_none_or(|ty| ty.meta.version != pin.type_version)
            || !product_of(cat, a).is_some_and(|p| p.meta.version == pin.article_version && p.aggregate_type == a.aggregate_type)
        {
            return Err(format!("{}: Geräte- oder Artikelversion geändert. Ersatz prüfen.", a.tag()));
        }
    }
    Ok(())
}
/// The power of an aggregate in kW.
fn power_of(cat: &dyn EngineeringCatalog, a: &Aggregate) -> Option<f64> {
    value_of(cat, a, "power_kw").and_then(|v| number(&v))
}

fn consumer_of(cat: &dyn EngineeringCatalog, a: &Aggregate) -> Option<Consumer> {
    let power = power_of(cat, a)?;
    let volts = value_of(cat, a, "voltage_v").and_then(|v| number(&v));
    let start = match value_of(cat, a, "start").and_then(|v| StartKind::from_code(&v)) {
        Some(s) => s,
        None if value_of(cat, a, "drive").is_some_and(|d| d == "fu") => StartKind::Converter,
        None => StartKind::Direct,
    };
    Some(Consumer {
        aggregate: Id::from_u32(0),
        power_kw: Some(power),
        voltage: volts.map(|volts| Voltage { volts, current: Current::Ac }),
        start,
        protection: value_of(cat, a, "protection").unwrap_or_default(),
        switching: value_of(cat, a, "switching").unwrap_or_default(),
        cable: value_of(cat, a, "cable").unwrap_or_default(),
    })
}

impl Project {
    /// The device profile of the bus device of an aggregate: the device's own, else the one its article names.
    fn profile_of<'c>(&self, cat: &'c dyn EngineeringCatalog, a: &Aggregate, device: Option<&BusDevice>) -> Option<&'c DeviceProfile> {
        let own = device.map(|d| d.profile.as_str()).filter(|p| !p.is_empty());
        let key = own.or_else(|| product_of(cat, a).map(|p| p.profile.as_str()).filter(|p| !p.is_empty()))?;
        cat.device_profile(key)
    }

    fn device_of(&self, aggregate: Id<Aggregate>) -> Option<(Id<BusDevice>, &BusDevice)> {
        self.objects().bus_devices.iter().find(|(_, d)| d.aggregate == Some(aggregate))
    }

    /// Makes a plant of the plant type `type_id` with its options: the plant, its aggregates, and what follows from
    /// them. All or none.
    pub fn make_plant(&mut self, cat: &dyn EngineeringCatalog, new: &NewPlant, rules: &DeriveRules) -> Result<(PlantMade, Vec<Delta>), String> {
        self.make_plant_with(cat, new, rules, |_| Ok(()))
    }

    pub(crate) fn make_plant_with(
        &mut self,
        cat: &dyn EngineeringCatalog,
        new: &NewPlant,
        rules: &DeriveRules,
        configure: impl Fn(&mut Aggregate) -> Result<(), String>,
    ) -> Result<(PlantMade, Vec<Delta>), String> {
        let NewPlant { schematic, plant_type: type_id, code, name, options } = *new;
        let ty = cat.plant_type(type_id).ok_or_else(|| format!("Den Anlagentyp «{type_id}» gibt es im Katalog nicht."))?;
        let code = code.trim().trim_start_matches('=').trim();
        if code.is_empty() {
            return Err("Der Anlagencode darf nicht leer sein.".into());
        }
        cat.check_interfaces(ty)?;
        let planned = ty.plan(options)?;
        let backup = self.clone();
        let result = (|| {
            let mut deltas = Vec::new();
            let mut given = options.clone();
            for o in &ty.options {
                if let Some(v) = o.default.clone().filter(|_| !given.contains_key(&o.key)) {
                    given.insert(o.key.clone(), v);
                }
            }
            let plant = Plant {
                code: code.to_string(),
                name: if name.trim().is_empty() { ty.name.clone() } else { name.trim().to_string() },
                schematic: self.plant_home(schematic),
                plant_type: ty.meta.id.clone(),
                options: given,
                ..Plant::default()
            };
            let applied = self.apply(&Edit::Add(Object::Plant(plant))).map_err(|e| e.to_string())?;
            let plant = match applied.new {
                Some(ObjectId::Plant(p)) => p,
                _ => return Err("Die Anlage wurde nicht angelegt.".to_string()),
            };
            deltas.push(applied.delta);
            for p in &planned {
                let type_name = cat.aggregate_type(&p.aggregate_type).map(|t| (t.name.clone(), t.meta.version));
                let mut aggregate = Aggregate {
                    plant,
                    code: p.code.clone(),
                    number: p.number.clone(),
                    name: if p.name.is_empty() { type_name.as_ref().map(|t| t.0.clone()).unwrap_or_default() } else { p.name.clone() },
                    aggregate_type: p.aggregate_type.clone(),
                    type_seen: type_name.map(|t| t.1).unwrap_or(0),
                    article: p.article.clone(),
                    article_key: cat.resolve_article(&p.article, &Default::default()).product().map(|p| p.article_key()).unwrap_or_default(),
                    interface: p.interface.clone(),
                    params: p.params.clone(),
                    connection: if p.connection == "bus" { Connection::Bus } else { Connection::Wired },
                    ..Aggregate::default()
                };
                configure(&mut aggregate)?;
                deltas.push(self.apply(&Edit::Add(Object::Aggregate(aggregate))).map_err(|e| e.to_string())?.delta);
            }
            let derived = self.derive_plant(cat, plant, rules)?;
            deltas.extend(derived.deltas.iter().cloned());
            Ok((PlantMade { plant, aggregates: planned.len(), derived }, deltas))
        })();
        if result.is_err() {
            *self = backup;
        }
        result
    }

    /// Derives what the aggregates of `plant` need and the project lacks: data points, bus devices, consumers. What is
    /// there stays as it is. All or none.
    pub fn derive_plant(&mut self, cat: &dyn EngineeringCatalog, plant: Id<Plant>, rules: &DeriveRules) -> Result<Derived, String> {
        if self.objects().plants.get(plant).is_none() {
            return Err("Die Anlage gibt es nicht (mehr).".into());
        }
        let backup = self.clone();
        let result = (|| {
            let mut out = Derived::default();
            let mut aggregates: Vec<(Id<Aggregate>, Aggregate)> = self.objects().aggregates.iter().filter(|(_, a)| a.plant == plant).map(|(i, a)| (i, a.clone())).collect();
            aggregates.sort_by(|a, b| (a.1.code.as_str(), a.1.number.as_str()).cmp(&(b.1.code.as_str(), b.1.number.as_str())));
            for (id, a) in aggregates {
                verify_version(cat, &a)?;
                let tag = a.tag();
                // an aggregate on a bus has a bus device; it is made when the aggregate has none
                let mut device = self.device_of(id).map(|(i, d)| (i, d.clone()));
                if a.connection == Connection::Bus && device.is_none() {
                    let profile = product_of(cat, &a).map(|p| p.profile.clone()).unwrap_or_default();
                    let new = BusDevice { name: format!("{} {tag}", a.name).trim().to_string(), aggregate: Some(id), article: a.article.clone(), profile, ..BusDevice::default() };
                    let applied = self.apply(&Edit::Add(Object::BusDevice(new.clone()))).map_err(|e| e.to_string())?;
                    if let Some(ObjectId::BusDevice(d)) = applied.new {
                        device = Some((d, new));
                    }
                    out.deltas.push(applied.delta);
                    out.devices += 1;
                }
                if let Some(ty) = cat.aggregate_type(&a.aggregate_type) {
                    let profile = self.profile_of(cat, &a, device.as_ref().map(|d| &d.1));
                    // the device names the profile its article gave
                    if let (Some(pr), Some((did, d))) = (profile, device.as_mut()) {
                        if d.profile.is_empty() {
                            d.profile = pr.meta.id.clone();
                            out.deltas.push(self.apply(&Edit::Set(ObjectId::BusDevice(*did), Object::BusDevice(d.clone()))).map_err(|e| e.to_string())?.delta);
                        }
                    }
                    for ep in ty.expected_points(&a.params) {
                        let t = ep.template;
                        let function = point_function(t.function);
                        let n: u32 = ep.code[1..].parse().unwrap_or(0);
                        let there =
                            self.objects().data_points.iter().find(|(_, d)| d.plant == plant && d.aggregate.trim() == tag && d.function == function && d.number == n).map(|(i, d)| (i, d.clone()));
                        if let Some((pid, d)) = there {
                            // a bus value still without its place in the device gets it once the profile is known
                            let value = profile.filter(|_| d.io == IoKind::Bus && d.address.trim().is_empty() && !t.key.is_empty()).and_then(|p| p.value(&t.key));
                            if let Some(v) = value {
                                let filled = DataPoint { address: v.address.clone(), device: d.device.or(device.as_ref().map(|x| x.0)), ..d };
                                out.deltas.push(self.apply(&Edit::Set(ObjectId::DataPoint(pid), Object::DataPoint(filled))).map_err(|e| e.to_string())?.delta);
                                out.points += 1;
                            }
                            continue;
                        }
                        // a bus aggregate takes a keyed point from its profile; without a profile it is a bus value to fill in,
                        // with a profile that lacks the key it stays on its own channel
                        let keyed = a.connection == Connection::Bus && !t.key.is_empty();
                        let value = if keyed { profile.and_then(|p| p.value(&t.key)) } else { None };
                        let on_bus = value.is_some() || (keyed && profile.is_none()) || t.channel == Channel::Bus;
                        let io = if on_bus { IoKind::Bus } else { io_of(t.channel) };
                        let mut point = DataPoint {
                            plant,
                            aggregate: tag.clone(),
                            function,
                            number: n,
                            io,
                            signal: t.signal.clone(),
                            text: t.text.clone(),
                            device: if on_bus { device.as_ref().map(|d| d.0) } else { None },
                            address: value.map(|v| v.address.clone()).unwrap_or_default(),
                            ..DataPoint::default()
                        };
                        if let Some(first) = rules.bacnet_first {
                            point.bacnet = bacnet_of(function);
                            point.bacnet_instance = self.next_bacnet_instance(point.bacnet, first);
                        }
                        out.deltas.push(self.apply(&Edit::Add(Object::DataPoint(point))).map_err(|e| e.to_string())?.delta);
                        out.points += 1;
                    }
                }
                if let Some(mut c) = consumer_of(cat, &a) {
                    c.aggregate = id;
                    let existing = self.objects().consumers.iter().find(|(_, x)| x.aggregate == id).map(|(i, x)| (i, x.clone()));
                    match existing {
                        None => {
                            out.deltas.push(self.apply(&Edit::Add(Object::Consumer(c))).map_err(|e| e.to_string())?.delta);
                            out.consumers += 1;
                        }
                        Some((cid, x)) => {
                            // what the planner set stays; only a gap is filled
                            let mut filled = Consumer { power_kw: x.power_kw.or(c.power_kw), voltage: x.voltage.or(c.voltage), ..x.clone() };
                            if filled.power_kw == c.power_kw && filled.voltage == c.voltage && filled.start == c.start {
                                if filled.protection.is_empty() {
                                    filled.protection = c.protection;
                                }
                                if filled.switching.is_empty() {
                                    filled.switching = c.switching;
                                }
                                if filled.cable.is_empty() {
                                    filled.cable = c.cable;
                                }
                            }
                            if filled != x {
                                out.deltas.push(self.apply(&Edit::Set(ObjectId::Consumer(cid), Object::Consumer(filled))).map_err(|e| e.to_string())?.delta);
                                out.consumers += 1;
                            }
                        }
                    }
                }
            }
            Ok(out)
        })();
        if result.is_err() {
            *self = backup;
        }
        result
    }

    /// The next free BACnet instance of an object type: after the highest in the project, from `first`.
    fn next_bacnet_instance(&self, object: BacnetObject, first: u32) -> u32 {
        self.objects().data_points.iter().filter(|(_, d)| d.bacnet == object && d.bacnet_instance > 0).map(|(_, d)| d.bacnet_instance + 1).max().unwrap_or(first).max(first)
    }

    /// What the plant still lacks, in the order of its aggregates: values the planner has to give, devices to place
    /// on a bus, data points not yet derived. Nothing here blocks anything.
    pub fn missing(&self, cat: &dyn EngineeringCatalog, plant: Id<Plant>) -> Vec<Missing> {
        let mut out = Vec::new();
        let Some(p) = self.objects().plants.get(plant) else { return out };
        let at = ObjectId::from(plant);
        if p.station.is_none() {
            out.push(Missing { object: at, kind: MissingKind::Station, text: format!("Anlage ={}: die Automationsstation fehlt.", p.code) });
        }
        let mut aggregates: Vec<(Id<Aggregate>, &Aggregate)> = self.objects().aggregates.iter().filter(|(_, a)| a.plant == plant).collect();
        aggregates.sort_by(|a, b| (a.1.code.as_str(), a.1.number.as_str()).cmp(&(b.1.code.as_str(), b.1.number.as_str())));
        for (id, a) in aggregates {
            let tag = a.tag();
            let at = ObjectId::from(id);
            let mut add = |kind, text: String| out.push(Missing { object: at, kind, text: format!("{tag}: {text}") });
            let ty = cat.aggregate_type(&a.aggregate_type);
            match ty {
                None if a.aggregate_type.is_empty() => add(MissingKind::Type, "der Aggregattyp fehlt.".into()),
                None => add(MissingKind::Type, format!("den Aggregattyp «{}» gibt es im Katalog nicht.", a.aggregate_type)),
                Some(t) => {
                    for d in &t.params {
                        if d.default.is_none() && a.params.get(&d.key).is_none_or(|v| v.trim().is_empty()) && !product_of(cat, a).is_some_and(|x| x.data.contains_key(&d.key)) {
                            add(MissingKind::Parameter, format!("{} fehlt.", d.label));
                        }
                    }
                }
            }
            if a.article.trim().is_empty() {
                add(MissingKind::Article, "der Artikel fehlt.".into());
            } else if let Some(message) = article_issue(cat, a) {
                add(MissingKind::Article, message);
            }
            let device = self.device_of(id);
            if a.connection == Connection::Bus {
                match device {
                    None => add(MissingKind::Bus, "das Busgerät fehlt (ableiten legt es an).".into()),
                    Some((_, d)) => {
                        if d.segment.is_none() {
                            add(MissingKind::Bus, "das Busgerät sitzt an keinem Bussegment.".into());
                        }
                        if d.address.trim().is_empty() {
                            add(MissingKind::Address, "die Busadresse fehlt.".into());
                        }
                        if self.profile_of(cat, a, Some(d)).is_none() {
                            add(MissingKind::Profile, "das Geräteprofil fehlt: der Artikel nennt keines.".into());
                        }
                    }
                }
            }
            if let Some(t) = ty {
                for ep in t.expected_points(&a.params) {
                    let function = point_function(ep.template.function);
                    let n: u32 = ep.code[1..].parse().unwrap_or(0);
                    if !self.objects().data_points.iter().any(|(_, d)| d.plant == plant && d.aggregate.trim() == tag && d.function == function && d.number == n) {
                        add(MissingKind::Point, format!("der Datenpunkt {} {} fehlt.", ep.code, ep.template.text));
                    }
                }
            }
            if power_of(cat, a).is_some() {
                match self.objects().consumers.iter().find(|(_, c)| c.aggregate == id) {
                    None => add(MissingKind::Consumer, "der Verbraucher fehlt (ableiten legt ihn an).".into()),
                    Some((_, c)) => {
                        if c.voltage.is_none() {
                            add(MissingKind::Consumer, "die Spannung fehlt.".into());
                        }
                        if !self.equipment(cat, ObjectId::Aggregate(id)).is_ok_and(|v| v.is_some_and(|c| !c.protection.is_empty() && !c.switching.is_empty() && !c.cable.is_empty())) {
                            add(MissingKind::Consumer, "Schutz, Schaltgerät oder Kabel sind noch nicht gewählt.".into());
                        }
                    }
                }
            }
        }
        for (_, d) in self.objects().data_points.iter().filter(|(_, d)| d.plant == plant) {
            let key = d.name();
            let at = ObjectId::from(plant);
            if d.io == IoKind::Bus {
                if d.device.is_none() {
                    out.push(Missing { object: at, kind: MissingKind::Bus, text: format!("{key}: der Buswert hat kein Busgerät.") });
                } else if d.address.trim().is_empty() {
                    out.push(Missing { object: at, kind: MissingKind::Address, text: format!("{key}: die Adresse im Gerät fehlt.") });
                }
            }
            if d.bacnet != BacnetObject::None && d.bacnet_instance == 0 {
                out.push(Missing { object: at, kind: MissingKind::Bacnet, text: format!("{key}: die BACnet-Instanz fehlt.") });
            }
        }
        out
    }
}

fn article_issue(cat: &dyn EngineeringCatalog, a: &Aggregate) -> Option<String> {
    use kxcatalog::identity::Resolution;
    let number = a.article.trim();
    let product = match cat.resolve_article(number, &a.article_key) {
        Resolution::Found(p) => p,
        Resolution::Missing => return Some(format!("Artikel «{number}» fehlt im Katalog.")),
        Resolution::Ambiguous => return Some(format!("Artikel «{number}» ist nicht eindeutig.")),
        Resolution::Conflict => return Some(format!("Die Kennungen des Artikels «{number}» widersprechen sich.")),
    };
    if product.meta.status != kxcatalog::Status::Deprecated {
        return None;
    }
    let replacement = product.meta.successor.as_deref().and_then(|id| cat.product(id)).filter(|p| p.meta.status == kxcatalog::Status::Released);
    let hint = replacement.map(|p| format!(" Ersatzvorschlag: {} {} ({}).", p.maker, p.typ, p.article_no)).unwrap_or_default();
    Some(format!("Artikel «{number}» ist abgekündigt.{hint}"))
}

/// A company-approved combination. Never extrapolate to a higher rating or another starting method.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Rating {
    min_kw: f64,
    max_kw: f64,
    voltage_v: f64,
    start: String,
    protection: String,
    switching: String,
    cable: String,
}

fn rating(table: &str, kw: f64, volts: f64, start: &str) -> Result<Rating, String> {
    let rows: Vec<Rating> = serde_json::from_str(table).map_err(|e| format!("Ungültige Auslegungstabelle: {e}"))?;
    if !kw.is_finite()
        || kw <= 0.
        || !volts.is_finite()
        || volts <= 0.
        || rows.iter().any(|r| r.min_kw < 0. || r.max_kw <= r.min_kw || r.voltage_v <= 0. || [&r.start, &r.protection, &r.switching, &r.cable].iter().any(|s| s.trim().is_empty()))
    {
        return Err("Unvollständige Auslegung oder ungültiger Leistungsbereich.".into());
    }
    let mut matches = rows.into_iter().filter(|r| r.start == start && r.voltage_v == volts && r.min_kw < kw && kw <= r.max_kw);
    let row = matches.next().ok_or_else(|| format!("Keine Auslegung für {kw} kW, {volts} V, {start}."))?;
    if matches.next().is_some() {
        return Err("Mehrere Auslegungen passen. Leistungsbereiche prüfen.".into());
    }
    Ok(row)
}

impl Project {
    /// Manual choices take priority. Compute the rated selection anew on every generation, so changing the
    /// power does not leave a previously selected article in the drawing.
    pub fn equipment(&self, cat: &dyn EngineeringCatalog, object: ObjectId) -> Result<Option<Consumer>, String> {
        let ObjectId::Aggregate(id) = object else { return Ok(None) };
        let Some(a) = self.objects().aggregates.get(id) else { return Ok(None) };
        verify_version(cat, a)?;
        let Some(mut c) = consumer_of(cat, a) else { return Ok(None) };
        c.aggregate = id;
        if let Some((_, manual)) = self.objects().consumers.iter().find(|(_, x)| x.aggregate == id) {
            for (target, value) in [(&mut c.protection, &manual.protection), (&mut c.switching, &manual.switching), (&mut c.cable, &manual.cable)] {
                if !value.trim().is_empty() {
                    target.clone_from(value);
                }
            }
        }
        if let Some(table) = value_of(cat, a, "equipment_table") {
            let row = rating(&table, c.power_kw.unwrap_or_default(), c.voltage.map_or(0., |u| u.volts), c.start.code())?;
            if c.protection.is_empty() {
                c.protection = row.protection;
            }
            if c.switching.is_empty() {
                c.switching = row.switching;
            }
            if c.cable.is_empty() {
                c.cable = row.cable;
            }
        }
        Ok(Some(c))
    }
}

#[cfg(test)]
mod engineering_sizing {
    use super::*;
    #[test]
    fn exact_company_ranges_and_no_fallback() {
        let one = r#"{"min_kw":0,"max_kw":1,"voltage_v":400,"start":"direct","protection":"F1","switching":"K1","cable":"W1"}"#;
        let two = one.replace("\"min_kw\":0", "\"min_kw\":1").replace("\"max_kw\":1", "\"max_kw\":2").replace("F1", "F2");
        let table = format!("[{one},{two}]");
        assert_eq!(rating(&table, 1., 400., "direct").unwrap().protection, "F1");
        assert_eq!(rating(&table, 1.1, 400., "direct").unwrap().protection, "F2");
        assert!(rating(&table, 2.1, 400., "direct").is_err());
        assert!(rating(&table, 1., 230., "direct").is_err());
        assert!(rating(&table, 1., 400., "fu").is_err());
        assert!(rating(&format!("[{one},{one}]"), 1., 400., "direct").is_err());
    }
}
