//! Fields of the schematic model (sheets, devices, terminals, cables, conductors, potentials, PLC channels, data
//! points), and the values of its typed attributes.

use super::project::{scope_key, Values};
use super::{number, Access, Catalog, Defs, FieldType, Link, ModelWrite, Subject};
use crate::{ObjectKind, Scope, Value};
use kxmodel::{
    Cable, CableAttrs, CableEnd, ChannelAttrs, Class, ConductorAttrs, CoreColor, CoreUse, Device, Field, FieldKind, IoClass, Potential, PotentialKind, Role, SheetKind, Signal, TerminalKind,
};

const DERIVED: Access = Access::Derived;
const STORED: Access = Access::Stored;
const REGISTER: Access = Access::Model(ModelWrite::Register);

fn choice(c: Vec<(&'static str, &'static str)>) -> FieldType {
    FieldType::Choice(c)
}

fn text_access(f: Field) -> Access {
    Access::Model(ModelWrite::DeviceText(f))
}

pub(super) fn define(c: &mut Catalog) {
    let plant = Subject::Object(ObjectKind::Plant);
    let location = Subject::Object(ObjectKind::Location);

    Defs::of(c, Subject::Sheet)
        .field("number", "Blattnummer", FieldType::Integer, DERIVED)
        .text("title", "Blatttitel", STORED)
        .text("revision", "Index", STORED)
        .field("kind", "Blattart", choice(SHEET_KINDS.iter().map(|k| (sheet_kind_code(*k), sheet_kind_label(*k))).collect()), DERIVED)
        .one("plant", "Anlage", plant, Link::Code, STORED)
        .one("location", "Ort", location, Link::Code, STORED)
        .many("functions", "Funktionen", Subject::SheetFunction, Link::Part, DERIVED)
        .one("document", "Dokument", Subject::Object(ObjectKind::Document), Link::Reverse, DERIVED)
        .one("project", "Projekt", Subject::Head, Link::Id, DERIVED);

    Defs::of(c, Subject::SheetFunction).field("column", "Spalte", FieldType::Integer, DERIVED).text("title", "Funktion / Aggregat", STORED).one("sheet", "Blatt", Subject::Sheet, Link::Id, DERIVED);

    let mut d = Defs::of(c, Subject::Device)
        .text("tag", "Kennzeichen", Access::SheetOnly)
        .field("class", "Geräteklasse", choice(CLASSES.iter().map(|k| (class_code(*k), class_label(*k))).collect()), DERIVED)
        .text("letter", "Kennbuchstabe", DERIVED)
        .text("designation", "Volle Kennzeichnung", DERIVED)
        .text("description", "Bezeichnung", text_access(Field::Desc))
        .text("article", "Artikel", Access::Model(ModelWrite::Article))
        .text("unit", "Einheit", DERIVED)
        .text("symbol", "Symbol", DERIVED)
        .text("locations", "Lage", DERIVED)
        .field("parts", "Teile", FieldType::Integer, DERIVED)
        .text("note", "Bemerkung", text_access(Field::Note))
        .text("point", "Potential / Punkt", text_access(Field::Point))
        .text("source", "Verweisziel", DERIVED)
        .field("role", "Rolle", choice(ROLES.iter().map(|r| (role_code(*r), role_label(*r))).collect()), DERIVED)
        .text("item", "Artikel oder Symbol", DERIVED)
        .field("by_others", "Fremdlieferung", FieldType::Bool, STORED);
    for n in 1..=9u8 {
        let (key, label) = NUMBERED[usize::from(n) - 1];
        d = d.text(key, label, Access::Model(ModelWrite::NumberedText(n)));
    }
    let mut d = d
        .one("plant", "Anlage", plant, Link::Code, Access::SheetOnly)
        .one("place", "Ort", location, Link::Code, Access::SheetOnly)
        .one("article_data", "Artikeldaten", Subject::Article, Link::Code, Access::Model(ModelWrite::Article))
        .many("pins", "Anschlüsse", Subject::Pin, Link::Part, DERIVED)
        .one("channel", "SPS-Kanal", Subject::Channel, Link::Part, DERIVED)
        .one("sheet", "Blatt", Subject::Sheet, Link::Id, DERIVED);
    // the company that takes each part of the work on the device: its own assignment in the plant, else the plant's
    for s in Scope::ALL {
        d = d.text(scope_key(*s), s.label(), DERIVED);
    }

    Defs::of(c, Subject::Pin).text("name", "Anschluss", Access::Model(ModelWrite::PinName)).text("label", "Beschriftung", STORED).text("designation", "Gerät:Anschluss", DERIVED).one(
        "device",
        "Gerät",
        Subject::Device,
        Link::Id,
        DERIVED,
    );

    Defs::of(c, Subject::Terminal)
        .text("number", "Klemme", Access::Model(ModelWrite::PinName))
        .text("article", "Typ", Access::Model(ModelWrite::Article))
        .field("kind", "Klemmenart", choice(TERMINAL_KINDS.iter().map(|k| (terminal_kind_code(*k), terminal_kind_label(*k))).collect()), STORED)
        .text("location", "Lage", DERIVED)
        .one("strip", "Leiste", Subject::Device, Link::Id, DERIVED)
        .one("inner", "Ziel innen", Subject::Pin, Link::Id, DERIVED)
        .one("outer", "Ziel aussen", Subject::Pin, Link::Id, DERIVED)
        .one("cable", "Kabel", Subject::Cable, Link::Id, DERIVED)
        .one("core", "Ader", Subject::Core, Link::Id, DERIVED);

    Defs::of(c, Subject::Cable)
        .text("tag", "Kennzeichen", Access::SheetOnly)
        .text("article", "Kabeltyp", Access::Model(ModelWrite::Article))
        .text("text", "Kabeltext", REGISTER)
        .field("cores", "Anzahl Adern", FieldType::Integer, REGISTER)
        .field("cross_section_mm2", "Querschnitt", number("mm²"), REGISTER)
        .field("shielded", "Geschirmt", FieldType::Bool, REGISTER)
        .field("outer_diameter_mm", "Aussendurchmesser", number("mm"), REGISTER)
        .text("from", "Von", REGISTER)
        .text("to", "Nach", REGISTER)
        .field("length_m", "Länge", number("m"), REGISTER)
        .text("laying", "Verlegeart", REGISTER)
        .text("purpose", "Verwendung", REGISTER)
        .text("description", "Bezeichnung", text_access(Field::Desc))
        .text("symbol", "Symbol", DERIVED)
        .text("locations", "Lage", DERIVED)
        .field("parts", "Darstellungen", FieldType::Integer, DERIVED)
        .one("plant", "Anlage", plant, Link::Code, Access::SheetOnly)
        .one("place", "Ort", location, Link::Code, Access::SheetOnly)
        .many("core_list", "Adern", Subject::Core, Link::Part, DERIVED);

    let colors = || choice(CORE_COLORS.iter().map(|k| (k.code(), core_color_label(*k))).collect());
    Defs::of(c, Subject::Core)
        .text("name", "Ader", Access::Model(ModelWrite::PinName))
        .field("color", "Aderfarbe", colors(), STORED)
        .field("cross_section_mm2", "Querschnitt", number("mm²"), STORED)
        .field("usage", "Verwendung", choice(CoreUse::ALL.iter().map(|u| (u.code(), core_use_label(*u))).collect()), STORED)
        .one("cable", "Kabel", Subject::Cable, Link::Id, DERIVED)
        .one("from", "Von", Subject::Pin, Link::Id, DERIVED)
        .one("to", "Nach", Subject::Pin, Link::Id, DERIVED)
        .one("potential", "Potential", Subject::Potential, Link::Id, DERIVED)
        .one("sheet", "Blatt", Subject::Sheet, Link::Id, DERIVED);

    Defs::of(c, Subject::Conductor)
        .field("cross_section_mm2", "Querschnitt", number("mm²"), STORED)
        .field("color", "Aderfarbe", colors(), STORED)
        .text("number", "Leiternummer", DERIVED)
        .text("cores", "Adern", Access::Model(ModelWrite::Core))
        .one("potential", "Potential", Subject::Potential, Link::Id, DERIVED)
        .one("from", "Von", Subject::Pin, Link::Id, DERIVED)
        .one("to", "Nach", Subject::Pin, Link::Id, DERIVED)
        .one("sheet", "Blatt", Subject::Sheet, Link::Id, DERIVED);

    Defs::of(c, Subject::Potential)
        .text("name", "Potential", STORED)
        .field("kind", "Potentialart", choice(POTENTIAL_KINDS.iter().map(|k| (potential_kind_code(*k), potential_kind_code(*k))).collect()), STORED)
        .field("volts", "Spannung", number("V"), STORED);

    Defs::of(c, Subject::Channel)
        .text("address", "Adresse", STORED)
        .field("class", "E/A-Klasse", choice(IoClass::ALL.iter().map(|k| (k.code(), k.label())).collect()), STORED)
        .field("signal", "Signal", choice(Signal::ALL.iter().map(|k| (k.code(), k.label())).collect()), STORED)
        .one("device", "Gerät", Subject::Device, Link::Id, DERIVED);

    Defs::of(c, Subject::DataPoint)
        .text("aggregate", "Aggregat", DERIVED)
        .text("code", "Datenpunkt", DERIVED)
        .text("function", "Funktion", DERIVED)
        .text("channel", "Kanal", DERIVED)
        .text("controller_pin", "Steuergerät:Anschluss", DERIVED)
        .text("terminals", "Klemmen", DERIVED)
        // what the project file keeps of a data point
        .text("key", "Adresse", DERIVED)
        .text("text", "Text", Access::Project)
        .text("signal", "Signal", Access::Project)
        .text("io", "E/A", Access::Project)
        .text("alarm_class", "Alarmklasse", Access::Project)
        .text("function_keys", "Funktionsschlüssel", DERIVED)
        .text("function_text", "Funktionsbeschreibung", DERIVED)
        .text("function_priority", "Alarmpriorität", DERIVED)
        .text("function_value", "Funktionswert", DERIVED)
        .text("bacnet", "BACnet-Objekt", Access::Project)
        .field("bacnet_instance", "BACnet-Instanz", FieldType::Integer, Access::Project)
        .one("plant", "Anlage", plant, Link::Code, DERIVED)
        .one("location", "Ort", location, Link::Code, DERIVED)
        .one("device", "Gerät", Subject::Device, Link::Id, DERIVED)
        .one("controller", "Steuergerät", Subject::Device, Link::Id, DERIVED)
        .one("sheet", "Blatt", Subject::Sheet, Link::Id, DERIVED);
}

