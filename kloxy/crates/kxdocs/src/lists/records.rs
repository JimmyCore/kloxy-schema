//! The records of each subject a list can show, read from an EWF project: their values under the paths of the field
//! catalog. A list definition picks, groups and orders them ([`super::engine`]).

use super::engine::Record;
use crate::articles::{articles_data, price_map, ArtPaths};
use kxewf::session::cabinet::part_data;
use kxewf::session::nets::Potentials;
use kxewf::session::Session;
use kxmodel::wirelist::Numbering;
use kxmodel::Field;
use kxproject::fields::project::object_values;
use kxproject::fields::project::scope_key;
use kxproject::fields::{class_code, role_code, Subject};
use kxproject::{AttributeOf, Holder, ObjectId, ObjectKind, Project, Scope};
use kxsdk::project::sidecar::{core_overrides, io_patterns, KProject};
use std::collections::HashMap;

/// What the records are read from besides the schematic.
#[derive(Clone, Copy)]
pub struct Sources<'a> {
    pub plant: Option<&'a KProject>,
    pub articles: &'a ArtPaths,
    /// the project the schematic belongs to, for lists over its objects
    pub project: Option<&'a Project>,
    /// where the PLC project binds a data point: its key (`H12.PU001.S01`) to the channel (`-A1.2 E3`)
    pub channels: Option<&'a std::collections::BTreeMap<String, String>>,
    /// the schematic the records are read from, in `project`: its plants are the ones its codes name
    pub schematic: Option<kxproject::Id<kxproject::Schematic>>,
}

/// How wires are numbered in the connection list.
pub fn numbering(plant: Option<&KProject>) -> Numbering {
    match plant.map(|k| &k.numbering) {
        Some(n) if n.start > 0 => Numbering { prefix: n.prefix.clone(), start: n.start, keep_names: !n.no_names },
        _ => Numbering::default(),
    }
}

/// Whether the records of `subject` need the potentials of the project (nets over all sheets).
pub fn needs_potentials(subject: Subject) -> bool {
    matches!(subject, Subject::DataPoint | Subject::Core | Subject::Conductor)
}

/// The subjects a list can show: those of the schematic, then the objects of the project.
pub fn list_subjects() -> Vec<Subject> {
    let mut out = vec![Subject::Device, Subject::Cable, Subject::Terminal, Subject::Core, Subject::Conductor, Subject::DataPoint, Subject::Sheet, Subject::SheetFunction];
    out.extend(ObjectKind::ALL.iter().filter(|k| **k != ObjectKind::AttributeDef).map(|k| Subject::Object(*k)));
    out.extend([Subject::IssuedDoc, Subject::OfferPosition]);
    out
}

/// The path of a company attribute in a list (`attr.warranty_until`).
pub const ATTRIBUTE: &str = "attr.";

/// Why the schematic has no project to list objects from. German, for the user.
pub const NO_PROJECT_FILE: &str = "Das Schema gehört zu keinem Projekt: Listen über Anlagen, Räume oder Beteiligte lesen die Projektdatei.";

/// The records of `subject`, in the order of the project. `pot`: the potentials, when [`needs_potentials`].
pub fn records(s: &Session, pot: Option<&Potentials>, src: Sources, subject: Subject) -> Result<Vec<Record>, String> {
    if s.project().is_none() {
        return Err(super::kinds::NOT_A_PROJECT.into());
    }
    let pot = || pot.ok_or_else(|| "Die Potentiale des Projekts fehlen.".to_string());
    Ok(match subject {
        // a schematic without a project file has no project articles
        Subject::Object(ObjectKind::ProjectArticle) if src.project.is_none() => Vec::new(),
        Subject::Object(_) | Subject::IssuedDoc | Subject::OfferPosition => project_subject_records(src.project.ok_or(NO_PROJECT_FILE)?, subject, src.schematic)?,
        Subject::Device => devices(s, src),
        Subject::Cable => cable_records(&s.devices(), &s.index(), src),
        Subject::Terminal => super::terminal_records(s, s.terminal_order),
        Subject::DataPoint => data_points(s, pot()?, src),
        Subject::SheetFunction => super::sheet_function_records(s, &src.plant.map(|k| k.anlagen.clone()).unwrap_or_default()),
        Subject::Sheet => sheets(s),
        Subject::Core => cores(s, pot()?, src),
        Subject::Conductor => conductors(s, pot()?, src),
        other => return Err(format!("Listen über «{}» gibt es noch nicht.", other.label())),
    })
}

