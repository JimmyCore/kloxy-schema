//! Reconciliation ("Abgleich"): does the plant model, the catalog and the schema still say the same?
//!
//! Changes nothing. It lists **findings**; the person decides per finding (take over into the model
//! or reset the schema). Nothing is overwritten silently.
//!
//! What is compared:
//!
//! | Finding | Source of the difference |
//! |---|---|
//! | `ViewMissing` | model aggregate whose tag stands in no column title of its plant |
//! | `UnknownTitle` | column title `PU005 …` that the model does not know |
//! | `NameDiffers` | the name behind the tag was changed in the schema (e.g. in EWF) |
//! | `CatalogNewer` / `CatalogDeprecated` / `CatalogMissing` / `Unlinked` | state of the link to the catalog |
//! | `ParamInvalid` | a parameter value the catalog type no longer allows |
//! | `PointMissing` / `PointWrongFunction` / `PointExtra` | target data points (catalog) against wired ones (data point list) |
//! | `PointsNotCheckable` | bus points: no wiring to compare with |
//!
//! Data points are compared per aggregate, by function letter and channel. The wired side
//! (the data point list of the schematic) is given in as [`WiredPoint`], so the comparison is testable without a schema.

use crate::plant::aggregates::{parse_title, plant_key, scan, Aggregate, AggregateCatalog, PlantModel};
use crate::plant::sheets;
use crate::sync::SyncStore;
#[cfg(test)]
use kxcatalog::Catalog;
use kxcatalog::{
    repository::{AggregateHistory, AggregateTypes},
    Channel,
};
use kxmodel::datapoints::DataPoint;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// good to know
    Info,
    /// should be looked at
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    ViewMissing,
    UnknownTitle { pages: Vec<i64> },
    NameDiffers { model: String, schema: String, pages: Vec<i64> },
    CatalogNewer { seen: u32, now: u32, changes: Vec<String> },
    CatalogDeprecated { successor: Option<String> },
    CatalogMissing,
    Unlinked,
    ParamInvalid { key: String, value: String },
    PointMissing { code: String, function: char, channel: Channel, text: String, required: bool },
    PointWrongFunction { code: String, expected: char, wired: char, channel: Channel },
    PointExtra { code: String, function: char, channel: Channel },
    PointsNotCheckable { count: usize },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    /// plant without `=`
    pub anl: String,
    /// `PU001`
    pub tag: String,
    /// model aggregate (`None` for titles the model does not know)
    pub aggregate: Option<u32>,
    pub severity: Severity,
    pub kind: Kind,
    /// sentence for the list, German
    pub text: String,
}

/// One wired data point: which aggregate (plant + tag) and what kind.
#[derive(Clone, Debug, PartialEq)]
pub struct WiredPoint {
    pub anl: String,
    pub tag: String,
    /// as numbered in the data point list (`A01`)
    pub code: String,
    pub function: char,
    pub channel: Channel,
}

/// Wired points from the data point list. Rows whose aggregate is not a column title of the
/// style `PU001 …` (a sheet title instead) cannot be attributed and are left out.
pub fn wired_from(points: &[DataPoint]) -> Vec<WiredPoint> {
    use kxmodel::IoClass as C;
    points
        .iter()
        .filter_map(|p| {
            let (code, num, _) = parse_title(&p.aggregate)?;
            Some(WiredPoint {
                anl: plant_key(&p.anl),
                tag: format!("{code}{num}"),
                code: p.code.clone(),
                function: p.code.chars().next()?,
                channel: match p.channel {
                    C::Di => Channel::Di,
                    C::Do => Channel::Do,
                    C::Ai => Channel::Ai,
                    C::Ao => Channel::Ao,
                },
            })
        })
        .collect()
}

