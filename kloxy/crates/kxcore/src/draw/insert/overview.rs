//! Project sheets and single-line bus connections. Each link represents a complete bus cable.
use super::ProjectRun;
use crate::workspace::{Document, Workspace};
use kxmodel::{
    edit::{Book, Edit, EditError, SheetEdit, Store},
    ElementId, SheetId,
};
use kxproject::ObjectId;
use kxsdk::api::plant::regenerate::{fnv_hex, look, Now};

struct View {
    key: String,
    title: String,
    lines: Vec<String>,
    bus: Option<Link>,
}
#[derive(Debug)]
struct Link {
    star: bool,
    first: bool,
    last: bool,
    supply: bool,
    cable: String,
    articles: Vec<String>,
}

impl Document {
    /// Validate physical endpoints against today's point requirements, including
    /// assignments imported from drawings or explicitly forced by the planner.
    pub(super) fn release_channels(&self, code: &str) -> Result<Vec<(String, String)>, String> {
        use crate::plant::plc;
        let project = self.objects_project().ok_or("Projekt fehlt.")?;
        let plant = self.generation_owner(&project, code)?;
        let demands = self.plant_demands(Some(plant));
        if demands.is_empty() {
            return Ok(vec![]);
        }
        let expected = project.objects().plants.get(plant).and_then(|p| p.station).and_then(|id| project.objects().stations.get(id)).ok_or("Station fehlt.")?;
        let catalog = plc::plc_catalog();
        let view = plc::derived_of(self, &catalog).ok_or("Keine SPS im Schema.")?;
        let expected = plc::unique_station(&view.proj, expected).ok_or("Station fehlt oder ist nicht eindeutig.")?;
        let mut bindings = std::collections::BTreeMap::new();
        let checks: Vec<_> = view.proj.stations.iter().map(|st| kxplc::assign::StationChecks::new(&catalog, st)).collect();
        for (st, check) in view.proj.stations.iter().zip(&checks) {
            for u in &st.uses {
                bindings.entry(u.dp.as_str()).or_insert_with(Vec::new).push((st, check, u));
            }
        }
        let mut channels = Vec::new();
        for demand in demands {
            let dp = demand.dp;
            let Some(rows) = bindings.remove(dp.as_str()) else {
                return Err(format!("Kanal für {dp} fehlt."));
            };
            let [(station, check, usage)] = rows.as_slice() else {
                return Err(format!("{dp} · Mehrere Kanalzuordnungen prüfen."));
            };
            if let Some(error) = check.errors(usage.slot, &usage.channel, demand.class, demand.signal.or(usage.signal)).next() {
                return Err(format!("{dp} · {}", error.message));
            }
            if !std::ptr::eq(expected, *station) {
                return Err(format!("{dp} · Kanal gehört zu einer anderen Station."));
            }
            channels.push((dp, format!("{} {}", station.module_tag(usage.slot), usage.channel)));
        }
        Ok(channels)
    }

