//! Generating the whole project: every plant that is complete is drawn, every plant that was drawn before is drawn
//! again next to the planner's hand work, and every plant that still lacks something is named with what it lacks.

use super::generate::Generated;
use crate::plant::principle::catalog_dir;
use crate::workspace::{Document, Workspace};
use kxproject::derive::MissingKind;
use kxproject::ObjectId;
use kxsdk::api::plant::sheet_plan::natural_key;
use serde::Serialize;

/// How far a plant is.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlantState {
    /// entered, but the model still lacks something
    Entered,
    /// nothing is lacking, nothing is drawn yet
    Complete,
    /// drawn by the generator
    Generated,
    Released,
}

/// One plant for the state list.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PlantRow {
    pub plant: ObjectId,
    pub code: String,
    pub name: String,
    pub state: PlantState,
    /// how many things the model still lacks for drawing (type and parameters)
    pub lacking: usize,
    /// how many parts of it the generator drew
    pub parts: usize,
}

/// What happened to one plant in a run.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PlantRun {
    pub code: String,
    pub state: PlantState,
    /// drawn (first time) or compared and drawn again
    pub done: Option<Generated>,
    /// why nothing was drawn
    pub left: Option<String>,
}

/// What generating the project did.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct ProjectRun {
    pub plants: Vec<PlantRun>,
    pub overviews: Vec<i64>,
    pub findings: Vec<String>,
}

impl Document {
    /// The plants of the project in the order of their codes, with how far each one is.
    pub fn engineering_plant_states(&self) -> Vec<PlantRow> {
        let Some(p) = self.objects_project() else { return Vec::new() };
        let cat = kxcatalog::store::company(&catalog_dir());
        let recorded = self.kloxy.as_ref().and_then(|k| k.generated());
        let mut rows: Vec<PlantRow> = p
            .objects()
            .plants
            .iter()
            .filter(|(_, plant)| plant.belongs_to(self.project.as_ref().map(|link| link.schematic)))
            .map(|(id, plant)| {
                let aggregates = p.aggregates_of_plant(&plant.code);
                let owner = ObjectId::from(id).code();
                let parts = recorded
                    .as_ref()
                    .map_or(0, |r| r.parts.iter().filter(|part| ObjectId::from_code(&part.aggregate).is_some_and(|a| aggregates.contains(&a) || (part.plant == owner && p.get(a).is_none()))).count());
                // only a missing type or parameter stops the drawing; the rest (article, station, protection) stays in the list of what is missing
                let lacking = p.missing(&cat, id).iter().filter(|m| matches!(m.kind, MissingKind::Type | MissingKind::Parameter)).count();
                let state = if parts > 0 {
                    let release = self.kloxy.as_ref().and_then(|k| k.generated()).and_then(|g| g.released.get(&ObjectId::from(id).code()));
                    if release.is_some_and(|r| self.release_key(&plant.code).as_ref() == Some(r)) {
                        PlantState::Released
                    } else {
                        PlantState::Generated
                    }
                } else if lacking > 0 {
                    PlantState::Entered
                } else {
                    PlantState::Complete
                };
                PlantRow { plant: ObjectId::from(id), code: plant.code.clone(), name: plant.name.clone(), state, lacking, parts }
            })
            .collect();
        rows.sort_by_key(|r| natural_key(&r.code));
        rows
    }
}