/// Compares model, catalog and schema.
///
/// * `cat`: `None` when there is no catalog (the catalog findings are then left out);
/// * `wired`: `None` or an empty list when the schema has no controller (then nothing can be
///   said about data points, and none are reported as missing).
pub fn reconcile<S: SyncStore + ?Sized>(s: &S, model: &PlantModel, cat: Option<&dyn AggregateHistory>, wired: Option<&[WiredPoint]>) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    // Blätter je Anlage einmal statt je Aggregat
    let mut by_plant: std::collections::HashMap<String, Vec<i64>> = std::collections::HashMap::new();
    for g in sheets::page_groups(s) {
        by_plant.entry(plant_key(&g.anl)).or_default().extend(g.pages.iter().map(|p| p.0));
    }

    for a in &model.aggregates {
        let tag = a.tag();
        let mk = |severity, kind, text: String| Finding { anl: a.anl.clone(), tag: tag.clone(), aggregate: Some(a.id), severity, kind, text };

        // 1. where it stands, and under which name
        let titles = titles_of(s, a, by_plant.get(&plant_key(&a.anl)).map(|v| v.as_slice()).unwrap_or(&[]));
        if titles.is_empty() {
            out.push(mk(Severity::Warning, Kind::ViewMissing, format!("{tag} {} steht in keinem Spaltentitel der Anlage ={}.", a.name, a.anl)));
        }
        let mut schema_names: Vec<(String, Vec<i64>)> = Vec::new();
        for (page, name) in &titles {
            if name.trim() == a.name.trim() {
                continue;
            }
            match schema_names.iter_mut().find(|(n, _)| n == name) {
                Some((_, p)) => p.push(*page),
                None => schema_names.push((name.clone(), vec![*page])),
            }
        }
        for (name, pages) in schema_names {
            out.push(mk(
                Severity::Warning,
                Kind::NameDiffers { model: a.name.clone(), schema: name.clone(), pages: pages.clone() },
                format!("{tag}: im Schema heisst es „{name}“ (Blatt {}), im Modell „{}“.", pages_text(&pages), a.name),
            ));
        }

        // 2. catalog link
        if let Some(cat) = cat {
            use crate::plant::aggregates::Link;
            match a.link(cat) {
                Link::Ok(_) => {}
                Link::Unlinked => out.push(mk(Severity::Info, Kind::Unlinked, format!("{tag} ist keinem Katalogtyp zugeordnet (aus dem Schema übernommen)."))),
                Link::Missing => {
                    out.push(mk(Severity::Warning, Kind::CatalogMissing, format!("{tag}: Der Katalogeintrag „{}“ wurde nicht gefunden (Katalog nicht erreichbar oder Eintrag entfernt).", a.type_id)))
                }
                Link::Deprecated { ty, successor } => {
                    let succ = successor.map(|t| t.meta.id.clone()).or_else(|| ty.meta.successor.clone());
                    let hint = match &succ {
                        Some(s) => format!(" Nachfolger: {s}."),
                        None => String::new(),
                    };
                    out.push(mk(Severity::Warning, Kind::CatalogDeprecated { successor: succ }, format!("{tag}: Der Typ „{}“ ist abgekündigt.{hint}", ty.name)));
                }
                Link::Newer { ty, seen } => {
                    let changes: Vec<String> =
                        cat.changes(&ty.meta.id, seen).iter().map(|c| format!("v{}→v{} {} ({}): {}", c.from, c.to, c.who, c.when.get(..10).unwrap_or(&c.when), c.note)).collect();
                    out.push(mk(
                        Severity::Warning,
                        Kind::CatalogNewer { seen, now: ty.meta.version, changes },
                        format!("{tag}: Der Typ „{}“ wurde im Katalog geändert (gesehen v{seen}, jetzt v{}).", ty.name, ty.meta.version),
                    ));
                }
            }
            if let Some(ty) = cat.aggregate_type(&a.type_id) {
                for (k, v) in &a.params {
                    let Some(def) = ty.params.iter().find(|p| &p.key == k) else {
                        out.push(mk(Severity::Info, Kind::ParamInvalid { key: k.clone(), value: v.clone() }, format!("{tag}: Der Parameter „{k}“ gibt es im Typ „{}“ nicht mehr.", ty.name)));
                        continue;
                    };
                    if !def.choices.is_empty() && !def.choices.contains(v) {
                        out.push(mk(
                            Severity::Warning,
                            Kind::ParamInvalid { key: k.clone(), value: v.clone() },
                            format!("{tag}: „{v}“ ist bei „{}“ nicht mehr erlaubt (erlaubt: {}).", def.label, def.choices.join(", ")),
                        ));
                    }
                }
            }
        }

        // 3. data points (only when the aggregate stands in the schema and there is a controller)
        if let (Some(cat), Some(wired)) = (cat, wired) {
            if !wired.is_empty() && !titles.is_empty() {
                let mine: Vec<&WiredPoint> = wired.iter().filter(|w| w.anl == a.anl && w.tag == tag).collect();
                compare_points(a, cat, &mine, &mut out);
            }
        }
    }

    // 4. titles the model does not know
    for p in scan(s, model, cat.map(|c| c as &dyn AggregateTypes)) {
        out.push(Finding {
            tag: format!("{}{}", p.code, p.num),
            text: format!("{}{} {} steht im Schema (Blatt {}), aber nicht im Anlagenmodell.", p.code, p.num, p.name, pages_text(&p.pages)).replace("  ", " "),
            anl: p.anl,
            aggregate: None,
            severity: Severity::Info,
            kind: Kind::UnknownTitle { pages: p.pages },
        });
    }

    out.sort_by(|a, b| b.severity.cmp(&a.severity).then_with(|| (&a.anl, &a.tag).cmp(&(&b.anl, &b.tag))));
    out
}