    fn release_key(&self, code: &str, legacy: bool, channels: Vec<(String, String)>) -> Option<String> {
        let project = self.objects_project()?;
        let plant = self.generation_owner(&project, code).ok()?;
        let inputs = project.plant_release_inputs(plant);
        let owner = ObjectId::Plant(plant).code();
        let ids: Vec<_> = inputs.keys().filter(|id| matches!(id, ObjectId::Aggregate(_))).map(|id| id.code()).collect();
        let k = self.kloxy.as_ref()?;
        let g = k.generated()?;
        // Old approvals remain valid only against their original whole-project key.
        let mut state = if legacy {
            project.to_text()
        } else {
            let attributes = project
                .values()
                .filter(|(holder, _, _)| holder.object().is_none_or(|id| inputs.contains_key(&id)))
                .map(|(holder, id, value)| (holder.object(), id, project.objects().attributes.get(id), value))
                .collect::<Vec<_>>();
            serde_json::to_string(&(project.head(), &inputs, attributes)).ok()?
        };
        let facts = project.generation_requirements(plant).ok()?;
        if !legacy && !facts.is_empty() {
            state.push_str(&serde_json::to_string(&facts).ok()?);
        }
        let keep: Vec<_> = self.page_nums().into_iter().filter(|page| k.sheet_numbered(*page).is_some_and(|id| g.sheets.contains(&id.as_u32()))).collect();
        let script = self.engineering_script_with(code, &keep).ok()?;
        if !script.gaps.is_empty() {
            return None;
        }
        for link in &script.composition.connections {
            super::generate::routes::check(k, g, link).ok()?;
            state.push_str(&serde_json::to_string(link).ok()?);
        }
        let mut required = 0;
        for step in &script.steps {
            if let kxsdk::api::plant::generate::Step::Part { origin, .. } = step {
                required += 1;
                let fingerprint = step.fingerprint();
                if !g.parts.iter().any(|r| r.aggregate == origin.aggregate.code() && r.typical == origin.typical && r.part == origin.part && r.script == fingerprint) {
                    return None;
                }
            }
        }
        if required == 0 || required != g.parts.iter().filter(|p| p.plant == owner || ids.contains(&p.aggregate)).count() {
            return None;
        }
        for (dp, channel) in channels {
            state.push_str(&format!("{dp}={channel}"));
        }
        for p in g.parts.iter().filter(|p| ids.contains(&p.aggregate)) {
            let m = k.sheet(SheetId::from_u32(p.sheet))?;
            let elements: Vec<_> = p.elements.iter().copied().map(ElementId::from_u32).collect();
            if elements.iter().any(|id| m.pos_of(*id).is_none()) {
                return None;
            }
            let Now::There(now) = look(&m, &elements) else { return None };
            state.push_str(&format!("{}:{}:{now}", p.sheet, p.script));
        }
        let key = fnv_hex(&state);
        Some(if legacy { key } else { format!("plant-v1-{key}") })
    }

