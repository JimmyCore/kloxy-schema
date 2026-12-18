//! Plant view shared by the GA panel, HMI exporter and commissioning workflow.
use crate::{commands::CommandOut, Workspace};
use kxdocs::ga::{Board, Network};
use kxproject::{commissioning::Protocol, Edit, Id, Object, ObjectId, Plant};
use serde_json::json;
use std::path::Path;

impl Workspace {
    pub fn ga_plants(&self) -> Result<Vec<(u32, String)>, String> {
        let p = self.doc.objects_project().ok_or("Kein Projekt geöffnet.")?;
        Ok(p.objects().plants.iter().map(|(id, pl)| (id.as_u32(), format!("{} · {}", pl.code, pl.name))).collect())
    }
    pub fn ga_board(&self, id: Id<Plant>) -> Result<Board, String> {
        let p = self.doc.objects_project().ok_or("Kein Projekt geöffnet.")?;
        let protocol = p.protocol(id)?;
        let pl = p.objects().plants.get(id).ok_or("Anlage fehlt.")?;
        let mut bindings = Vec::new();
        for (pid, pt) in p.objects().data_points.iter().filter(|(_, pt)| pt.plant == id) {
            bindings.push(json!({"id":format!("dp-{}",pid.as_u32()),"point":pid,"name":pt.key(&pl.code),"detail":pt.text,
                "aggregate":pt.aggregate,"kind":pt.function.label(),"signal":pt.signal,"io":pt.io.code(),"address":pt.address,
                "bacnet":pt.bacnet.code(),"instance":pt.bacnet_instance,"alarm":pt.alarm_class}));
        }
        for f in &pl.description.functions {
            let encoded = f.key.as_bytes().iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join("");
            bindings.push(json!({"id":format!("fn-{encoded}"),"test":format!("fn-{}",f.key),"kind":f.kind.label(),"name":f.key,"detail":f.text,"function":f}));
        }
        let mut networks = Vec::new();
        if pl.belongs_to(self.doc.project.as_ref().map(|l| l.schematic)) {
            let devices = self.doc.devices();
            let company = crate::docs::projdata::company_dir();
            use kxsdk::api::principle::{graph, media::MediaTable, ports::PortTable};
            let media = MediaTable::load(&company);
            let ports = PortTable::load(&company.join("Symbole"));
            let find = |s: &str| crate::check::checks::find_symbol(self.doc.book.libraries(), s);
            let model = self.doc.plant_model();
            let pages = self.doc.principle_pages();
            let separator = crate::settings::CHANNELS_AKS.value_in(&self.doc).rule().sep;
            for &page in &pages {
                let Some(sheet) = self.doc.model(page) else { continue };
                let graph = graph::build_from(page, &sheet, &devices, &self.doc.appearances(page), &media, &ports, &find);
                for net in &graph.nets {
                    let mut aggregates = Vec::new();
                    let mut symbol = None;
                    let mut electrical = Vec::new();
                    for sym in net.ports.iter().filter_map(|port| port.sym) {
                        let label = model.as_ref().and_then(|m| m.princ_labels.iter().find(|l| l.page == page && l.sym == sym));
                        let dev = label.and_then(|l| l.ken).and_then(|k| devices.device(k)).or_else(|| devices.device_of(sym));
                        let aks = label
                            .map(|l| l.aks.as_str())
                            .filter(|s| !s.is_empty())
                            .or_else(|| model.as_ref()?.dp_marks.iter().find(|m| m.page == page && m.sym == sym).map(|m| m.aks.as_str()))
                            .unwrap_or("");
                        let matches = self.doc.matches_principle_plant(aks, &pl.code, separator);
                        if matches {
                            symbol = Some(sym);
                            aggregates.push(aks.to_string());
                        }
                        if let Some(d) = dev.filter(|d| d.plant.trim_start_matches('=') == pl.code || (matches && d.plant.is_empty())) {
                            symbol = Some(sym);
                            aggregates.push(format!("-{}", d.tag));
                            electrical.extend(devices.placements_of(d.id).filter(|a| !pages.contains(&a.page)).map(|a| (a.page, a.id.as_i64())));
                        }
                    }
                    let Some(sym) = symbol else { continue };
                    aggregates.sort();
                    aggregates.dedup();
                    electrical.sort();
                    electrical.dedup();
                    let arrows = net.arrows.iter().filter_map(|i| graph.arrows.get(*i)).map(|a| (a.at, a.dir)).collect();
                    networks.push(Network { page, symbol: sym.as_i64(), medium: net.media.join(", "), arrows, aggregates, electrical });
                }
            }
        }
        Ok(Board { protocol, networks, bindings })
    }

    pub fn ga_save(&mut self, previous: Protocol, returned: Protocol) -> CommandOut {
        let result = self.doc.objects_commit(|p, _| {
            let id = previous.plant;
            let now = p.protocol(id)?;
            if now != previous {
                return Err("Prüfstand geändert. Anlage neu laden.".into());
            }
            let mut plant = p.objects().plants.get(id).cloned().ok_or("Anlage fehlt.")?;
            plant.commissioning = now.reconcile(returned)?;
            let delta = p.apply(&Edit::Set(ObjectId::Plant(id), Object::Plant(plant))).map_err(|e| e.to_string())?.delta;
            Ok((vec![delta], "Prüfstand übernommen.".into()))
        });
        match result {
            Ok(m) => crate::out::out(self, true, m, vec![]),
            Err(e) => crate::out::out(self, false, e, vec![]),
        }
    }

    pub fn ga_export(&mut self, id: Id<Plant>, kind: &str, path: &Path) -> Result<(), String> {
        let board = self.ga_board(id)?;
        let protocol = serde_json::to_vec_pretty(&board.protocol).map_err(|e| e.to_string())?;
        let bytes = match kind {
            "protocol" if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")) => protocol,
            "hmi" | "built" if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")) => {
                let mut files = board.files()?;
                if kind == "built" {
                    if !board.protocol.ready() {
                        return Err("Offene oder fehlerhafte Prüfungen.".into());
                    }
                    let book = self.function_book(None, None)?;
                    let ch = book.chapters.iter().find(|ch| ch.id == ObjectId::Plant(id)).ok_or("Anlage fehlt.")?;
                    if !ch.findings.is_empty() || ch.paragraphs.iter().any(|p| p.stale) {
                        return Err("Befunde der Funktionsbeschreibung zuerst klären.".into());
                    }
                    files.push(("anlage.json".into(), serde_json::to_vec_pretty(ch).map_err(|e| e.to_string())?));
                    files.push(("pruefprotokoll.json".into(), protocol));
                }
                if crate::base::settings::INCLUDE_SHEETS.value_in(&self.doc) {
                    for page in board.networks.iter().map(|n| n.page).collect::<std::collections::BTreeSet<_>>() {
                        let paper = self.doc.header(page).ok_or("Blatt fehlt.")?.paper;
                        let svg = kxprint::svg::items_svg(paper[2], paper[3], self.doc.page_items(page).iter().cloned());
                        files.push((format!("prinzip-{page}.svg"), svg.into_bytes()));
                    }
                }
                kxcatalog::zip::write(&files)
            }
            _ => return Err("JSON für Prüfprotokolle, ZIP für Anlagenpakete wählen.".into()),
        };
        kxmodel::files::write_atomic(path, &bytes).map_err(|e| e.to_string())
    }
}
