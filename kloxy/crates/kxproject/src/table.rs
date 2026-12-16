//! Tables of the engineering objects (plants, aggregates, data points, bus segments, bus devices, stations): the columns
//! come from the field catalog, the cells are text as a person types it, and a set of cells or new rows is one change
//! that is taken whole or not at all.

use crate::fields::{self, FieldType, Subject};
use crate::{
    Aggregate, BacnetObject, BusDevice, BusKind, BusSegment, Connection, DataPoint, Delta, Edit, Id, IoKind, Object, ObjectId, ObjectKind, ObjectRef, Plant, PointFunction, Port, PortMedium, Progress,
    Project, Schematic, Station, Value,
};
use std::collections::BTreeMap;

/// The kinds a table is made for.
pub const TABLE_KINDS: [ObjectKind; 6] = [ObjectKind::Plant, ObjectKind::Aggregate, ObjectKind::DataPoint, ObjectKind::BusSegment, ObjectKind::BusDevice, ObjectKind::Station];

/// What a cell holds.
#[derive(Clone, Debug, PartialEq)]
pub enum ColumnType {
    Text,
    Number,
    Integer,
    Bool,
    /// code and German label of each choice
    Choice(Vec<(&'static str, &'static str)>),
    /// another object, written as its short name (`H12`, `H12.PU001`)
    Link(ObjectKind),
}

/// A column of a table.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub key: &'static str,
    pub label: &'static str,
    pub ty: ColumnType,
    pub writable: bool,
}

/// One row: the object and its cells in the order of the columns.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: ObjectId,
    pub cells: Vec<String>,
}

/// One cell to set.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub object: ObjectId,
    pub key: String,
    pub text: String,
}

/// What new rows made.
#[derive(Debug, Default)]
pub struct Added {
    pub ids: Vec<ObjectId>,
    pub deltas: Vec<Delta>,
}

/// Fields no table writes: the schematic of a plant follows the schematic the table belongs to.
const SKIPPED: [&str; 1] = ["schematic"];

/// The columns of the table of `kind`, in the order of the catalog: fields, then the relations that point at one object.
pub fn columns(kind: ObjectKind) -> Vec<Column> {
    let c = fields::catalog();
    let subject = Subject::Object(kind);
    let mut out: Vec<Column> = c
        .fields_of(subject)
        .map(|f| Column {
            key: f.key,
            label: f.label,
            ty: match &f.ty {
                FieldType::Choice(options) => ColumnType::Choice(options.clone()),
                FieldType::Bool => ColumnType::Bool,
                FieldType::Integer => ColumnType::Integer,
                FieldType::Number { .. } => ColumnType::Number,
                _ => ColumnType::Text,
            },
            writable: f.access.writable(),
        })
        .collect();
    for r in c.relations_of(subject).filter(|r| !r.many && !SKIPPED.contains(&r.key)) {
        if let Subject::Object(to) = r.to {
            out.push(Column { key: r.key, label: r.label, ty: ColumnType::Link(to), writable: r.access.writable() });
        }
    }
    out
}

impl Project {
    /// The short name a cell shows for the object `id` (and a cell takes back): a plant by its code, an aggregate by plant
    /// and tag, a station by its tag, the rest by name.
    pub fn cell_name(&self, id: ObjectId) -> String {
        let t = self.objects();
        match id {
            ObjectId::Plant(i) => t.plants.get(i).map(|p| p.code.clone()),
            ObjectId::Aggregate(i) => t.aggregates.get(i).map(|a| format!("{}.{}", t.plants.get(a.plant).map(|p| p.code.as_str()).unwrap_or(""), a.tag())),
            ObjectId::Station(i) => t.stations.get(i).map(|s| s.tag.clone()),
            ObjectId::BusSegment(i) => t.bus_segments.get(i).map(|s| s.name.clone()),
            ObjectId::BusDevice(i) => t.bus_devices.get(i).map(|d| d.name.clone()),
            ObjectId::Cabinet(i) => t.cabinets.get(i).map(|c| c.name.clone()),
            ObjectId::Location(i) => t.locations.get(i).map(|l| l.code.clone()),
            ObjectId::Trade(i) => t.trades.get(i).map(|x| x.code.clone()),
            ObjectId::Network(i) => t.networks.get(i).map(|n| n.name.clone()),
            other => Some(self.label(other)),
        }
        .unwrap_or_default()
    }

