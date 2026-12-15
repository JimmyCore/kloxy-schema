//! Rows of a list that are objects of their own: a cable is added in the cable list before it is drawn, and deleted
//! there with everything that shows it. Only a kloxy project keeps a cable without a sheet; EWF refuses with the reason.
//! Project articles and data points are objects of the project file, added and deleted in their lists for either store.

use crate::docs::engineering::NewObject;
use crate::workspace::Document;
use kxdocs::lists::{ListField, RowRef};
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
    /// a project article: its article number
    #[serde(default)]
    pub article: String,
    /// a data point: the aggregate (`PU001`) and the function
    #[serde(default)]
    pub aggregate: String,
    #[serde(default)]
    pub function: Option<kxproject::PointFunction>,
}

/// A new cable with values of its record by list column (article and the cable columns).
#[derive(Clone, Debug, Default)]
pub struct NewCable {
    pub row: NewRow,
    pub data: Vec<(ListField, String)>,
}

/// What a change of rows did.
#[derive(Serialize, Clone, Debug)]
pub struct RowsOut {
    pub message: String,
    /// the cable of a new row
    pub cable: Option<CableId>,
    /// the project article or data point of a new row
    pub object: Option<kxproject::ObjectId>,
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

/// The lists with rows of their own: cables, project articles, data points.
const CABLES: &str = "kabel";
const ARTICLES: &str = "projektartikel";
const POINTS: &str = "datenpunkte";

fn only_cables(kind: &str) -> Result<(), String> {
    match kind == CABLES {
        true => Ok(()),
        false => Err("Zeilen anlegen und löschen geht in der Kabelliste, der Liste der Projektartikel und der Datenpunktliste; die anderen Listen folgen dem Schema.".into()),
    }
}

impl Document {
    /// Adds a row to the list `kind`: a cable that is not drawn yet, one undo step.
    pub fn list_row_add(&mut self, kind: &str, row: &NewRow) -> Result<RowsOut, String> {
        match kind {
            ARTICLES => return self.article_row_add(row),
            POINTS => return self.point_row_add(row),
            _ => only_cables(kind)?,
        }
        let (cables, message) = self.cables_add(&[NewCable { row: row.clone(), data: vec![] }])?;
        Ok(RowsOut { message, cable: cables.first().copied(), object: None })
    }

    /// Adds cables that are not drawn yet, with their data, in one undo step; nothing is added when one is refused.
    pub fn cables_add(&mut self, new: &[NewCable]) -> Result<(Vec<CableId>, String), String> {
        self.proposal.project_guard()?;
        let devs = self.devices();
        let mut fresh: Vec<kxmodel::Cable> = Vec::new();
        let mut adds = Vec::new();
        for (i, n) in new.iter().enumerate() {
            let (plant, place) = match (n.row.plant.trim(), n.row.place.trim()) {
                ("", "") if n.row.page > 0 => self.plant_and_place(n.row.page),
                (a, b) => (a.trim_start_matches('=').to_string(), b.trim_start_matches('+').to_string()),
            };
            let tag = match n.row.tag.trim().trim_start_matches('-') {
                "" => next_cable_tag(devs.cables().iter().chain(&fresh), &plant, &place),
                t => t.to_string(),
            };
            let mut probe =
                kxmodel::Cable { id: CableId::from_i64(-1 - i as i64), tag: tag.clone(), plant: plant.clone(), place: place.clone(), attrs: CableAttrs::default(), cores: vec![], placements: vec![] };
            for (field, value) in &n.data {
                let key = match field {
                    ListField::Typ => "article",
                    f => f.cable_key().ok_or_else(|| format!("-{tag}: «{}» ist keine Angabe des Kabels.", f.label()))?,
                };
                crate::docs::listcells::set_cable_field(&devs, &probe.clone(), key, value, &mut probe.attrs).map_err(|e| format!("-{tag}: {e}"))?;
            }
            adds.push(RegisterEdit::AddCable { tag, plant, place, attrs: probe.attrs.clone() });
            // the next free number counts the cables of this call too
            fresh.push(probe);
        }
        let added = self
            .edit(0, |s| {
                let mut ids = Vec::new();
                for a in &adds {
                    ids.extend(s.apply_register(a)?);
                }
                Ok(ids)
            })
            .map_err(|e| e.to_string())?
            .value;
        let devs = self.devices();
        let tags: Vec<String> = added.iter().filter_map(|c| devs.cable(*c)).map(|c| format!("-{}", c.tag)).collect();
        let message = match tags.as_slice() {
            [one] => format!("Kabel {one} angelegt."),
            many => format!("Kabel {} angelegt.", many.join(", ")),
        };
        Ok((added, message))
    }