const NUMBERED: [(&str, &str); 9] =
    [("text1", "Text 1"), ("text2", "Text 2"), ("text3", "Text 3"), ("text4", "Text 4"), ("text5", "Text 5"), ("text6", "Text 6"), ("text7", "Text 7"), ("text8", "Text 8"), ("text9", "Text 9")];

/// The path from a device to a text field of it; `None` for a text kind without fixed meaning.
pub fn device_text_key(f: &Field) -> Option<&'static str> {
    match f {
        Field::Tag => Some("tag"),
        Field::Type => Some("article"),
        Field::Desc => Some("description"),
        Field::Text(n) => NUMBERED.get(usize::from(*n).checked_sub(1)?).map(|(k, _)| *k),
        Field::Place => Some("place.code"),
        Field::Location => Some("locations"),
        Field::Pin => Some("pins.name"),
        Field::Note => Some("note"),
        Field::Source => Some("source"),
        Field::Point => Some("point"),
        Field::Label => Some("pins.label"),
        // a text kind the format names but kloxy gives no meaning; companies name it with an attribute
        Field::Other(_) => None,
    }
}

fn text(s: &str) -> Option<Value> {
    (!s.is_empty()).then(|| Value::Text(s.to_string()))
}

/// Values of a device of the register.
pub fn device_values(d: &Device) -> Values {
    let Device { id: _, tag, class, plant, place, placements } = d;
    vec![("tag", text(tag)), ("class", Some(Value::Text(class_code(*class).into()))), ("plant", text(plant)), ("place", text(place)), ("parts", Some(Value::Number(placements.len() as f64)))]
}

