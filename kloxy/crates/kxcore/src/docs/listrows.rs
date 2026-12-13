//! Rows of a list that are objects of their own: a cable is added in the cable list before it is drawn, and deleted
//! there with everything that shows it. Only a kloxy project keeps a cable without a sheet; EWF refuses with the reason.

use crate::workspace::Document;
use kxdocs::lists::RowRef;
use kxmodel::edit::RegisterEdit;
use kxmodel::{CableAttrs, CableId, Role, TagId};
use serde::{Deserialize, Serialize};

/// A new row: tag (empty: the next free `W` number), plant and place without their sign; both empty: those of sheet
/// `page`.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct NewRow {
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub plant: String,
    #[serde(default)]
    pub place: String,
    #[serde(default)]
    pub page: i64,
}

/// What a change of rows did.
#[derive(Serialize, Clone, Debug)]
pub struct RowsOut {
    pub message: String,
    /// the cable of a new row
    pub cable: Option<CableId>,
}

/// What deleting a row touches beside the row: the cable symbol and cores that show it, by sheet location.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RowTouch {
    pub tag: String,
    /// locations of the cable symbols (`104.2`)
    pub symbols: Vec<String>,
    /// locations of the cores
    pub cores: Vec<String>,
}

/// Only the cable list has rows of its own.
const CABLES: &str = "kabel";

fn only_cables(kind: &str) -> Result<(), String> {
    match kind == CABLES {
        true => Ok(()),
        false => Err("Zeilen anlegen und löschen geht in der Kabelliste; die anderen Listen folgen dem Schema.".into()),
    }
}

impl Document {
    /// Adds a row to the list `kind`: a cable that is not drawn yet, one undo step.
    pub fn list_row_add(&mut self, kind: &str, row: &NewRow) -> Result<RowsOut, String> {
        only_cables(kind)?;
        self.proposal.project_guard()?;
        let (plant, place) = match (row.plant.trim(), row.place.trim()) {
            ("", "") if row.page > 0 => self.plant_and_place(row.page),
            (a, b) => (a.to_string(), b.to_string()),
        };
        let tag = match row.tag.trim() {
            "" => next_cable_tag(&self.devices(), &plant, &place),
            t => t.to_string(),
        };
        let edit = RegisterEdit::AddCable { tag, plant, place, attrs: CableAttrs::default() };
        let cable = self.edit(0, |s| s.apply_register(&edit)).map_err(|e| e.to_string())?.value;
        let tag = cable.and_then(|c| self.devices().cable(c).map(|c| c.tag.clone())).unwrap_or_default();
        Ok(RowsOut { message: format!("Kabel -{tag} angelegt."), cable })
    }

    /// What deleting the rows `refs` of the list `kind` touches; a row that is no cable is refused.
    pub fn list_rows_touch(&self, kind: &str, refs: &[RowRef]) -> Result<Vec<RowTouch>, String> {
        only_cables(kind)?;
        let devs = self.devices();
        cables_of(refs)?
            .into_iter()
            .map(|id| {
                let c = devs.cable(id).ok_or("Dieses Kabel gibt es nicht (mehr).")?;
                let (mut symbols, mut cores) = (Vec::new(), Vec::new());
                for p in devs.placements_of_cable(id) {
                    match p.role {
                        Role::Main => symbols.push(p.location.clone()),
                        _ => cores.push(p.location.clone()),
                    }
                }
                Ok(RowTouch { tag: c.tag.clone(), symbols, cores })
            })
            .collect()
    }

    /// Deletes the rows `refs` of the list `kind` with what shows them on the sheets ([`Document::list_rows_touch`]), in
    /// one undo step.
    pub fn list_rows_delete(&mut self, kind: &str, refs: &[RowRef]) -> Result<RowsOut, String> {
        only_cables(kind)?;
        self.proposal.project_guard()?;
        let cables = cables_of(refs)?;
        if cables.is_empty() {
            return Ok(RowsOut { message: "Nichts zu löschen.".into(), cable: None });
        }
        let devs = self.devices();
        let tags: Vec<String> = cables.iter().filter_map(|c| devs.cable(*c)).map(|c| format!("-{}", c.tag)).collect();
        self.edit(0, |s| cables.iter().try_for_each(|c| s.apply_register(&RegisterEdit::DeleteCable { cable: *c }).map(|_| ()))).map_err(|e| e.to_string())?;
        Ok(RowsOut { message: format!("Kabel {} gelöscht.", tags.join(", ")), cable: None })
    }
}

/// The cables of the rows; a row of something else is refused.
fn cables_of(refs: &[RowRef]) -> Result<Vec<CableId>, String> {
    let mut out = Vec::new();
    for r in refs {
        match r.tag {
            Some(TagId::Cable(c)) if !out.contains(&c) => out.push(c),
            Some(TagId::Cable(_)) => {}
            _ => return Err("Eine der Zeilen ist kein Kabel.".into()),
        }
    }
    Ok(out)
}

/// `W` with the number one above the highest of the cables in `plant` and `place`.
fn next_cable_tag(devs: &kxmodel::Devices, plant: &str, place: &str) -> String {
    let number = |t: &str| t.trim_start_matches('-').strip_prefix(['W', 'w']).and_then(|n| n.parse::<u32>().ok());
    let high = devs.cables().iter().filter(|c| c.plant == plant && c.place == place).filter_map(|c| number(&c.tag)).max().unwrap_or(0);
    format!("W{}", high + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxmodel::{Cable, Devices};

    #[test]
    fn a_new_cable_takes_the_next_free_number_of_its_place() {
        let cable = |id: i64, tag: &str, place: &str| Cable {
            id: CableId::from_i64(id),
            tag: tag.into(),
            plant: "L01".into(),
            place: place.into(),
            attrs: CableAttrs::default(),
            cores: vec![],
            placements: vec![],
        };
        let devs = Devices::new(vec![], vec![cable(1, "W3", "UV1"), cable(2, "W12", "UV2"), cable(3, "104W2", "UV1")], vec![]);
        assert_eq!(next_cable_tag(&devs, "L01", "UV1"), "W4");
        assert_eq!(next_cable_tag(&devs, "L01", "UV3"), "W1");
        let rows = [RowRef { tag: Some(TagId::Cable(CableId::from_i64(1))), ..RowRef::default() }, RowRef { tag: Some(TagId::Device(kxmodel::DeviceId::from_i64(5))), ..RowRef::default() }];
        assert_eq!(cables_of(&rows[..1]), Ok(vec![CableId::from_i64(1)]));
        assert!(cables_of(&rows).is_err(), "a device row is no cable");
    }
}