/// Location of each sheet, without `-` for none.
fn sheet_places(s: &Session) -> HashMap<i64, String> {
    s.page_groups().into_iter().flat_map(|g| g.pages.into_iter().map(move |(n, _)| (n, g.ort.trim_matches('-').to_string()))).collect()
}

/// One record per placement: what is drawn, with the values of its device. A device row groups its placements.
fn devices(s: &Session, src: Sources) -> Vec<Record> {
    device_records(&s.devices(), &s.index(), &sheet_places(s), src)
}

/// One record per placement of `devs`, as `devices` has it; `ix` gives the texts, `places` the location of each sheet.
pub fn device_records(devs: &kxmodel::Devices, ix: &kxmodel::ProjectIndex, places: &HashMap<i64, String>, src: Sources) -> Vec<Record> {
    let arts = articles_data(src.articles);
    let by_typ: HashMap<&str, &kxewf::library::Article> = arts.iter().map(|a| (a.typ.trim(), a)).collect();
    let prices = price_map(src.articles);
    let mut out = Vec::new();
    for x in devs.placements() {
        let mut r = Record::new(x.role == kxmodel::Role::Main);
        r.syms = vec![x.id];
        r.page = x.page;
        r.text("role", role_code(x.role)).text("symbol", x.name.trim()).text("article", x.article.trim()).text("unit", kxproject::PIECES);
        r.text("item", if x.article.trim().is_empty() { format!("({})", x.name.trim()) } else { x.article.trim().to_string() });
        r.text("sheet.number", x.page.to_string()).text("sheet.location.code", places.get(&x.page).cloned().unwrap_or_default());
        r.text("description", ix.text(x.id, &Field::Desc).map(|t| t.trim().replace('\n', " ")).unwrap_or_default());
        // a cable symbol shows its cable: tag and place of the cable, class `cable`
        let own = x.device.and_then(|d| devs.device(d)).map(kxmodel::Tagged::Device).or_else(|| x.cable.and_then(|c| devs.cable(c)).map(kxmodel::Tagged::Cable));
        match own {
            Some(d) => {
                let class = match d {
                    kxmodel::Tagged::Device(d) => d.class,
                    kxmodel::Tagged::Cable(_) => kxmodel::Class::Cable,
                };
                r.text("tag", d.tag()).text("class", class_code(class)).text("plant.code", d.plant()).text("place.code", d.place()).text("locations", locations(devs, d.placements()));
                if let Some(p) = src.project {
                    put_plant_of_device(&mut r, p, src.schematic, d.plant(), d.tag());
                }
                r.number("parts", Some(d.placements().len() as f64));
                if let kxmodel::Tagged::Device(d) = d {
                    if src.plant.is_some_and(|k| k.is_foreign(d.id)) {
                        r.text("by_others", "true");
                    }
                }
            }
            None => {
                r.text("class", class_code(x.class)).text("locations", &x.location);
            }
        }
        put_article_data(&mut r, x.article.trim(), &by_typ, &prices);
        out.push(r);
    }
    out
}

/// The data of article `typ` from the article master under `article_data.`.
fn put_article_data(r: &mut Record, typ: &str, by_typ: &HashMap<&str, &kxewf::library::Article>, prices: &HashMap<String, kxewf::session::cabinet::PriceEntry>) {
    if typ.is_empty() {
        return;
    }
    let part = part_data(typ, "", by_typ.get(typ).copied(), prices.get(typ));
    r.text("article_data.name", part.name).text("article_data.maker", part.maker).text("article_data.supplier", part.supplier);
    r.text("article_data.etim", part.etim).text("article_data.order_number", part.article_no);
    r.number("article_data.price", part.price).number("article_data.width_mm", part.width).number("article_data.mass_kg", part.mass);
}

/// The records of `def` with what the project file adds to its subject: the project articles when it counts them, the
/// data points of the plants in a list over data points.
pub fn with_project_objects(def: &super::ListDef, src: Sources, mut recs: Vec<Record>) -> Vec<Record> {
    let Some(p) = src.project else { return recs };
    if def.project_articles {
        recs.extend(project_article_records(p, src).into_iter().filter(|r| r.object.is_none_or(|o| p.belongs_to(o, src.schematic))));
    }
    if def.subject().is_ok_and(|s| s == Subject::DataPoint) {
        merge_project_points(&mut recs, p, src.schematic, src.channels);
    }
    recs
}

