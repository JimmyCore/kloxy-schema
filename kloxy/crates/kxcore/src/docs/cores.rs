//! The cable cores of the conductors on either store: which connection a core is assigned to, the cores a connection
//! runs in, and the findings about cores (on more than one conductor, free, unknown, a conductor between places without
//! one).

use crate::docs::articles::default_paths;
use crate::workspace::{Document, Workspace};
use kxdocs::lists::{self, AssignedCore, CellSet, ListField};
use kxmodel::connections::Finding;
use kxmodel::core_use::{core_findings, core_uses, CoreLink};
use kxmodel::wirelist::Connection;
use kxmodel::{Devices, ElementId, Sheet};
use std::sync::Arc;

impl Workspace {
    /// The core of the conductors the wire pieces `ids` on sheet `page` belong to (`-W1:3`; empty takes it off), as a
    /// cell of the connection list would set it: one undo step, checked by the rules.
    pub fn wire_set_core(&mut self, page: i64, ids: &[ElementId], value: &str) -> Result<String, String> {
        let cell = CellSet { field: ListField::Core, syms: vec![], value: value.into(), tag: None, wires: ids.to_vec(), objects: vec![], page };
        let out = self.list_set_cells(&[cell], false)?;
        match out.refused.into_iter().next() {
            Some(r) => Err(r.reason),
            None => Ok(out.message),
        }
    }
}

impl Document {
    /// The core the conductors of the wire pieces `ids` on sheet `page` run in, as typed (`-W1:3`); empty when none;
    /// `None` when they differ, or in an EWF project, which shows a core by its symbol.
    pub fn wire_core(&self, page: i64, ids: &[ElementId]) -> Option<String> {
        if self.session.is_some() {
            return None;
        }
        let m = self.model(page)?;
        let devs = self.devices();
        let mut seen: Vec<String> = ids
            .iter()
            .filter_map(|i| m.conductor_of(*i))
            .map(|c| c.attrs.core.as_ref().map(|k| format!("-{}:{}", devs.cable(k.value.cable).map(|x| x.tag.as_str()).unwrap_or("?"), k.value.core)).unwrap_or_default())
            .collect();
        seen.dedup();
        match seen.as_slice() {
            [one] => Some(one.clone()),
            _ => None,
        }
    }

    /// The circuit sheets with their number (principle diagrams carry no conductors of cables).
    fn circuit_sheets(&self) -> Vec<(i64, Arc<Sheet>)> {
        self.sheet_models().into_iter().filter(|(_, n, _)| !self.is_principle_sheet(*n)).map(|(_, n, m)| (n, m)).collect()
    }

    /// The register with the type data of the cables, so each cable knows all its cores.
    pub(crate) fn typed_devices(&self) -> Devices {
        let paths = default_paths();
        lists::typed_cables(&self.devices(), lists::Sources { plant: self.kp.as_ref(), articles: &paths, project: None, channels: None, schematic: None })
    }

    /// The conductors the cores carry, assigned or at a core symbol.
    pub fn core_links(&self) -> Vec<CoreLink> {
        core_uses(&self.devices(), &self.circuit_sheets())
    }

    /// The findings about cores.
    pub fn core_findings(&self) -> Vec<Finding> {
        core_findings(&self.typed_devices(), &self.circuit_sheets())
    }

    /// The cores assigned to conductors (not drawn), with the connection they run in.
    pub(crate) fn assigned_cores(&self, cons: &[Connection]) -> Vec<AssignedCore> {
        let sheets = self.circuit_sheets();
        self.core_links()
            .into_iter()
            .filter(|u| u.drawn.is_none())
            .filter_map(|u| {
                let m = &sheets.iter().find(|(n, _)| *n == u.page)?.1;
                let wires = &m.conductors.iter().find(|c| c.id == u.conductor)?.wires;
                let con = cons.iter().find(|c| c.page == u.page && c.wires.iter().any(|w| wires.contains(w)))?;
                Some(AssignedCore { core: u.core, page: u.page, from: con.from.clone(), to: con.to.clone(), potential: con.potential.clone() })
            })
            .collect()
    }

    /// Adds to each connection the cores assigned to its conductors.
    pub(crate) fn add_assigned_cores(&self, cons: &mut [Connection]) {
        let devs = self.devices();
        let sheets = self.circuit_sheets();
        for c in cons.iter_mut() {
            let Some((_, m)) = sheets.iter().find(|(n, _)| *n == c.page) else { continue };
            for k in m.conductors.iter().filter(|k| k.wires.iter().any(|w| c.wires.contains(w))) {
                let Some(core) = &k.attrs.core else { continue };
                let label = format!("-{}:{}", devs.cable(core.value.cable).map(|x| x.tag.as_str()).unwrap_or("?"), core.value.core);
                if !c.cores.split(", ").any(|x| x == label) {
                    c.cores = if c.cores.is_empty() { label } else { format!("{}, {label}", c.cores) };
                }
            }
        }
    }
}
