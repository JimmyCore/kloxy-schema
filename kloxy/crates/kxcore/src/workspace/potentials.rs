//! Potentials of the open project on either store, and the tag a message names a placement by.

use super::Document;
use kxmodel::connections::{self, Finding, PageMarks, Sources, Unpaired};
use kxmodel::edit::{Book, EditError, RegisterEdit};
use kxmodel::graph::{key, PageGraph};
use kxmodel::wirelist::color_name;
use kxmodel::{CableId, Core, CoreColor, Known, Origin, PlacementFacts, PlacementId, Potentials, Role, ShapeKind};
use std::sync::Arc;

/// One core colour to set: `colour` for core `core` of `cable`, `None` takes a chosen colour off.
#[derive(Clone, Debug, PartialEq)]
pub struct CoreColourSet {
    pub cable: CableId,
    pub core: String,
    pub colour: Option<CoreColor>,
}

impl Document {
    /// The page nets of all sheets joined to potentials, on either store. Principle diagrams have no nets. An EWF project
    /// caches them per state; a kloxy project once per change counter.
    pub fn potentials(&mut self) -> Result<Arc<Potentials>, String> {
        if let Some(s) = self.session.as_mut() {
            return s.potentials().map_err(|e| format!("Potentiale konnten nicht berechnet werden: {e}"));
        }
        if self.kloxy.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        if let Some((gen, pot)) = &self.chk.potentials {
            if *gen == self.gen {
                return Ok(pot.clone());
            }
        }
        let k = self.kloxy.as_ref().ok_or("Kein Schema geöffnet.")?;
        let mut pages = Vec::new();
        let mut facts = std::collections::HashMap::new();
        for num in self.page_nums() {
            let (Some(id), Some(sheet)) = (self.sheet_id(num), self.model(num)) else { continue };
            let graph = match (self.is_principle_sheet(num), k.wire_geometry(id)) {
                (false, Some(mut g)) => {
                    g.build_nets();
                    g
                }
                _ => PageGraph::default(),
            };
            pages.push((num, Arc::new(graph)));
            facts.extend(PlacementFacts::of_sheet(&sheet));
        }
        let pot = Arc::new(Potentials::build(&pages, facts));
        self.chk.potentials = Some((self.gen, pot.clone()));
        Ok(pot)
    }

    /// The symbols and texts of every placement of the project, on either store.
    pub fn sym_texts(&self) -> Arc<kxmodel::symtexts::SymTexts> {
        if let Some(s) = &self.session {
            return s.sym_texts();
        }
        let sheets: Vec<(i64, Arc<kxmodel::Sheet>)> = self.page_nums().into_iter().filter_map(|n| self.model(n).map(|m| (n, m))).collect();
        Arc::new(kxmodel::symtexts::SymTexts::of_sheets(sheets.iter().map(|(n, m)| (*n, m.as_ref()))))
    }

    /// The channel texts of the project (data point text of every I/O box against the device wired to it), on either store.
    /// An EWF project caches it per state; a kloxy project once per change counter, read by the AKS rule of the company.
    pub fn chan_report(&mut self) -> Result<Arc<kxmodel::chantext::ChanReport>, String> {
        if let Some(s) = self.session.as_mut() {
            return s.channel_report().map_err(|e| format!("Potentiale konnten nicht berechnet werden: {e}"));
        }
        if let Some((gen, report)) = &self.chk.chan {
            if *gen == self.gen {
                return Ok(report.clone());
            }
        }
        let pot = self.potentials()?;
        let texts = self.sym_texts();
        let devices = self.devices();
        let tag_of = |s: PlacementId, page: i64| self.tag_of(s, page);
        let place_of = |s: PlacementId| devices.placement(s).map(|p| p.location.clone()).filter(|l| !l.is_empty());
        let report = Arc::new(kxmodel::chantext::channel_report(
            &kxmodel::chantext::ChanSources { pot: &pot, syms: &texts, tag_of: &tag_of, place_of: &place_of },
            &crate::base::settings::CHANNELS_AKS.value().rule(),
        ));
        self.chk.chan = Some((self.gen, report.clone()));
        Ok(report)
    }