/// The key of a data point read from the drawing: plant, the aggregate tag (first word of its column title) and code.
fn drawn_key(r: &Record) -> String {
    let get = |path: &str| r.get(path).map(|v| v.text()).unwrap_or_default();
    let aggregate = get("aggregate");
    format!("{}.{}.{}", get("plant.code").trim_start_matches('='), aggregate.split_whitespace().next().unwrap_or(""), get("code"))
}

/// The data points of the project file join the records read from the drawing: one with the same key gives its values
/// to that record, any other is a record of its own, with the channel the PLC project binds it to.
fn merge_project_points(recs: &mut Vec<Record>, p: &Project, schematic: Option<kxproject::Id<kxproject::Schematic>>, channels: Option<&std::collections::BTreeMap<String, String>>) {
    let t = p.objects();
    for (id, d) in t.data_points.iter() {
        let Some(plant) = t.plants.get(d.plant).filter(|x| x.belongs_to(schematic)) else { continue };
        let key = d.key(&plant.code);
        let at = recs.iter().position(|r| r.object.is_none() && drawn_key(r) == key);
        let r = match at {
            Some(i) => &mut recs[i],
            None => {
                let mut r = Record::new(true);
                r.text("plant.code", &plant.code).text("aggregate", d.aggregate.trim()).text("code", d.code()).text("function", d.function.label());
                if let Some(class) = d.io.class() {
                    r.text("channel", class.code());
                }
                if let Some(ch) = channels.and_then(|c| c.get(&key)) {
                    r.text("controller_pin", ch);
                }
                recs.push(r);
                recs.last_mut().expect("just pushed")
            }
        };
        r.object = Some(id.into());
        r.text("key", &key).text("text", d.text.trim()).text("signal", d.signal.trim()).text("io", d.io.code()).text("alarm_class", d.alarm_class.trim());
        if d.bacnet != kxproject::BacnetObject::None {
            r.text("bacnet", d.bacnet.code());
        }
        if d.bacnet_instance > 0 {
            r.number("bacnet_instance", Some(f64::from(d.bacnet_instance)));
        }
    }
}

/// One record per project article under the paths of a device record (article, item, plant, place, the article data),
/// standing for its quantity: a bill of materials counts it with the devices of its article. Its place is the location
/// of its cabinet, else of its plant's cabinet.
pub fn project_article_records(p: &Project, src: Sources) -> Vec<Record> {
    let arts = articles_data(src.articles);
    let by_typ: HashMap<&str, &kxewf::library::Article> = arts.iter().map(|a| (a.typ.trim(), a)).collect();
    let prices = price_map(src.articles);
    let t = p.objects();
    let mut out = Vec::new();
    for (id, a) in t.articles.iter() {
        let mut r = Record::new(true);
        r.object = Some(id.into());
        r.pieces = Some(a.quantity);
        let typ = a.article.trim();
        r.text("article", typ).text("item", if typ.is_empty() { format!("({})", a.text.trim()) } else { typ.to_string() });
        r.text("symbol", a.purpose.label()).text("description", a.text.trim()).text("purpose", a.purpose.label()).text("unit", a.unit_shown());
        r.number("quantity", Some(a.quantity));
        let plant = a.plant.and_then(|i| t.plants.get(i));
        if let Some(pl) = plant {
            r.text("plant.code", &pl.code);
            put_plant_of_device(&mut r, p, src.schematic, &pl.code, "");
        }
        if let Some(cab) = a.cabinet.or_else(|| plant.and_then(|pl| pl.cabinet)).and_then(|c| t.cabinets.get(c)) {
            r.text("cabinet.name", &cab.name);
            if let Some(l) = t.locations.get(cab.location) {
                r.text("place.code", &l.code);
            }
        }
        put_article_data(&mut r, typ, &by_typ, &prices);
        out.push(r);
    }
    out
}

/// The locations of the placements, joined (`102.3, 104.1`).
fn locations(devs: &kxmodel::Devices, placements: &[kxmodel::PlacementId]) -> String {
    let lagen: Vec<&str> = placements.iter().filter_map(|p| devs.placement(*p)).map(|p| p.location.as_str()).filter(|l| !l.is_empty()).collect();
    lagen.join(", ")
}