    /// Rows of the table of `kind` for `schematic`: the plants it sees and what hangs on them; stations and bus objects
    /// belong to the whole project.
    pub fn table(&self, kind: ObjectKind, schematic: Option<Id<Schematic>>) -> Vec<Row> {
        let cols = columns(kind);
        let seen: Vec<Id<Plant>> = self.plants_of(schematic).map(|(i, _)| i).collect();
        let mut rows = Vec::new();
        for (id, object) in self.objects().all().into_iter().filter(|(id, _)| id.kind() == kind) {
            let own = match object {
                ObjectRef::Plant(_) => seen.iter().any(|p| ObjectId::from(*p) == id),
                ObjectRef::Aggregate(a) => seen.contains(&a.plant),
                ObjectRef::DataPoint(d) => seen.contains(&d.plant),
                _ => true,
            };
            if own {
                rows.push(Row { id, cells: self.cells_of(object, &cols) });
            }
        }
        rows
    }

    fn cells_of(&self, object: ObjectRef<'_>, cols: &[Column]) -> Vec<String> {
        let values: BTreeMap<&str, Option<Value>> = fields::project::object_values(object).into_iter().collect();
        cols.iter()
            .map(|c| match values.get(c.key).cloned().flatten() {
                None => String::new(),
                Some(Value::Text(t)) => match &c.ty {
                    ColumnType::Choice(options) => options.iter().find(|(code, _)| *code == t).map(|(_, label)| label.to_string()).unwrap_or(t),
                    _ => t,
                },
                Some(Value::Number(n)) => number_text(n),
                Some(Value::Bool(b)) => (if b { "Ja" } else { "Nein" }).into(),
                Some(Value::Ref(id)) => self.cell_name(id),
                Some(_) => String::new(),
            })
            .collect()
    }

    /// Sets cells, all or none: the first cell that is refused gives its reason with the row's object. Gives what
    /// changed, for undo.
    pub fn set_cells(&mut self, schematic: Option<Id<Schematic>>, cells: &[Cell]) -> Result<Vec<Delta>, String> {
        let backup = self.clone();
        let result = (|| {
            let mut deltas = Vec::new();
            for c in cells {
                let mut object = self.objects().get(c.object).and_then(own).ok_or_else(|| format!("{} gibt es nicht (mehr).", c.object.code()))?;
                write_cell(self, schematic, &mut object, &c.key, &c.text).map_err(|e| format!("{} {}: {e}", c.object.kind().label(), self.cell_name(c.object)))?;
                if self.objects().get(c.object).is_some_and(|now| now == object.as_ref()) {
                    continue;
                }
                deltas.push(self.apply(&Edit::Set(c.object, object)).map_err(|e| e.to_string())?.delta);
            }
            Ok(deltas)
        })();
        if result.is_err() {
            *self = backup;
        }
        result
    }

    /// Adds one object per row, each row a list of (column key, text); the rows take what a table cell takes. A plant
    /// belongs to the home schematic of `schematic`; an aggregate or data point needs its plant in its cells.
    pub fn add_rows(&mut self, schematic: Option<Id<Schematic>>, kind: ObjectKind, rows: &[Vec<(String, String)>]) -> Result<Added, String> {
        if !TABLE_KINDS.contains(&kind) {
            return Err(format!("Für {} gibt es keine Tabelle.", kind.label()));
        }
        let backup = self.clone();
        let result = (|| {
            let mut out = Added::default();
            for (n, row) in rows.iter().enumerate() {
                let line = |e: String| format!("Zeile {}: {e}", n + 1);
                let mut object = match kind {
                    ObjectKind::Plant => Object::Plant(Plant { schematic: self.plant_home(schematic), ..Plant::default() }),
                    ObjectKind::Aggregate => Object::Aggregate(Aggregate::default()),
                    ObjectKind::DataPoint => Object::DataPoint(DataPoint::default()),
                    ObjectKind::BusSegment => Object::BusSegment(BusSegment::default()),
                    ObjectKind::BusDevice => Object::BusDevice(BusDevice::default()),
                    _ => Object::Station(Station::default()),
                };
                // the plant first, the hardware class last: the other cells of the row may need the one and set the other
                let rank = |k: &str| match k {
                    "plant" => 0,
                    "io" => 2,
                    _ => 1,
                };
                let mut cells: Vec<&(String, String)> = row.iter().collect();
                cells.sort_by_key(|(k, _)| rank(k));
                for (key, text) in cells {
                    write_cell(self, schematic, &mut object, key, text).map_err(line)?;
                }
                match &mut object {
                    Object::Aggregate(a) if !self.objects().plants.contains(a.plant) => return Err(line("Die Anlage fehlt.".into())),
                    Object::DataPoint(d) => {
                        if !self.objects().plants.contains(d.plant) {
                            return Err(line("Die Anlage fehlt.".into()));
                        }
                        if d.number == 0 {
                            d.number = self.next_point_number(d);
                        }
                    }
                    _ => {}
                }
                let applied = self.apply(&Edit::Add(object)).map_err(|e| line(e.to_string()))?;
                out.ids.extend(applied.new);
                out.deltas.push(applied.delta);
            }
            Ok(out)
        })();
        if result.is_err() {
            *self = backup;
        }
        result
    }