    pub fn engineering_release(&mut self, code: &str) -> Result<(), String> {
        self.proposal.guard()?;
        let row = self.engineering_plant_states().into_iter().find(|r| r.code == code).ok_or("Anlage fehlt.")?;
        let key = self.checked_release_key(&row, false)?;
        let page = self.page_nums().first().copied().ok_or("Kein Blatt.")?;
        self.edit_kloxy(page, false, |k| {
            let mut rec = k.generated().cloned().ok_or_else(|| EditError::Refused("Keine Herkunftsdaten.".into()))?;
            rec.released.insert(row.plant.code(), key);
            k.set_generated(Some(rec));
            Ok(())
        })
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// The desktop shows the same refusal the writer would return. The writer
    /// always looks up the row again under the current project revision.
    pub fn engineering_release_blocker(&self, row: &super::PlantRow) -> Option<String> {
        self.checked_release_key(row, false).err()
    }

    pub(super) fn checked_release_key(&self, row: &super::PlantRow, legacy: bool) -> Result<String, String> {
        let code = row.code.as_str();
        if row.parts == 0 {
            return Err("Zuerst die Anlage erzeugen.".into());
        }
        if let Some(item) = self.engineering_missing(row.plant)?.first() {
            return Err(format!("{} · {}", item.object.code(), item.text));
        }
        if let Some(item) = self.engineering_bus_check()?.first() {
            return Err(format!("Projektbus · {} · {}", item.object.code(), item.text));
        }
        if let Some(item) = self.engineering_sheet_plan()?.unplaced.iter().find(|u| u.tag.starts_with(&format!("{code}."))) {
            return Err(format!("{} · {}", item.tag, item.why));
        }
        let channels = self.release_channels(code)?;
        if let Some(key) = self.release_key(code, legacy, channels) {
            return Ok(key);
        }
        Err("Teile fehlen oder Bausteine sind veraltet. Anlage neu abgleichen.".into())
    }
}

impl Workspace {
    fn overview_data(&self) -> Result<Vec<View>, String> {
        let project = self.doc.objects_project().ok_or("Kein Projekt.")?;
        let t = project.objects();
        let mut views = Vec::new();
        for (id, c) in t.cabinets.iter() {
            let mut lines = vec![format!("Einspeisung · {}", c.upstream_protection)];
            if let Some(a) = c.rated_current_a {
                lines.push(format!("Bemessungsstrom {a} A"));
            }
            if let Some(ka) = c.short_circuit_ka {
                lines.push(format!("Kurzschlussstrom {ka} kA"));
            }
            lines.extend(c.control_voltages.iter().map(|u| format!("Steuerspannung {u}")));
            lines.extend(t.stations.iter().filter(|(_, s)| s.cabinet == Some(id)).map(|(_, s)| format!("{} · {} · {}", s.tag, s.name, s.head)));
            views.push(View { key: ObjectId::from(id).code(), title: format!("Schrank · {}", c.name), lines, bus: None });
        }
        let plc = crate::plant::plc::derived(self, &crate::plant::plc::plc_catalog()).unwrap_or_default();
        for (id, s) in t.stations.iter() {
            let mut lines = vec![format!("{} · {} · {}", s.name, s.family, s.head)];
            lines.extend(s.ports.iter().map(|p| format!("{} · {}", p.name, p.medium.label())));
            if let Some(st) = plc.proj.station_by_tag(&s.tag) {
                lines.extend(st.modules.iter().map(|m| format!("Steckplatz {} · {} · {}", m.slot, st.module_tag(m.slot), m.typ)));
                lines.extend(st.uses.iter().map(|u| format!("{} {} → {} · {}", st.module_tag(u.slot), u.channel, u.dp, u.text)));
            }
            views.push(View { key: ObjectId::from(id).code(), title: format!("Steuerung · {}", s.tag), lines, bus: None });
        }
        for (id, n) in t.networks.iter() {
            let mut lines = vec![format!("{} · Gateway {}", n.subnet, n.gateway)];
            lines.extend(t.bus_devices.iter().filter(|(_, b)| b.network == Some(id)).map(|(_, b)| format!("{} · {}", b.name, b.address)));
            views.push(View { key: ObjectId::from(id).code(), title: format!("Netzwerk · {}", n.name), lines, bus: None });
        }
        for (id, b) in t.bus_segments.iter() {
            let master = b
                .master_station
                .and_then(|i| t.stations.get(i))
                .map(|s| s.tag.as_str())
                .or_else(|| b.master_gateway.and_then(|i| t.bus_devices.get(i)).map(|d| d.name.as_str()))
                .unwrap_or("Master offen");
            let mut lines = vec![format!("{master} · {} · {}", b.port, b.cable_type)];
            let first = if b.terminated_first { "ja" } else { "nein" };
            let last = if b.terminated_last { "ja" } else { "nein" };
            let power = if b.supply_on_cable { "ja" } else { "nein" };
            lines.push(format!("Abschluss Anfang {first} · Ende {last} · Versorgung über Bus {power}"));
            let mut devices: Vec<_> = t.bus_devices.iter().filter(|(_, d)| d.segment == Some(id)).collect();
            devices.sort_by_key(|(i, d)| (d.position == 0, d.position, i.as_u32()));
            let link = Link {
                star: b.kind.medium() == kxproject::PortMedium::Ethernet,
                first: b.terminated_first,
                last: b.terminated_last,
                supply: b.supply_on_cable,
                cable: b.cable_type.clone(),
                articles: devices.iter().map(|(_, d)| d.article.clone()).collect(),
            };
            lines.extend(devices.into_iter().map(|(_, d)| format!("{} · {} · Adresse {} · {}", d.position, d.name, d.address, d.article)));
            views.push(View { key: ObjectId::from(id).code(), title: format!("{} · {}", b.kind.label(), b.name), lines, bus: Some(link) });
        }
        Ok(views)
    }

