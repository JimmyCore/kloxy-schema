//! What a project holds besides its sheets that the twin carries between the stores: the logo, the attributes, the names
//! of plants and places, the letter profile and the settings of the path rule. The logo is a drawing stream in the main
//! file of the EWF project (or a picture on its pages); the rest lives in the sidecar `<name>.kx.json`, the on or off of
//! the path rule also in the header of the main file.

use super::companions::schema_path;
use kxewf::session::{canonical_png, Logo, Session, TextLogo};
use kxkxp::file::{AttributeRec, FieldRec, Levels, LogoRec, PathTags, ReceivedFact, ReceivedRec, ReceivedValue};
use kxkxp::store::Project;
use kxmodel::edit::{Book, EditError};
use kxmodel::pipeline::CheckHistory;
use kxmodel::{DeviceId, Devices, PlacementId};
use kxsdk::api::project::sidecar::{default_attributes, sidecar_path, Attribute, KProject, Target};
use kxsdk::api::project::solution::{Fact, Received};
use kxsdk::api::sync::{IdMap, Refusal};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A logo as the kloxy file keeps it.
pub fn logo_rec(l: &Logo) -> LogoRec {
    match l {
        Logo::Text(t) => LogoRec::Text { lines: t.lines.clone(), size_pt: t.size, bold: t.bold },
        Logo::Picture(png) => LogoRec::Picture { png: LogoRec::text_of(png) },
        Logo::Drawing(r) => LogoRec::Drawing { ewf: LogoRec::text_of(&r.to_bytes()) },
    }
}

/// The logo a kept record stands for; `None` for a picture or drawing that cannot be read.
pub fn logo_of(r: &LogoRec) -> Option<Logo> {
    Some(match r {
        LogoRec::Text { lines, size_pt, bold } => Logo::Text(TextLogo { lines: lines.clone(), size: *size_pt, bold: *bold }),
        LogoRec::Picture { png } => Logo::Picture(canonical_png(&LogoRec::bytes_of(png)).ok()?),
        LogoRec::Drawing { ewf } => Logo::Drawing(kxewf::raw::Record::from_bytes(&LogoRec::bytes_of(ewf))?),
    })
}

/// The record with a picture as the logo keeps it (decoded and written again, so two files of the same picture are the
/// same bytes); a text or drawing stays as it is. Refused when the picture cannot be read.
pub fn canonical_logo(r: &LogoRec) -> std::io::Result<LogoRec> {
    Ok(match r {
        LogoRec::Picture { png } => LogoRec::Picture { png: LogoRec::text_of(&canonical_png(&LogoRec::bytes_of(png))?) },
        other => other.clone(),
    })
}

/// Do both records draw the same logo? A record that cannot be read draws nothing the other could equal.
pub fn logo_same(a: &LogoRec, b: &LogoRec) -> bool {
    matches!((logo_of(a), logo_of(b)), (Some(a), Some(b)) if a.same(&b))
}

/// What the sidecar says its schematic received from its project; `None` when it received nothing.
pub fn received_rec(kp: &KProject) -> Option<ReceivedRec> {
    let fact = |f: &Fact| match f {
        Fact::Attribute(l) => ReceivedFact::Attribute(l.clone()),
        Fact::PlantName(c) => ReceivedFact::PlantName(c.clone()),
        Fact::PlantFunction(c) => ReceivedFact::PlantFunction(c.clone()),
        Fact::PlaceWithin(c) => ReceivedFact::PlaceWithin(c.clone()),
    };
    let r = &kp.received;
    (!r.is_empty()).then(|| ReceivedRec { stamp: r.stamp.clone(), values: r.values.iter().map(|(f, v)| ReceivedValue { fact: fact(f), value: v.clone() }).collect() })
}

/// What a schematic received from its project, as the sidecar keeps it.
pub fn received_of(rec: Option<&ReceivedRec>) -> Received {
    let fact = |f: &ReceivedFact| match f {
        ReceivedFact::Attribute(l) => Fact::Attribute(l.clone()),
        ReceivedFact::PlantName(c) => Fact::PlantName(c.clone()),
        ReceivedFact::PlantFunction(c) => Fact::PlantFunction(c.clone()),
        ReceivedFact::PlaceWithin(c) => Fact::PlaceWithin(c.clone()),
    };
    let mut values: Vec<(Fact, String)> = rec.map(|r| r.values.iter().map(|v| (fact(&v.fact), v.value.clone())).collect()).unwrap_or_default();
    values.sort();
    Received { stamp: rec.map(|r| r.stamp.clone()).unwrap_or_default(), values }
}