    /// The data points of the project (every device wired to a channel of a controller), on either store. `patterns`: names or
    /// tags of the controllers.
    pub fn data_points(&mut self, patterns: &[String]) -> Result<Vec<kxmodel::datapoints::DataPoint>, String> {
        use kxmodel::datapoints::{column_titles, data_points, DataSources, PageData};
        if let Some(s) = self.session.as_mut() {
            return s.data_points(patterns).map_err(|e| format!("Potentiale konnten nicht berechnet werden: {e}"));
        }
        let pot = self.potentials()?;
        let devices = self.devices();
        let tag_of = |s: PlacementId, page: i64| self.tag_of(s, page);
        let page = |num: i64| {
            let head = self.page_head(num);
            let columns = match (self.model(num), self.header(num)) {
                (Some(m), Some(h)) => column_titles(&m, &h),
                _ => Vec::new(),
            };
            PageData { plant: head.plant, place: head.place, title: head.title, columns }
        };
        Ok(data_points(&DataSources { pot: &pot, devices: &devices, tag_of: &tag_of, page: &page }, patterns))
    }

    /// The connection check over all sheets, on either store: open ends, branches without a junction, bridged contacts,
    /// overlapping wires, interruption points without counterpart, unconnected pins.
    pub fn connection_findings(&mut self) -> Result<Vec<Finding>, String> {
        let mut out = self.wire_findings()?;
        out.extend(self.core_findings());
        out.extend(self.colour_findings());
        Ok(out)
    }

    /// The connection check of the wires, without the cores.
    fn wire_findings(&mut self) -> Result<Vec<Finding>, String> {
        if let Some(s) = self.session.as_mut() {
            return s.check_connections().map_err(|e| format!("Prüfung fehlgeschlagen: {e}"));
        }
        let pot = self.potentials()?;
        let mut pages = Vec::new();
        for num in self.page_nums() {
            let (Some(sheet), Some(g)) = (self.model(num), pot.graphs.get(&num)) else { continue };
            if self.is_principle_sheet(num) {
                continue;
            }
            let lines = sheet.shapes.iter().filter(|s| s.kind == ShapeKind::Line).filter_map(|s| s.ends).map(|(a, b)| (key(a), key(b)));
            let from_before = sheet.devices.iter().filter(|d| d.role == Role::LinkedPart && d.family.as_str().eq_ignore_ascii_case("Abb_prv")).filter_map(|d| d.placement).collect();
            pages.push((num, Arc::new(connections::page_check(num, g, &PageMarks::new(g, lines, from_before)))));
        }
        let devices = self.devices();
        let place_of = |id: PlacementId| {
            let p = devices.placement(id)?;
            Some(Unpaired { page: p.page, name: p.pins.first().cloned().unwrap_or_default(), objs: self.locate_symbol(p.page, id) })
        };
        let tag_of = |p: PlacementId, page: i64| self.tag_of(p, page);
        Ok(connections::check(&pot, &Sources { pages, tag_of: &tag_of, place_of: &place_of }))
    }

    /// All cable cores of the project with colour, ends and potential, on either store. `overrides`: colours set by hand,
    /// by "cable:core". Empty without a project.
    pub fn cable_cores(&mut self, overrides: &std::collections::HashMap<String, String>) -> Vec<kxmodel::wirelist::CableCore> {
        if !self.has_project() {
            return vec![];
        }
        let Ok(pot) = self.potentials() else { return vec![] };
        kxmodel::wirelist::cable_cores(&pot, &self.devices(), &|p, page| self.tag_of(p, page), overrides)
    }

    /// The core colours a person chose, by "cable:core": an EWF project keeps them next to the project, a kloxy project in
    /// the cores of its cables.
    pub fn core_overrides(&self) -> std::collections::HashMap<String, String> {
        let mut out = kxsdk::project::sidecar::core_overrides(self.kp.as_ref());
        if self.session.is_none() && self.kloxy.is_some() {
            let devices = self.devices();
            for cable in devices.cables() {
                for core in &cable.cores {
                    if let Some(c) = core.color.as_ref().filter(|c| matches!(c.origin, Origin::Set | Origin::Stored)) {
                        out.insert(core_key(&cable.tag, &core.name), color_name(c.value).to_string());
                    }
                }
            }
        }
        out
    }

    /// Sets the colour of core `core` of a cable, or takes the choice off with `None`; one undo step. Gives whether it
    /// changed anything. A kloxy project keeps the colour in the core of the cable, an EWF project next to the project.
    pub fn set_core_colour(&mut self, page: i64, cable: CableId, core: &str, colour: Option<CoreColor>) -> Result<bool, EditError> {
        self.set_core_colours(page, &[CoreColourSet { cable, core: core.to_string(), colour }]).map(|n| n > 0)
    }