/// The register with the type data of every cable from the article master ([`kxsdk::cables::typed`]).
pub fn typed_cables(devs: &kxmodel::Devices, src: Sources) -> kxmodel::Devices {
    kxsdk::cables::typed(devs, Some(&kxcatalog::Catalog::open(&src.articles.catalog)))
}

/// One record per cable of the register, drawn or not: its attributes with the type data of its article, and of its
/// main symbol the description, the symbol and the article when the cable has none of its own. `ix` gives the texts
/// of the symbols.
pub fn cable_records(devs: &kxmodel::Devices, ix: &kxmodel::ProjectIndex, src: Sources) -> Vec<Record> {
    let devs = &typed_cables(devs, src);
    let tag_of = |d: kxmodel::DeviceId| devs.device(d).map(|d| d.tag.clone()).unwrap_or_default();
    devs.cables()
        .iter()
        .map(|c| {
            let mut r = Record::new(true);
            r.tag = Some(kxmodel::TagId::Cable(c.id));
            // the main symbol first: a cell edits it
            let main = devs.placements_of_cable(c.id).find(|p| p.role == kxmodel::Role::Main);
            r.syms = main.map(|m| m.id).into_iter().chain(c.placements.iter().copied().filter(|p| Some(*p) != main.map(|m| m.id))).collect();
            r.page = main.or_else(|| devs.placements_of_cable(c.id).next()).map(|p| p.page).unwrap_or(0);
            for (key, v) in kxproject::fields::cable_values(c, &tag_of) {
                let path = match key {
                    "plant" => "plant.code",
                    "place" => "place.code",
                    k => k,
                };
                if let Some(v) = v {
                    put_plain(&mut r, path, &v);
                }
            }
            r.text("locations", locations(devs, &c.placements));
            if let Some(m) = main {
                r.text("symbol", m.name.trim()).text("description", ix.text(m.id, &Field::Desc).map(|t| t.trim().replace('\n', " ")).unwrap_or_default());
                if c.attrs.article.is_none() {
                    r.text("article", m.article.trim());
                }
            }
            if let Some(p) = src.project {
                put_plant_of_device(&mut r, p, src.schematic, &c.plant, &c.tag);
            }
            r
        })
        .collect()
}

/// A value of the model in a record; the model holds no references.
fn put_plain(r: &mut Record, path: &str, v: &kxproject::Value) {
    match v {
        kxproject::Value::Number(n) => r.number(path, Some(*n)),
        kxproject::Value::Bool(b) => r.text(path, if *b { "true" } else { "false" }),
        kxproject::Value::Text(t) => r.text(path, t.as_str()),
        _ => r,
    };
}

fn data_points(s: &Session, pot: &Potentials, src: Sources) -> Vec<Record> {
    data_point_records(&s.data_points_with(pot, &io_patterns(src.plant)), src.plant)
}

/// One record per data point, as the lists over data points read it.
pub fn data_point_records(points: &[kxmodel::datapoints::DataPoint], plant: Option<&KProject>) -> Vec<Record> {
    points
        .iter()
        .map(|p| {
            let mut r = super::data::io_record(plant, &super::data::IoEntry::from(p));
            r.text("location.code", &p.ort).text("device.description", &p.device_name).text("terminals", p.terminals.join(", "));
            r
        })
        .collect()
}

fn sheets(s: &Session) -> Vec<Record> {
    let index = s.index();
    let rows = index.sheets().map(|(n, _)| {
        let ps = s.page_settings(n).unwrap_or_default();
        SheetRow { number: n, title: ps.title, revision: ps.idx, plant: ps.anl, place: ps.ort }
    });
    sheet_records(rows)
}

/// What a sheet list shows of a sheet.
pub struct SheetRow {
    pub number: i64,
    pub title: String,
    pub revision: String,
    pub plant: String,
    pub place: String,
}

/// One record per sheet.
pub fn sheet_records(rows: impl IntoIterator<Item = SheetRow>) -> Vec<Record> {
    rows.into_iter()
        .map(|s| {
            let mut r = Record::new(true);
            r.page = s.number;
            r.text("number", s.number.to_string())
                .text("title", s.title.trim())
                .text("revision", s.revision.trim())
                .text("plant.code", s.plant.trim().trim_matches('-'))
                .text("location.code", s.place.trim().trim_matches('-'));
            r
        })
        .collect()
}