/// The attributes of the sidecar that are not one of the three project texts.
pub(crate) fn attributes_rec(kp: &KProject) -> Vec<AttributeRec> {
    kp.attributes
        .iter()
        .filter(|a| !matches!(a.target, Target::Header(_)))
        .map(|a| AttributeRec {
            label: a.label.clone(),
            value: a.value.clone(),
            field: match &a.target {
                Target::Field { rect, label } => Some(FieldRec { rect: *rect, label: label.clone() }),
                _ => None,
            },
        })
        .collect()
}

/// The PLC record the sidecar keeps, with the controllers of the I/O list; `None` while it keeps none.
pub(crate) fn plc_rec(kp: &KProject) -> Option<kxmodel::PlcRecord> {
    let rec = kxmodel::PlcRecord { controllers: kp.controllers.clone(), ..kp.plc.clone() };
    (!rec.is_empty()).then_some(rec)
}

/// Where a card sits: the first placement of the card, that of the carrier and the slot.
type PlacedSeat = (PlacementId, PlacementId, String);

/// What the project keeps of its PLC, by placements: the record and where the cards sit.
type PlcState = (Option<kxmodel::PlcRecord>, Vec<PlacedSeat>);

fn first_placement(devs: &Devices, d: DeviceId) -> Option<PlacementId> {
    devs.device(d)?.placements.first().copied()
}

fn sorted(mut seats: Vec<PlacedSeat>) -> Vec<PlacedSeat> {
    seats.sort();
    seats
}

/// The PLC data of the twin, by the placements of the twin.
fn twin_plc(project: &Project) -> PlcState {
    let devs = project.devices();
    let seats = project.seats().into_iter().filter_map(|(card, carrier, slot)| Some((first_placement(&devs, card)?, first_placement(&devs, carrier)?, slot))).collect();
    (project.plc().cloned(), sorted(seats))
}

/// The PLC data of the EWF project, by the placements of the twin it is paired with.
fn ewf_plc(s: &Session, ids: &IdMap) -> PlcState {
    let kp = sidecar_of(s).and_then(|(_, kp)| kp);
    let to_twin = |p: PlacementId| ids.placements.to_source(p);
    let devs = s.devices();
    let seats = kp.iter().flat_map(|kp| kp.seats.iter()).filter_map(|x| Some((to_twin(first_placement(&devs, x.card)?)?, to_twin(first_placement(&devs, x.carrier)?)?, x.slot.clone()))).collect();
    (kp.as_ref().and_then(plc_rec).map(|r| r.map_placements(&|p| to_twin(p))), sorted(seats))
}

/// The sidecar to write for the PLC data of the twin, on top of `sidecar` (what the rest of the twin needs written): the
/// record and the seats in the placements and devices of the EWF project that the twin's are paired with.
pub(crate) fn with_plc(sidecar: Option<SidecarWrite>, project: &Project, s: &Session, ids: &IdMap) -> Option<SidecarWrite> {
    let (rec, seats) = twin_plc(project);
    let rec = rec.unwrap_or_default().map_placements(&|p| ids.placements.to_target(p));
    let devs = s.devices();
    let want =
        seats.into_iter().filter_map(|(card, carrier, slot)| Some((devs.device_of(ids.placements.to_target(card)?)?.id, devs.device_of(ids.placements.to_target(carrier)?)?.id, slot))).collect();
    plc_write(sidecar, s, rec, want)
}

