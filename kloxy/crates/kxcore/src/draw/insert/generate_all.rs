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
    pub review: Vec<GenerationIssue>,
}

/// A follow-up for both the planner and an agent. References use project IDs,
/// with the sheet number of the actual placement rather than a planned position.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct GenerationIssue {
    pub kind: &'static str,
    pub object: ObjectId,
    pub part: String,
    pub sheet: Option<i64>,
    pub message: String,
    pub needs_review: bool,
}

/// What generating the project did.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct ProjectRun {
    pub plants: Vec<PlantRun>,
    pub overviews: Vec<i64>,
    pub findings: Vec<String>,
    /// Current model findings are independent of what this run changed.
    pub bus: Vec<kxproject::bus::BusFinding>,
}

impl Document {
    /// Review the model and the actual outcome separately. A skipped part is
    /// still visible even if other parts of the same plant were generated.
    pub fn generation_review(&self, plant: ObjectId, code: &str, done: Option<&Generated>) -> Vec<GenerationIssue> {
        use kxsdk::api::plant::regenerate::Do;
        let mut issues = Vec::new();
        let mut add = |kind, object, part: &str, sheet, message, needs_review| issues.push(GenerationIssue { kind, object, part: part.into(), sheet, message, needs_review });
        match self.engineering_missing(plant) {
            Ok(rows) => {
                for row in rows {
                    add("missing", row.object, "", None, row.text, true);
                }
            }
            Err(e) => add("model", plant, "", None, e, true),
        }
        match self.engineering_sheet_plan() {
            Ok(plan) => {
                for u in plan.unplaced.into_iter().filter(|u| u.tag.split_once('.').is_some_and(|(owner, _)| owner == code)) {
                    add("unplaced", u.aggregate, "", None, format!("{} · {}. Baustein und Blattzuordnung prüfen.", u.tag, u.why), true);
                }
            }
            Err(e) => add("plan", plant, "", None, e, true),
        }
        if let Some(g) = done {
            for gap in &g.gaps {
                add("placeholder", gap.aggregate, &gap.part, None, format!("{} · {}", gap.field, gap.why), true);
            }
            for text in &g.skipped {
                add("skipped", plant, "", None, text.clone(), true);
            }
            for text in &g.unassigned {
                add("channel", plant, "", None, text.clone(), true);
            }
            if g.unassigned.is_empty() {
                if let Err(message) = self.release_channels(code) {
                    add("channel", plant, "", None, message, true);
                }
            }
            for a in &g.actions {
                let (kind, message, review) = match a.what {
                    Do::Conflict => ("conflict", "Vorlage und Zeichnung geändert. Beide Stände vergleichen.", true),
                    Do::KeepAskedAway => ("removed", "Im Modell entfernt. Handänderung vor dem Löschen prüfen.", true),
                    Do::StaysDeleted => ("deleted", "Von Hand gelöscht. Fehlendes Teil prüfen.", true),
                    Do::KeepHandChange => ("preserved", "Handänderung beibehalten.", false),
                    _ => continue,
                };
                let sheet = self.kloxy.as_ref().and_then(|k| {
                    let rec = k.generated()?.parts.iter().find(|p| p.aggregate == a.aggregate.code() && p.typical == a.typical && p.part == a.part)?;
                    self.page_nums().into_iter().find(|n| k.sheet_numbered(*n).is_some_and(|s| s.as_u32() == rec.sheet))
                });
                add(kind, a.aggregate, &a.part, sheet, message.into(), review);
            }
        }
        issues
    }

