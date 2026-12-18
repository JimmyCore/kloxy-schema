//! Project-wide sheets. A bus line is an overview of the order on a segment, separate
//! from the conductors of the installation.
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
    bus: bool,
}

impl Document {
    pub(super) fn release_key(&self, code: &str) -> Option<String> {
        let project = self.objects_project()?;
        let ids: Vec<_> = project.aggregates_of_plant(code).iter().map(|a| a.code()).collect();
        let k = self.kloxy.as_ref()?;
        let g = k.generated()?;
        let mut state = project.to_text();
        for p in g.parts.iter().filter(|p| ids.contains(&p.aggregate)) {
            let m = k.sheet(SheetId::from_u32(p.sheet))?;
            let elements: Vec<_> = p.elements.iter().copied().map(ElementId::from_u32).collect();
            let Now::There(now) = look(&m, &elements) else { return None };
            state.push_str(&format!("{}:{}:{now}", p.sheet, p.script));
        }
        Some(fnv_hex(&state))
    }

    pub fn engineering_release(&mut self, code: &str) -> Result<(), String> {
        self.proposal.guard()?;
        let row = self.engineering_plant_states().into_iter().find(|r| r.code == code).ok_or("Anlage fehlt.")?;
        let missing_channels = self.project_demands().into_iter().filter(|d| d.dp.split_once('.').is_some_and(|(plant, _)| plant == code)).map(|d| d.dp).collect::<Vec<_>>();
        if !missing_channels.is_empty() {
            let channels = self.point_channels();
            if let Some(dp) = missing_channels.iter().find(|dp| !channels.contains_key(*dp)) {
                return Err(format!("Kanal für {dp} fehlt."));
            }
        }
        if row.parts == 0 || !self.engineering_missing(row.plant)?.is_empty() || !self.engineering_bus_check()?.is_empty() {
            return Err("Zuerst Anlage erzeugen und offene Angaben sowie Busbefunde klären.".into());
        }
        if self.engineering_sheet_plan()?.unplaced.iter().any(|u| u.tag.starts_with(&format!("{code}."))) {
            return Err("Die Anlage hat noch nicht platzierte Aggregate.".into());
        }
        let key = self.release_key(code).ok_or("Erzeugte Teile fehlen.")?;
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
            views.push(View { key: ObjectId::from(id).code(), title: format!("Schrank · {}", c.name), lines, bus: false });
        }
        let plc = crate::plant::plc::derived(self, &crate::plant::plc::plc_catalog()).unwrap_or_default();
        for (id, s) in t.stations.iter() {
            let mut lines = vec![format!("{} · {} · {}", s.name, s.family, s.head)];
            lines.extend(s.ports.iter().map(|p| format!("{} · {}", p.name, p.medium.label())));
            if let Some(st) = plc.proj.station_by_tag(&s.tag) {
                lines.extend(st.modules.iter().map(|m| format!("Steckplatz {} · {} · {}", m.slot, st.module_tag(m.slot), m.typ)));
                lines.extend(st.uses.iter().map(|u| format!("{} {} → {} · {}", st.module_tag(u.slot), u.channel, u.dp, u.text)));
            }
            views.push(View { key: ObjectId::from(id).code(), title: format!("Steuerung · {}", s.tag), lines, bus: false });
        }
        for (id, n) in t.networks.iter() {
            let mut lines = vec![format!("{} · Gateway {}", n.subnet, n.gateway)];
            lines.extend(t.bus_devices.iter().filter(|(_, b)| b.network == Some(id)).map(|(_, b)| format!("{} · {}", b.name, b.address)));
            views.push(View { key: ObjectId::from(id).code(), title: format!("Netzwerk · {}", n.name), lines, bus: false });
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
            lines.extend(devices.into_iter().map(|(_, d)| format!("{} · {} · Adresse {} · {}", d.position, d.name, d.address, d.article)));
            views.push(View { key: ObjectId::from(id).code(), title: format!("{} · {}", b.kind.label(), b.name), lines, bus: true });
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
        let mut next = nums.iter().max().copied().unwrap_or(0);
        self.doc
            .edit_kloxy(first, false, |s| {
                let mut rec = s.generated().cloned().unwrap_or_default();
                let model = s.open_sheet(first).ok_or_else(|| EditError::Refused("Blatt fehlt.".into()))?;
                let form = s.form_definition(model).ok_or_else(|| EditError::Refused("Form fehlt.".into()))?;
                for v in &views {
                    for (index, lines) in v.lines.chunks(16).enumerate() {
                        let key = format!("{}:{index}", v.key);
                        let script = fnv_hex(&format!("{} {lines:?}", v.title));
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
                        let mut last = None;
                        for (i, text) in std::iter::once(&v.title).chain(lines.iter()).enumerate() {
                            let top = y + h - dy * (i + 1) as f64;
                            elements.extend(s.apply(&Edit::AddText { sheet: id, at: [x + dx * 3.0, top], text: text.clone(), size: if i == 0 { 14.0 } else { 10.0 } })?.new);
                            if v.bus && i > 0 {
                                let at = [x + dx, top];
                                let mut segments = vec![(at, [x + 2.5 * dx, top])];
                                if let Some(prev) = last {
                                    segments.push((prev, at));
                                }
                                elements.extend(kxsdk::api::ops::add_wires(s, page, &segments, None, false));
                                last = Some(at);
                            }
                        }
                        let Now::There(drawn) = look(s.sheet(id).ok_or(EditError::NoSheet(id))?.as_ref(), &elements) else {
                            return Err(EditError::Refused("Leere Übersicht.".into()));
                        };
                        rec.views.retain(|p| p.part != key);
                        rec.views.push(kxkxp::file::GeneratedPart {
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
        self.doc.touch_all();
        Ok(())
    }
}