/// Values of a cable of the register; `tag_of` gives the tag of a device it starts or ends at.
pub fn cable_values(c: &Cable, tag_of: &dyn Fn(kxmodel::DeviceId) -> String) -> Values {
    let Cable { id: _, tag, plant, place, attrs, cores: _, placements } = c;
    let CableAttrs { article, text: t, cores, cross_section_mm2, shielded, outer_diameter_mm, from, to, length_m, laying, purpose } = attrs;
    let end = |e: &Option<kxmodel::Known<CableEnd>>| {
        e.as_ref().and_then(|k| match &k.value {
            CableEnd::Device(d) => text(&tag_of(*d)),
            CableEnd::Place(code) => text(code),
        })
    };
    vec![
        ("tag", text(tag)),
        ("plant", text(plant)),
        ("place", text(place)),
        ("parts", Some(Value::Number(placements.len() as f64))),
        ("outer_diameter_mm", outer_diameter_mm.map(|k| Value::Number(k.value))),
        ("from", end(from)),
        ("to", end(to)),
        ("length_m", length_m.map(|k| Value::Number(k.value))),
        ("laying", laying.as_ref().and_then(|k| text(&k.value))),
        ("purpose", purpose.as_ref().and_then(|k| text(&k.value))),
        ("article", article.as_ref().and_then(|k| text(&k.value))),
        ("text", t.as_ref().and_then(|k| text(&k.value))),
        ("cores", cores.map(|k| Value::Number(f64::from(k.value)))),
        ("cross_section_mm2", cross_section_mm2.map(|k| Value::Number(k.value))),
        ("shielded", shielded.map(|k| Value::Bool(k.value))),
    ]
}

