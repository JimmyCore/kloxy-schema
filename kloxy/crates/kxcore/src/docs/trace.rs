//! Scoped evidence for one aggregate or one of its points.
use crate::workspace::Workspace;
use kxproject::{Id, ObjectId, Plant, Project};
use kxsdk::api::principle::{graph, media::MediaTable, ports::PortTable};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Serialize, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Evidence {
    Point { id: String, key: String, io: String, signal: String, channels: Vec<kxproject::commissioning::Connection>, bus: Option<String>, address: String },
    Port { page: i64, placement: i64, pin: u32, name: String, media: Vec<String>, peers: Vec<u32>, connected: bool },
    Pin { page: i64, device: i64, placement: i64, pin: u32, name: String, peers: Vec<u32>, connected: bool },
}

#[derive(Debug, Serialize)]
pub struct Trace {
    pub plant: String,
    pub tag: String,
    pub candidates: Vec<String>,
    pub gaps: BTreeSet<String>,
    pub pages: BTreeSet<i64>,
    pub facts: Vec<Evidence>,
}

fn resolve(project: &Project, source: ObjectId) -> Result<(Id<Plant>, Trace), String> {
    let objects = project.objects();
    let (plant, tag) = match source {
        ObjectId::Aggregate(id) => objects.aggregates.get(id).map(|a| (a.plant, a.tag())),
        ObjectId::DataPoint(id) => objects.data_points.get(id).map(|p| (p.plant, p.aggregate.trim().to_owned())),
        _ => None,
    }
    .ok_or("Aggregat oder Datenpunkt fehlt.")?;
    let candidates = objects.aggregates.iter().filter(|(_, a)| a.plant == plant && a.tag() == tag).map(|(id, _)| ObjectId::from(id).code()).collect();
    Ok((plant, Trace { plant: ObjectId::from(plant).code(), tag, candidates, gaps: BTreeSet::new(), pages: BTreeSet::new(), facts: vec![] }))
}

#[derive(Default)]
pub(super) struct TraceInputs {
    channels: std::collections::BTreeMap<Id<Plant>, std::collections::BTreeMap<String, Vec<kxproject::commissioning::Connection>>>,
}
impl Workspace {
    /// Resolve navigation targets at read time. A placement id is local to its drawing.
    pub fn desktop_equipment_trace(&self, source: ObjectId) -> Result<serde_json::Value, String> {
        let trace = self.equipment_trace(source)?;
        let mut response = serde_json::to_value(&trace).map_err(|e| e.to_string())?;
        let mut by_page = std::collections::BTreeMap::new();
        for (i, fact) in trace.facts.iter().enumerate() {
            let (page, id, pin) = match fact {
                Evidence::Pin { page, placement, pin, .. } | Evidence::Port { page, placement, pin, .. } => (*page, *placement, *pin),
                Evidence::Point { .. } => continue,
            };
            let targets = by_page.entry(page).or_insert_with(|| {
                let mut targets = std::collections::BTreeMap::new();
                if let Some(m) = self.doc.model(page) {
                    for d in m.devices.iter().chain(&m.locked_devices) {
                        if let Some(placement) = d.placement {
                            targets.insert((placement.as_i64(), None), d.at);
                            for p in &d.pins {
                                targets.insert((placement.as_i64(), Some(p.id.as_u32())), p.at);
                            }
                        }
                    }
                }
                targets
            });
            if let Some(at) = targets.get(&(id, Some(pin))).or_else(|| targets.get(&(id, None))) {
                response["facts"][i]["at"] = serde_json::json!(at);
            }
        }
        Ok(response)
    }

    pub fn equipment_trace(&self, source: ObjectId) -> Result<Trace, String> {
        let project = self.doc.objects_project().ok_or("Kein Projekt.")?;
        self.trace_in(&project, source, &mut TraceInputs::default())
    }

    pub(super) fn trace_in(&self, project: &Project, source: ObjectId, inputs: &mut TraceInputs) -> Result<Trace, String> {
        let (id, mut result) = resolve(project, source)?;
        let objects = project.objects();
        let plant = objects.plants.get(id).ok_or("Anlage fehlt.")?;
        if result.candidates.len() != 1 || result.tag.is_empty() {
            result.gaps.insert("aggregate".into());
            return Ok(result);
        }
        let scope = self.doc.project.as_ref().map(|l| l.schematic);
        let local = plant.belongs_to(scope) && objects.plants.iter().filter(|(_, p)| p.belongs_to(scope) && p.code == plant.code).count() == 1;
        for (pid, point) in objects.data_points.iter().filter(|(_, p)| p.plant == id && p.aggregate.trim() == result.tag) {
            let key = point.key(&plant.code);
            let paths = if local { inputs.channels.entry(id).or_insert_with(|| self.ga_connections(id)).get(&key).cloned().unwrap_or_default() } else { vec![] };
            let bus = point.device.map(|d| ObjectId::from(d).code());
            let pid = ObjectId::from(pid).code();
            if match point.device {
                Some(d) => objects.bus_devices.get(d).is_none() || point.address.trim().is_empty() || !paths.is_empty(),
                None => paths.len() != 1,
            } {
                result.gaps.insert(format!("binding:{pid}"));
            }
            result.facts.push(Evidence::Point { id: pid, key, io: point.io.code().into(), signal: point.signal.clone(), channels: paths, bus, address: point.address.clone() });
        }
        if result.facts.is_empty() {
            result.gaps.insert("points".into());
        }
        if local {
            self.trace_drawings(&plant.code, &mut result)
        } else {
            result.gaps.insert("schematic".into());
        }
        Ok(result)
    }