fn cores(s: &Session, pot: &Potentials, src: Sources) -> Vec<Record> {
    core_records(&s.cable_cores_with(pot, &core_overrides(src.plant)), &typed_cables(&s.devices(), src), &[])
}

/// One record per core: each drawn core, then each core of a cable's type that is not drawn. `devs`: the register with
/// the type data of the cables ([`typed_cables`]); a drawn core takes the colour of its type from the article master
/// unless it was set by hand.
/// A core assigned to a connection without a core symbol: where it runs.
#[derive(Clone, Debug, PartialEq)]
pub struct AssignedCore {
    pub core: kxmodel::CoreRef,
    pub page: i64,
    pub from: String,
    pub to: String,
    pub potential: String,
}

/// One record per core: the drawn core symbols, then the cores of each cable's type that have none, with the
/// connection they are assigned to (`assigned`).
pub fn core_records(drawn: &[kxmodel::wirelist::CableCore], devs: &kxmodel::Devices, assigned: &[AssignedCore]) -> Vec<Record> {
    use kxmodel::wirelist::color_name;
    let typed_core = |c: &kxmodel::wirelist::CableCore| devs.cable_of(c.sym).and_then(|k| k.cores.iter().find(|x| x.name == c.core).map(|x| (k.id, x)));
    let mut out: Vec<Record> = drawn
        .iter()
        .map(|c| {
            let mut r = Record::new(true);
            r.syms = vec![c.sym];
            r.page = c.page;
            let core = typed_core(c).map(|x| x.1);
            let by_hand = c.core_color.is_some_and(|k| k.origin == kxmodel::Origin::Set);
            let color = match core.and_then(|k| k.color).filter(|k| k.origin != kxmodel::Origin::Estimated && !by_hand) {
                Some(k) => color_name(k.value).to_string(),
                None => c.color.clone(),
            };
            r.text("cable.tag", &c.cable).text("cable.article", &c.typ).text("cross_section_mm2", &c.section).text("name", &c.core).text("color", color);
            r.text("from.designation", &c.from).text("to.designation", &c.to).text("potential.name", &c.potential).text("sheet.number", c.page.to_string());
            if let Some(u) = core.and_then(|k| k.usage) {
                r.text("usage", u.value.code());
            }
            r
        })
        .collect();
    for cable in devs.cables() {
        let shown = format!("-{}", cable.tag.trim_start_matches('-'));
        let article = kxsdk::cables::article_of(devs, cable);
        for k in cable.cores.iter().filter(|k| !drawn.iter().any(|c| c.core == k.name && typed_core(c).is_some_and(|x| x.0 == cable.id))) {
            let mut r = Record::new(true);
            r.text("cable.tag", &shown).text("cable.article", &article).text("name", &k.name);
            r.text("color", k.color.map(|c| color_name(c.value)).unwrap_or("schwarz, nummeriert"));
            r.number("cross_section_mm2", k.cross_section_mm2.map(|x| x.value));
            if let Some(a) = assigned.iter().find(|a| a.core.cable == cable.id && a.core.core == k.name) {
                r.page = a.page;
                r.text("from.designation", &a.from).text("to.designation", &a.to).text("potential.name", &a.potential).text("sheet.number", a.page.to_string());
            }
            if let Some(u) = k.usage {
                r.text("usage", u.value.code());
            }
            out.push(r);
        }
    }
    out
}

fn conductors(s: &Session, pot: &Potentials, src: Sources) -> Vec<Record> {
    conductor_records(&s.connections_with(pot, &numbering(src.plant)))
}

/// One record per connection of the connection list.
pub fn conductor_records(connections: &[kxmodel::wirelist::Connection]) -> Vec<Record> {
    connections
        .iter()
        .map(|c| {
            let mut r = Record::new(true);
            r.page = c.page;
            r.text("sheet.number", c.page.to_string()).text("number", &c.number).text("potential.name", &c.potential);
            r.text("from.designation", &c.from).text("to.designation", &c.to).text("cores", &c.cores);
            r.wires = c.wires.clone();
            r
        })
        .collect()
}

