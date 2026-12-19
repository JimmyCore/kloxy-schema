//! Read-only PLC data: module catalog, data points that need a channel, overview of the open project.

use super::selection;
use crate::workspace::{Document, Workspace};
use kxplant::plc::native::{derive_with, Derived};
use kxplant::plc::view::{self as pv, ModuleSummary, PlcOverview};
use kxplc::{Catalog, Demand, ModuleType};

/// PLC data of the open project: from the drawing and the seats, with jumpers, settings and signals from the project
/// file.
pub(crate) fn derived(w: &Workspace, cat: &Catalog) -> Option<Derived> {
    derived_of(&w.doc, cat)
}

/// [`derived`] of a document.
pub(crate) fn derived_of(doc: &Document, cat: &Catalog) -> Option<Derived> {
    let stored = doc.plc_record();
    let devs = doc.devices();
    let nat = native_of(doc)?;
    let mut view = derive_with(&devs, &nat, cat, &stored, &doc.seats());
    if let Some(project) = doc.objects_project() {
        let schematic = doc.project.as_ref().map(|l| l.schematic);
        let cabinet = schematic.and_then(|id| project.objects().schematics.get(id)).and_then(|s| s.cabinet);
        for (_, source) in project.objects().stations.iter() {
            if source.schematic.is_some() && source.schematic != schematic || source.cabinet.is_some() && cabinet.is_some() && source.cabinet != cabinet {
                continue;
            }
            let Some(st) = view.proj.stations.iter_mut().find(|st| source.cpu.map_or_else(|| !source.tag.is_empty() && source.tag == st.tag, |cpu| st.sym.is_some_and(|sym| sym == cpu))) else {
                continue;
            };
            if !source.name.is_empty() {
                st.name.clone_from(&source.name);
            }
            if st.family.is_empty() {
                st.family.clone_from(&source.family);
            }
            if st.head.is_empty() {
                st.head.clone_from(&source.head);
            }
        }
    }
    Some(view)
}

/// The cards and channels in the drawing of the open project.
pub(crate) fn native(w: &Workspace) -> Option<kxmodel::plcnative::NativePlc> {
    native_of(&w.doc)
}

fn native_of(doc: &Document) -> Option<kxmodel::plcnative::NativePlc> {
    doc.kloxy.as_ref().map(|_| kxplant::plc::native::read_model(&doc.devices()))
}

impl Document {
    /// Where the PLC project of the open schematic binds each data point: its key (`H12.PU001.S01`) to the module and
    /// channel (`-A1.2 E3`).
    pub(crate) fn point_channels(&self) -> std::collections::BTreeMap<String, String> {
        let Some(d) = derived_of(self, &plc_catalog()) else { return Default::default() };
        unique_channels(d.proj.stations.iter().flat_map(|st| st.uses.iter().map(move |u| (u.dp.clone(), format!("{} {}", st.module_tag(u.slot), u.channel)))))
    }

    pub(crate) fn point_bindings(&self) -> kxproject::points::Bindings {
        use kxproject::points::{Bindings, Channel};
        let mut bindings = Bindings::new();
        if let Some(d) = derived_of(self, &plc_catalog()) {
            for station in &d.proj.stations {
                for u in &station.uses {
                    if !u.dp.is_empty() {
                        bindings.entry(u.dp.clone()).or_default().push(Channel { station: station.id, slot: u.slot, channel: u.channel.clone() });
                    }
                }
            }
        }
        bindings
    }

    /// The data points a channel of this schematic may carry: its own without a project; in a project those of its
    /// plants, and of the plants of the whole project in its cabinet (every one when the schematic has no cabinet).
    pub(crate) fn project_demands(&self) -> Vec<Demand> {
        self.plant_demands(None)
    }

    pub(crate) fn plant_demands(&self, owner: Option<kxproject::Id<kxproject::Plant>>) -> Vec<Demand> {
        let Some(project) = self.objects_project() else { return Vec::new() };
        let schematic = self.project.as_ref().map(|l| l.schematic);
        let t = project.objects();
        let cabinet = schematic.and_then(|s| t.schematics.get(s)).and_then(|s| s.cabinet);
        let mut out = Vec::new();
        for (_, d) in t.data_points.iter() {
            if owner.is_some_and(|id| id != d.plant) {
                continue;
            }
            let Some(plant) = t.plants.get(d.plant).filter(|p| in_plc_scope(p, schematic, cabinet)) else { continue };
            let Some((class, signal)) = point_requirements(d) else { continue };
            out.push(Demand { dp: d.key(&plant.code), device: format!("{}.{}", plant.code, d.aggregate.trim()), class, signal, text: d.text.trim().to_string() });
        }
        out
    }
}

/// Folder of the company's own module data: `<company>/SPS`.
pub fn company_plc_dir() -> std::path::PathBuf {
    crate::base::settings::company_dir().join("SPS")
}

/// Shipped manufacturer data plus the company's own (the same order number replaces).
pub fn plc_catalog() -> Catalog {
    Catalog::with_company(&company_plc_dir()).0
}

/// Search in the module catalog. `family` limits to what fits into a station of that family.
pub fn catalog_search(query: &str, family_id: Option<&str>, kind: Option<&str>, class: Option<&str>, signal: Option<&str>, with_old: bool) -> Vec<ModuleSummary> {
    pv::search(&plc_catalog(), query, family_id, kind, class, signal, with_old)
}

/// A model with all data (terminals, channels, settings, rules, source).
pub fn module_detail(typ: &str) -> Option<ModuleType> {
    plc_catalog().get(typ).cloned()
}

