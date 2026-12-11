//! The records of each subject a list can show, read from an EWF project: their values under the paths of the field
//! catalog. A list definition picks, groups and orders them ([`super::engine`]).

use super::engine::Record;
use crate::articles::{articles_data, price_map, ArtPaths};
use kxewf::lists::{ListSource, ProjectLists};
use kxewf::session::cabinet::part_data;
use kxewf::session::listrows::{terminal_entries, terminal_placement};
use kxewf::session::nets::Potentials;
use kxewf::session::wirelist::Numbering;
use kxewf::session::Session;
use kxmodel::Field;
use kxproject::fields::project::object_values;
use kxproject::fields::{class_code, role_code, Subject};
use kxproject::{AttributeOf, Holder, ObjectId, ObjectKind, Project};
use kxsdk::project::sidecar::{core_overrides, io_patterns, KProject};
use std::collections::HashMap;

/// What the records are read from besides the schematic.
#[derive(Clone, Copy)]
pub struct Sources<'a> {
    pub plant: Option<&'a KProject>,
    pub articles: &'a ArtPaths,
    /// the project the schematic belongs to, for lists over its objects
    pub project: Option<&'a Project>,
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
    let mut out = vec![Subject::Device, Subject::Terminal, Subject::Core, Subject::Conductor, Subject::DataPoint, Subject::Sheet, Subject::SheetFunction];
    out.extend(ObjectKind::ALL.iter().filter(|k| **k != ObjectKind::AttributeDef).map(|k| Subject::Object(*k)));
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
        Subject::Object(k) if k != ObjectKind::AttributeDef => project_records(src.project.ok_or(NO_PROJECT_FILE)?, k),
        Subject::Device => devices(s, src),
        Subject::Terminal => terminals(s),
        Subject::DataPoint => data_points(s, pot()?, src),
        Subject::SheetFunction => sheet_functions(s, src),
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
    let devs = s.devices();
    let ix = s.index();
    let places = sheet_places(s);
    let arts = articles_data(src.articles);
    let by_typ: HashMap<&str, &kxewf::library::Article> = arts.iter().map(|a| (a.typ.trim(), a)).collect();
    let prices = price_map(src.articles);
    let mut out = Vec::new();
    for x in devs.placements() {
        let mut r = Record::new(x.role == kxmodel::Role::Main);
        r.syms = vec![x.id];
        r.page = x.page;
        r.text("role", role_code(x.role)).text("symbol", x.name.trim()).text("article", x.article.trim());
        r.text("item", if x.article.trim().is_empty() { format!("({})", x.name.trim()) } else { x.article.trim().to_string() });
        r.text("sheet.number", x.page.to_string()).text("sheet.location.code", places.get(&x.page).cloned().unwrap_or_default());
        r.text("description", ix.text(x.id, &Field::Desc).map(|t| t.trim().replace('\n', " ")).unwrap_or_default());
        match x.device.and_then(|d| devs.device(d)) {
            Some(d) => {
                let lagen: Vec<&str> = d.placements.iter().filter_map(|p| devs.placement(*p)).map(|p| p.location.as_str()).filter(|l| !l.is_empty()).collect();
                r.text("tag", &d.tag).text("class", class_code(d.class)).text("plant.code", &d.plant).text("place.code", &d.place).text("locations", lagen.join(", "));
                r.number("parts", Some(d.placements.len() as f64));
                if src.plant.is_some_and(|k| k.is_foreign(d.id)) {
                    r.text("by_others", "true");
                }
            }
            None => {
                r.text("class", class_code(x.class)).text("locations", &x.location);
            }
        }
        let typ = x.article.trim();
        if !typ.is_empty() {
            let part = part_data(typ, "", by_typ.get(typ).copied(), prices.get(typ));
            r.text("article_data.name", part.name).text("article_data.maker", part.maker).text("article_data.supplier", part.supplier);
            r.text("article_data.etim", part.etim).text("article_data.order_number", part.article_no);
            r.number("article_data.price", part.price).number("article_data.width_mm", part.width).number("article_data.mass_kg", part.mass);
        }
        out.push(r);
    }
    out
}

/// One record per terminal, in the order of the terminal plan. A terminal without a tag of its own belongs to the
/// strip of the terminal before it.
fn terminals(s: &Session) -> Vec<Record> {
    let Some(p) = s.project() else { return Vec::new() };
    let devs = s.devices();
    // targets and cores as the wiring is drawn now
    let links = s.terminal_links();
    let lists = ProjectLists::new(p, &[]).with_terminal_links(&links);
    let cols = [
        ("strip.tag", "kle_ken"),
        ("number", "kle_ans"),
        ("article", "kle_typ"),
        ("inner.device.tag", "int_ken"),
        ("inner.name", "int_ans"),
        ("outer.device.tag", "ext_ken"),
        ("outer.name", "ext_ans"),
        ("cable.tag", "kab_ken"),
        ("core.name", "kab_ans"),
        ("location", "kle_lge"),
    ];
    let mut strip = String::new();
    let mut out = Vec::new();
    for i in terminal_entries(p, s.terminal_order) {
        let mut r = Record::new(true);
        for (path, col) in cols {
            let mut v = lists.cell("Kle_box", i, col).unwrap_or_default();
            if path == "strip.tag" {
                if v.is_empty() {
                    v.clone_from(&strip);
                } else {
                    strip.clone_from(&v);
                }
            }
            r.text(path, v);
        }
        if let Some(sym) = terminal_placement(p, i) {
            r.syms = vec![sym];
            r.page = devs.placement(sym).map(|x| x.page).unwrap_or(0);
        }
        out.push(r);
    }
    out
}

