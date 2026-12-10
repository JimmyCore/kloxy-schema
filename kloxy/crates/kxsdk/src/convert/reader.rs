//! Reads EWF symbols for placing them in a kloxy project: the device a symbol makes is built as EWF builds it and
//! converted like a converted sheet, so placing gives the same on both stores.

use super::{device, placement_rec, ports, symbol_rec};
use kxewf::library::SymbolFile;
use kxewf::session::designation::Profile;
use kxewf::session::store::{appearances, definition, read_symbol};
use kxewf::session::xref::library_slots;
use kxewf::session::{group_alone, symbol_kind, Session, SymbolLookupFn};
use kxkxp::store::{Made, SymbolReader, Written};
use kxmodel::edit::{EditError, SymbolDef};
use kxmodel::placing::SymbolKind;
use kxmodel::P;
use std::sync::Arc;

/// The symbol libraries and the tag profile of an EWF session, for placing in a kloxy project.
#[derive(Clone)]
pub struct EwfSymbols {
    lookup: Option<SymbolLookupFn>,
    profile: Profile,
}

impl EwfSymbols {
    /// The libraries and tag profile `s` places with.
    pub fn of(s: &Session) -> Self {
        EwfSymbols { lookup: s.symbol_lookup.clone(), profile: s.tag_profile }
    }

    fn not_a_device(def: &SymbolDef) -> EditError {
        EditError::Refused(format!("Das Symbol «{}» ergibt kein Gerät.", def.name))
    }
}

impl SymbolReader for EwfSymbols {
    fn find(&self, name: &str) -> Option<Arc<SymbolDef>> {
        let file: SymbolFile = self.lookup.as_ref().and_then(|f| f(name))?;
        Some(Arc::new(definition(&file, None)))
    }

    fn kind(&self, def: &SymbolDef) -> Result<SymbolKind, EditError> {
        Ok(symbol_kind(self.profile, &read_symbol(def)?))
    }

    fn make(&self, def: &SymbolDef, at: P, placement: i64, written: &Written) -> Result<Made, EditError> {
        let sym = read_symbol(def)?;
        let (doc, pins) = group_alone(&sym, placement, at, written.tag.as_deref(), written.pins.as_deref());
        let m = kxewf::model::sheet(&doc);
        let d = m.devices.first().ok_or_else(|| Self::not_a_device(def))?;
        let (side, links) = ports(&doc);
        let looks = appearances(&doc);
        let device = device(d, false, &side, &links, &|id| looks.get(&id).cloned());
        let symbol = symbol_rec(&doc, d).ok_or_else(|| Self::not_a_device(def))?;
        let placement = placement_rec(&kxewf::devices::unplaced(&sym, &pins), 0);
        Ok(Made { device, placement, symbol })
    }

    fn slot_pins(&self, name: &str) -> Vec<Vec<String>> {
        let lib = self.lookup.as_ref().and_then(|f| f(name.trim()));
        lib.map(|s| library_slots(&s).into_iter().map(|(_, pins)| pins).collect()).unwrap_or_default()
    }
}