/// Data points that need a channel: those of the plant model with the signal from the product catalog, and those of
/// the project file.
pub fn demands(w: &Workspace) -> Vec<Demand> {
    let mut out = match w.doc.plant_model().filter(|p| !p.aggregates.is_empty()) {
        Some(plant) => pv::demands(&plant, &crate::plant::principle::open_catalog(None).1),
        None => Vec::new(),
    };
    // a data point of the project file with the key of one of the plant model stands for it
    for d in w.doc.project_demands() {
        match out.iter_mut().find(|x| x.dp == d.dp) {
            Some(x) => *x = d,
            None => out.push(d),
        }
    }
    out
}

/// Everything for the "Steuerung" tab of the open project.
pub fn overview(w: &Workspace) -> PlcOverview {
    let cat = plc_catalog();
    let mut d = derived(w, &cat).unwrap_or_default();
    // Planned stations belong to the project. Expose them in the same view without putting
    // an undrawn CPU in the native PLC record or offering it for channel assignment.
    if let Some(project) = w.doc.objects_project() {
        let schematic = w.doc.project.as_ref().map(|l| l.schematic);
        let cabinet = schematic.and_then(|id| project.objects().schematics.get(id)).and_then(|s| s.cabinet);
        for (id, st) in project.objects().stations.iter() {
            if st.schematic.is_some() && st.schematic != schematic || st.cabinet.is_some() && cabinet.is_some() && st.cabinet != cabinet {
                continue;
            }
            if d.proj.stations.iter().any(|s| st.cpu.is_some() && s.sym == st.cpu || !st.tag.is_empty() && s.tag == st.tag) {
                continue;
            }
            let mut key = u32::MAX - id.as_u32();
            while d.proj.station(key).is_some() {
                key = key.saturating_sub(1);
            }
            d.proj.stations.push(kxplc::Station { id: key, tag: st.tag.clone(), name: st.name.clone(), family: st.family.clone(), head: st.head.clone(), ..Default::default() });
        }
    }
    // principle diagrams that carry PLC symbols (loaded sheets): there they are not devices
    let mut on_principle: Vec<i64> = w
        .doc
        .loaded_pages()
        .into_iter()
        .filter(|n| w.doc.is_principle_sheet(*n) && w.doc.model(*n).is_some_and(|m| m.devices.iter().any(|d| kxsdk::api::library::plc::is_plc_symbol(&d.symbol_name))))
        .collect();
    on_principle.sort();
    // the data points are known once the schematic has a project, its own data points or a plant model
    let known = w.doc.project.is_some() || w.doc.objects_project().is_some_and(|p| !p.objects().data_points.is_empty()) || w.doc.plant_model().is_some_and(|p| !p.aggregates.is_empty());
    pv::overview(&w.doc.devices(), on_principle, &d, &demands(w), known, &cat, selection(w))
}

/// Only an unambiguous binding can prove a requested assignment. A third occurrence must
/// not reinstate an ambiguous data point.
fn unique_channels(rows: impl Iterator<Item = (String, String)>) -> std::collections::BTreeMap<String, String> {
    let mut points = std::collections::BTreeMap::new();
    for (point, channel) in rows {
        points.entry(point).and_modify(|v| *v = None).or_insert(Some(channel));
    }
    points.into_iter().filter_map(|(p, c)| c.map(|c| (p, c))).collect()
}

pub(crate) fn unique_station<'a>(project: &'a kxplc::PlcProject, expected: &kxproject::Station) -> Option<&'a kxplc::Station> {
    let mut matching = project.stations.iter().filter(|s| expected.cpu.map_or_else(|| !expected.tag.is_empty() && s.tag == expected.tag, |cpu| s.sym == Some(cpu)));
    let station = matching.next()?;
    matching.next().is_none().then_some(station)
}

pub(crate) fn in_plc_scope(p: &kxproject::Plant, schematic: Option<kxproject::Id<kxproject::Schematic>>, cabinet: Option<kxproject::Id<kxproject::Cabinet>>) -> bool {
    p.belongs_to(schematic) && (p.schematic.is_some() || cabinet.is_none() || p.cabinet.is_none() || p.cabinet == cabinet)
}

pub(crate) fn point_requirements(d: &kxproject::DataPoint) -> Option<(kxplc::IoClass, Option<kxplc::Signal>)> {
    let class = d.io.class()?;
    let signal = Some(d.signal.trim()).filter(|s| !s.is_empty()).and_then(|s| kxplc::Signal::from_code(s).or_else(|| kxplc::Signal::parse_loose(s)));
    let class = kxplc::IoClass::parse(class.code()).expect("the four channel classes");
    Some((class, signal))
}

#[cfg(test)]
mod channel_tests {
    #[test]
    fn generation_never_picks_the_first_of_two_matching_stations() {
        let expected = kxproject::Station { tag: "A1".into(), ..Default::default() };
        let station = kxplc::Station { tag: "A1".into(), ..Default::default() };
        let mut project = kxplc::PlcProject::default();
        project.stations.push(station.clone());
        assert!(super::unique_station(&project, &expected).is_some());
        project.stations.push(station);
        assert!(super::unique_station(&project, &expected).is_none());
    }

    #[test]
    fn duplicate_bindings_never_satisfy_an_assignment() {
        let rows = [("A", "AI1"), ("B", "AI2"), ("A", "AI3"), ("A", "AI4")];
        let found = super::unique_channels(rows.into_iter().map(|(p, c)| (p.into(), c.into())));
        assert_eq!(found.len(), 1);
        assert_eq!(found["B"], "AI2");
    }
}