/// Sets the value of the cable field `key` from what was typed, as set by hand; empty clears it. An end names a device
/// by its tag (`device` finds it), else a place. Refuses a value that does not fit the field, or a field that is not
/// kept in the cable's record.
pub fn set_cable_value(attrs: &mut CableAttrs, key: &str, input: &str, device: &dyn Fn(&str) -> Option<kxmodel::DeviceId>) -> Result<(), String> {
    use kxmodel::Known;
    let t = input.trim();
    let words = |s: &str| (!s.is_empty()).then(|| Known::set(s.to_string()));
    let end = |s: &str| -> Option<Known<CableEnd>> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        let e = match device(s.trim_start_matches('-')) {
            Some(d) => CableEnd::Device(d),
            None => CableEnd::Place(s.trim_start_matches('+').to_string()),
        };
        Some(Known::set(e))
    };
    match key {
        "article" => attrs.article = words(t),
        "text" => attrs.text = words(t),
        "laying" => attrs.laying = words(t),
        "purpose" => attrs.purpose = words(t),
        "from" => attrs.from = end(t),
        "to" => attrs.to = end(t),
        "length_m" => attrs.length_m = measure(t, "m", "Länge")?.map(Known::set),
        "cross_section_mm2" => attrs.cross_section_mm2 = measure(t, "mm²", "Querschnitt")?.map(Known::set),
        "outer_diameter_mm" => attrs.outer_diameter_mm = measure(t, "mm", "Aussendurchmesser")?.map(Known::set),
        "cores" => {
            attrs.cores = match t {
                "" => None,
                n => Some(Known::set(n.parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(|| format!("Anzahl Adern: „{n}“ ist keine ganze Zahl über 0."))?)),
            }
        }
        "shielded" => {
            attrs.shielded = match t.to_lowercase().as_str() {
                "" => None,
                "ja" | "true" | "1" | "x" => Some(Known::set(true)),
                "nein" | "false" | "0" => Some(Known::set(false)),
                _ => return Err(format!("Geschirmt: „{t}“ ist weder ja noch nein.")),
            }
        }
        other => return Err(format!("„{other}“ steht nicht im Kabel selbst.")),
    }
    Ok(())
}

/// A positive number as typed (comma or point), its unit may follow; empty is none.
fn measure(t: &str, unit: &str, label: &str) -> Result<Option<f64>, String> {
    let n = t.strip_suffix(unit).unwrap_or(t).trim();
    if n.is_empty() {
        return Ok(None);
    }
    match n.replace(',', ".").parse::<f64>() {
        Ok(v) if v.is_finite() && v >= 0.0 => Ok(Some(v)),
        _ => Err(format!("{label}: „{t}“ ist keine Zahl in {unit}.")),
    }
}