/// The sidecar to write for the PLC data of kept project data, once its placements are drawn into `s`: `placed` says which
/// placement of the EWF project each placement of the data became.
pub(crate) fn with_plc_data(sidecar: Option<SidecarWrite>, data: &kxkxp::file::ProjectData, placed: &std::collections::HashMap<i64, PlacementId>, s: &Session) -> Option<SidecarWrite> {
    let to = |p: PlacementId| placed.get(&p.as_i64()).copied();
    let rec = data.project.plc.clone().unwrap_or_default().map_placements(&to);
    let devs = s.devices();
    let device_at = |device: i64| data.placements.iter().find(|p| p.device == Some(device)).and_then(|p| devs.device_of(to(PlacementId::from_i64(p.id))?)).map(|d| d.id);
    let want = data.devices.iter().filter_map(|d| d.attrs.seat.as_ref().and_then(|x| Some((device_at(d.id)?, device_at(x.carrier)?, x.slot.clone())))).collect();
    plc_write(sidecar, s, rec, want)
}

/// The sidecar with the PLC `rec` (placements of the EWF project, controllers included) and the seats `want` (card,
/// carrier, slot) on top of what `sidecar` writes; `None` when nothing is to be written.
fn plc_write(sidecar: Option<SidecarWrite>, s: &Session, rec: kxmodel::PlcRecord, want: Vec<(DeviceId, DeviceId, String)>) -> Option<SidecarWrite> {
    let (path, existing) = sidecar_of(s)?;
    let mode = sidecar.as_ref().and_then(|w| w.mode);
    let header = sidecar.as_ref().and_then(|w| w.header.clone());
    let mut kp = match &sidecar {
        Some(SidecarWrite { kp: Some(kp), .. }) => kp.clone(),
        _ => existing.clone().unwrap_or_else(|| blank_sidecar(&path)),
    };
    (kp.controllers, kp.plc) = (rec.controllers.clone(), kxmodel::PlcRecord { controllers: vec![], ..rec });
    kp.seats.retain(|s| want.iter().any(|(card, ..)| *card == s.card));
    for (card, carrier, slot) in &want {
        kp.set_seat(*card, Some((*carrier, slot)));
    }
    let write = existing.as_ref() != Some(&kp) && !(existing.is_none() && kp == blank_sidecar(&path));
    (write || mode.is_some() || header.is_some()).then(|| SidecarWrite { path, kp: write.then_some(kp), mode, header })
}

fn blank_sidecar(path: &std::path::Path) -> KProject {
    KProject { version: 1, schema: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), ..Default::default() }
}

/// The sidecar of the EWF project of `s`, with its path.
fn sidecar_of(s: &Session) -> Option<(PathBuf, Option<KProject>)> {
    let path = sidecar_path(&schema_path(s)?);
    let kp = KProject::load(&path);
    Some((path, kp))
}

/// The attributes the EWF project keeps in its sidecar; `None` while it has none.
pub(crate) fn ewf_attributes(s: &Session) -> Option<Vec<AttributeRec>> {
    sidecar_of(s)?.1.as_ref().map(attributes_rec)
}

/// What the stores held of the carried things at the last sync, as short hashes; empty for a link that knew nothing of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidePrints {
    #[serde(default)]
    pub attributes: String,
    #[serde(default)]
    pub logo: String,
    #[serde(default)]
    pub levels: String,
    #[serde(default)]
    pub received: String,
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub plc: String,
    #[serde(default)]
    pub tables: String,
    #[serde(default)]
    pub settings: String,
    #[serde(default)]
    pub header: String,
    pub checks: String,
    #[serde(default)]
    pub objects: String,
}

fn print_of(bytes: &[u8]) -> String {
    super::twin::hash(bytes)
}

fn print_json<T: Serialize>(x: &T) -> String {
    print_of(serde_json::to_string(x).unwrap_or_default().as_bytes())
}

/// The print of attributes.
pub(crate) fn attributes_print(a: Option<&[AttributeRec]>) -> String {
    print_json(&a)
}

/// The print of a logo: what it draws, not the numbers EWF gave its stream.
pub(crate) fn logo_print(l: Option<&Logo>) -> String {
    print_of(l.map(Logo::bare).unwrap_or_default().as_slice())
}