    /// The next free number of the aggregate and function of `d` in its plant.
    pub fn next_point_number(&self, d: &DataPoint) -> u32 {
        let taken = self.objects().data_points.iter().map(|(_, x)| x).filter(|x| x.plant == d.plant && x.aggregate.trim() == d.aggregate.trim() && x.function == d.function);
        taken.map(|x| x.number).max().unwrap_or(0) + 1
    }

    /// The object named `text` among the objects of `kind`, as a cell writes it; none for an empty text.
    fn find_named(&self, kind: ObjectKind, text: &str, schematic: Option<Id<Schematic>>) -> Result<Option<ObjectId>, String> {
        let text = text.trim().trim_start_matches('=');
        if text.is_empty() {
            return Ok(None);
        }
        let same = |a: &str| a.trim().trim_start_matches('=').eq_ignore_ascii_case(text);
        let found: Vec<ObjectId> = match kind {
            // a plant the schematic sees
            ObjectKind::Plant => self.plant_of(text, schematic).map(ObjectId::from).into_iter().collect(),
            _ => self.objects().all().into_iter().filter(|(id, _)| id.kind() == kind).filter(|(id, _)| same(&self.cell_name(*id))).map(|(id, _)| id).collect(),
        };
        match found.as_slice() {
            [one] => Ok(Some(*one)),
            [] => Err(format!("{} „{text}“ gibt es nicht.", kind.label())),
            _ => Err(format!("{} „{text}“ gibt es mehrmals.", kind.label())),
        }
    }
}

/// An object of the kinds a table edits, to change and set back.
fn own(object: ObjectRef<'_>) -> Option<Object> {
    Some(match object {
        ObjectRef::Plant(x) => Object::Plant(x.clone()),
        ObjectRef::Aggregate(x) => Object::Aggregate(x.clone()),
        ObjectRef::DataPoint(x) => Object::DataPoint(x.clone()),
        ObjectRef::BusSegment(x) => Object::BusSegment(x.clone()),
        ObjectRef::BusDevice(x) => Object::BusDevice(x.clone()),
        ObjectRef::Station(x) => Object::Station(x.clone()),
        _ => return None,
    })
}

fn number_text(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e12 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

fn parse_number(text: &str) -> Result<Option<f64>, String> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() {
        return Ok(None);
    }
    t.parse::<f64>().map(Some).map_err(|_| format!("„{}“ ist keine Zahl.", text.trim()))
}

fn parse_count(text: &str) -> Result<u32, String> {
    match parse_number(text)? {
        None => Ok(0),
        Some(n) if n >= 0.0 && n.fract() == 0.0 && n < f64::from(u32::MAX) => Ok(n as u32),
        Some(_) => Err(format!("„{}“ ist keine ganze Zahl ab 0.", text.trim())),
    }
}

fn parse_bool(text: &str) -> Result<bool, String> {
    match text.trim().to_lowercase().as_str() {
        "ja" | "j" | "yes" | "true" | "1" | "x" => Ok(true),
        "" | "nein" | "n" | "no" | "false" | "0" => Ok(false),
        other => Err(format!("„{other}“ ist weder Ja noch Nein.")),
    }
}

/// The choice a cell names, by its label or its code.
fn parse_choice<T: Copy>(text: &str, all: &[T], label: impl Fn(T) -> &'static str, code: impl Fn(T) -> &'static str) -> Result<Option<T>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    all.iter()
        .copied()
        .find(|x| label(*x).eq_ignore_ascii_case(t) || code(*x).eq_ignore_ascii_case(t))
        .map(Some)
        .ok_or_else(|| format!("„{t}“ ist keiner von: {}.", all.iter().map(|x| label(*x)).collect::<Vec<_>>().join(", ")))
}

/// `drive=fu; voltage_v=400` as the parameters of an aggregate.
fn parse_params(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for part in text.split([';', '\n']).map(str::trim).filter(|p| !p.is_empty()) {
        let (k, v) = part.split_once('=').ok_or_else(|| format!("„{part}“: Parameter als Schlüssel=Wert, getrennt durch Strichpunkt."))?;
        out.insert(k.trim().to_string(), v.trim().to_string());
    }
    Ok(out)
}

/// `COM1 (RS-485), X2 (Ethernet)` as the ports of a station.
fn parse_ports(text: &str) -> Result<Vec<Port>, String> {
    let mut out = Vec::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (name, medium) = match part.split_once('(') {
            Some((n, m)) => (n.trim(), m.trim_end_matches(')').trim()),
            None => (part, ""),
        };
        let medium = if medium.is_empty() { PortMedium::default() } else { parse_choice(medium, PortMedium::ALL, PortMedium::label, PortMedium::code)?.unwrap_or_default() };
        out.push(Port { name: name.to_string(), medium });
    }
    Ok(out)
}

