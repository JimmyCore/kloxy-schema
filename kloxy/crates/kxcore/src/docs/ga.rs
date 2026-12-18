//! Plant view shared by the GA panel, HMI exporter and commissioning workflow.
use crate::{commands::CommandOut, Workspace};
use kxdocs::ga::{Board, Network};
use kxproject::{commissioning::Protocol, Edit, Id, Object, ObjectId, Plant};
use serde_json::json;
use std::path::Path;

/// A completed issue is published as a whole directory. Concurrent writers
/// can only reuse an existing issue after comparing its complete contents.
fn archive_issue(root: &Path, plant: u32, bytes: &[u8]) -> std::io::Result<()> {
    use std::{fs, io};
    let parent = root.join(plant.to_string());
    fs::create_dir_all(&parent)?;
    let digest = kxdocs::versions::digest(bytes);
    let issued = parent.join(&digest);
    let verify = || {
        if fs::read(issued.join("As-built.zip"))? == bytes {
            Ok(())
        } else {
            Err(io::Error::new(io::ErrorKind::InvalidData, "Archivinhalt weicht ab. Bestehende Ausgabe bleibt erhalten."))
        }
    };
    if issued.try_exists()? {
        return verify();
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let stage = loop {
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = parent.join(format!(".tmp-{}-{n}", std::process::id()));
        match fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let file = stage.join("As-built.zip");
    let result = fs::write(&file, bytes).and_then(|_| fs::rename(&stage, &issued));
    if let Err(e) = result {
        let _ = fs::remove_file(file);
        let _ = fs::remove_dir(stage);
        return if issued.try_exists()? { verify() } else { Err(e) };
    }
    Ok(())
}

impl Workspace {
    fn ga_connections(&self, plant: Id<Plant>) -> std::collections::BTreeMap<String, Vec<kxproject::commissioning::Connection>> {
        let mut paths = std::collections::BTreeMap::<String, Vec<kxproject::commissioning::Connection>>::new();
        let Some(project) = self.doc.objects_project() else { return paths };
        if !project.objects().plants.get(plant).is_some_and(|p| p.belongs_to(self.doc.project.as_ref().map(|l| l.schematic))) {
            return paths;
        }
        let catalog = crate::plc::plc_catalog();
        let Some(derived) = crate::plc::derived(self, &catalog) else { return paths };
        for station in &derived.proj.stations {
            let layout = kxplc::layout::layout(&catalog, station);
            for used in station.uses.iter().filter(|u| !u.dp.is_empty()) {
                let channel = kxplc::assign::module_type(&catalog, station, &layout, used.slot).and_then(|m| m.channel(&used.channel));
                let terminals = channel.map(|c| c.terminal_ids().into_iter().map(String::from).collect()).unwrap_or_default();
                paths.entry(used.dp.clone()).or_default().push(kxproject::commissioning::Connection {
                    station: station.id,
                    slot: used.slot,
                    module: station.module_tag(used.slot),
                    channel: used.channel.clone(),
                    device: used.device.clone(),
                    terminals,
                });
            }
        }
        for path in paths.values_mut() {
            path.sort();
        }
        paths
    }

    fn ga_local(&self, id: Id<Plant>) -> bool {
        self.doc.objects_project().is_some_and(|p| p.objects().plants.get(id).is_some_and(|pl| pl.belongs_to(self.doc.project.as_ref().map(|l| l.schematic))))
    }

    pub fn ga_plants(&self) -> Result<Vec<(u32, String)>, String> {
        let p = self.doc.objects_project().ok_or("Kein Projekt geöffnet.")?;
        Ok(p.objects().plants.iter().map(|(id, pl)| (id.as_u32(), format!("{} · {}", pl.code, pl.name))).collect())
    }
    pub fn ga_board(&self, id: Id<Plant>) -> Result<Board, String> {
        let p = self.doc.objects_project().ok_or("Kein Projekt geöffnet.")?;
        let connections = self.ga_connections(id);
        let protocol = p.protocol_with_connections(id, &connections)?;
        let pl = p.objects().plants.get(id).ok_or("Anlage fehlt.")?;
        let mut bindings = Vec::new();
        for (pid, pt) in p.objects().data_points.iter().filter(|(_, pt)| pt.plant == id) {
            let key = pt.key(&pl.code);
            let test = format!("dp-{}", pid.as_u32());
            bindings.push(json!({"id":test,"test":test,"connections":connections.get(&key).map(Vec::as_slice).unwrap_or_default(),
                "bacnet_device":pl.station.and_then(|s|p.objects().stations.get(s)).map(|s|s.bacnet_device),"point":pid,"name":pt.key(&pl.code),"detail":pt.text,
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
        if !self.ga_local(previous.plant) {
            return crate::out::no(self, "Für die Prüfung das Schema der Anlage öffnen.");
        }
        let connections = self.ga_connections(previous.plant);
        if self.doc.project.as_ref().is_some_and(|l| kxproject::Project::read(&l.file).as_ref().ok() != Some(&l.project)) {
            return crate::out::no(self, "Projektdatei geändert. Vor der Übernahme neu öffnen.");
        }
        let result = self.doc.objects_commit(|p, _| {
            let id = previous.plant;
            let now = p.protocol_with_connections(id, &connections)?;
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
        if !self.ga_local(id) {
            return Err("Für die Ausgabe das Schema der Anlage öffnen.".into());
        }
        if self.doc.project.as_ref().is_some_and(|l| kxproject::Project::read(&l.file).as_ref().ok() != Some(&l.project)) {
            return Err("Projektdatei geändert. Vor der Ausgabe neu öffnen.".into());
        }
        let board = self.ga_board(id)?;
        let protocol = serde_json::to_vec_pretty(&board.protocol).map_err(|e| e.to_string())?;
        let bytes = match kind {
            "protocol" if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")) => protocol,
            "hmi" | "built" if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")) => {
                let mut files = board.files()?;
                let project = self.doc.objects_project().ok_or("Projekt fehlt.")?;
                let (ede, gaps) = super::engineering_bus::ede_tables(&project, Some(id))?;
                files.push(("EDE.csv".into(), ede.into_bytes()));
                files.push(("EDE-offen.csv".into(), gaps.into_bytes()));
                let mut rows = String::from("ID;Datenpunkt;Feldgerät;Station;Steckplatz;Modul;Kanal;Modulklemmen;BACnet-Gerät;BACnet;Instanz;Prüfung\r\n");
                for b in board.bindings.iter().filter(|b| b.get("point").is_some()) {
                    let key = b["id"].as_str().unwrap_or_default();
                    let paths = b["connections"].as_array().ok_or("Kanalzuordnung fehlt.")?;
                    if paths.len() > 1 {
                        return Err(format!("{key} · Kanalzuordnung mehrdeutig."));
                    }
                    let path = paths.first().unwrap_or(&serde_json::Value::Null);
                    let terminals = path["terminals"].as_array().into_iter().flatten().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", ");
                    let state = board.protocol.tests.iter().find(|t| t.id == key).map(|t| t.result.state);
                    let numeric = |v: &serde_json::Value| v.as_u64().map(|n| n.to_string()).unwrap_or_default();
                    let cells = [
                        key,
                        b["name"].as_str().unwrap_or_default(),
                        path["device"].as_str().unwrap_or_default(),
                        &numeric(&path["station"]),
                        &numeric(&path["slot"]),
                        path["module"].as_str().unwrap_or_default(),
                        path["channel"].as_str().unwrap_or_default(),
                        &terminals,
                        &numeric(&b["bacnet_device"]),
                        b["bacnet"].as_str().unwrap_or_default(),
                        &b["instance"].to_string(),
                        serde_json::json!(state).as_str().unwrap_or_default(),
                    ]
                    .map(kxcatalog::pricelist::csv_field);
                    rows.push_str(&cells.join(";"));
                    rows.push_str("\r\n");
                }
                files.push(("Datenpunkte.csv".into(), rows.into_bytes()));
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
                    let issue = json!({"format":1, "project":board.protocol.project, "plant":id, "code":board.protocol.code,
                        "issued_by":crate::users::author(), "date":kxmodel::form::today(),
                        "protocol_digest":kxdocs::versions::digest(&protocol)});
                    files.push(("Ausgabe.json".into(), serde_json::to_vec_pretty(&issue).map_err(|e| e.to_string())?));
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
        // A copy must never replace an issue, including one from another project.
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let target = parent.canonicalize().map_err(|e| format!("Zielordner nicht verfügbar: {e}"))?;
        if target.ancestors().any(|p| p.extension().is_some_and(|s| s.eq_ignore_ascii_case("as-built"))) {
            return Err("Für die Exportkopie einen Ort ausserhalb des As-built-Archivs wählen.".into());
        }
        if kind == "built" {
            let link = self.doc.project.as_ref().ok_or("Für die As-built-Ausgabe zuerst eine Projektdatei anlegen.")?;
            let archive = link.file.with_extension("as-built");
            archive_issue(&archive, id.as_u32(), &bytes).map_err(|e| format!("As-built-Archiv konnte nicht gesichert werden: {e}"))?;
        }
        kxmodel::files::write_atomic(path, &bytes).map_err(|e| e.to_string())
    }
}