/// The records of a subject of the project file: its objects, the documents of its issues, the positions of its offers.
/// With `schematic` only the objects of plants of that schematic or of the whole project.
pub fn project_subject_records(p: &Project, subject: Subject, schematic: Option<kxproject::Id<kxproject::Schematic>>) -> Result<Vec<Record>, String> {
    Ok(match subject {
        // objects of a plant of another schematic are that schematic's
        Subject::Object(k) if k != ObjectKind::AttributeDef => {
            let mut recs = project_records(p, k);
            recs.retain(|r| r.object.is_none_or(|o| p.belongs_to(o, schematic)));
            recs
        }
        Subject::IssuedDoc => issued_doc_records(p),
        Subject::OfferPosition => offer_position_records(p),
        other => return Err(format!("«{}» steht nicht in der Projektdatei.", other.label())),
    })
}

/// One record per document of an issue: the revision that went out, whether the document has a newer one since, the
/// document and the issue (date, purpose, to whom).
fn issued_doc_records(p: &Project) -> Vec<Record> {
    let mut out = Vec::new();
    for (id, issue) in p.objects().issues.iter() {
        for it in &issue.items {
            let mut r = Record::new(true);
            for (key, v) in kxproject::fields::project::issued_values(it) {
                if let Some(v) = v {
                    put_deep(&mut r, p, key, &v);
                }
            }
            let now = p.objects().documents.get(it.document).map(|d| d.revision.clone()).unwrap_or_default();
            r.text("outdated", if now != it.revision { "true" } else { "false" });
            put_object(&mut r, p, "issue.", id.into());
            // the recipient by its company, two steps on
            if let Some(party) = p.objects().parties.get(issue.to) {
                put_object(&mut r, p, "issue.to.company.", party.company.into());
            }
            out.push(r);
        }
    }
    out
}

/// One record per position of an offer, with the offer.
fn offer_position_records(p: &Project) -> Vec<Record> {
    let mut out = Vec::new();
    for (id, offer) in p.objects().offers.iter() {
        for pos in &offer.positions {
            let mut r = Record::new(true);
            for (key, v) in kxproject::fields::project::position_values(pos) {
                if let Some(v) = v {
                    put_deep(&mut r, p, key, &v);
                }
            }
            put_object(&mut r, p, "offer.", id.into());
            out.push(r);
        }
    }
    out
}

/// One record per object of `kind` in the project: its stored fields, the fields of the objects it refers to one
/// step on (`trade.name`), and the company attributes it holds (`attr.warranty_until`).
fn project_records(p: &Project, kind: ObjectKind) -> Vec<Record> {
    let mut out = Vec::new();
    for (id, _) in p.objects().all().into_iter().filter(|(id, _)| id.kind() == kind) {
        let mut r = Record::new(true);
        put_object(&mut r, p, "", id);
        // the purpose as a person reads and types it
        if let ObjectId::ProjectArticle(a) = id {
            if let Some(a) = p.objects().articles.get(a) {
                r.text("purpose", a.purpose.label());
            }
        }
        r.object = Some(id);
        out.push(r);
    }
    out
}

/// The values of the project file the data fields of the forms of `schematic` show: the project with its company
/// attributes and the first party of each role (`client.company.name`), the plants and locations by their code, and the
/// document of each sheet by the sheet's number (`number_of`).
pub fn field_data(p: &Project, schematic: kxproject::Id<kxproject::Schematic>, number_of: impl Fn(kxmodel::SheetId) -> Option<i64>) -> kxmodel::form::FieldData {
    let mut project = Record::new(true);
    for (key, v) in kxproject::fields::project::head_values(p.head()) {
        if let Some(v) = v {
            put_deep(&mut project, p, key, &v);
        }
    }
    for (aid, a) in p.objects().attributes.iter().filter(|(_, a)| a.applies_to == AttributeOf::Project) {
        if let Some(v) = p.value(Holder::Project, aid) {
            put(&mut project, p, &format!("{ATTRIBUTE}{}", a.key), v);
        }
    }
    for role in kxproject::PartyRole::ALL {
        if let Some((id, _)) = p.objects().parties.iter().find(|(_, x)| x.role == *role) {
            put_object(&mut project, p, &format!("{}.", role.code()), id.into());
        }
    }
    let by_code = |kind: ObjectKind, code: &dyn Fn(ObjectId) -> Option<String>| {
        let mut out = std::collections::BTreeMap::new();
        // the plants of this schematic, its own before those of the whole project
        let mut ids: Vec<ObjectId> = match kind {
            ObjectKind::Plant => p.plants_of(Some(schematic)).map(|(id, _)| ObjectId::from(id)).collect(),
            _ => p.objects().all().into_iter().map(|(id, _)| id).filter(|id| id.kind() == kind).collect(),
        };
        ids.sort_by_key(|id| match id {
            ObjectId::Plant(x) => p.objects().plants.get(*x).is_none_or(|x| x.schematic.is_none()),
            _ => false,
        });
        for id in ids {
            let Some(c) = code(id).filter(|c| !c.is_empty()) else { continue };
            let mut r = Record::new(true);
            put_object(&mut r, p, "", id);
            out.entry(c).or_insert_with(|| r.texts());
        }
        out
    };
    let plants = by_code(ObjectKind::Plant, &|id| match id {
        ObjectId::Plant(x) => p.objects().plants.get(x).map(|x| x.code.clone()),
        _ => None,
    });
    let locations = by_code(ObjectKind::Location, &|id| match id {
        ObjectId::Location(x) => p.objects().locations.get(x).map(|x| x.code.clone()),
        _ => None,
    });
    let mut documents = std::collections::BTreeMap::new();
    for (id, d) in p.objects().documents.iter().filter(|(_, d)| d.schematic == Some(schematic)) {
        let Some(n) = d.sheet.and_then(&number_of) else { continue };
        let mut r = Record::new(true);
        put_object(&mut r, p, "", id.into());
        documents.insert(n, r.texts());
    }
    kxmodel::form::FieldData { project: project.texts(), plants, locations, documents }
}