    /// [`Document::set_core_colour`] for several cores as one undo step; gives how many changed.
    pub fn set_core_colours(&mut self, page: i64, sets: &[CoreColourSet]) -> Result<usize, EditError> {
        if self.session.is_none() {
            let (edits, changed) = self.kloxy_core_edits(sets)?;
            if edits.is_empty() {
                return Ok(0);
            }
            return self
                .edit_kloxy(page, false, |k| {
                    for e in &edits {
                        k.apply_register(e)?;
                    }
                    Ok(())
                })
                .map(|_| changed);
        }
        let devices = self.devices();
        let mut changes = Vec::new();
        for set in sets {
            let core = set.core.trim();
            if core.is_empty() {
                return Err(EditError::Refused("Die Ader braucht einen Namen.".into()));
            }
            let c = devices.cable(set.cable).ok_or_else(|| EditError::Refused("Dieses Kabel gibt es nicht (mehr).".into()))?;
            let key = core_key(&c.tag, core);
            let want = set.colour.map(|c| color_name(c).to_string());
            if self.kp.as_ref().and_then(|k| k.core_colors.get(&key)) != want.as_ref() {
                changes.push((key, want));
            }
        }
        if changes.is_empty() {
            return Ok(0);
        }
        self.checkpoint();
        self.mark_side();
        let kp = self.ensure_kp().ok_or_else(|| EditError::Refused("Das gibt es nur in einem Schema, nicht im Einzelblatt.".into()))?;
        let changed = changes.len();
        for (key, want) in changes {
            match want {
                Some(w) => kp.core_colors.insert(key, w),
                None => kp.core_colors.remove(&key),
            };
        }
        self.kp_changed();
        Ok(changed)
    }

    /// The register edits that give the cores of a kloxy project the colours of `sets`, and how many cores change.
    pub(crate) fn kloxy_core_edits(&self, sets: &[CoreColourSet]) -> Result<(Vec<RegisterEdit>, usize), EditError> {
        let devices = self.devices();
        let mut by_cable: Vec<(CableId, Vec<Core>)> = Vec::new();
        let mut changed = 0;
        for set in sets {
            let core = set.core.trim();
            if core.is_empty() {
                return Err(EditError::Refused("Die Ader braucht einen Namen.".into()));
            }
            let c = devices.cable(set.cable).ok_or_else(|| EditError::Refused("Dieses Kabel gibt es nicht (mehr).".into()))?;
            let at = match by_cable.iter().position(|(id, _)| *id == set.cable) {
                Some(at) => at,
                None => {
                    by_cable.push((set.cable, c.cores.clone()));
                    by_cable.len() - 1
                }
            };
            let cores = &mut by_cable[at].1;
            let before = cores.clone();
            match cores.iter_mut().find(|k| k.name.trim() == core) {
                Some(k) => k.color = set.colour.map(Known::set),
                None => cores.push(Core { name: core.to_string(), color: set.colour.map(Known::set), ..Core::default() }),
            }
            if *cores != before {
                changed += 1;
            }
        }
        let mut edits = Vec::new();
        for (cable, cores) in by_cable {
            let c = devices.cable(cable).ok_or_else(|| EditError::Refused("Dieses Kabel gibt es nicht (mehr).".into()))?;
            if cores != c.cores {
                edits.push(RegisterEdit::SetCable { cable, attrs: c.attrs.clone(), cores });
            }
        }
        Ok((edits, changed))
    }

    /// The tag of placement `sym` as page `page` shows it, one line ("-K1"), or "Sym 12" when it has none.
    pub fn tag_of(&self, sym: PlacementId, page: i64) -> String {
        if let Some(s) = &self.session {
            return s.tag_of(sym, page);
        }
        let devs = self.devices();
        let shown = devs.tagged_of(sym).filter(|_| devs.placement(sym).is_some_and(|p| p.device.is_some() || p.cable.is_some())).map(|d| {
            let head = |n: i64| self.plant_and_place(n);
            let tag_text = |t: &str| self.tag_text(t);
            kxmodel::links::shown_tag(d, page, &kxmodel::links::LabelRules { head: &head, tag_text: &tag_text })
        });
        match shown {
            Some(t) if !t.is_empty() => t,
            _ => format!("Sym {}", sym.as_i64()),
        }
    }

    /// The placement that element `id` of page `num` belongs to, on either store.
    pub fn placement_of_object(&self, num: i64, id: kxmodel::ElementId) -> Option<PlacementId> {
        match &self.session {
            Some(s) => s.placement_of_object(num, id),
            None => {
                let sheet = self.model(num)?;
                kxmodel::links::placement_at(&sheet, id)
            }
        }
    }
}

/// The key of a core in the colours chosen by hand: the cable tag as the lists show it, then the core.
pub(crate) fn core_key(cable_tag: &str, core: &str) -> String {
    format!("-{}:{}", cable_tag.trim().trim_start_matches('-'), core.trim())
}