impl WidePrints {
    /// The prints of what `project` holds now.
    pub fn of(project: &Project) -> WidePrints {
        WidePrints {
            attributes: attributes_print(project.attributes()),
            logo: logo_print(project.logo().and_then(logo_of).as_ref()),
            levels: print_json(project.levels()),
            received: print_json(&project.received()),
            profile: print_json(&project.tag_profile()),
            path: print_json(&project.path_settings()),
            plc: print_json(&twin_plc(project)),
            tables: print_json(&twin_tables(project)),
            settings: print_json(project.settings()),
            header: print_json(&project.header()),
            checks: print_json(project.checks()),
            objects: print_of(project.own_objects().as_bytes()),
        }
    }
}

/// The sheets of the lists written as tables, by number: the sheet ids of `tables` through the book `sheets`; a sheet the
/// book does not have is left out.
pub(crate) fn tables_numbers(sheets: &[kxkxp::file::SheetEntry], tables: &std::collections::BTreeMap<String, Vec<u32>>) -> std::collections::BTreeMap<String, Vec<i64>> {
    let number = |id: &u32| sheets.iter().find(|s| s.id == *id).map(|s| s.number);
    tables.iter().map(|(k, ids)| (k.clone(), ids.iter().filter_map(number).collect::<Vec<i64>>())).filter(|(_, v)| !v.is_empty()).collect()
}

/// The sheets of the lists of the twin, by number.
fn twin_tables(project: &Project) -> std::collections::BTreeMap<String, Vec<i64>> {
    let data = &project.folder.data.project;
    tables_numbers(&data.sheets, &data.tables)
}

/// The sheets of the lists the sidecar of the EWF project keeps, by number; sheets the project does not have are left out.
fn ewf_tables(s: &Session) -> std::collections::BTreeMap<String, Vec<i64>> {
    let pages = s.page_nums();
    let kp = sidecar_of(s).and_then(|(_, kp)| kp);
    kp.map(|kp| kp.table_pages.into_iter().map(|(k, v)| (k, v.into_iter().filter(|n| pages.contains(n)).collect::<Vec<i64>>())).filter(|(_, v)| !v.is_empty()).collect()).unwrap_or_default()
}

/// What the sidecar says its schematic received from its project.
pub(crate) fn ewf_received(s: &Session) -> Option<ReceivedRec> {
    sidecar_of(s).and_then(|(_, kp)| kp).and_then(|kp| received_rec(&kp))
}

/// The names of plants and places the sidecar keeps.
pub(crate) fn ewf_levels(s: &Session) -> Levels {
    sidecar_of(s).and_then(|(_, kp)| kp).map(|kp| levels_rec(&kp)).unwrap_or_default()
}

/// The names the sidecar keeps for plants and places.
pub(crate) fn levels_rec(kp: &KProject) -> Levels {
    Levels { plant_names: kp.anlagen.clone(), plant_functions: kp.functions.clone(), place_parents: kp.locations.clone() }
}

/// The values of the project's own settings the sidecar keeps.
pub(crate) fn ewf_settings(s: &Session) -> std::collections::BTreeMap<String, serde_json::Value> {
    sidecar_of(s).and_then(|(_, kp)| kp).map(|kp| kp.settings).unwrap_or_default()
}

/// The settings the header of the main file of an EWF project holds; `None` for a single sheet.
pub(crate) fn ewf_header(s: &Session) -> Option<kxkxp::file::ProjectHeader> {
    let p = s.project()?;
    let h = |k: &str| p.header(k).unwrap_or_default().trim().to_string();
    Some(kxkxp::file::ProjectHeader {
        norm: h("norm"),
        tag_format: h("bmk"),
        max_pages: h("pages").parse().unwrap_or(0),
        options: h("option").split_whitespace().map(str::to_string).collect(),
        hide: h("hide"),
    })
}

/// Writes the settings into the header, the lines that differ only; returns whether anything changed. The highest sheet
/// number 0 says nothing.
pub(crate) fn header_into(s: &mut Session, header: &kxkxp::file::ProjectHeader) -> bool {
    let Some(p) = s.project_mut() else { return false };
    let mut want = vec![("norm", header.norm.clone()), ("bmk", header.tag_format.clone()), ("option", header.options.join(" ")), ("hide", header.hide.clone())];
    if header.max_pages > 0 {
        want.push(("pages", header.max_pages.to_string()));
    }
    let differs: Vec<(&str, String)> = want.into_iter().filter(|(k, v)| p.header(k).unwrap_or_default().trim() != v.trim()).collect();
    if differs.is_empty() {
        return false;
    }
    if let Some(h) = p.main_mut().section_mut("HEADER") {
        for (k, v) in &differs {
            h.set(k, v);
        }
    }
    p.mark_modified();
    true
}