    pub(super) fn generate_overviews(&mut self, run: &mut ProjectRun) -> Result<(), String> {
        self.doc.proposal.project_guard()?;
        let views = self.overview_data()?;
        let expected: std::collections::BTreeSet<_> = views.iter().flat_map(|v| v.lines.chunks(16).enumerate().map(move |(i, _)| format!("{}:{i}", v.key))).collect();
        if let Some(rec) = self.doc.kloxy.as_ref().and_then(|k| k.generated()) {
            for old in rec.views.iter().filter(|p| !expected.contains(&p.part)) {
                run.findings.push(format!("Übersicht {} hat keine Quelle mehr. Bitte Blatt prüfen.", old.part));
            }
        }
        if views.is_empty() {
            return Ok(());
        }
        let nums = self.doc.page_nums();
        let first = nums.first().copied().ok_or("Kein Vorbild für die Übersicht.")?;
        let mut changed = Vec::new();
        let mut next = nums.iter().max().copied().unwrap_or(0);
        self.doc
            .edit_kloxy(first, false, |s| {
                let mut rec = s.generated().cloned().unwrap_or_default();
                let model = s.open_sheet(first).ok_or_else(|| EditError::Refused("Blatt fehlt.".into()))?;
                let form = s.form_definition(model).ok_or_else(|| EditError::Refused("Form fehlt.".into()))?;
                for v in &views {
                    for (index, lines) in v.lines.chunks(16).enumerate() {
                        let key = format!("{}:{index}", v.key);
                        let script = fnv_hex(&format!("{} {lines:?} {:?}", v.title, v.bus));
                        let previous = rec.views.iter().find(|p| p.part == key);
                        let id = if let Some(p) = previous {
                            let sheet = SheetId::from_u32(p.sheet);
                            let ids: Vec<_> = p.elements.iter().copied().map(ElementId::from_u32).collect();
                            if s.sheet(sheet).map(|m| look(&m, &ids)) != Some(Now::There(p.drawn.clone())) {
                                run.findings.push(format!("{}: Handänderung bleibt erhalten.", v.title));
                                continue;
                            }
                            if p.script == script {
                                continue;
                            }
                            s.apply(&Edit::Delete { sheet, ids })?;
                            sheet
                        } else {
                            next = next.checked_add(1).ok_or_else(|| EditError::Refused("Keine Blattnummer frei.".into()))?;
                            let made = s.apply_sheet(&SheetEdit::Add { number: next, title: v.title.clone(), form: form.clone() })?;
                            run.overviews.push(next);
                            made.or_else(|| s.open_sheet(next)).ok_or_else(|| EditError::Refused("Übersicht fehlt.".into()))?
                        };
                        let page = s.sheets().into_iter().find(|i| s.sheet_numbered(i.number) == Some(id)).ok_or(EditError::NoSheet(id))?.number;
                        let [x, y, w, h] = s.sheet(id).ok_or(EditError::NoSheet(id))?.header.frame;
                        let dx = w / 20.0;
                        let dy = h / 21.0;
                        let mut elements = Vec::new();
                        let mut last: Option<[f64; 2]> = None;
                        let offset = index * 16;
                        let bus_x = x + dx * 1.8;
                        let target = x + dx * 5.;
                        let node = |s: &mut kxkxp::store::Project, kind: &str, at: [f64; 2], pin: &str, tag: String, article: &str| -> Result<Vec<ElementId>, EditError> {
                            let def = kxsdk::api::library::electrical::bus_connector(kind, pin);
                            let ids = kxsdk::api::ops::place(s, page, &def, at, Some(&tag))?;
                            if !article.is_empty() {
                                let device = *ids.first().ok_or_else(|| EditError::Refused("Busgerät fehlt.".into()))?;
                                s.apply(&Edit::SetArticle { sheet: id, device, article: article.into() })?;
                            }
                            Ok(ids)
                        };
                        let cross = |s: &mut kxkxp::store::Project, at: [f64; 2], boundary: usize, onward: bool| -> Result<Vec<ElementId>, EditError> {
                            let def = kxsdk::api::library::electrical::bus_continuation(onward);
                            let name = format!("BUS-{}-{boundary}", v.key.trim_start_matches("bus_segment:"));
                            let ids = kxsdk::api::ops::place(s, page, &def, at, Some(&name))?;
                            let label = s
                                .sheet(id)
                                .and_then(|m| m.device_of(*ids.first()?)?.texts.iter().find(|t| matches!(t.field, kxmodel::Field::Pin | kxmodel::Field::Label)).map(|t| t.id))
                                .ok_or_else(|| EditError::Refused("Verweis ohne Anschluss.".into()))?;
                            kxsdk::api::ops::set_text(s, page, label, &name)?;
                            Ok(ids)
                        };
                        for (i, text) in std::iter::once(&v.title).chain(lines.iter()).enumerate() {
                            let top = y + h - dy * (i + 1) as f64;
                            elements.extend(
                                s.apply(&Edit::AddText { sheet: id, at: [if v.bus.is_some() { target + 55. } else { x + dx * 3. }, top], text: text.clone(), size: if i == 0 { 14.0 } else { 10.0 } })?
                                    .new,
                            );
                            let Some(bus) = &v.bus else { continue };
                            if i == 0 || offset + i <= 2 {
                                continue;
                            }
                            let n = offset + i - 2;
                            let mut segments = Vec::new();
                            let start = [bus_x, top];
                            if bus.star {
                                elements.extend(node(s, "Port", start, "LAN", format!("-{page}P{n}"), "")?);
                            } else {
                                let prev = last.unwrap_or([bus_x, top + dy]);
                                if last.is_none() {
                                    if index == 0 {
                                        elements.extend(node(s, "Master", prev, "BUS", format!("-{page}A0"), "")?);
                                    } else {
                                        elements.extend(cross(s, prev, index, false)?);
                                    }
                                    if bus.first && index == 0 {
                                        let at = [x + dx * 0.6, prev[1]];
                                        elements.extend(node(s, "Abschluss", at, "R", format!("-{page}R1"), "")?);
                                        segments.push((at, prev));
                                    }
                                    if bus.supply && index == 0 {
                                        let at = [bus_x, prev[1] + dy];
                                        elements.extend(node(s, "Versorgung", at, "U", format!("-{page}G1"), "")?);
                                        segments.push((at, prev));
                                    }
                                }
                                segments.push((prev, start));
                                last = Some(start);
                                if i == lines.len() && n < bus.articles.len() {
                                    let at = [bus_x, top - dy];
                                    elements.extend(cross(s, at, index + 1, true)?);
                                    segments.push((start, at));
                                }
                                if bus.last && n == bus.articles.len() {
                                    let at = [bus_x, top - dy];
                                    elements.extend(node(s, "Abschluss", at, "R", format!("-{page}R2"), "")?);
                                    segments.push((start, at));
                                }
                            }
                            let terminal = [x + dx * 3., top];
                            let cable = [x + dx * 4., top];
                            let end = [target, top];
                            elements.extend(node(s, "Klemme", terminal, "00", format!("-{page}X{n}"), "")?);
                            elements.extend(node(s, "Kabel", cable, "00", format!("-{page}W{n}"), &bus.cable)?);
                            elements.extend(node(s, "Gerät", end, if bus.star { "LAN" } else { "BUS" }, format!("-{page}A{n}"), &bus.articles[n - 1])?);
                            segments.extend([(start, terminal), (terminal, cable), (cable, end)]);
                            elements.extend(kxsdk::api::ops::add_wires(s, page, &segments, None, true));
                        }
                        let Now::There(drawn) = look(s.sheet(id).ok_or(EditError::NoSheet(id))?.as_ref(), &elements) else {
                            return Err(EditError::Refused("Leere Übersicht.".into()));
                        };
                        rec.views.retain(|p| p.part != key);
                        changed.push(key.clone());
                        rec.views.push(kxkxp::file::GeneratedPart {
                            plant: String::new(),
                            equipment: Default::default(),
                            aggregate: v.key.clone(),
                            typical: "overview".into(),
                            version: 1,
                            part: key,
                            sheet: id.as_u32(),
                            elements: elements.iter().map(|e| e.as_u32()).collect(),
                            script,
                            drawn,
                        });
                    }
                }
                s.set_generated(Some(rec));
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        // The follow-up numbers devices, terminals and cables. Record the result, not the provisional tags.
        if !changed.is_empty() {
            self.doc
                .edit_kloxy(first, true, |s| {
                    let mut rec = s.generated().cloned().unwrap_or_default();
                    for view in rec.views.iter_mut().filter(|v| changed.contains(&v.part)) {
                        let sheet = SheetId::from_u32(view.sheet);
                        let m = s.sheet(sheet).ok_or(EditError::NoSheet(sheet))?;
                        let ids: Vec<_> = view.elements.iter().copied().map(ElementId::from_u32).collect();
                        if let Now::There(now) = look(&m, &ids) {
                            view.drawn = now;
                        }
                    }
                    s.set_generated(Some(rec));
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
        }
        self.doc.touch_all();
        Ok(())
    }
}
