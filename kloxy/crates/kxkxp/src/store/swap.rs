//! Replacing a device by another symbol of its group: the old device goes, the new one is placed where it stood, and
//! what the device carries (tag, article, pin names, field texts) is written back. It is built from the operations
//! of the store, so tags, the register and the wires follow the rules of those.

use super::{refused, Project};
use crate::model;
use kxmodel::edit::{Applied, Edit, EditError, History, NewField, Splice, Store, Symbol, Undo};
use kxmodel::placing::SymbolKind;
use kxmodel::{ElementId, Field, Placement, Role, SheetId};

/// Fields whose texts stay with the device besides tag, article and pin names.
const KEPT: [Field; 6] = [Field::Desc, Field::Text(1), Field::Text(2), Field::Text(3), Field::Text(4), Field::Place];

/// Does a device of this role and family take the new symbol: same role, same group (`Ger_M` and `Ger_B`)?
fn same_group(old: &Placement, new: &SymbolKind) -> bool {
    let base = |f: &str| f.chars().take(3).collect::<String>();
    old.role == new.role && !old.family.is_empty() && base(old.family.as_str()) == base(new.family.as_str())
}

/// Is the old symbol a principle symbol (drawn without a device kind, or linked to a device as `Ger`)?
fn is_principle(role: Role, family: &str) -> bool {
    match role {
        Role::Linked => family.trim() == "Ger",
        Role::Other => family.trim().is_empty(),
        _ => false,
    }
}

/// Does the new symbol take the place of the old one: a device of the same role and group, or a principle symbol for a
/// principle symbol (which keeps its link to a device)?
fn takes_place(old: &Placement, new: &SymbolKind) -> bool {
    if new.device && same_group(old, new) {
        return true;
    }
    is_principle(old.role, old.family.as_str()) && new.role == Role::Other && new.family.as_str().trim().is_empty()
}

impl Project {
    /// [`Edit::Swap`]: the device that `device` is part of gets the new symbol. A refused swap leaves the project as it
    /// was.
    pub(super) fn swap(&mut self, sheet: SheetId, device: ElementId, symbol: &Symbol) -> Result<Applied, EditError> {
        let reader = self.symbols.clone().ok_or_else(|| refused("Symbole tauschen"))?;
        let def = match symbol {
            Symbol::Named(n) => reader.find(n).ok_or_else(|| EditError::NoSymbol(n.clone()))?,
            Symbol::Defined(d) => d.clone(),
        };
        let kind = reader.kind(&def)?;
        let model = Store::sheet(self, sheet).ok_or(EditError::NoSheet(sheet))?;
        let old = model.device_of(device).ok_or(EditError::WrongElement(device, "kein Teil eines Geräts"))?.clone();
        if !takes_place(&old, &kind) {
            return Err(EditError::Refused(format!("{} kann nicht durch {} ersetzt werden (andere Gruppe).", old.symbol_name.trim(), def.name)));
        }
        let register = model::devices(&self.folder.data);
        let dependents = old.placement.map_or(0, |p| register.parts_of(p).count());
        if dependents > 0 {
            return Err(EditError::Refused(format!("Das Gerät hat {dependents} Teilsymbol(e) (Kontakte, Hilfskontaktblöcke). Erst diese löschen oder neu zuordnen, dann tauschen.")));
        }
        let mark = self.mark();
        let done = self.swap_steps(sheet, &old, symbol, &kind);
        if done.is_err() {
            self.since(&mark).revert(self);
        }
        done
    }

    fn swap_steps(&mut self, sheet: SheetId, old: &Placement, symbol: &Symbol, kind: &SymbolKind) -> Result<Applied, EditError> {
        // the tag stays only for the same kind of device; another kind (lamp instead of motor) gets its own letter
        let tag = Some(old.tag()).filter(|t| old.role == Role::Main && old.family == kind.family && !t.trim_start_matches('-').is_empty());
        // a principle symbol linked to a device is linked again, its fields where the old ones stood
        let relink = old.master.filter(|_| old.role == Role::Linked && old.family.as_str().trim() == "Ger");
        let fields: Vec<NewField> = old
            .texts
            .iter()
            .filter(|t| matches!(t.field, Field::Tag | Field::Location | Field::Type | Field::Text(3)))
            .filter_map(|t| t.at.map(|at| NewField { field: t.field.clone(), at, size: t.size.max(6.0) }))
            .collect();
        self.apply(&Edit::Delete { sheet, ids: old.members.clone() })?;
        let placed = self.apply(&Edit::Place { sheet, symbol: symbol.clone(), at: old.at, tag, turn: vec![], splice: Splice::default() })?;
        let first = *placed.new.first().ok_or_else(|| refused("Das Symbol zu setzen"))?;
        let now = Store::sheet(self, sheet).ok_or(EditError::NoSheet(sheet))?;
        let new = now.device_of(first).ok_or(EditError::NoElement(first))?;
        let same = |a: &kxmodel::DevText, b: &kxmodel::DevText| a.text.trim() != b.text.trim() && !a.text.trim().is_empty();
        // pin names, then the other fields, each in the order of the old device
        let pins = |d: &Placement| d.texts.iter().filter(|t| t.field == Field::Pin).cloned().collect::<Vec<_>>();
        for (o, n) in pins(old).iter().zip(&pins(new)) {
            if same(o, n) {
                self.apply(&Edit::SetPinName { sheet, pin: n.id, name: o.text.trim().to_string() })?;
            }
        }
        for field in &KEPT {
            let of = |d: &Placement| d.texts.iter().filter(|t| &t.field == field).cloned().collect::<Vec<_>>();
            let now = Store::sheet(self, sheet).ok_or(EditError::NoSheet(sheet))?;
            let new = now.device_of(first).ok_or(EditError::NoElement(first))?;
            for (o, n) in of(old).iter().zip(&of(new)) {
                if same(o, n) {
                    self.apply(&Edit::SetText { sheet, text: n.id, to: o.text.clone() })?;
                }
            }
        }
        if !old.article.trim().is_empty() && relink.is_none() {
            self.apply(&Edit::SetArticle { sheet, device: first, article: old.article.trim().to_string() })?;
        }
        if let Some(master) = relink {
            self.apply(&Edit::LinkPrinciple { sheet, view: first, master })?;
            self.apply(&Edit::AddFields { sheet, view: first, fields })?;
        }
        Ok(placed)
    }
}