/// The runs of the check pipeline the sidecar keeps.
fn ewf_checks(s: &Session) -> CheckHistory {
    sidecar_of(s).and_then(|(_, kp)| kp).map(|kp| kp.checks).unwrap_or_default()
}

/// The own objects of a schematic without a project the sidecar keeps.
fn ewf_objects(s: &Session) -> String {
    sidecar_of(s).and_then(|(_, kp)| kp).map(|kp| kp.objects).unwrap_or_default()
}

/// The letter profile the sidecar keeps.
pub(crate) fn ewf_profile(s: &Session) -> String {
    sidecar_of(s).and_then(|(_, kp)| kp).map(|kp| kp.tag_profile).unwrap_or_default()
}

/// Makes the EWF project show the logo of the twin, or none when the twin has none.
pub(crate) fn logo_into(project: &Project, s: &mut Session) -> Option<Refusal> {
    let done = match project.logo().and_then(logo_of) {
        Some(logo) => s.set_logo(&logo),
        None if s.logo().is_some() => s.clear_logo(),
        None => return None,
    };
    done.err().map(|e| Refusal { sheet: None, edit: "logo".into(), error: EditError::Refused(e.to_string()) })
}

/// What the twin carries into the sidecar and the header of the EWF project.
pub(crate) struct Wide<'a> {
    pub texts: &'a [String; 3],
    pub attributes: Option<&'a [AttributeRec]>,
    pub levels: &'a Levels,
    pub received: Option<&'a ReceivedRec>,
    pub profile: &'a str,
    pub path: Option<&'a PathTags>,
    /// the sheets of the lists written as tables, by number
    pub tables: std::collections::BTreeMap<String, Vec<i64>>,
    /// the values of the project's own settings
    pub settings: &'a std::collections::BTreeMap<String, serde_json::Value>,
    /// the settings of the header
    pub header: Option<&'a kxkxp::file::ProjectHeader>,
    /// the runs of the check pipeline
    pub checks: &'a CheckHistory,
    /// the own objects of a schematic without a project, as project file text
    pub objects: &'a str,
}

