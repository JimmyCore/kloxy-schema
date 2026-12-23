//! Fields of the project head and the project objects, and their stored values.

use super::{number, Access, Catalog, Defs, FieldType, Link, Subject};
use crate::kinds::{ObjectId, ObjectRef};
use crate::{
    Address, Aggregate, ArticlePurpose, AttributeDef, BacnetObject, BusDevice, BusKind, BusSegment, Cabinet, Company, Connection, Consumer, Counted, DataPoint, Date, Document, DocumentKind,
    FieldCable, Head, Id, IoKind, Issue, IssuePurpose, IssuedDoc, Location, LocationKind, LocationLevel, Network, NetworkForm, ObjectKind, Offer, OfferPosition, OfferStatus, Order, OrderKind,
    OrderStatus, Party, PartyRole, Person, Phase, Plant, PlantStatus, PointFunction, Price, Progress, ProjectArticle, ProjectStatus, Quantity, Release, Schematic, SchematicFormat, Scope, Space,
    SpaceKind, StartKind, Station, Trade, Value,
};
use kxmodel::placing::TerminalInsert;

/// Stored values by field or relation key. Parts (offer positions, issued documents) have their own reader and stand
/// here with no value.
pub type Values = Vec<(&'static str, Option<Value>)>;

const P: Access = Access::Project;

fn obj(k: ObjectKind) -> Subject {
    Subject::Object(k)
}

fn choice(c: &[(&'static str, &'static str)]) -> FieldType {
    FieldType::Choice(c.to_vec())
}

fn address(d: Defs<'_>) -> Defs<'_> {
    d.text("street", "Strasse", P).text("postcode", "PLZ", P).text("place", "Ort", P).text("region", "Kanton, Region", P).text("country", "Land", P)
}

pub(super) fn define(c: &mut Catalog) {
    use ObjectKind as K;
    Defs::of(c, Subject::Head)
        .text("number", "Projektnummer", P)
        .text("name", "Projektname", P)
        .text("short_name", "Kurzname", P)
        .text("erp_number", "ERP-Nummer", P)
        .field("phase", "Phase SIA 112", choice(Phase::CHOICES), P)
        .field("status", "Projektstatus", choice(ProjectStatus::CHOICES), P)
        .field("start", "Beginn", FieldType::Date, P)
        .field("handover", "Übergabe", FieldType::Date, P)
        .field("warranty_end", "Garantie bis", FieldType::Date, P)
        .text("language", "Sprache", P)
        .text("currency", "Währung", P)
        .field("vat", "MWST-Satz", FieldType::Rate, P)
        .text("standard_profile", "Normprofil", P)
        .text("client_profile", "Bauherrenprofil", P)
        .text("standard_version", "Version Firmenstandard", P)
        .field("terminal_insert", "Klemmennummerierung im Projekt", choice(&TerminalInsert::ALL.map(TerminalInsert::choice)), P)
        .field("plant_scope", "Anlagenkennzeichen eindeutig", choice(crate::PlantScope::CHOICES), P)
        .one("site", "Areal", obj(K::Space), Link::Id, P);
    // the first party of each role, by its role (`client.company.name`)
    let mut d = Defs::of(c, Subject::Head);
    for role in PartyRole::ALL {
        d = d.one(role.code(), role.label(), obj(K::Party), Link::Reverse, Access::Derived);
    }

    let d = Defs::of(c, obj(K::Space)).field("kind", "Art", choice(SpaceKind::CHOICES), P).text("code", "Code", P).text("name", "Name", P);
    address(d)
        .text("register_id", "EGRID / EGID", P)
        .text("usage", "Nutzung", P)
        .field("area_m2", "Fläche", number("m²"), P)
        .field("height_m", "Höhe", number("m"), P)
        .text("ifc_guid", "IFC-GUID", P)
        .one("parent", "Liegt in", obj(K::Space), Link::Id, P);

    Defs::of(c, obj(K::Location))
        .field("level", "Ebene", choice(LocationLevel::CHOICES), P)
        .text("code", "Code", P)
        .text("name", "Name", P)
        .field("kind", "Art", choice(LocationKind::CHOICES), P)
        .text("designation", "Kennzeichnung", Access::Derived)
        .one("space", "Im Gebäude", obj(K::Space), Link::Id, P)
        .one("within", "Liegt in", obj(K::Location), Link::Code, P)
        .one("cabinet", "Schrank", obj(K::Cabinet), Link::Reverse, Access::Derived);

    Defs::of(c, obj(K::Cabinet))
        .text("name", "Name", P)
        .field("network_form", "Netzform", choice(NetworkForm::CHOICES), P)
        .field("rated_current_a", "Bemessungsstrom", number("A"), P)
        .field("short_circuit_ka", "Kurzschlussstrom", number("kA"), P)
        .text("upstream_protection", "Vorsicherung", P)
        .text("control_voltages", "Steuerspannungen", P)
        .text("ip_rating", "Schutzart", P)
        .text("sections", "Felder", P)
        .one("location", "Ort", obj(K::Location), Link::Id, P)
        .one("builder", "Schaltanlagenbauer", obj(K::Party), Link::Id, P);

    let d = Defs::of(c, obj(K::Company)).text("name", "Name", P).text("legal_form", "Rechtsform", P).text("uid", "UID / MWST-Nr.", P);
    address(d).text("phone", "Telefon", P).text("email", "E-Mail", P).text("web", "Web", P).text("iban", "IBAN", P).text("erp_number", "ERP-Nummer", P).text(
        "master_key",
        "Adressbuch-Schlüssel",
        Access::Derived,
    );

    Defs::of(c, obj(K::Person))
        .text("name", "Name", P)
        .text("function", "Funktion", P)
        .text("email", "E-Mail", P)
        .text("phone", "Telefon", P)
        .one("company", "Firma", obj(K::Company), Link::Id, P)
        .text("master_key", "Adressbuch-Schlüssel", Access::Derived);

    Defs::of(c, obj(K::Trade)).text("code", "Code", P).text("name", "Name", P).text("bkp", "BKP / eBKP-H", P);

    Defs::of(c, obj(K::Party))
        .field("role", "Rolle", choice(PartyRole::CHOICES), P)
        .one("company", "Firma", obj(K::Company), Link::Id, P)
        .many("contacts", "Kontakte", obj(K::Person), Link::Id, P)
        .one("trade", "Gewerk", obj(K::Trade), Link::Id, P);

    let mut d = Defs::of(c, obj(K::Plant))
        .text("code", "Anlagencode", P)
        .text("name", "Name", P)
        .text("function", "Übergeordnete Funktion", P)
        .text("plant_type", "Anlagentyp", P)
        .text("options", "Optionen", P)
        .field("progress", "Fortschritt", choice(Progress::CHOICES), P)
        .field("status", "Status", choice(PlantStatus::CHOICES), Access::Derived)
        .one("trade", "Gewerk", obj(K::Trade), Link::Id, P)
        .many("serves", "Versorgt", obj(K::Space), Link::Id, P)
        .one("cabinet", "Schrank", obj(K::Cabinet), Link::Id, P)
        .one("station", "Automationsstation", obj(K::Station), Link::Id, P)
        .one("schematic", "Schema", obj(K::Schematic), Link::Id, P);
    for s in Scope::ALL {
        d = d.one(scope_key(*s), s.label(), obj(K::Party), Link::Id, P);
    }

    Defs::of(c, obj(K::Schematic))
        .text("name", "Name", P)
        .text("path", "Datei", P)
        .field("format", "Format", choice(SchematicFormat::CHOICES), P)
        .one("cabinet", "Schrank", obj(K::Cabinet), Link::Id, P)
        .one("trade", "Gewerk", obj(K::Trade), Link::Id, P);

    Defs::of(c, obj(K::Offer))
        .text("number", "Offertnummer", P)
        .field("version", "Version", FieldType::Integer, P)
        .field("date", "Datum", FieldType::Date, P)
        .field("valid_until", "Gültig bis", FieldType::Date, P)
        .field("discount", "Rabatt", FieldType::Rate, P)
        .field("vat", "MWST-Satz", FieldType::Rate, P)
        .field("status", "Status", choice(OfferStatus::CHOICES), P)
        .one("customer", "Kunde", obj(K::Party), Link::Id, P)
        .many("positions", "Positionen", Subject::OfferPosition, Link::Part, P);

    Defs::of(c, Subject::OfferPosition)
        .text("number", "Position", P)
        .text("text", "Text", P)
        .text("unit", "Einheit", P)
        .field("quantity", "Menge", number(""), P)
        .field("counted", "Menge aus dem Modell", choice(Counted::CHOICES), P)
        .text("count_article", "Gezählter Artikel", P)
        .field("price", "Einheitspreis", FieldType::Money, P)
        .text("price_article", "Preis aus Artikel", P)
        .one("plant", "Anlage", obj(K::Plant), Link::Id, P)
        .one("count_plant", "Gezählte Anlage", obj(K::Plant), Link::Id, P)
        .one("offer", "Offerte", obj(K::Offer), Link::Reverse, Access::Derived);

    Defs::of(c, obj(K::Order))
        .text("number", "Auftragsnummer", P)
        .field("kind", "Art", choice(OrderKind::CHOICES), P)
        .field("amount", "Betrag", FieldType::Money, P)
        .field("date", "Datum", FieldType::Date, P)
        .field("status", "Status", choice(OrderStatus::CHOICES), P)
        .one("customer", "Kunde", obj(K::Party), Link::Id, P)
        .one("offer", "Offerte", obj(K::Offer), Link::Id, P)
        .one("parent", "Hauptauftrag", obj(K::Order), Link::Id, P)
        .many("plants", "Anlagen", obj(K::Plant), Link::Id, P);

    Defs::of(c, obj(K::Document))
        .text("number", "Dokumentnummer", P)
        .text("title", "Titel", P)
        .field("kind", "Art", choice(DocumentKind::CHOICES), P)
        .text("dcc", "Dokumentart (DCC)", P)
        .text("revision", "Index", P)
        .field("release", "Freigabe", choice(Release::CHOICES), P)
        .one("schematic", "Schema", obj(K::Schematic), Link::Id, P)
        .one("sheet", "Blatt", Subject::Sheet, Link::Id, P)
        .one("plant", "Anlage", obj(K::Plant), Link::Id, P);

    Defs::of(c, obj(K::Issue)).field("date", "Datum", FieldType::Date, P).field("purpose", "Zweck", choice(IssuePurpose::CHOICES), P).one("to", "Empfänger", obj(K::Party), Link::Id, P).many(
        "items",
        "Dokumente",
        Subject::IssuedDoc,
        Link::Part,
        P,
    );

    Defs::of(c, Subject::IssuedDoc)
        .text("revision", "Index beim Versand", P)
        .field("outdated", "Überholt", FieldType::Bool, Access::Derived)
        .one("document", "Dokument", obj(K::Document), Link::Id, P)
        .one("issue", "Planversand", obj(K::Issue), Link::Reverse, Access::Derived);

    Defs::of(c, obj(K::ProjectArticle))
        .text("article", "Artikel", P)
        .field("quantity", "Menge", number(""), P)
        .text("unit", "Einheit", P)
        .text("text", "Text", P)
        .field("purpose", "Zweck", choice(ArticlePurpose::CHOICES), P)
        .one("plant", "Anlage", obj(K::Plant), Link::Id, P)
        .one("cabinet", "Schrank", obj(K::Cabinet), Link::Id, P);

    Defs::of(c, obj(K::DataPoint))
        .text("aggregate", "Aggregat", P)
        .field("function", "Funktion", choice(PointFunction::CHOICES), P)
        .field("number", "Nummer", FieldType::Integer, P)
        .text("code", "Datenpunkt", Access::Derived)
        .text("key", "Adresse", Access::Derived)
        .field("io", "E/A", choice(IoKind::CHOICES), P)
        .text("signal", "Signal", P)
        .text("text", "Text", P)
        .text("alarm_class", "Alarmklasse", P)
        .field("bacnet", "BACnet-Objekt", choice(BacnetObject::CHOICES), P)
        .field("bacnet_instance", "BACnet-Instanz", FieldType::Integer, P)
        .text("address", "Wert am Busgerät", P)
        .one("device", "Busgerät", obj(K::BusDevice), Link::Id, P)
        .one("plant", "Anlage", obj(K::Plant), Link::Id, P);

    Defs::of(c, obj(K::Aggregate))
        .text("code", "Code", P)
        .text("number", "Nummer", P)
        .text("tag", "Aggregat", Access::Derived)
        .text("name", "Name", P)
        .text("aggregate_type", "Aggregattyp", P)
        .text("article", "Artikel", P)
        .text("params", "Parameter", P)
        .field("connection", "Anbindung", choice(Connection::CHOICES), P)
        .one("plant", "Anlage", obj(K::Plant), Link::Id, P)
        .one("location", "Ort", obj(K::Location), Link::Id, P);

    Defs::of(c, obj(K::Station))
        .text("tag", "Kennzeichen", P)
        .text("name", "Name", P)
        .text("family", "Familie", P)
        .text("head", "CPU", P)
        .text("ports", "Schnittstellen", P)
        .field("bacnet_device", "BACnet-Geräteinstanz", FieldType::Integer, P)
        .one("cabinet", "Schrank", obj(K::Cabinet), Link::Id, P);

    Defs::of(c, obj(K::BusSegment))
        .text("name", "Name", P)
        .field("kind", "Busart", choice(BusKind::CHOICES), P)
        .text("port", "Schnittstelle", P)
        .field("terminated_first", "Abschluss am ersten Gerät", FieldType::Bool, P)
        .field("terminated_last", "Abschluss am letzten Gerät", FieldType::Bool, P)
        .field("supply_on_cable", "Speisung auf dem Buskabel", FieldType::Bool, P)
        .text("cable_type", "Kabeltyp", P)
        .field("length_m", "Länge", number("m"), P)
        .one("master_station", "Station", obj(K::Station), Link::Id, P)
        .one("master_gateway", "Gateway", obj(K::BusDevice), Link::Id, P);

    Defs::of(c, obj(K::BusDevice))
        .text("name", "Name", P)
        .field("position", "Stelle in der Linie", FieldType::Integer, P)
        .text("address", "Adresse", P)
        .text("article", "Artikel", P)
        .text("profile", "Geräteprofil", P)
        .one("segment", "Segment", obj(K::BusSegment), Link::Id, P)
        .one("aggregate", "Aggregat", obj(K::Aggregate), Link::Id, P)
        .one("network", "Netzwerk", obj(K::Network), Link::Id, P);

    Defs::of(c, obj(K::Network)).text("name", "Name", P).text("subnet", "Subnetz", P).field("vlan", "VLAN", FieldType::Integer, P).text("gateway", "Gateway", P).one(
        "cabinet",
        "Schrank",
        obj(K::Cabinet),
        Link::Id,
        P,
    );

    Defs::of(c, obj(K::Consumer))
        .field("power_kw", "Leistung", number("kW"), P)
        .text("voltage", "Spannung", P)
        .field("start", "Anlaufart", choice(StartKind::CHOICES), P)
        .text("protection", "Schutzorgan", P)
        .text("switching", "Schaltgerät", P)
        .text("cable", "Kabel", P)
        .one("aggregate", "Aggregat", obj(K::Aggregate), Link::Id, P);

    Defs::of(c, obj(K::FieldCable))
        .text("number", "Kabelnummer", P)
        .text("cable_type", "Kabeltyp", P)
        .text("from_object", "Von", P)
        .text("from_terminal", "Von, Klemme", P)
        .text("to_object", "Nach", P)
        .text("to_terminal", "Nach, Klemme", P)
        .field("length_m", "Länge", number("m"), P);

    let kinds: Vec<(&'static str, &'static str)> = crate::AttributeOf::all().into_iter().map(|k| (k.code(), k.label())).collect();
    Defs::of(c, obj(K::AttributeDef)).text("key", "Schlüssel", P).text("label", "Bezeichnung", P).field("applies_to", "Gilt für", FieldType::Choice(kinds), P).text("value_type", "Werttyp", P).field(
        "required",
        "Pflichtfeld",
        FieldType::Bool,
        P,
    );
}

/// The relation key of a scope on a plant.
pub fn scope_key(s: Scope) -> &'static str {
    match s {
        Scope::Planning => "planning",
        Scope::Supply => "supply",
        Scope::Mounting => "mounting",
        Scope::Wiring => "wiring",
        Scope::Commissioning => "commissioning",
    }
}

fn text(s: &str) -> Option<Value> {
    (!s.is_empty()).then(|| Value::Text(s.to_string()))
}

fn code(c: &'static str) -> Option<Value> {
    Some(Value::Text(c.to_string()))
}

fn num(x: Option<f64>) -> Option<Value> {
    x.map(Value::Number)
}

fn date(x: Option<Date>) -> Option<Value> {
    x.map(Value::Date)
}

fn one<T>(x: Option<Id<T>>) -> Option<Value>
where
    ObjectId: From<Id<T>>,
{
    x.map(|i| Value::Ref(i.into()))
}

fn many<T>(xs: &[Id<T>]) -> Option<Value>
where
    ObjectId: From<Id<T>>,
{
    (!xs.is_empty()).then(|| Value::Refs(xs.iter().map(|i| ObjectId::from(*i)).collect()))
}

fn address_values(a: &Address) -> Values {
    let Address { street, postcode, place, region, country } = a;
    vec![("street", text(street)), ("postcode", text(postcode)), ("place", text(place)), ("region", text(region)), ("country", text(country))]
}

/// Stored values of the head.
pub fn head_values(h: &Head) -> Values {
    let Head {
        number,
        name,
        short_name,
        erp_number,
        phase,
        status,
        start,
        handover,
        warranty_end,
        language,
        currency,
        vat,
        site,
        standard_profile,
        client_profile,
        standard_version,
        terminal_insert,
        plant_scope,
    } = h;
    vec![
        ("number", text(number)),
        ("name", text(name)),
        ("short_name", text(short_name)),
        ("erp_number", text(erp_number)),
        ("phase", code(phase.code())),
        ("status", code(status.code())),
        ("start", date(*start)),
        ("handover", date(*handover)),
        ("warranty_end", date(*warranty_end)),
        ("language", text(language)),
        ("currency", text(currency)),
        ("vat", Some(Value::Rate(*vat))),
        ("site", one(*site)),
        ("standard_profile", text(standard_profile)),
        ("client_profile", text(client_profile)),
        ("standard_version", text(standard_version)),
        ("terminal_insert", terminal_insert.and_then(|rule| code(rule.choice().0))),
        ("plant_scope", code(plant_scope.code())),
    ]
}

/// Stored values of an object.
pub fn object_values(o: ObjectRef<'_>) -> Values {
    match o {
        ObjectRef::ProjectArticle(x) => {
            let ProjectArticle { article, article_key: _, quantity, unit, text: t, purpose, plant, cabinet } = x;
            vec![
                ("article", text(article)),
                ("quantity", num(Some(*quantity))),
                ("unit", text(unit)),
                ("text", text(t)),
                ("purpose", code(purpose.code())),
                ("plant", one(*plant)),
                ("cabinet", one(*cabinet)),
            ]
        }
        ObjectRef::DataPoint(x) => {
            let DataPoint { plant, aggregate, function, number, io, signal, text: t, alarm_class, bacnet, bacnet_instance, device, address } = x;
            vec![
                ("aggregate", text(aggregate)),
                ("function", code(function.code())),
                ("number", Some(Value::Number(f64::from(*number)))),
                ("code", text(&x.code())),
                ("io", code(io.code())),
                ("signal", text(signal)),
                ("text", text(t)),
                ("alarm_class", text(alarm_class)),
                ("bacnet", (*bacnet != BacnetObject::None).then(|| bacnet.code()).and_then(code)),
                ("bacnet_instance", (*bacnet_instance > 0).then(|| Value::Number(f64::from(*bacnet_instance)))),
                ("address", text(address)),
                ("device", one(*device)),
                ("plant", one(Some(*plant))),
            ]
        }
        ObjectRef::Aggregate(x) => {
            let Aggregate { plant, code: c, number, name, aggregate_type, type_seen: _, interface: _, article, article_key: _, params, location, connection } = x;
            let params: Vec<String> = params.iter().map(|(k, v)| format!("{k}={v}")).collect();
            vec![
                ("code", text(c)),
                ("number", text(number)),
                ("tag", text(&x.tag())),
                ("name", text(name)),
                ("aggregate_type", text(aggregate_type)),
                ("article", text(article)),
                ("params", text(&params.join("; "))),
                ("connection", code(connection.code())),
                ("plant", one(Some(*plant))),
                ("location", one(*location)),
            ]
        }
        ObjectRef::Station(x) => {
            let Station { cabinet, tag, name, family, head, ports, bacnet_device, .. } = x;
            let ports: Vec<String> = ports.iter().map(|p| format!("{} ({})", p.name, p.medium.label())).collect();
            vec![
                ("tag", text(tag)),
                ("name", text(name)),
                ("family", text(family)),
                ("head", text(head)),
                ("ports", text(&ports.join(", "))),
                ("bacnet_device", (*bacnet_device > 0).then(|| Value::Number(f64::from(*bacnet_device)))),
                ("cabinet", one(*cabinet)),
            ]
        }
        ObjectRef::BusSegment(x) => {
            let BusSegment { name, kind, master_station, master_gateway, port, terminated_first, terminated_last, supply_on_cable, cable_type, length_m } = x;
            vec![
                ("name", text(name)),
                ("kind", code(kind.code())),
                ("port", text(port)),
                ("terminated_first", Some(Value::Bool(*terminated_first))),
                ("terminated_last", Some(Value::Bool(*terminated_last))),
                ("supply_on_cable", Some(Value::Bool(*supply_on_cable))),
                ("cable_type", text(cable_type)),
                ("length_m", num(*length_m)),
                ("master_station", one(*master_station)),
                ("master_gateway", one(*master_gateway)),
            ]
        }
        ObjectRef::BusDevice(x) => {
            let BusDevice { name, segment, position, address, aggregate, article, profile, network } = x;
            vec![
                ("name", text(name)),
                ("position", (*position > 0).then(|| Value::Number(f64::from(*position)))),
                ("address", text(address)),
                ("article", text(article)),
                ("profile", text(profile)),
                ("segment", one(*segment)),
                ("aggregate", one(*aggregate)),
                ("network", one(*network)),
            ]
        }
        ObjectRef::Network(x) => {
            let Network { name, subnet, vlan, gateway, cabinet } = x;
            vec![("name", text(name)), ("subnet", text(subnet)), ("vlan", vlan.map(|v| Value::Number(f64::from(v)))), ("gateway", text(gateway)), ("cabinet", one(*cabinet))]
        }
        ObjectRef::Consumer(x) => {
            let Consumer { aggregate, power_kw, voltage, start, protection, switching, cable } = x;
            vec![
                ("power_kw", num(*power_kw)),
                ("voltage", voltage.and_then(|v| text(&v.to_string()))),
                ("start", code(start.code())),
                ("protection", text(protection)),
                ("switching", text(switching)),
                ("cable", text(cable)),
                ("aggregate", one(Some(*aggregate))),
            ]
        }
        ObjectRef::FieldCable(x) => {
            let FieldCable { number, cable_type, from, to, length_m } = x;
            let end = |o: Option<ObjectId>| o.and_then(|o| text(&o.code()));
            vec![
                ("number", text(number)),
                ("cable_type", text(cable_type)),
                ("from_object", end(from.object)),
                ("from_terminal", text(&from.terminal)),
                ("to_object", end(to.object)),
                ("to_terminal", text(&to.terminal)),
                ("length_m", num(*length_m)),
            ]
        }
        ObjectRef::Space(x) => {
            let Space { kind, parent, code: c, name, address, register_id, usage, area_m2, height_m, ifc_guid } = x;
            let mut v = vec![("kind", code(kind.code())), ("parent", one(*parent)), ("code", text(c)), ("name", text(name))];
            v.extend(address_values(address));
            v.extend([("register_id", text(register_id)), ("usage", text(usage)), ("area_m2", num(*area_m2)), ("height_m", num(*height_m)), ("ifc_guid", text(ifc_guid))]);
            v
        }
        ObjectRef::Location(x) => {
            let Location { level, code: c, name, kind, space, within } = x;
            vec![("level", code(level.code())), ("code", text(c)), ("name", text(name)), ("kind", code(kind.code())), ("space", one(*space)), ("within", one(*within))]
        }
        ObjectRef::Cabinet(x) => {
            let Cabinet { location, name, network_form, rated_current_a, short_circuit_ka, upstream_protection, control_voltages, ip_rating, sections, builder } = x;
            let voltages: Vec<String> = control_voltages.iter().map(|v| v.to_string()).collect();
            vec![
                ("location", one(Some(*location))),
                ("name", text(name)),
                ("network_form", network_form.and_then(|n| code(n.code()))),
                ("rated_current_a", num(*rated_current_a)),
                ("short_circuit_ka", num(*short_circuit_ka)),
                ("upstream_protection", text(upstream_protection)),
                ("control_voltages", text(&voltages.join(", "))),
                ("ip_rating", text(ip_rating)),
                ("sections", text(&sections.join(", "))),
                ("builder", one(*builder)),
            ]
        }
        ObjectRef::Company(x) => {
            let Company { name, legal_form, uid, address, phone, email, web, iban, erp_number, master_key } = x;
            let mut v = vec![("name", text(name)), ("legal_form", text(legal_form)), ("uid", text(uid))];
            v.extend(address_values(address));
            v.extend([("phone", text(phone)), ("email", text(email)), ("web", text(web)), ("iban", text(iban)), ("erp_number", text(erp_number)), ("master_key", text(master_key))]);
            v
        }
        ObjectRef::Person(x) => {
            let Person { name, function, email, phone, company, master_key } = x;
            vec![("name", text(name)), ("function", text(function)), ("email", text(email)), ("phone", text(phone)), ("company", one(*company)), ("master_key", text(master_key))]
        }
        ObjectRef::Trade(x) => {
            let Trade { code: c, name, bkp } = x;
            vec![("code", text(c)), ("name", text(name)), ("bkp", text(bkp))]
        }
        ObjectRef::Party(x) => {
            let Party { role, company, contacts, trade } = x;
            vec![("role", code(role.code())), ("company", one(Some(*company))), ("contacts", many(contacts)), ("trade", one(*trade))]
        }
        ObjectRef::Plant(x) => {
            let Plant { commissioning: _, description: _, code: c, schematic, name, function, trade, plant_type, options, serves, cabinet, station, progress, scopes, devices: _ } = x;
            let mut v = vec![
                ("code", text(c)),
                ("name", text(name)),
                ("function", text(function)),
                ("trade", one(*trade)),
                ("plant_type", text(plant_type)),
                ("options", text(&options.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; "))),
                ("serves", many(serves)),
                ("cabinet", one(*cabinet)),
                ("station", one(*station)),
                ("schematic", one(*schematic)),
                ("progress", code(progress.code())),
            ];
            for s in Scope::ALL {
                v.push((scope_key(*s), one(scopes.iter().find(|a| a.scope == *s).map(|a| a.party))));
            }
            v
        }
        ObjectRef::Schematic(x) => {
            let Schematic { name, path, format, cabinet, trade, article_mappings: _, assembly: _, product_pack: _ } = x;
            vec![("name", text(name)), ("path", text(path)), ("format", code(format.code())), ("cabinet", one(*cabinet)), ("trade", one(*trade))]
        }
        ObjectRef::Offer(x) => {
            let Offer { number, version, date: d, valid_until, customer, positions: _, discount, vat, status } = x;
            vec![
                ("number", text(number)),
                ("version", Some(Value::Number(f64::from(*version)))),
                ("date", date(*d)),
                ("valid_until", date(*valid_until)),
                ("customer", one(Some(*customer))),
                ("positions", None),
                ("discount", Some(Value::Rate(*discount))),
                ("vat", Some(Value::Rate(*vat))),
                ("status", code(status.code())),
            ]
        }
        ObjectRef::Order(x) => {
            let Order { number, kind, customer, offer, parent, plants, amount, date: d, status } = x;
            vec![
                ("number", text(number)),
                ("kind", code(kind.code())),
                ("customer", one(Some(*customer))),
                ("offer", one(*offer)),
                ("parent", one(*parent)),
                ("plants", many(plants)),
                ("amount", amount.map(Value::Money)),
                ("date", date(*d)),
                ("status", code(status.code())),
            ]
        }
        ObjectRef::Document(x) => {
            let Document { function_snapshot: _, number, title, kind, dcc, schematic, sheet, plant, revision, release } = x;
            vec![
                ("number", text(number)),
                ("title", text(title)),
                ("kind", code(kind.code())),
                ("dcc", text(dcc)),
                ("schematic", one(*schematic)),
                ("sheet", sheet.map(|s| Value::Number(f64::from(s.as_u32())))),
                ("plant", one(*plant)),
                ("revision", text(revision)),
                ("release", code(release.code())),
            ]
        }
        ObjectRef::Issue(x) => {
            let Issue { date: d, to, purpose, items: _ } = x;
            vec![("date", date(*d)), ("to", one(Some(*to))), ("purpose", code(purpose.code())), ("items", None)]
        }
        ObjectRef::AttributeDef(x) => {
            let AttributeDef { key, label, applies_to, value_type, required } = x;
            vec![("key", text(key)), ("label", text(label)), ("applies_to", code(applies_to.code())), ("value_type", text(&value_type.label())), ("required", Some(Value::Bool(*required)))]
        }
    }
}

/// Stored values of an offer position: the stated quantity and price, and where they come from.
pub fn position_values(p: &OfferPosition) -> Values {
    let OfferPosition { number, text: t, unit, quantity, price, plant } = p;
    let (counted, count_article, count_plant) = match quantity {
        Quantity::Counted { count, .. } => (code(count.what.code()), text(&count.article), one(count.plant)),
        Quantity::Manual(_) => (None, None, None),
    };
    let price_article = match price {
        Price::Article { number, .. } => text(number),
        Price::Manual(_) => None,
    };
    vec![
        ("number", text(number)),
        ("text", text(t)),
        ("unit", text(unit)),
        ("quantity", num(quantity.stated())),
        ("counted", counted),
        ("count_article", count_article),
        ("count_plant", count_plant),
        ("price", price.stated().map(Value::Money)),
        ("price_article", price_article),
        ("plant", one(*plant)),
    ]
}

/// Stored values of a document in an issue.
pub fn issued_values(d: &IssuedDoc) -> Values {
    let IssuedDoc { document, revision } = d;
    vec![("document", one(Some(*document))), ("revision", text(revision))]
}