/// The fields of the object `id` under `prefix` (`plant.`), those of the objects it refers to one step on, and its
/// company attributes.
fn put_object(r: &mut Record, p: &Project, prefix: &str, id: ObjectId) {
    let Some(o) = p.objects().get(id) else { return };
    for (key, v) in object_values(o) {
        if let Some(v) = v {
            put_deep(r, p, &format!("{prefix}{key}"), &v);
        }
    }
    for (aid, a) in p.objects().attributes.iter().filter(|(_, a)| a.applies_to == AttributeOf::Objects(id.kind())) {
        if let Some(v) = p.value(Holder::Object(id), aid) {
            put(r, p, &format!("{prefix}{ATTRIBUTE}{}", a.key), v);
        }
    }
}

/// `v` under `path`, and when it refers to an object, that object's fields one step on (`path.name`).
fn put_deep(r: &mut Record, p: &Project, path: &str, v: &kxproject::Value) {
    put(r, p, path, v);
    if let kxproject::Value::Ref(to) = v {
        if let Some(t) = p.objects().get(*to) {
            for (k2, v2) in object_values(t) {
                if let Some(v2) = v2 {
                    put(r, p, &format!("{path}.{k2}"), &v2);
                }
            }
        }
    }
}

/// The plant `code` of a device under `plant.`, and the company that takes each part of the work on the device: the
/// device's own assignment, else the plant's.
fn put_plant_of_device(r: &mut Record, p: &Project, schematic: Option<kxproject::Id<kxproject::Schematic>>, code: &str, tag: &str) {
    let Some((id, plant)) = p.plant_of(code, schematic).and_then(|id| Some((id, p.objects().plants.get(id)?))) else { return };
    put_object(r, p, "plant.", id.into());
    for s in Scope::ALL {
        if let Some(party) = plant.party_for(tag, *s) {
            put(r, p, scope_key(*s), &kxproject::Value::Ref(party.into()));
        }
    }
}

/// A value of the project in a record: numbers stay numbers, a reference shows the name of what it refers to.
fn put(r: &mut Record, p: &Project, path: &str, v: &kxproject::Value) {
    use kxproject::Value as V;
    // a party shows its company: the role is in the column header
    let name = |id: &ObjectId| match (id, p.objects().get(*id)) {
        (ObjectId::Party(x), _) => p.objects().parties.get(*x).and_then(|x| p.objects().companies.get(x.company)).map(|c| c.name.clone()).unwrap_or_default(),
        (_, o) => o.map(|o| o.name()).unwrap_or_default(),
    };
    match v {
        V::Text(t) => r.text(path, t.as_str()),
        V::Number(n) => r.number(path, Some(*n)),
        V::Bool(b) => r.text(path, if *b { "true" } else { "false" }),
        V::Date(d) => r.text(path, d.to_string()),
        V::Money(m) => r.text(path, m.to_string()),
        V::Rate(x) => r.text(path, x.to_string()),
        V::Ref(id) => r.text(path, name(id)),
        V::Refs(ids) => r.text(path, ids.iter().map(name).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ")),
    };
}