impl<'a> Wide<'a> {
    pub fn of_project(p: &'a Project) -> Wide<'a> {
        Wide {
            texts: p.project_texts(),
            attributes: p.attributes(),
            levels: p.levels(),
            received: p.received(),
            profile: p.tag_profile(),
            path: p.path_settings(),
            tables: twin_tables(p),
            settings: p.settings(),
            header: p.header(),
            checks: p.checks(),
            objects: p.own_objects(),
        }
    }

    pub fn of_data(d: &'a kxkxp::file::ProjectFile, checks: &'a CheckHistory, objects: &'a str) -> Wide<'a> {
        Wide {
            texts: &d.texts,
            attributes: d.attributes.as_deref(),
            levels: &d.levels,
            received: d.received.as_ref(),
            profile: &d.tag_profile,
            path: d.path_tags.as_ref(),
            tables: tables_numbers(&d.sheets, &d.tables),
            settings: &d.settings,
            header: d.header.as_ref(),
            checks,
            objects,
        }
    }
}

/// What the EWF project gets besides its sheets: the sidecar to write and the kind of numbering for the header `bmk`.
pub(crate) struct SidecarWrite {
    pub path: PathBuf,
    /// `None` when only the header changes
    pub kp: Option<KProject>,
    pub mode: Option<&'static str>,
    /// the settings the header gets
    pub header: Option<kxkxp::file::ProjectHeader>,
}

impl SidecarWrite {
    /// Sets the header, before the project is saved.
    pub fn set_header(&self, s: &mut Session) {
        if let Some(h) = &self.header {
            header_into(s, h);
        }
        if let Some(mode) = self.mode {
            super::companions::set_mode(s, mode);
        }
    }

    /// Writes the sidecar, after the project is saved.
    pub fn save(&self) -> Result<(), String> {
        let Some(kp) = &self.kp else { return Ok(()) };
        kp.save(&self.path).map_err(|e| format!("Die Projektdatei liess sich nicht in {} schreiben: {e}", self.path.display()))
    }
}

/// The sidecar the EWF project gets for what the twin carries, when it differs from the one it has: the rows of the three
/// project texts are kept, with the text of the twin where that changed, then the attributes of the twin; the names of
/// plants and places, the letter profile and the settings of the path rule are the twin's. `s` still has the project texts
/// it had before the twin's were set.
pub(crate) fn sidecar_for(w: &Wide, s: &Session) -> Option<SidecarWrite> {
    let (path, existing) = sidecar_of(s)?;
    let blank = || blank_sidecar(&path);
    let mut kp = existing.clone().unwrap_or_else(blank);
    if let Some(rows) = w.attributes {
        let before = s.project_header();
        let mut header: Vec<Attribute> = kp.attributes.iter().filter(|a| matches!(a.target, Target::Header(_))).cloned().collect();
        if header.is_empty() {
            header = default_attributes(&before, &[], true).into_iter().filter(|a| matches!(a.target, Target::Header(_))).collect();
        }
        for a in header.iter_mut() {
            if let Target::Header(i) = a.target {
                if w.texts[i] != before[i] {
                    a.value = w.texts[i].clone();
                }
            }
        }
        let others = rows.iter().map(|r| Attribute {
            label: r.label.clone(),
            value: r.value.clone(),
            target: r.field.as_ref().map(|f| Target::Field { rect: f.rect, label: f.label.clone() }).unwrap_or_default(),
        });
        let new: Vec<Attribute> = header.into_iter().chain(others).collect();
        if !(kp.attributes.is_empty() && rows.is_empty()) {
            kp.attributes = new;
        }
    }
    (kp.anlagen, kp.functions, kp.locations) = (w.levels.plant_names.clone(), w.levels.plant_functions.clone(), w.levels.place_parents.clone());
    kp.received = received_of(w.received);
    kp.tag_profile = w.profile.to_string();
    kp.table_pages = w.tables.clone();
    kp.settings = w.settings.clone();
    kp.checks = w.checks.clone();
    kp.objects = w.objects.to_string();
    // the path rule is written where the EWF project does not already give the twin's state
    let mode_now = s.project().and_then(|p| p.header("bmk")).unwrap_or_default();
    if kxsdk::api::pathtags::ewf_settings(&mode_now, Some(&kp)).as_ref() != w.path {
        let rule = w.path.cloned().unwrap_or_default();
        kp.tag_rule = if w.path.is_some_and(|p| !p.off) { "pfad".into() } else { String::new() };
        (kp.tag_pattern, kp.tag_reorder, kp.tag_split_strips, kp.tag_cables_serial) = (rule.pattern.clone(), rule.reorder, rule.split_strips, rule.running_cables);
        kp.fixed_tags = rule.fixed.iter().map(|d| kxmodel::DeviceId::from_i64(*d)).collect();
    }
    // the header names the numbering kind as the path rule is on (by the pattern) or off
    let first = mode_now.trim().split('_').next().unwrap_or("");
    let mode = match w.path {
        Some(p) if !p.off => Some(if p.pattern.starts_with("{bk}") { "kbs" } else { "bks" }).filter(|m| *m != first),
        _ => kxmodel::pathtags::mode_pattern(&mode_now).map(|_| "knn"),
    };
    let write = !(existing.as_ref() == Some(&kp) || (existing.is_none() && kp == blank()));
    let header = w.header.filter(|h| ewf_header(s).as_ref() != Some(*h)).cloned();
    (write || mode.is_some() || header.is_some()).then(|| SidecarWrite { path, kp: write.then_some(kp), mode, header })
}

/// Who changed a value since the last sync, by the prints of the EWF side `e`, the twin `k` and the sync `was`.
#[derive(Debug, PartialEq, Eq)]
enum Change {
    Nothing,
    /// only the EWF project did
    Ewf,
    /// both did, differently
    Both,
}

fn changed(e: &str, k: &str, was: &str) -> Change {
    if e == k || was.is_empty() || e == was {
        Change::Nothing
    } else if k == was {
        Change::Ewf
    } else {
        Change::Both
    }
}

/// What [`take_changes`] did: the things taken over, and one German line per thing both sides changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct WideTaken {
    pub taken: Vec<String>,
    pub left: Vec<String>,
}

/// What reading the EWF project again takes over of the carried things: what the EWF project changed since the last sync
/// and the twin did not. The twin keeps its own where both changed.
pub(crate) fn take_changes(project: &mut Project, s: &mut Session, was: &WidePrints, ids: &IdMap) -> WideTaken {
    let mut out = WideTaken::default();
    let rows = ewf_attributes(s);
    match changed(&attributes_print(rows.as_deref()), &attributes_print(project.attributes()), &was.attributes) {
        Change::Ewf => {
            if let Some(rows) = rows {
                project.set_attributes(rows);
                out.taken.push("Attribute".into());
            }
        }
        Change::Both => out.left.push("Die Attribute des Projekts wurden in beiden Schemas geändert: KXS behält die eigenen.".into()),
        Change::Nothing => {}
    }
    let logo = s.logo();
    match changed(&logo_print(logo.as_ref()), &logo_print(project.logo().and_then(logo_of).as_ref()), &was.logo) {
        Change::Ewf => {
            project.set_logo(logo.as_ref().map(logo_rec));
            out.taken.push("Logo".into());
        }
        Change::Both => out.left.push("Das Logo wurde in beiden Schemas geändert: KXS behält das eigene.".into()),
        Change::Nothing => {}
    }
    let levels = ewf_levels(s);
    match changed(&print_json(&levels), &print_json(project.levels()), &was.levels) {
        Change::Ewf => {
            project.set_levels(levels);
            out.taken.push("Anlagen und Orte".into());
        }
        Change::Both => out.left.push("Die Namen der Anlagen und Orte wurden in beiden Schemas geändert: KXS behält die eigenen.".into()),
        Change::Nothing => {}
    }
    let received = ewf_received(s);
    match changed(&print_json(&received), &print_json(&project.received()), &was.received) {
        Change::Ewf => {
            project.set_received(received.unwrap_or_default());
            out.taken.push("Abgleich mit dem Projekt".into());
        }
        Change::Both => out.left.push("Der Abgleich mit dem Projekt wurde in beiden Schemas geändert: KXS behält den eigenen.".into()),
        Change::Nothing => {}
    }
    let profile = ewf_profile(s);
    match changed(&print_json(&profile), &print_json(&project.tag_profile()), &was.profile) {
        Change::Ewf => {
            project.set_tag_profile(&profile);
            out.taken.push("Buchstabenprofil".into());
        }
        Change::Both => out.left.push("Das Buchstabenprofil wurde in beiden Schemas geändert: KXS behält das eigene.".into()),
        Change::Nothing => {}
    }
    let path = super::companions::path_tags_of(s);
    match changed(&print_json(&path), &print_json(&project.path_settings()), &was.path) {
        Change::Ewf => {
            project.put_path_settings(path);
            out.taken.push("Kennzeichnung nach Pfad".into());
        }
        Change::Both => out.left.push("Die Regel der Kennzeichnung nach Pfad wurde in beiden Schemas geändert: KXS behält die eigene.".into()),
        Change::Nothing => {}
    }
    let tables = ewf_tables(s);
    match changed(&print_json(&tables), &print_json(&twin_tables(project)), &was.tables) {
        Change::Ewf => {
            let keys: Vec<String> = project.folder.data.project.tables.keys().cloned().collect();
            for key in keys.iter().filter(|k| !tables.contains_key(*k)) {
                project.set_table_sheets(key, &[]);
            }
            for (key, numbers) in &tables {
                let ids: Vec<kxmodel::SheetId> = numbers.iter().filter_map(|n| project.sheet_numbered(*n)).collect();
                project.set_table_sheets(key, &ids);
            }
            out.taken.push("Listenblätter".into());
        }
        Change::Both => out.left.push("Die Blätter der Listen wurden in beiden Schemas geändert: KXS behält die eigenen.".into()),
        Change::Nothing => {}
    }
    let settings = ewf_settings(s);
    match changed(&print_json(&settings), &print_json(project.settings()), &was.settings) {
        Change::Ewf => {
            project.put_settings(settings);
            out.taken.push("Einstellungen".into());
        }
        Change::Both => out.left.push("Die Einstellungen des Projekts wurden in beiden Schemas geändert: KXS behält die eigenen.".into()),
        Change::Nothing => {}
    }
    let checks = ewf_checks(s);
    match changed(&print_json(&checks), &print_json(project.checks()), &was.checks) {
        Change::Ewf => {
            project.set_checks(checks);
            out.taken.push("Prüfberichte".into());
        }
        Change::Both => out.left.push("Die Prüfberichte wurden in beiden Schemas geändert: KXS behält die eigenen.".into()),
        Change::Nothing => {}
    }
    let objects = ewf_objects(s);
    match changed(&print_of(objects.as_bytes()), &print_of(project.own_objects().as_bytes()), &was.objects) {
        Change::Ewf => {
            project.set_own_objects(objects);
            out.taken.push("Projektartikel und Datenpunkte".into());
        }
        Change::Both => out.left.push("Die Projektartikel und Datenpunkte wurden in beiden Schemas geändert: KXS behält die eigenen.".into()),
        Change::Nothing => {}
    }
    let header = ewf_header(s);
    match changed(&print_json(&header), &print_json(&project.header()), &was.header) {
        Change::Ewf => {
            project.set_header(header);
            out.taken.push("Projektkopf".into());
        }
        Change::Both => out.left.push("Der Projektkopf wurde in beiden Schemas geändert: KXS behält den eigenen.".into()),
        Change::Nothing => {}
    }
    let plc = ewf_plc(s, ids);
    match changed(&print_json(&plc), &print_json(&twin_plc(project)), &was.plc) {
        Change::Ewf => {
            put_plc(project, plc);
            out.taken.push("SPS-Daten".into());
        }
        Change::Both => out.left.push("Die SPS-Daten wurden in beiden Schemas geändert: KXS behält die eigenen.".into()),
        Change::Nothing => {}
    }
    out
}

/// Makes the PLC data of the twin `plc`: the record and the cards in their slots.
fn put_plc(project: &mut Project, (rec, seats): PlcState) {
    project.set_plc(rec.unwrap_or_default());
    let devs = project.devices();
    let want: Vec<(DeviceId, DeviceId, String)> = seats.into_iter().filter_map(|(card, carrier, slot)| Some((devs.device_of(card)?.id, devs.device_of(carrier)?.id, slot))).collect();
    for (card, ..) in project.seats() {
        if !want.iter().any(|(c, ..)| *c == card) {
            let _ = project.set_seat(card, None);
        }
    }
    for (card, carrier, slot) in &want {
        let _ = project.set_seat(*card, Some((*carrier, slot)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_taken_only_when_the_ewf_project_alone_changed_it() {
        assert_eq!(changed("b", "a", "a"), Change::Ewf);
        assert_eq!(changed("a", "b", "a"), Change::Nothing, "only the twin changed it");
        assert_eq!(changed("b", "c", "a"), Change::Both);
        assert_eq!(changed("a", "a", "x"), Change::Nothing, "the same on both sides");
        assert_eq!(changed("b", "a", ""), Change::Nothing, "a link that knew nothing of it");
    }

    #[test]
    fn logos_and_records_go_to_the_file_and_back() {
        let text = Logo::Text(TextLogo { lines: vec!["Muster AG".into()], size: 20.0, bold: true });
        assert!(logo_of(&logo_rec(&text)).is_some_and(|l| l.same(&text)));
        let mut r = kxewf::raw::Record::new("Ext 2");
        r.lines.push(kxewf::raw::Line::new("symbol A"));
        let drawing = Logo::Drawing(r);
        assert!(logo_of(&logo_rec(&drawing)).is_some_and(|l| l.same(&drawing)));
        assert!(logo_of(&LogoRec::Drawing { ewf: "kein Record".into() }).is_none());
        assert!(logo_of(&LogoRec::Picture { png: "kein PNG".into() }).is_none());
        assert_ne!(logo_print(Some(&text)), logo_print(Some(&drawing)));
        assert_ne!(logo_print(Some(&text)), logo_print(None));
    }
}