    fn trace_drawings(&self, code: &str, result: &mut Trace) {
        let devices = self.doc.devices();
        let Some(model) = self.doc.plant_model() else {
            result.gaps.insert("plant_model".into());
            return;
        };
        let sep = crate::settings::CHANNELS_AKS.value_in(&self.doc).rule().sep;
        let matches = |aks: &str| self.doc.matches_principle_plant(aks, code, sep) && aks.rsplit([sep, '.', '-', '_']).next() == Some(result.tag.as_str());
        let mut symbols = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for label in model.princ_labels.iter().filter(|l| matches(&l.aks)) {
            symbols.insert((label.page, label.sym));
            if let Some(id) = label.ken {
                ids.insert(id);
            }
        }
        for mark in model.dp_marks.iter().filter(|m| matches(&m.aks)) {
            symbols.insert((mark.page, mark.sym));
        }
        for &(_, sym) in &symbols {
            if let Some(d) = devices.device_of(sym) {
                ids.insert(d.id);
            }
        }
        for d in devices.devices().iter().filter(|d| d.plant.trim_start_matches('=') == code && d.tag == result.tag) {
            ids.insert(d.id);
        }
        // Field chains carry the scoped address in the third device text.
        for a in devices.placements().iter().filter(|a| a.texts.iter().any(|(n, value)| *n == 3 && matches(value))) {
            if let Some(d) = devices.device_of(a.id) {
                ids.insert(d.id);
            }
        }
        let candidates = devices
            .placements()
            .iter()
            .filter(|a| a.device.is_some_and(|id| ids.contains(&id)) || a.master.and_then(|master| devices.device_of(master)).is_some_and(|d| ids.contains(&d.id)))
            .map(|a| a.page)
            .collect::<BTreeSet<_>>();
        result.pages.extend(&candidates);
        let principle = candidates.into_iter().filter(|page| self.doc.is_principle_sheet(*page)).collect::<BTreeSet<_>>();
        for a in devices.placements().iter().filter(|a| principle.contains(&a.page)) {
            if a.master.and_then(|master| devices.device_of(master)).is_some_and(|d| ids.contains(&d.id)) {
                symbols.insert((a.page, a.id));
            }
        }
        for id in ids {
            let Some(device) = devices.device(id) else {
                result.gaps.insert(format!("device:{}", id.as_i64()));
                continue;
            };
            if !device.plant.is_empty() && device.plant.trim_start_matches('=') != code {
                result.gaps.insert(format!("scope:{}", id.as_i64()));
                continue;
            }
            for a in devices.placements_of(id) {
                if principle.contains(&a.page) {
                    symbols.insert((a.page, a.id));
                    continue;
                }
                result.pages.insert(a.page);
                let Some(sheet) = self.doc.model(a.page) else {
                    result.gaps.insert(format!("sheet:{}", a.page));
                    continue;
                };
                let Some(placement) = sheet.placement(a.id) else {
                    result.gaps.insert(format!("placement:{}", a.id.as_i64()));
                    continue;
                };
                for pin in &placement.pins {
                    let net = sheet.net_of(pin.id).and_then(|n| sheet.nets.get(n));
                    let peers = net.into_iter().flat_map(|n| &n.pins).filter(|p| **p != pin.id).map(|p| p.as_u32()).collect();
                    result.facts.push(Evidence::Pin { page: a.page, device: id.as_i64(), placement: a.id.as_i64(), pin: pin.id.as_u32(), name: pin.name.clone(), peers, connected: net.is_some() });
                }
            }
        }
        if !result.facts.iter().any(|f| matches!(f, Evidence::Pin { .. })) {
            result.gaps.insert("electrical".into());
        }
        if symbols.is_empty() {
            result.gaps.insert("principle".into());
            return;
        }
        let company = crate::docs::projdata::company_dir();
        let media = MediaTable::load(&company);
        let ports = PortTable::load(&company.join("Symbole"));
        let find = |s: &str| crate::check::checks::find_symbol(self.doc.book.libraries(), s);
        for page in symbols.iter().map(|x| x.0).collect::<BTreeSet<_>>() {
            result.pages.insert(page);
            let Some(sheet) = self.doc.model(page) else {
                result.gaps.insert(format!("sheet:{page}"));
                continue;
            };
            let g = graph::build_from(page, &sheet, &devices, &self.doc.appearances(page), &media, &ports, &find);
            for (port, net) in g.nets.iter().flat_map(|n| n.ports.iter().map(move |p| (p, Some(n)))).chain(g.free_ports.iter().map(|p| (p, None))) {
                let Some(sym) = port.sym.filter(|s| symbols.contains(&(page, *s))) else { continue };
                if net.is_none() {
                    result.gaps.insert(format!("port:{page}:{}", port.obj.as_u32()));
                }
                let peers = net.into_iter().flat_map(|n| &n.ports).filter(|p| p.obj != port.obj).map(|p| p.obj.as_u32()).collect();
                result.facts.push(Evidence::Port {
                    page,
                    placement: sym.as_i64(),
                    pin: port.obj.as_u32(),
                    name: port.name.clone(),
                    media: net.map(|n| n.media.clone()).unwrap_or_default(),
                    peers,
                    connected: net.is_some(),
                });
            }
        }
        if !result.facts.iter().any(|f| matches!(f, Evidence::Port { .. })) {
            result.gaps.insert("ports".into());
        }
    }
}
#[test]
fn point_and_equipment_resolve_in_their_own_schematic() {
    use kxproject::{Aggregate, DataPoint, Edit, Object, Schematic};
    let mut p = Project::new();
    for name in ["East", "West"] {
        let mut add = |obj| p.apply(&Edit::Add(obj)).unwrap().new.unwrap();
        let ObjectId::Schematic(schematic) = add(Object::Schematic(Schematic { name: name.into(), path: format!("{name}.ewf"), ..Default::default() })) else { panic!() };
        let ObjectId::Plant(plant) = add(Object::Plant(Plant { code: "H01".into(), schematic: Some(schematic), ..Default::default() })) else { panic!() };
        let agg = add(Object::Aggregate(Aggregate { plant, code: "PU".into(), number: "001".into(), ..Default::default() }));
        let point = add(Object::DataPoint(DataPoint { plant, aggregate: "PU001".into(), number: 1, ..Default::default() }));
        for source in [agg, point] {
            let (scope, trace) = resolve(&p, source).unwrap();
            assert_eq!(scope, plant);
            assert_eq!(trace.candidates, [agg.code()]);
        }
    }
}