    /// Renames the cable of row `row` of the list `kind` to `tag` (without its sign); every view of it follows, one undo
    /// step. A tag another device or cable has in its plant and place is refused.
    pub fn list_row_rename(&mut self, kind: &str, row: &RowRef, tag: &str) -> Result<RowsOut, String> {
        only_cables(kind)?;
        self.proposal.project_guard()?;
        let [cable] = cables_of(std::slice::from_ref(row))?[..] else { return Err("Diese Zeile ist kein Kabel.".into()) };
        if self.session.is_some() {
            return Err(kxewf::session::store::EWF_CABLES.into());
        }
        let tag = tag.trim().trim_start_matches('-').trim();
        if tag.is_empty() {
            return Err("Das Kennzeichen darf nicht leer sein.".into());
        }
        let old = self.devices().cable(cable).map(|c| c.tag.clone()).ok_or("Dieses Kabel gibt es nicht (mehr).")?;
        if old == tag {
            return Ok(RowsOut { message: format!("Das Kabel heisst schon -{tag}."), cable: Some(cable), object: None });
        }
        self.edit(0, |s| s.apply_register(&RegisterEdit::RenameCable { cable, tag: tag.to_string() })).map_err(|e| e.to_string())?;
        Ok(RowsOut { message: format!("Kabel -{old} heisst jetzt -{tag}."), cable: Some(cable), object: None })
    }

    /// What deleting the rows `refs` of the list `kind` touches; a row that is no cable is refused.
    pub fn list_rows_touch(&self, kind: &str, refs: &[RowRef]) -> Result<Vec<RowTouch>, String> {
        if matches!(kind, ARTICLES | POINTS) {
            // an object of the project file shows on no sheet
            return Ok(objects_of(refs)?.into_iter().map(|o| RowTouch { tag: self.object_name(o), symbols: vec![], cores: vec![] }).collect());
        }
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
        if matches!(kind, ARTICLES | POINTS) {
            let message = self.project_objects_remove(&objects_of(refs)?)?;
            return Ok(RowsOut { message, cable: None, object: None });
        }
        only_cables(kind)?;
        self.proposal.project_guard()?;
        let cables = cables_of(refs)?;
        if cables.is_empty() {
            return Ok(RowsOut { message: "Nichts zu löschen.".into(), cable: None, object: None });
        }
        let devs = self.devices();
        let tags: Vec<String> = cables.iter().filter_map(|c| devs.cable(*c)).map(|c| format!("-{}", c.tag)).collect();
        self.edit(0, |s| cables.iter().try_for_each(|c| s.apply_register(&RegisterEdit::DeleteCable { cable: *c }).map(|_| ()))).map_err(|e| e.to_string())?;
        Ok(RowsOut { message: format!("Kabel {} gelöscht.", tags.join(", ")), cable: None, object: None })
    }
}

impl Document {
    /// A new project article in the plant and cabinet of the sheet shown.
    fn article_row_add(&mut self, row: &NewRow) -> Result<RowsOut, String> {
        let what = row.article.trim();
        if what.is_empty() {
            return Err("Artikelnummer angeben.".into());
        }
        let code = self.plant_code_of(row);
        let cabinet = self.cabinet_of(row, &code);
        let object = kxproject::Object::ProjectArticle(kxproject::ProjectArticle { article: what.to_string(), quantity: 1.0, cabinet, ..Default::default() });
        let (ids, message) = self.project_objects_add(vec![NewObject { object, plant: Some(code) }])?;
        Ok(RowsOut { message, cable: None, object: ids.first().copied() })
    }