impl Workspace {
    /// Draws every complete plant, draws the plants drawn before again, and names the plants that still lack something.
    /// A plant that cannot be drawn does not stop the others.
    pub fn engineering_generate_project(&mut self) -> Result<ProjectRun, String> {
        if !self.doc.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        self.doc.proposal.project_guard()?;
        let mark = self.doc.step_mark();
        let mut run = ProjectRun::default();
        let segments: Vec<_> = self
            .doc
            .objects_project()
            .map(|p| {
                p.objects()
                    .bus_segments
                    .iter()
                    .filter(|(_, s)| !matches!(s.kind, kxproject::BusKind::Knx | kxproject::BusKind::ModbusTcp | kxproject::BusKind::BacnetIp | kxproject::BusKind::Ethernet))
                    .map(|(id, _)| ObjectId::BusSegment(id))
                    .collect()
            })
            .unwrap_or_default();
        for id in segments {
            if let Err(e) = self.doc.engineering_bus_assign(id) {
                run.findings.push(e);
            }
        }
        for row in self.doc.engineering_plant_states() {
            let result = match row.state {
                PlantState::Entered => Err(format!("{} Angaben fehlen noch", row.lacking)),
                PlantState::Complete => self.engineering_generate(&row.code),
                PlantState::Generated => self.engineering_regenerate(&row.code),
                PlantState::Released => Err("Freigegebene Anlage bleibt unverändert.".into()),
            };
            run.plants.push(match result {
                Ok(g) => PlantRun { code: row.code, state: row.state, done: Some(g), left: None },
                Err(e) => PlantRun { code: row.code, state: row.state, done: None, left: Some(e) },
            });
        }
        if let Err(e) = self.generate_overviews(&mut run) {
            self.take_back_since(mark);
            return Err(e);
        }
        self.doc.group_engineering_steps(mark);
        Ok(run)
    }
}

impl Document {
    /// Compare the original circuit sheets retained in a project with the generated equipment.
    /// Exclude covers, list sheets and bus overviews. Keep both directions of each deviation.
    pub fn engineering_comparison(&mut self) -> Result<Vec<String>, String> {
        use std::collections::{BTreeMap, BTreeSet};
        let mut generated = BTreeSet::new();
        let mut overview = BTreeSet::new();
        let mut owners = BTreeMap::new();
        if let Some(p) = self.objects_project() {
            for (_, plant) in p.objects().plants.iter().filter(|(_, plant)| plant.belongs_to(self.project.as_ref().map(|link| link.schematic))) {
                for id in p.aggregates_of_plant(&plant.code) {
                    owners.insert(id.code(), plant.code.clone());
                }
            }
        }
        let mut codes = BTreeMap::new();
        if let Some(k) = self.kloxy.as_ref() {
            if let Some(g) = k.generated() {
                generated.extend(g.sheets.iter().copied());
                overview.extend(g.views.iter().map(|p| p.sheet));
                for part in &g.parts {
                    if let Some(code) = owners.get(&part.aggregate) {
                        codes.insert(part.sheet, code.clone());
                    }
                }
            }
        }
        let mut counts = BTreeMap::<(String, String), [usize; 2]>::new();
        let potentials = self.potentials()?;
        let mut wiring = Wiring::default();
        let mut sources = BTreeSet::new();
        let mut drawings = BTreeSet::new();
        for page in self.page_nums() {
            if !self.have_page(page) {
                return Err(format!("Blatt {page} kann nicht gelesen werden."));
            }
            let Some(id) = self.kloxy.as_ref().and_then(|k| k.sheet_numbered(page)).map(|id| id.as_u32()) else { continue };
            if overview.contains(&id) || self.is_principle_sheet(page) {
                continue;
            }
            let new = generated.contains(&id);
            let code = codes.get(&id).cloned().unwrap_or_else(|| kxmodel::plant::plant_key(&self.plant_and_place(page).0));
            if code.is_empty() {
                continue;
            }
            let m = self.model(page).ok_or_else(|| format!("Blatt {page} fehlt."))?;
            for d in m.devices.iter().chain(&m.locked_devices) {
                if d.class.is_reference() {
                    continue;
                }
                if new {
                    drawings.insert(code.clone());
                } else {
                    sources.insert(code.clone());
                }
                let tag = d.tag();
                for pin in &d.pins {
                    let net = potentials.graphs.get(&page).and_then(|g| g.net_of_obj.get(&pin.id)).and_then(|index| potentials.of_net.get(&(page, *index))).copied();
                    wiring.add(&code, new, net, tag.trim(), pin.name.trim());
                }
                let item = format!("{} · {}", d.symbol_name, if d.article.is_empty() { "ohne Artikel" } else { &d.article });
                counts.entry((code.clone(), item)).or_default()[usize::from(new)] += 1;
            }
        }
        let mut report = Vec::new();
        for code in sources.union(&drawings) {
            if !sources.contains(code) {
                report.push(format!("{code} · kein manuell gezeichnetes Vergleichsblatt."));
                continue;
            }
            if !drawings.contains(code) {
                report.push(format!("{code} · keine generierten Geräte. Abdeckung und Modell prüfen."));
                continue;
            }
            let start = report.len();
            for ((owner, item), [old, new]) in counts.iter().filter(|((owner, _), _)| owner == code) {
                if old != new {
                    report.push(format!(
                        "{owner} · {item} · manuell {old}, generiert {new} · {}",
                        if old > new { "im Baustein fehlend oder abweichender Artikel" } else { "zusätzlich im Baustein oder abweichender Artikel" }
                    ));
                }
            }
            wiring.compare(code, &mut report);
            if report.len() == start {
                report.push(format!("{code} · gleiche Symbol- und Artikelmengen sowie gleiche Anschlussgruppen innerhalb der Anlage."));
            }
        }
        Ok(report)
    }
}

