//! Reads EWF symbols and forms for a kloxy schematic: the device a symbol makes and the sheet a form makes are built as
//! EWF builds them and converted like a converted sheet, so placing and adding sheets give the same on both stores.

use super::{device, form_rec, graphic_rec, placement_rec, ports, sheet_head, sheet_items, symbol_rec, Losses};
use kxewf::library::SymbolFile;
use kxewf::session::designation::Profile;
use kxewf::session::store::{appearances, definition, read_symbol};
use kxewf::session::xref::library_slots;
use kxewf::session::{form_sheet, graphic_alone, graphic_ops, group_alone, ops_of, pose_of, symbol_kind, PageSettings, Session, SymbolLookupFn};
use kxkxp::file::{self, SheetFile};
use kxkxp::store::{FormReader, MadeSheet};
use kxkxp::store::{Made, MadeGraphic, SymbolReader, Written};
use kxmodel::draw::Prim;
use kxmodel::edit::{EditError, FormDef, SymbolDef};
use kxmodel::placing::SymbolKind;
use kxmodel::P;
use std::sync::Arc;

/// The symbol libraries and the tag profile of an EWF session, for placing in a kloxy schematic.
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

    /// The libraries `lookup` finds symbols in, with the default tag profile.
    pub fn new(lookup: Option<SymbolLookupFn>) -> Self {
        EwfSymbols { lookup, profile: Profile::default() }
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
        let (side, links) = ports(&doc);
        let looks = appearances(&doc);
        let (device, loose, symbol) = match m.devices.first() {
            // made from its own definition: the plain pose
            Some(d) => (Some(device(d, false, false, (0, false), &side, &links, &|id| looks.get(&id).cloned())), Vec::new(), symbol_rec(&doc, d).ok_or_else(|| Self::not_a_device(def))?),
            // a cabinet housing is no device on the sheet: its work field is
            None if doc.objects.iter().any(|o| o.raw_kind() == "Work") => {
                let kept = match kxewf::symdef::definition_of(&sym) {
                    Ok(own) => file::SymbolRec::of(&def.name, def.library.clone(), own),
                    Err(_) => file::SymbolRec::ewf(&def.name, def.library.clone(), def.body.ewf().ok_or_else(|| Self::not_a_device(def))?),
                };
                // its tag stands on the sheet by itself, the work field is made when the view is added
                let items = sheet_items(&m, &doc, &|id| looks.get(&id).cloned(), &|_| Some((0, false)), &mut Vec::new(), &mut Default::default(), &mut Losses::default());
                let work = file::Item::Table { id: 0, table: file::TableKind::Work, first: 1, rows: 0, filled: 0, place: String::new(), locked: false, outline: None };
                (None, std::iter::once(work).chain(items.into_iter().filter(|i| matches!(i, file::Item::DeviceText { .. }))).collect(), kept)
            }
            None => return Err(Self::not_a_device(def)),
        };
        let placement = placement_rec(&kxewf::devices::unplaced(&sym, &pins), 0);
        Ok(Made { device, loose, placement, symbol })
    }

    fn graphic(&self, def: &SymbolDef, at: P) -> Result<MadeGraphic, EditError> {
        let sym = read_symbol(def)?;
        if sym.is_device() {
            return Err(EditError::Refused(format!("Das Symbol «{}» ist ein Gerät.", def.name)));
        }
        let doc = graphic_alone(&sym, at);
        let m = kxewf::model::sheet(&doc);
        let g = m.graphics.first().ok_or_else(|| EditError::Refused(format!("Das Symbol «{}» ergibt keine Grafik.", def.name)))?;
        let symbol = graphic_rec(&doc, g).ok_or_else(|| EditError::Refused(format!("Das Symbol «{}» hat keine lesbare Zeichnung.", def.name)))?;
        Ok(MadeGraphic { frame: g.frame, symbol })
    }

    fn slot_pins(&self, name: &str) -> Vec<Vec<String>> {
        let lib = self.lookup.as_ref().and_then(|f| f(name.trim()));
        lib.map(|s| library_slots(&s).into_iter().map(|(_, pins)| pins).collect()).unwrap_or_default()
    }

    fn drawing(&self, def: &SymbolDef, at: P, turn: u8, mirror: bool) -> Vec<Prim> {
        let mut out = Vec::new();
        if let Ok(sym) = read_symbol(def) {
            kxewf::draw::stream_prims(&graphic_ops(&sym.graphic, &ops_of(turn, mirror)), at, &mut out);
        }
        out
    }

    fn pose(&self, def: &SymbolDef, drawn: &SymbolDef) -> Option<(u8, bool)> {
        pose_of(&read_symbol(def).ok()?.graphic, &read_symbol(drawn).ok()?.graphic)
    }
}

/// Reads EWF forms for new sheets of a kloxy schematic.
#[derive(Clone, Copy, Debug, Default)]
pub struct EwfForms;

impl FormReader for EwfForms {
    fn sheet(&self, form: &FormDef, id: u32, number: i64, day: &str) -> Result<MadeSheet, EditError> {
        let bytes = form.body.ewf().ok_or_else(|| EditError::Refused(format!("Das Formular «{}» ist kein EWF-Formular.", form.name)))?;
        let mut doc = kxewf::doc::Doc::parse(bytes).map_err(|e| EditError::Refused(format!("Das Formular «{}» ist nicht lesbar: {e}", form.name)))?;
        form_sheet(&mut doc, number, day);
        let m = kxewf::model::sheet(&doc);
        let looks = appearances(&doc);
        // a form has no nets: no potentials to keep
        let items = sheet_items(&m, &doc, &|id| looks.get(&id).cloned(), &|_| Some((0, false)), &mut Vec::new(), &mut Default::default(), &mut Losses::default());
        let mut head = sheet_head(&m, number, PageSettings::default(), String::new());
        head.id = id;
        let kept = form_rec(&m, &doc, &form.name).ok_or_else(|| EditError::Refused(format!("Das Formular «{}» hat keine Formularteile.", form.name)))?;
        Ok(MadeSheet { sheet: SheetFile { head, items }, form: kept })
    }

    fn drawing(&self, form: &FormDef, texts: &[(usize, String)], logo: Option<&kxkxp::file::LogoRec>) -> Vec<Vec<Prim>> {
        let logo = logo.and_then(super::wide::logo_of);
        form.body.ewf().and_then(|bytes| kxewf::formdef::form_prims_with_logo(bytes, texts, logo.as_ref()).ok()).unwrap_or_default()
    }
}
