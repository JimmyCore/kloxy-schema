//! Cells of a list set on a kloxy project: a field on the sheet through the operation the properties use, a value of
//! a cable through its record, the core of a connection at its conductors, all cells in one undo step. A cable without
//! a symbol is a row of its own and is written through its record only.

use crate::docs::listtable::CellsOut;
use crate::workspace::Document;
use kxdocs::lists::{self as li, CellRefusal, CellSet, ListField};
use kxmodel::edit::{Edit, NewField, RegisterEdit};
use kxmodel::{Cable, CableAttrs, CableId, CoreRef, DeviceId, Devices, ElementId, Field, PlacementId, TagId};
use std::collections::BTreeMap;

/// What the cells will write: operations on sheets and the new data of cables.
#[derive(Default)]
struct Writes {
    edits: Vec<Edit>,
    cables: BTreeMap<CableId, CableAttrs>,
}

impl Document {
    /// [`Document::list_set_cells`] on a kloxy project.
    pub(crate) fn list_set_cells_model(&mut self, cells: &[CellSet], valid_only: bool) -> Result<CellsOut, String> {
        if !self.has_project() {
            return Err(li::NOT_A_PROJECT.into());
        }
        self.proposal.project_guard()?;
        let devs = self.devices();
        let mut w = Writes::default();
        let mut refused = Vec::new();
        let mut set = 0usize;
        let mut objects = 0usize;
        for (index, c) in cells.iter().enumerate() {
            // a refused cell leaves the writes of the others as they were
            let mut next = Writes { edits: w.edits.clone(), cables: w.cables.clone() };
            match self.plan_cell(&devs, c, &mut next) {
                Ok(n) => {
                    w = next;
                    set += 1;
                    objects += n;
                }
                Err(reason) => refused.push(CellRefusal { index, reason }),
            }
        }
        if set == 0 || !(refused.is_empty() || valid_only) {
            let message = match refused.len() {
                0 => "Nichts zu setzen.".to_string(),
                1 => format!("{} Nichts geändert.", refused[0].reason),
                n => format!("{n} Zellen lassen sich nicht setzen. Nichts geändert."),
            };
            return Ok(CellsOut { message, set: 0, refused });
        }
        let cores = |id: CableId| devs.cable(id).map(|c| c.cores.clone()).unwrap_or_default();
        self.edit(0, |s| {
            for e in &w.edits {
                s.apply(e)?;
            }
            for (cable, attrs) in &w.cables {
                s.apply_register(&RegisterEdit::SetCable { cable: *cable, attrs: attrs.clone(), cores: cores(*cable) })?;
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
        let msg = match cells {
            [one] => format!("{} bei {objects} {} auf „{}“ gesetzt.", one.field.label(), if objects == 1 { "Objekt" } else { "Objekten" }, one.value.trim()),
            _ => format!("{set} Zellen gesetzt."),
        };
        let message = if refused.is_empty() { msg } else { format!("{msg} {} übersprungen.", refused.len()) };
        Ok(CellsOut { message, set, refused })
    }

    /// Plans one cell into `w`; gives how many objects it touches.
    fn plan_cell(&self, devs: &Devices, c: &CellSet, w: &mut Writes) -> Result<usize, String> {
        if c.field == ListField::Core {
            return self.plan_core(c, w);
        }
        let cable = match c.tag {
            Some(TagId::Cable(id)) => Some(devs.cable(id).ok_or("Dieses Kabel gibt es nicht (mehr).")?),
            _ => None,
        };
        if let Some(key) = c.field.cable_key() {
            let cable = cable.ok_or("Diese Zeile ist kein Kabel.")?;
            set_in_record(devs, cable, key, &c.value, w)?;
            return Ok(1);
        }
        if let (ListField::Typ, Some(cable)) = (c.field, cable) {
            // the record keeps the article of a cable without a symbol, or one written there
            if c.syms.is_empty() || cable.attrs.article.is_some() {
                set_in_record(devs, cable, "article", &c.value, w)?;
            }
            if c.syms.is_empty() {
                return Ok(1);
            }
        }
        if c.syms.is_empty() {
            return Err(match cable {
                Some(_) => format!("Ein Kabel ohne Symbol hat keine {}.", c.field.label()),
                None => "Diese Zeile zeigt auf kein Gerät.".into(),
            });
        }
        if c.field == ListField::Klemme && c.value.trim().is_empty() {
            return Err("Eine Klemmennummer darf nicht leer sein.".into());
        }
        // the first symbol of the row carries the cable's fields; each device of a grouped row carries its own
        let syms: &[PlacementId] = if cable.is_some() { &c.syms[..1] } else { &c.syms };
        for &id in syms {
            w.edits.extend(self.sheet_edits(devs, id, c.field, c.value.trim())?);
        }
        Ok(syms.len())
    }

    /// The core of a connection: assigned to each conductor of its net, or taken off them.
    fn plan_core(&self, c: &CellSet, w: &mut Writes) -> Result<usize, String> {
        if c.wires.is_empty() {
            return Err("Diese Zeile ist keine Verbindung.".into());
        }
        let core = parse_core(&self.typed_devices(), &c.value)?;
        let gone = || "Diese Verbindung gibt es nicht (mehr).".to_string();
        let sheet = self.sheet_id(c.page).ok_or_else(gone)?;
        let m = self.model(c.page).ok_or_else(gone)?;
        let mut done: Vec<ElementId> = Vec::new();
        for k in c.wires.iter().filter_map(|x| m.conductor_of(*x)) {
            if !done.contains(&k.id) {
                done.push(k.id);
                w.edits.push(Edit::SetCore { sheet, conductor: k.id, core: core.clone() });
            }
        }
        match done.len() {
            0 => Err(gone()),
            n => Ok(n),
        }
    }

    /// The operations that write `field` at the symbol `id`, as the properties do.
    fn sheet_edits(&self, devs: &Devices, id: PlacementId, field: ListField, value: &str) -> Result<Vec<Edit>, String> {
        let gone = || "Das Symbol dieser Zeile gibt es nicht (mehr).".to_string();
        let page = devs.placement(id).map(|p| p.page).ok_or_else(gone)?;
        let sheet = self.sheet_id(page).ok_or_else(gone)?;
        let m = self.model(page).ok_or_else(gone)?;
        let d = m.devices.iter().find(|d| d.placement == Some(id)).ok_or_else(gone)?;
        let tag = || devs.tagged_of(id).map(|t| format!("-{}", t.tag())).unwrap_or_default();
        Ok(match field {
            ListField::Typ => vec![Edit::SetArticle { sheet, device: d.id, article: value.to_string() }],
            ListField::Bezeichnung => desc_edits(sheet, d, value).map_err(|e| format!("{e} ({})", tag()))?,
            ListField::Klemme => {
                let pin = d.pins.first().ok_or_else(|| format!("{} hat keinen Anschluss.", tag()))?;
                vec![Edit::SetPinName { sheet, pin: pin.id, name: value.to_string() }]
            }
            f => return Err(format!("«{}» steht im Kabel, nicht auf dem Blatt.", f.label())),
        })
    }
}

/// A core as typed (`-W1:3`); empty is none. The cable must have that core when its type names its cores.
fn parse_core(typed: &Devices, input: &str) -> Result<Option<CoreRef>, String> {
    let t = input.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let (tag, name) = t
        .rsplit_once(':')
        .map(|(a, b)| (a.trim().trim_start_matches('-'), b.trim()))
        .filter(|(a, b)| !a.is_empty() && !b.is_empty())
        .ok_or_else(|| format!("„{t}“: Kabel und Ader mit Doppelpunkt, z. B. -W1:3."))?;
    let cable = typed.cable_by_tag(tag).ok_or_else(|| format!("Das Kabel -{tag} gibt es nicht."))?;
    if !cable.cores.is_empty() && !cable.cores.iter().any(|k| k.name == name) {
        let names = cable.cores.iter().map(|k| k.name.as_str()).collect::<Vec<_>>().join(", ");
        return Err(format!("Das Kabel -{tag} hat keine Ader {name} (Adern {names})."));
    }
    Ok(Some(CoreRef { cable: cable.id, core: name.to_string() }))
}

/// Sets the cable field `key` in the data the cable will get, after the cells before it.
fn set_in_record(devs: &Devices, cable: &Cable, key: &str, value: &str, w: &mut Writes) -> Result<(), String> {
    let mut attrs = w.cables.get(&cable.id).cloned().unwrap_or_else(|| cable.attrs.clone());
    set_cable_field(devs, cable, key, value, &mut attrs)?;
    w.cables.insert(cable.id, attrs);
    Ok(())
}

/// Sets the cable field `key` of `cable` in `attrs`; an end naming a device tag becomes that device.
pub(crate) fn set_cable_field(devs: &Devices, cable: &Cable, key: &str, value: &str, attrs: &mut CableAttrs) -> Result<(), String> {
    kxproject::fields::set_cable_value(attrs, key, value, &|tag| device_for_end(devs, cable, tag))
}

/// The device an end of `cable` names by its tag: the one in the cable's plant and place, else the only one.
fn device_for_end(devs: &Devices, cable: &Cable, tag: &str) -> Option<DeviceId> {
    let hits: Vec<&kxmodel::Device> = devs.devices().iter().filter(|d| d.tag.eq_ignore_ascii_case(tag.trim())).collect();
    match hits.iter().find(|d| d.plant == cable.plant && d.place == cable.place) {
        Some(d) => Some(d.id),
        None if hits.len() == 1 => Some(hits[0].id),
        None => None,
    }
}

/// The operations that set the description of device `d` to `value`, as the properties do: a symbol without the field
/// gets one below its tag.
pub(crate) fn desc_edits(sheet: kxmodel::SheetId, d: &kxmodel::Placement, value: &str) -> Result<Vec<Edit>, String> {
    let set = Edit::SetDeviceText { sheet, device: d.id, field: Field::Desc, text: value.to_string() };
    if d.text(&Field::Desc).is_some() {
        return Ok(vec![set]);
    }
    if value.is_empty() {
        return Ok(vec![]);
    }
    let (size, at) = match d.text(&Field::Tag).and_then(|t| t.at.map(|at| (t.size, at))) {
        Some((size, at)) => (size.max(8.0), [at[0], at[1] - size.max(8.0) - 2.0]),
        None => {
            let frame = d.frame.or(d.bbox).ok_or("Das Symbol hat kein Feld «Bezeichnung».")?;
            (10.0, [frame[0], frame[1] - 12.0])
        }
    };
    Ok(vec![Edit::AddFields { sheet, view: d.id, fields: vec![NewField { field: Field::Desc, at, size }] }, set])
}