impl Workspace {
    /// Only for hosts that authorised the complete project. The same tracer
    /// supplies desktop evidence and private script results.
    pub(crate) fn engineering_trace(&self, p: &Project, item: &mut kxsdk::api::tools::context::Entry) -> Result<(), String> {
        let Some(source @ ObjectId::Aggregate(aggregate)) = p.planning().items().get(&item.id).and_then(|i| i.binding) else {
            item.gaps.push("aggregate".into());
            return Ok(());
        };
        let trace = self.trace_in(p, source, &mut TraceInputs::default())?;
        if let Some(plant) = p.objects().aggregates.get(aggregate).and_then(|a| p.objects().plants.get(a.plant)) {
            let owns = |id: kxproject::Id<kxproject::DataPoint>| item.points.iter().any(|point| point.id == id.as_u32());
            for f in &plant.description.functions {
                if f.point.is_some_and(owns) || f.clauses.iter().flat_map(|c| c.points()).any(owns) {
                    item.functions.push(f.key.clone());
                }
            }
            if let Some(member) = plant.schematic.and_then(|id| p.objects().schematics.get(id)) {
                for mapping in &member.article_mappings {
                    if trace.facts.iter().any(|f| matches!(f,Evidence::Pin{page,placement,..} if *placement==mapping.placement.as_i64() && self.doc.model(*page).is_some_and(|s|s.id==mapping.sheet))) {
                        item.products.push(kxsdk::api::tools::context::Product {
                            placement: mapping.placement.as_i64(),
                            article: mapping.article.clone(),
                            version: mapping.version,
                            variant: serde_json::to_value(&mapping.variant).map_err(|e| e.to_string())?,
                            sources: mapping.sources.len(),
                        });
                    }
                }
            }
        }
        item.pages = trace.pages.into_iter().collect();
        item.gaps = trace.gaps.into_iter().collect();
        for fact in trace.facts {
            use kxsdk::api::tools::context::Endpoint;
            match fact {
                Evidence::Pin { page, placement, pin, name, connected, peers, .. } => item.endpoints.push(Endpoint { page, placement, pin, name, connected, peers, media: vec![], process: false }),
                Evidence::Port { page, placement, pin, name, connected, peers, media } => item.endpoints.push(Endpoint { page, placement, pin, name, connected, peers, media, process: true }),
                Evidence::Point { key, channels, .. } => {
                    if let Some(point) = item.points.iter_mut().find(|point| point.key == key) {
                        point.channels = channels.into_iter().map(|c| format!("{}/{}/{}", c.station, c.slot, c.channel)).collect();
                    }
                }
            }
        }
        Ok(())
    }
}