/// Values of the attributes of a conductor or core.
pub fn conductor_values(a: &ConductorAttrs) -> Values {
    // the core names its cable by id: lists write it with the cable's tag
    let ConductorAttrs { cross_section_mm2, color, core: _ } = a;
    vec![("cross_section_mm2", cross_section_mm2.map(|k| Value::Number(k.value))), ("color", color.map(|k| Value::Text(k.value.code().into())))]
}

/// Values of the attributes of a PLC channel.
pub fn channel_values(a: &ChannelAttrs) -> Values {
    let ChannelAttrs { address, class, signal } = a;
    vec![("address", address.as_ref().and_then(|k| text(&k.value))), ("class", class.map(|k| Value::Text(k.value.code().into()))), ("signal", signal.map(|k| Value::Text(k.value.code().into())))]
}

/// Values of a potential.
pub fn potential_values(p: &Potential) -> Values {
    let Potential { name, kind, volts } = p;
    vec![("name", text(&name.value)), ("kind", Some(Value::Text(potential_kind_code(kind.value).into()))), ("volts", volts.map(|k| Value::Number(k.value)))]
}

const ROLES: [Role; 5] = [Role::Main, Role::Part, Role::Linked, Role::LinkedPart, Role::Other];

/// Code of the role of a symbol, as lists filter by it.
pub fn role_code(r: Role) -> &'static str {
    match r {
        Role::Main => "main",
        Role::Part => "part",
        Role::Linked => "linked",
        Role::LinkedPart => "linked-part",
        Role::Other => "other",
    }
}

fn role_label(r: Role) -> &'static str {
    match r {
        Role::Main => "Hauptsymbol",
        Role::Part => "Teilsymbol",
        Role::Linked => "Darstellung",
        Role::LinkedPart => "Teil einer Darstellung",
        Role::Other => "Anderes",
    }
}

const CLASSES: [Class; 14] = [
    Class::Terminal,
    Class::Cable,
    Class::Protection,
    Class::Coil,
    Class::Switch,
    Class::Field(FieldKind::Motor),
    Class::Field(FieldKind::Sensor),
    Class::Field(FieldKind::Actuator),
    Class::Field(FieldKind::Heater),
    Class::PlcChannel,
    Class::PlcModule,
    Class::Break,
    Class::Equipment,
    Class::Other,
];

/// Code of a device class, as lists filter by it.
pub fn class_code(c: Class) -> &'static str {
    match c {
        Class::Terminal => "terminal",
        Class::Cable => "cable",
        Class::Protection => "protection",
        Class::Coil => "coil",
        Class::Switch => "switch",
        Class::Field(FieldKind::Motor) => "motor",
        Class::Field(FieldKind::Sensor) => "sensor",
        Class::Field(FieldKind::Actuator) => "actuator",
        Class::Field(FieldKind::Heater) => "heater",
        Class::PlcChannel => "plc-channel",
        Class::PlcModule => "plc-module",
        Class::Break => "break",
        Class::Equipment => "equipment",
        Class::Other => "other",
    }
}

fn class_label(c: Class) -> &'static str {
    match c {
        Class::Terminal => "Klemme",
        Class::Cable => "Kabel",
        Class::Protection => "Schutzorgan",
        Class::Coil => "Spule",
        Class::Switch => "Schalter, Kontakt",
        Class::Field(FieldKind::Motor) => "Motor",
        Class::Field(FieldKind::Sensor) => "Fühler",
        Class::Field(FieldKind::Actuator) => "Stellantrieb",
        Class::Field(FieldKind::Heater) => "Heizung, Leuchte",
        Class::PlcChannel => "SPS-Kanal",
        Class::PlcModule => "SPS-Karte",
        Class::Break => "Unterbrechung",
        Class::Equipment => "Betriebsmittel",
        Class::Other => "Anderes",
    }
}

const SHEET_KINDS: [SheetKind; 3] = [SheetKind::Electrical, SheetKind::Principle, SheetKind::List];

fn sheet_kind_code(k: SheetKind) -> &'static str {
    match k {
        SheetKind::Electrical => "electrical",
        SheetKind::Principle => "principle",
        SheetKind::List => "list",
    }
}