    /// The plants of the project in the order of their codes, with how far each one is.
    pub fn engineering_plant_states(&self) -> Vec<PlantRow> {
        let Some(p) = self.objects_project() else { return Vec::new() };
        let cat = kxcatalog::store::company(&catalog_dir());
        let recorded = self.kloxy.as_ref().and_then(|k| k.generated());
        let mut counts = std::collections::BTreeMap::new();
        if let Some(rec) = recorded {
            for part in &rec.parts {
                if let Some(ObjectId::Aggregate(id)) = ObjectId::from_code(&part.aggregate) {
                    let owner = p.objects().aggregates.get(id).map(|a| ObjectId::Plant(a.plant).code());
                    *counts.entry(owner.as_deref().unwrap_or(&part.plant).to_owned()).or_insert(0usize) += 1;
                }
            }
        }
        let mut rows: Vec<PlantRow> = p
            .objects()
            .plants
            .iter()
            .filter(|(_, plant)| self.generation_scope(&p, plant))
            .map(|(id, plant)| {
                let owner = ObjectId::from(id).code();
                let parts = counts.get(&owner).copied().unwrap_or_default();
                // only a missing type or parameter stops the drawing; the rest (article, station, protection) stays in the list of what is missing
                let lacking = p.missing(&cat, id).iter().filter(|m| matches!(m.kind, MissingKind::Type | MissingKind::Parameter)).count();
                let state = if parts > 0 {
                    PlantState::Generated
                } else if lacking > 0 {
                    PlantState::Entered
                } else {
                    PlantState::Complete
                };
                let mut row = PlantRow { plant: ObjectId::from(id), code: plant.code.clone(), name: plant.name.clone(), state, lacking, parts };
                if let Some(saved) = recorded.and_then(|g| g.released.get(&owner)) {
                    if self.checked_release_key(&row, !saved.starts_with("plant-v1-")).as_ref().ok() == Some(saved) {
                        row.state = PlantState::Released;
                    }
                }
                row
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
        let rows = self.doc.engineering_plant_states();
        let mut batch = super::GenerationBatch::default();
        batch.pending.extend(rows.iter().filter(|r| matches!(r.state, PlantState::Complete | PlantState::Generated)).map(|r| r.code.clone()));
        for row in rows {
            batch.pending.remove(&row.code);
            let result = match row.state {
                PlantState::Entered => Err(format!("{} Angaben fehlen noch", row.lacking)),
                PlantState::Complete => self.generate_run(&row.code, false, &mut batch),
                PlantState::Generated => self.generate_run(&row.code, true, &mut batch),
                PlantState::Released => Err("Freigegebene Anlage bleibt unverändert.".into()),
            };
            let mut review = if row.state == PlantState::Released { vec![] } else { self.doc.generation_review(row.plant, &row.code, result.as_ref().ok()) };
            if let Err(message) = &result {
                if row.state != PlantState::Released {
                    review.push(GenerationIssue { kind: "not_generated", object: row.plant, part: String::new(), sheet: None, message: message.clone(), needs_review: true });
                }
            }
            let (done, left) = match result {
                Ok(g) => (Some(g), None),
                Err(e) => (None, Some(e)),
            };
            run.plants.push(PlantRun { code: row.code, state: row.state, done, left, review });
        }
        if let Err(e) = self.generate_overviews(&mut run) {
            self.take_back_since(mark);
            return Err(e);
        }
        match self.doc.engineering_bus_check() {
            Ok(rows) => run.bus = rows,
            Err(e) => run.findings.push(e),
        }
        // Record the final state after drawing, assignment and overview changes.
        let states: std::collections::BTreeMap<_, _> = self.doc.engineering_plant_states().into_iter().map(|r| (r.code, r.state)).collect();
        for plant in &mut run.plants {
            if let Some(state) = states.get(&plant.code) {
                plant.state = *state;
            }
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
        let mut planned = BTreeSet::new();
        if let Some(p) = self.objects_project() {
            for (id, plant) in p.objects().plants.iter().filter(|(_, plant)| plant.belongs_to(self.project.as_ref().map(|link| link.schematic))) {
                planned.insert(plant.code.clone());
                for (a, _) in p.objects().aggregates.iter().filter(|(_, a)| a.plant == id) {
                    owners.insert(ObjectId::Aggregate(a).code(), plant.code.clone());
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
        let mut counts = BTreeMap::<(String, String), [Vec<String>; 2]>::new();
        let mut pages = BTreeMap::<String, [BTreeSet<i64>; 2]>::new();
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
                pages.entry(code.clone()).or_default()[usize::from(new)].insert(page);
                let tag = d.tag();
                for pin in &d.pins {
                    let net = potentials.graphs.get(&page).and_then(|g| g.net_of_obj.get(&pin.id)).and_then(|index| potentials.of_net.get(&(page, *index))).copied();
                    wiring.add(&code, new, net, tag.trim(), pin.name.trim(), page);
                }
                let item = format!("{} · {}", d.symbol_name, if d.article.is_empty() { "ohne Artikel" } else { &d.article });
                counts.entry((code.clone(), item)).or_default()[usize::from(new)].push(format!("{tag} (Blatt {page}, Element {})", d.id.as_u32()));
            }
        }
        let mut report = Vec::new();
        for code in &planned {
            if !sources.contains(code) && !drawings.contains(code) {
                report.push(format!("{code} · keine vergleichbaren Geräte auf manuellen oder generierten Blättern."));
            }
        }
        for code in sources.union(&drawings) {
            let locations = |index: usize| pages[code][index].iter().map(i64::to_string).collect::<Vec<_>>().join(", ");
            report.push(format!("{code} · Vergleich · manuelle Blätter [{}], generierte Blätter [{}]", locations(0), locations(1)));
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
                if old.len() != new.len() {
                    report.push(format!(
                        "{owner} · {item} · manuell {} [{}], generiert {} [{}] · {}",
                        old.len(),
                        old.join(", "),
                        new.len(),
                        new.join(", "),
                        if old.len() > new.len() { "im Baustein fehlend oder abweichender Artikel" } else { "zusätzlich im Baustein oder abweichender Artikel" }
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
    pages: std::collections::BTreeMap<(String, String), std::collections::BTreeSet<i64>>,
}
impl Wiring {
    fn add(&mut self, plant: &str, generated: bool, net: Option<usize>, tag: &str, pin: &str, page: i64) {
        let side = &mut self.plants.entry(plant.into()).or_default()[usize::from(generated)];
        if tag.is_empty() || pin.is_empty() {
            side.unknown += 1;
            return;
        }
        let endpoint = (tag.to_owned(), pin.to_owned());
        side.pages.entry(endpoint.clone()).or_default().insert(page);
        match net {
            Some(id) => side.nets.entry(id).or_default().push(endpoint),
            None => side.free.push(endpoint),
        }
    }

    fn compare(&mut self, plant: &str, report: &mut Vec<String>) {
        let Some(mut sides) = self.plants.remove(plant) else { return };
        let mut counts = std::collections::BTreeMap::new();
        for (i, side) in sides.iter_mut().enumerate() {
            if side.unknown > 0 {
                let source = if i == 0 { "manuell" } else { "generiert" };
                report.push(format!("{plant} · {source} · {} Anschlüsse ohne Kennzeichen oder Anschlussname nicht vergleichbar.", side.unknown));
            }
            for (connected, mut net) in std::mem::take(&mut side.nets).into_values().map(|net| (true, net)).chain(std::mem::take(&mut side.free).into_iter().map(|p| (false, vec![p]))) {
                net.sort();
                counts.entry((connected, net)).or_insert([0usize; 2])[i] += 1;
            }
        }
        for ((connected, net), [old, new]) in counts {
            if old == new {
                continue;
            }
            let locations = sides
                .each_ref()
                .map(|side| net.iter().filter_map(|ep| side.pages.get(ep)).flatten().collect::<std::collections::BTreeSet<_>>().into_iter().map(i64::to_string).collect::<Vec<_>>().join(", "));
            let pins = net.into_iter().map(|(tag, pin)| format!("{tag}/{pin}")).collect::<Vec<_>>().join(" ↔ ");
            let kind = if connected { "Anschlussgruppe" } else { "Freier Anschluss" };
            report.push(format!("{plant} · {kind} {pins} · manuell {old}, generiert {new} · Anschlüsse auf Blättern manuell [{}], generiert [{}]", locations[0], locations[1]));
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
                w.add("H", false, Some(n), "X", source, 102);
                w.add("H", false, Some(n), "Y", target, 102);
                w.add("H", true, Some(n + 10), "Y", target, 202);
                w.add("H", true, Some(if crossed { 13 - n } else { n + 10 }), "X", source, 202);
            }
            let mut report = vec![];
            w.compare("H", &mut report);
            assert_eq!(report.len(), if crossed { 4 } else { 0 });
            assert!(report.iter().all(|m| m.contains("[102]") && m.contains("[202]")));
        }
    }
}