/// Soll against Ist for one aggregate. First pairs by function and channel, then by channel alone
/// (the wired function letter is a guess from the device kind, so that is only a hint), the rest is missing / extra.
fn compare_points(a: &Aggregate, cat: &dyn AggregateTypes, wired: &[&WiredPoint], out: &mut Vec<Finding>) {
    let tag = a.tag();
    let mk = |severity, kind, text: String| Finding { anl: a.anl.clone(), tag: tag.clone(), aggregate: Some(a.id), severity, kind, text };
    let expected = a.expected_points(cat);
    let bus = expected.iter().filter(|e| e.template.channel == Channel::Bus).count();
    if bus > 0 {
        out.push(mk(Severity::Info, Kind::PointsNotCheckable { count: bus }, format!("{tag}: {bus} Busdatenpunkt(e) lassen sich nicht gegen die Verdrahtung prüfen.")));
    }
    let soll: Vec<_> = expected.iter().filter(|e| e.template.channel != Channel::Bus).collect();
    let mut used = vec![false; wired.len()];
    let mut paired = vec![false; soll.len()];

    for (i, e) in soll.iter().enumerate() {
        if let Some(j) = (0..wired.len()).find(|&j| !used[j] && wired[j].function == e.template.function.letter() && wired[j].channel == e.template.channel) {
            used[j] = true;
            paired[i] = true;
        }
    }
    for (i, e) in soll.iter().enumerate() {
        if paired[i] {
            continue;
        }
        if let Some(j) = (0..wired.len()).find(|&j| !used[j] && wired[j].channel == e.template.channel) {
            used[j] = true;
            paired[i] = true;
            let (exp, got) = (e.template.function.letter(), wired[j].function);
            out.push(mk(
                Severity::Info,
                Kind::PointWrongFunction { code: e.code.clone(), expected: exp, wired: got, channel: e.template.channel },
                format!("{tag}: Datenpunkt {} ({}) ist als {got} verdrahtet erkannt, vorgesehen ist {exp}.", e.code, e.template.text),
            ));
        }
    }
    for (i, e) in soll.iter().enumerate() {
        if paired[i] {
            continue;
        }
        let required = e.template.required;
        out.push(mk(
            if required { Severity::Warning } else { Severity::Info },
            Kind::PointMissing { code: e.code.clone(), function: e.template.function.letter(), channel: e.template.channel, text: e.template.text.clone(), required },
            format!("{tag}: Datenpunkt {} ({}, {}) ist nicht verdrahtet{}.", e.code, e.template.text, e.template.channel.code(), if required { "" } else { " (nicht zwingend)" }),
        ));
    }
    for (j, w) in wired.iter().enumerate() {
        if !used[j] {
            out.push(mk(
                Severity::Info,
                Kind::PointExtra { code: w.code.clone(), function: w.function, channel: w.channel },
                format!("{tag}: Verdrahteter Datenpunkt {} ({}) hat keine Vorlage im Katalog.", w.code, w.channel.code()),
            ));
        }
    }
}

/// (page, name behind the tag) for every column title of the aggregate's plant that carries its tag.
fn titles_of<S: SyncStore + ?Sized>(s: &S, a: &Aggregate, pages: &[i64]) -> Vec<(i64, String)> {
    let tag = a.tag();
    let mut v = Vec::new();
    for &page in pages {
        for f in &sheets::page_functions(s, page) {
            if let Some((c, n, name)) = parse_title(&f.title) {
                if format!("{c}{n}") == tag {
                    v.push((page, name));
                }
            }
        }
    }
    v
}

fn pages_text(p: &[i64]) -> String {
    p.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")
}

impl Finding {
    /// Short label for a list tab.
    pub fn label(&self) -> &'static str {
        match &self.kind {
            Kind::ViewMissing => "Ansicht fehlt",
            Kind::UnknownTitle { .. } => "Nicht im Modell",
            Kind::NameDiffers { .. } => "Name abweichend",
            Kind::CatalogNewer { .. } => "Katalog geändert",
            Kind::CatalogDeprecated { .. } => "Abgekündigt",
            Kind::CatalogMissing => "Katalogeintrag fehlt",
            Kind::Unlinked => "Ohne Katalogtyp",
            Kind::ParamInvalid { .. } => "Parameter",
            Kind::PointMissing { .. } => "Datenpunkt fehlt",
            Kind::PointWrongFunction { .. } => "Funktion abweichend",
            Kind::PointExtra { .. } => "Datenpunkt ohne Vorlage",
            Kind::PointsNotCheckable { .. } => "Bus nicht prüfbar",
        }
    }
}

#[cfg(test)]
#[path = "reconcile_tests.rs"]
mod tests;
