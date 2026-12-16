//! Drawing a placed device at another size: every point and box of its parts moves away from or towards the insertion
//! point (letters keep their size), and its symbol is the definition scaled the same way (see [`kxmodel::scale`]). The
//! wires on its pins follow them. The project keeps the scaled definition under its own name, so the sheet reads
//! without the libraries.

use super::place::SymbolReader;
use super::turn::{follow_pins, move_device};
use super::{Index, Register};
use crate::file::{Item, SheetFile, SymbolRec};
use kxmodel::edit::EditError;
use kxmodel::scale::{factor, scaled, scaled_name, split_name, steps_of, GRID};
use kxmodel::{ElementId, P};

/// [`Edit::Scale`](kxmodel::edit::Edit::Scale): the device `device` is part of is drawn at `percent` of its symbol. A
/// refused operation leaves the sheet and the register as they were.
pub(super) fn scale(f: &mut SheetFile, reg: &mut Register, reader: Option<&dyn SymbolReader>, device: ElementId, percent: u32) -> Result<(), EditError> {
    let k = *Index::of(f).items(&[device])?.iter().next().ok_or(EditError::NoElement(device))?;
    let Item::Device(old) = &f.items[k] else { return Err(EditError::WrongElement(device, "kein Teil eines Geräts")) };
    let (base, now) = split_name(&old.symbol);
    let refuse = |what: &str| Err(EditError::Refused(what.to_string()));
    // only a symbol of the libraries has a plain size to scale from
    if reader.is_none_or(|r| r.find(base).is_none()) {
        return Err(EditError::Refused(format!("Das Symbol «{base}» ist nicht in den Bibliotheken.")));
    }
    let Some(current) = reg.symbols.iter().find(|s| s.name == old.symbol) else { return refuse("Das Gerät hat kein Symbol im Projekt, das sich in einer anderen Grösse zeichnen liesse.") };
    let Some(shown) = current.definition.clone() else { return refuse("Die Zeichnung des Symbols ist nicht lesbar, es lässt sich nicht in einer anderen Grösse zeichnen.") };
    let library = current.library.clone();
    // the plain size from the project, or by scaling the drawn one back
    let plain = reg.symbols.iter().find(|s| s.name == base).and_then(|s| s.definition.clone()).unwrap_or_else(|| scaled(&shown, 1.0 / factor(now)));
    if !steps_of(&plain, GRID).contains(&percent) {
        return Err(EditError::Refused(format!("Dieses Symbol gibt es nicht in {percent} %, seine Anschlüsse kämen neben das Raster.")));
    }
    if old.placement.and_then(|id| reg.placements.iter().find(|p| p.id == id)).is_some_and(|p| !p.slots.is_empty()) {
        return refuse("Geräte mit Kontaktspiegel werden nicht in einer anderen Grösse gezeichnet.");
    }
    if now == percent {
        return Ok(());
    }
    let name = scaled_name(base, percent);
    if !reg.symbols.iter().any(|s| s.name == name) {
        reg.symbols.push(SymbolRec::of(&name, library, scaled(&plain, factor(percent))));
        reg.symbols.sort_by(|a, b| a.name.cmp(&b.name));
    }
    let Item::Device(d) = &mut f.items[k] else { return Ok(()) };
    let (origin, by) = (d.at, factor(percent) / factor(now));
    let about = move |p: P| [origin[0] + (p[0] - origin[0]) * by, origin[1] + (p[1] - origin[1]) * by];
    let mut pins = Vec::new();
    move_device(d, &about, &mut pins);
    d.symbol = name;
    follow_pins(f, &pins);
    Ok(())
}