    /// A new data point of an aggregate in the plant of the sheet shown, with the next free number of its function.
    fn point_row_add(&mut self, row: &NewRow) -> Result<RowsOut, String> {
        let aggregate = row.aggregate.trim().to_uppercase();
        if aggregate.is_empty() {
            return Err("Aggregat angeben (z. B. PU001).".into());
        }
        let code = self.plant_code_of(row);
        if code.is_empty() {
            return Err("Anlage angeben (z. B. H12): das Blatt nennt keine.".into());
        }
        let function = row.function.unwrap_or_default();
        let object = kxproject::Object::DataPoint(kxproject::DataPoint { aggregate, function, io: function.io(), ..Default::default() });
        let (ids, message) = self.project_objects_add(vec![NewObject { object, plant: Some(code) }])?;
        Ok(RowsOut { message, cable: None, object: ids.first().copied() })
    }

    /// Plant code of a new row: its own, else that of the sheet shown.
    fn plant_code_of(&self, row: &NewRow) -> String {
        match row.plant.trim() {
            "" if row.page > 0 => self.plant_and_place(row.page).0,
            p => p.trim_start_matches('=').to_string(),
        }
    }

    /// The cabinet of a new article: the one at the place of the row (else of the sheet shown), else that of its plant.
    fn cabinet_of(&self, row: &NewRow, code: &str) -> Option<kxproject::Id<kxproject::Cabinet>> {
        let link = self.project.as_ref()?;
        let t = link.project.objects();
        let place = match row.place.trim() {
            "" if row.page > 0 => self.plant_and_place(row.page).1,
            p => p.trim_start_matches('+').to_string(),
        };
        let at_place = t.cabinets.iter().find(|(_, c)| !place.is_empty() && t.locations.get(c.location).is_some_and(|l| l.code == place)).map(|(id, _)| id);
        let plant = link.project.plant_of(code, Some(link.schematic)).and_then(|id| t.plants.get(id));
        at_place.or_else(|| plant.and_then(|p| p.cabinet))
    }

    /// How a person recognises an object of the project file.
    fn object_name(&self, id: kxproject::ObjectId) -> String {
        self.project.as_ref().map(|l| l.project.label(id)).unwrap_or_else(|| id.code())
    }
}

/// The objects of the project file the rows show; a row without one is refused.
fn objects_of(refs: &[RowRef]) -> Result<Vec<kxproject::ObjectId>, String> {
    let mut out = Vec::new();
    for r in refs {
        if r.objects.is_empty() {
            return Err("Eine der Zeilen steht nicht in der Projektdatei (nur gezeichnet); sie lässt sich hier nicht löschen.".into());
        }
        for o in &r.objects {
            if !out.contains(o) {
                out.push(*o);
            }
        }
    }
    Ok(out)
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
fn next_cable_tag<'a>(cables: impl Iterator<Item = &'a kxmodel::Cable>, plant: &str, place: &str) -> String {
    let number = |t: &str| t.trim_start_matches('-').strip_prefix(['W', 'w']).and_then(|n| n.parse::<u32>().ok());
    let high = cables.filter(|c| c.plant == plant && c.place == place).filter_map(|c| number(&c.tag)).max().unwrap_or(0);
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
        assert_eq!(next_cable_tag(devs.cables().iter(), "L01", "UV1"), "W4");
        assert_eq!(next_cable_tag(devs.cables().iter(), "L01", "UV3"), "W1");
        let rows = [RowRef { tag: Some(TagId::Cable(CableId::from_i64(1))), ..RowRef::default() }, RowRef { tag: Some(TagId::Device(kxmodel::DeviceId::from_i64(5))), ..RowRef::default() }];
        assert_eq!(cables_of(&rows[..1]), Ok(vec![CableId::from_i64(1)]));
        assert!(cables_of(&rows).is_err(), "a device row is no cable");
    }
}
