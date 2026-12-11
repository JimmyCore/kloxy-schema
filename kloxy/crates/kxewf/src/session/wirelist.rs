//! Cable list, connection list and wire numbers ("Leiternummern") of an EWF project. The lists are read from the
//! potentials (`kxmodel::wirelist`); the wire numbers are plain text objects in blue, size 7, one per net and page, so
//! EWF shows them like any other text. They are found again by colour and size, never mixed up with user texts of
//! other colours.

use super::nets::Potentials;
use super::Session;
use crate::style::Attr;
use kxmodel::wirelist::{self, CableCore, Connection, Numbering};
use std::collections::HashMap;

/// Colour of the wire number texts (`tcolor`).
pub const WIRE_NO_COLOR: &str = "&000050B4";
/// Text size of wire numbers.
pub const WIRE_NO_SIZE: f64 = wirelist::WIRE_NUMBER_SIZE;

impl Session {
    /// All cable cores with ends, potential and colour. `overrides`: hand-set colours by "cable:core".
    pub fn cable_cores(&mut self, overrides: &HashMap<String, String>) -> std::io::Result<Vec<CableCore>> {
        let pot = self.potentials()?;
        Ok(self.cable_cores_with(&pot, overrides))
    }

    pub fn cable_cores_with(&self, pot: &Potentials, overrides: &HashMap<String, String>) -> Vec<CableCore> {
        if self.project().is_none() {
            return vec![];
        }
        wirelist::cable_cores(pot, &self.devices(), &|p, page| self.tag_of(p, page), overrides)
    }

    /// Wire number of every potential that has wires (by potential id).
    pub fn wire_numbers_with(&self, pot: &Potentials, num: &Numbering) -> HashMap<usize, String> {
        wirelist::wire_numbers(pot, num)
    }

    /// Connection list: devices wired together, in the order of the wire.
    pub fn connections(&mut self, num: &Numbering) -> std::io::Result<Vec<Connection>> {
        let pot = self.potentials()?;
        Ok(self.connections_with(&pot, num))
    }

    pub fn connections_with(&self, pot: &Potentials, num: &Numbering) -> Vec<Connection> {
        wirelist::connections(pot, &|p, page| self.tag_of(p, page), num)
    }

    /// Removes all wire number texts (blue, size 7). Returns how many.
    pub fn remove_wire_numbers(&mut self) -> std::io::Result<usize> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut n = 0;
        for pg in nums {
            self.ensure_loaded(pg)?;
            let doc = self.doc(pg).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
            let ids: Vec<usize> = doc
                .objects
                .iter()
                .enumerate()
                .filter(|(i, o)| o.raw_kind() == "Text" && o.style.get(Attr::Tcolor) == Some(WIRE_NO_COLOR) && (o.style.tsize() - WIRE_NO_SIZE).abs() < 0.01 && doc.group_of(*i).is_none())
                .map(|(i, _)| i)
                .collect();
            if !ids.is_empty() {
                n += ids.len();
                let old = self.auto_break;
                self.auto_break = false;
                self.delete_objects_slots(pg, &ids);
                self.auto_break = old;
            }
        }
        Ok(n)
    }

    /// (Re)writes the wire numbers as texts next to the wires. Returns the count.
    pub fn place_wire_numbers(&mut self, num: &Numbering) -> std::io::Result<usize> {
        self.remove_wire_numbers()?;
        let pot = self.potentials()?;
        let mut placed = 0;
        for (pg, at, label) in wirelist::wire_number_places(&pot, num) {
            if let Some(i) = self.add_text(pg, at, &label, WIRE_NO_SIZE) {
                self.set_obj_style(pg, i, Attr::Tsize, &crate::num::fmt_num(WIRE_NO_SIZE));
                self.set_obj_style(pg, i, Attr::Tcolor, WIRE_NO_COLOR);
                placed += 1;
            }
        }
        Ok(placed)
    }
}
