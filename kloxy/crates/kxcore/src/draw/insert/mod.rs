//! Insert and swap as commands: net (rails, own nets), kit (set of parts below the rails), macro,
//! date and swap symbol. Each command is one undo step; if it does nothing the step is taken back.
//! The domain logic is in `kxsdk::api::wiring::kits` and the document store (swap, paste, xref); this file only wires it
//! to the library, the selection and undo.
//!
//! Placing with the pointer (kit, macro): the core gives the plan (`kit_plan`) and the application (`apply_kit_at`,
//! `apply_macro_at`); the tool in `tools.rs` calls them on "move" and "down".

mod date;
mod generate;
mod generate_all;
mod graphics;
mod kits;
mod macros;
mod overview;
mod rails;
mod swap;

pub use date::{date_text, insert_date};
pub(crate) use generate::{equipment_key, GenerationBatch};
pub use generate::{Drawn, Generated};
pub use generate_all::{GenerationIssue, PlantRow, PlantRun, PlantState, ProjectRun};
pub use graphics::{graphic_candidates, redraw, GraphicCandidate};
pub use kits::{apply_kit_at, insert_kit, kit_index, kit_plan, kits, snap_kit_x, KitPlan};
pub(crate) use macros::load_drawing;
pub use macros::{apply_macro_at, insert_macro, save_objects, save_objects_with};
pub use rails::{ewd_files, insert_net, macro_dir, macro_file, net_dir, rail_sets};
pub use swap::{swap, swap_candidates, SwapCandidate};

use crate::workspace::Document;
use kxmodel::symbol::SymbolDefinition;
use std::path::PathBuf;
use std::rc::Rc;

type P = [f64; 2];

impl Document {
    fn lib_info(&mut self, name: &str, kind: &str) -> Option<(String, PathBuf)> {
        let idx = self.book.index();
        // in the order of the libraries (without a setting: the own ones first), offered before hidden
        let prep = self.book.prepared();
        let pick = |f: &dyn Fn(&kxsdk::api::tools::SymInfo) -> bool| {
            idx.iter().enumerate().filter(|(_, s)| f(s)).min_by_key(|(i, _)| (prep[*i].off || prep[*i].shadowed_by.is_some(), prep[*i].rank)).map(|(_, s)| s)
        };
        pick(&|s| s.name.trim() == name && s.kind.trim() == kind).or_else(|| pick(&|s| s.name.trim() == name)).map(|s| (s.id.clone(), s.path.clone()))
    }

    /// Symbol of a role (`kxsdk::api::symbols::roles`) with its file.
    pub(crate) fn role_symbol(&mut self, key: &str) -> Option<Rc<SymbolDefinition>> {
        let info = self.book.role(key)?;
        self.book.symbol(&info.path)
    }

    /// Break points "Verweis <" and "Verweis >": the roles, else the first fitting kind (own first).
    pub(crate) fn break_symbols(&mut self) -> Option<(Rc<SymbolDefinition>, Rc<SymbolDefinition>)> {
        let (a, b) = self.break_paths()?;
        Some((self.book.symbol(&a)?, self.book.symbol(&b)?))
    }

    /// [`Self::break_symbols`] as definitions.
    pub(crate) fn break_definitions(&mut self) -> Option<(Rc<kxmodel::symbol::SymbolDefinition>, Rc<kxmodel::symbol::SymbolDefinition>)> {
        let (a, b) = self.break_paths()?;
        Some((self.book.symbol(&a)?, self.book.symbol(&b)?))
    }

    /// The files of the two break point symbols.
    fn break_paths(&mut self) -> Option<(PathBuf, PathBuf)> {
        let by_role = (self.book.role("verweis.zurueck"), self.book.role("verweis.vor"));
        if let (Some(a), Some(b)) = by_role {
            if a.pins.len() == 1 && b.pins.len() == 1 {
                return Some((a.path.clone(), b.path.clone()));
            }
        }
        let idx = self.book.index();
        let prep = self.book.prepared();
        let pick = |k: &str| {
            let mut c: Vec<_> = idx.iter().enumerate().filter(|(_, s)| s.kind.trim() == k && s.pins.len() == 1).collect();
            // in the order of the libraries (without a setting: the own ones first)
            c.sort_by_key(|(i, _)| (prep[*i].off, prep[*i].rank));
            let c: Vec<_> = c.into_iter().map(|(_, s)| s).collect();
            c.iter().find(|s| s.frame[3] >= 8.0 && !s.name.contains("Kennz")).or(c.first()).map(|s| s.path.clone())
        };
        Some((pick("lAbb_prv")?, pick("lAbb_nxt")?))
    }
}