/// Writes the cell `key` of `object` from `text`. Links are looked up in `p`.
fn write_cell(p: &Project, schematic: Option<Id<Schematic>>, object: &mut Object, key: &str, text: &str) -> Result<(), String> {
    macro_rules! link {
        ($kind:ident) => {
            match p.find_named(ObjectKind::$kind, text, schematic)? {
                Some(ObjectId::$kind(i)) => Some(i),
                _ => None,
            }
        };
    }
    let not_here = || Err(format!("Die Spalte «{key}» lässt sich hier nicht schreiben."));
    match object {
        Object::Plant(x) => match key {
            "code" => {
                let code = text.trim().trim_start_matches('=').trim().to_string();
                if code.is_empty() {
                    return Err("Der Anlagencode darf nicht leer sein.".into());
                }
                x.code = code;
            }
            "name" => x.name = text.trim().into(),
            "function" => x.function = text.trim().trim_start_matches('=').into(),
            "plant_type" => x.plant_type = text.trim().into(),
            "progress" => x.progress = parse_choice(text, Progress::ALL, Progress::label, Progress::code)?.unwrap_or_default(),
            "cabinet" => x.cabinet = link!(Cabinet),
            "station" => x.station = link!(Station),
            "trade" => x.trade = link!(Trade),
            _ => return not_here(),
        },
        Object::Aggregate(x) => match key {
            "code" => x.code = text.trim().to_uppercase(),
            "number" => x.number = text.trim().into(),
            "name" => x.name = text.trim().into(),
            "aggregate_type" => x.aggregate_type = text.trim().into(),
            "article" => x.article = text.trim().into(),
            "params" => x.params = parse_params(text)?,
            "connection" => x.connection = parse_choice(text, Connection::ALL, Connection::label, Connection::code)?.unwrap_or_default(),
            "plant" => x.plant = link!(Plant).ok_or("Die Anlage fehlt.")?,
            "location" => x.location = link!(Location),
            _ => return not_here(),
        },
        Object::DataPoint(x) => match key {
            "aggregate" => x.aggregate = text.trim().to_uppercase(),
            "function" => {
                // the hardware class follows the function, as long as no later cell says otherwise
                x.function = parse_choice(text, PointFunction::ALL, PointFunction::label, PointFunction::code)?.unwrap_or_default();
                x.io = x.function.io();
            }
            "number" => x.number = parse_count(text)?,
            "io" => x.io = parse_choice(text, IoKind::ALL, IoKind::label, IoKind::code)?.unwrap_or_default(),
            "signal" => x.signal = text.trim().into(),
            "text" => x.text = text.trim().into(),
            "alarm_class" => x.alarm_class = text.trim().into(),
            "bacnet" => x.bacnet = parse_choice(text, BacnetObject::ALL, BacnetObject::label, BacnetObject::code)?.unwrap_or_default(),
            "bacnet_instance" => x.bacnet_instance = parse_count(text)?,
            "address" => x.address = text.trim().into(),
            "device" => x.device = link!(BusDevice),
            "plant" => x.plant = link!(Plant).ok_or("Die Anlage fehlt.")?,
            _ => return not_here(),
        },
        Object::BusSegment(x) => match key {
            "name" => x.name = text.trim().into(),
            "kind" => x.kind = parse_choice(text, BusKind::ALL, BusKind::label, BusKind::code)?.unwrap_or_default(),
            "port" => x.port = text.trim().into(),
            "terminated_first" => x.terminated_first = parse_bool(text)?,
            "terminated_last" => x.terminated_last = parse_bool(text)?,
            "supply_on_cable" => x.supply_on_cable = parse_bool(text)?,
            "cable_type" => x.cable_type = text.trim().into(),
            "length_m" => x.length_m = parse_number(text)?,
            "master_station" => x.master_station = link!(Station),
            "master_gateway" => x.master_gateway = link!(BusDevice),
            _ => return not_here(),
        },
        Object::BusDevice(x) => match key {
            "name" => x.name = text.trim().into(),
            "position" => x.position = parse_count(text)?,
            "address" => x.address = text.trim().into(),
            "article" => x.article = text.trim().into(),
            "profile" => x.profile = text.trim().into(),
            "segment" => x.segment = link!(BusSegment),
            "aggregate" => x.aggregate = link!(Aggregate),
            _ => return not_here(),
        },
        Object::Station(x) => match key {
            "tag" => x.tag = text.trim().into(),
            "name" => x.name = text.trim().into(),
            "family" => x.family = text.trim().into(),
            "head" => x.head = text.trim().into(),
            "ports" => x.ports = parse_ports(text)?,
            "bacnet_device" => x.bacnet_device = parse_count(text)?,
            "cabinet" => x.cabinet = link!(Cabinet),
            _ => return not_here(),
        },
        _ => return not_here(),
    }
    Ok(())
}