fn data_points(s: &Session, pot: &Potentials, src: Sources) -> Vec<Record> {
    s.data_points_with(pot, &io_patterns(src.plant))
        .iter()
        .map(|p| {
            let mut r = super::data::io_record(src.plant, &super::data::IoEntry::from(p));
            r.text("location.code", &p.ort).text("device.description", &p.device_name).text("terminals", p.terminals.join(", "));
            r
        })
        .collect()
}

/// One record per function named over a path; a sheet without any gives one record with only its own values, so every
/// sheet shows.
fn sheet_functions(s: &Session, src: Sources) -> Vec<Record> {
    let names = src.plant.map(|k| k.anlagen.clone()).unwrap_or_default();
    let mut out = Vec::new();
    for g in s.page_groups() {
        for (n, t) in &g.pages {
            let mut sheet = Record::new(true);
            sheet.page = *n;
            sheet.text("sheet.plant.code", &g.anl).text("sheet.plant.name", names.get(&g.anl).cloned().unwrap_or_default()).text("sheet.location.code", &g.ort);
            sheet.text("sheet.number", n.to_string()).text("sheet.title", t);
            let fns = s.page_functions(*n);
            if fns.is_empty() {
                out.push(sheet.clone());
            }
            for f in fns {
                let mut r = sheet.clone();
                r.text("column", f.column.to_string()).text("title", f.title);
                out.push(r);
            }
        }
    }
    out
}

fn sheets(s: &Session) -> Vec<Record> {
    s.index()
        .sheets()
        .map(|(n, _)| {
            let ps = s.page_settings(n).unwrap_or_default();
            let mut r = Record::new(true);
            r.page = n;
            r.text("number", n.to_string())
                .text("title", ps.title.trim())
                .text("revision", ps.idx.trim())
                .text("plant.code", ps.anl.trim().trim_matches('-'))
                .text("location.code", ps.ort.trim().trim_matches('-'));
            r
        })
        .collect()
}

fn cores(s: &Session, pot: &Potentials, src: Sources) -> Vec<Record> {
    s.cable_cores_with(pot, &core_overrides(src.plant))
        .iter()
        .map(|c| {
            let mut r = Record::new(true);
            r.syms = vec![c.sym];
            r.page = c.page;
            r.text("cable.tag", &c.cable).text("cable.article", &c.typ).text("cross_section_mm2", &c.section).text("name", &c.core).text("color", &c.color);
            r.text("from.designation", &c.from).text("to.designation", &c.to).text("potential.name", &c.potential).text("sheet.number", c.page.to_string());
            r
        })
        .collect()
}

fn conductors(s: &Session, pot: &Potentials, src: Sources) -> Vec<Record> {
    s.connections_with(pot, &numbering(src.plant))
        .iter()
        .map(|c| {
            let mut r = Record::new(true);
            r.page = c.page;
            r.text("sheet.number", c.page.to_string()).text("number", &c.number).text("potential.name", &c.potential);
            r.text("from.designation", &c.from).text("to.designation", &c.to).text("cores", &c.cores);
            r
        })
        .collect()
}

/// One record per object of `kind` in the project: its stored fields, the fields of the objects it refers to one
/// step on (`trade.name`), and the company attributes it holds (`attr.warranty_until`).
fn project_records(p: &Project, kind: ObjectKind) -> Vec<Record> {
    let attrs: Vec<_> = p.objects().attributes.iter().filter(|(_, a)| a.applies_to == AttributeOf::Objects(kind)).collect();
    let mut out = Vec::new();
    for (id, o) in p.objects().all().into_iter().filter(|(id, _)| id.kind() == kind) {
        let mut r = Record::new(true);
        for (key, v) in object_values(o) {
            let Some(v) = v else { continue };
            put(&mut r, p, key, &v);
            // one step on along a reference
            if let kxproject::Value::Ref(to) = v {
                if let Some(t) = p.objects().get(to) {
                    for (k2, v2) in object_values(t) {
                        if let Some(v2) = v2 {
                            put(&mut r, p, &format!("{key}.{k2}"), &v2);
                        }
                    }
                }
            }
        }
        for (aid, a) in &attrs {
            if let Some(v) = p.value(Holder::Object(id), *aid) {
                put(&mut r, p, &format!("{ATTRIBUTE}{}", a.key), v);
            }
        }
        out.push(r);
    }
    out
}

/// A value of the project in a record: numbers stay numbers, a reference shows the name of what it refers to.
fn put(r: &mut Record, p: &Project, path: &str, v: &kxproject::Value) {
    use kxproject::Value as V;
    let name = |id: &ObjectId| p.objects().get(*id).map(|o| o.name()).unwrap_or_default();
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