/// Compare multisets of endpoints independently of sheet numbers, element ids and wire routes.
/// Potential ids are local to the open document and never form part of a comparison key.
#[derive(Default)]
struct Wiring {
    plants: std::collections::BTreeMap<String, [Connections; 2]>,
}
#[derive(Default)]
struct Connections {
    nets: std::collections::BTreeMap<usize, Vec<(String, String)>>,
    free: Vec<(String, String)>,
    unknown: usize,
}
impl Wiring {
    fn add(&mut self, plant: &str, generated: bool, net: Option<usize>, tag: &str, pin: &str) {
        let side = &mut self.plants.entry(plant.into()).or_default()[usize::from(generated)];
        if tag.is_empty() || pin.is_empty() {
            side.unknown += 1;
            return;
        }
        let endpoint = (tag.to_owned(), pin.to_owned());
        match net {
            Some(id) => side.nets.entry(id).or_default().push(endpoint),
            None => side.free.push(endpoint),
        }
    }

    fn compare(&mut self, plant: &str, report: &mut Vec<String>) {
        let Some(sides) = self.plants.remove(plant) else { return };
        let mut counts = std::collections::BTreeMap::new();
        for (i, side) in sides.into_iter().enumerate() {
            if side.unknown > 0 {
                let source = if i == 0 { "manuell" } else { "generiert" };
                report.push(format!("{plant} · {source} · {} Anschlüsse ohne Kennzeichen oder Anschlussname nicht vergleichbar.", side.unknown));
            }
            for (connected, mut net) in side.nets.into_values().map(|net| (true, net)).chain(side.free.into_iter().map(|p| (false, vec![p]))) {
                net.sort();
                counts.entry((connected, net)).or_insert([0usize; 2])[i] += 1;
            }
        }
        for ((connected, net), [old, new]) in counts {
            if old == new {
                continue;
            }
            let pins = net.into_iter().map(|(tag, pin)| format!("{tag}/{pin}")).collect::<Vec<_>>().join(" ↔ ");
            let kind = if connected { "Anschlussgruppe" } else { "Freier Anschluss" };
            report.push(format!("{plant} · {kind} {pins} · manuell {old}, generiert {new}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Wiring;
    #[test]
    fn comparison_ignores_net_ids_and_order_but_finds_crossed_wires() {
        for crossed in [false, true] {
            let mut w = Wiring::default();
            for (n, source, target) in [(1, "1", "A"), (2, "2", "B")] {
                w.add("H", false, Some(n), "X", source);
                w.add("H", false, Some(n), "Y", target);
                w.add("H", true, Some(n + 10), "Y", target);
                w.add("H", true, Some(if crossed { 13 - n } else { n + 10 }), "X", source);
            }
            let mut report = vec![];
            w.compare("H", &mut report);
            assert_eq!(report.len(), if crossed { 4 } else { 0 });
        }
    }
}