fn sheet_kind_label(k: SheetKind) -> &'static str {
    match k {
        SheetKind::Electrical => "Stromlaufplan",
        SheetKind::Principle => "Prinzipschema",
        SheetKind::List => "Liste",
    }
}

const TERMINAL_KINDS: [TerminalKind; 5] = [TerminalKind::Through, TerminalKind::Disconnect, TerminalKind::Fuse, TerminalKind::PE, TerminalKind::N];

/// Stable code of a terminal kind.
pub fn terminal_kind_code(k: TerminalKind) -> &'static str {
    match k {
        TerminalKind::Through => "through",
        TerminalKind::Disconnect => "disconnect",
        TerminalKind::Fuse => "fuse",
        TerminalKind::PE => "pe",
        TerminalKind::N => "n",
    }
}

fn terminal_kind_label(k: TerminalKind) -> &'static str {
    match k {
        TerminalKind::Through => "Durchgangsklemme",
        TerminalKind::Disconnect => "Trennklemme",
        TerminalKind::Fuse => "Sicherungsklemme",
        TerminalKind::PE => "Schutzleiterklemme",
        TerminalKind::N => "N-Klemme",
    }
}

const POTENTIAL_KINDS: [PotentialKind; 9] =
    [PotentialKind::L1, PotentialKind::L2, PotentialKind::L3, PotentialKind::N, PotentialKind::PE, PotentialKind::PEN, PotentialKind::DcPlus, PotentialKind::DcZero, PotentialKind::Other];

fn potential_kind_code(k: PotentialKind) -> &'static str {
    match k {
        PotentialKind::L1 => "L1",
        PotentialKind::L2 => "L2",
        PotentialKind::L3 => "L3",
        PotentialKind::N => "N",
        PotentialKind::PE => "PE",
        PotentialKind::PEN => "PEN",
        PotentialKind::DcPlus => "L+",
        PotentialKind::DcZero => "M",
        PotentialKind::Other => "other",
    }
}

const CORE_COLORS: [CoreColor; 13] = [
    CoreColor::Black,
    CoreColor::Brown,
    CoreColor::Red,
    CoreColor::Orange,
    CoreColor::Yellow,
    CoreColor::Green,
    CoreColor::Blue,
    CoreColor::Violet,
    CoreColor::Grey,
    CoreColor::White,
    CoreColor::Pink,
    CoreColor::Turquoise,
    CoreColor::GreenYellow,
];

fn core_color_label(c: CoreColor) -> &'static str {
    match c {
        CoreColor::Black => "schwarz",
        CoreColor::Brown => "braun",
        CoreColor::Red => "rot",
        CoreColor::Orange => "orange",
        CoreColor::Yellow => "gelb",
        CoreColor::Green => "grün",
        CoreColor::Blue => "blau",
        CoreColor::Violet => "violett",
        CoreColor::Grey => "grau",
        CoreColor::White => "weiss",
        CoreColor::Pink => "rosa",
        CoreColor::Turquoise => "türkis",
        CoreColor::GreenYellow => "grün-gelb",
    }
}

fn core_use_label(u: CoreUse) -> &'static str {
    match u {
        CoreUse::Phase => "Aussenleiter",
        CoreUse::Neutral => "Neutralleiter",
        CoreUse::Protective => "Schutzleiter",
        CoreUse::Signal => "Signal",
        CoreUse::Spare => "Reserve",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_value_has_its_own_code() {
        let codes = |v: Vec<&str>| {
            let mut s = v.clone();
            s.sort();
            s.dedup();
            s.len() == v.len()
        };
        assert!(codes(CLASSES.iter().map(|c| class_code(*c)).collect()));
        assert!(codes(CORE_COLORS.iter().map(|c| c.code()).collect()));
        assert!(codes(POTENTIAL_KINDS.iter().map(|c| potential_kind_code(*c)).collect()));
        assert!(codes(TERMINAL_KINDS.iter().map(|c| terminal_kind_code(*c)).collect()));
        assert!(CORE_COLORS.iter().all(|c| CoreColor::from_code(c.code()) == Some(*c)));
    }
}
