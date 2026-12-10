//! The book of a kloxy project: sheets added from a form and deleted, and the data fields of the forms that follow
//! from the book. As in EWF a new sheet takes plant and place of the sheet before it, and deleting a sheet takes its
//! devices out of the register and the links to them with it.

use super::{refused, unlink, Project};
use crate::file::{FormKind, Item, Part, SheetEntry, SheetFile};
use crate::map;
use kxmodel::edit::{Book, EditError, FormDef, SheetEdit, SheetInfo};
use kxmodel::form::{self, BookFacts, SheetFacts};
use kxmodel::{Field, SheetId};
use std::collections::HashSet;

/// Reads forms for new sheets; the layer that knows their format plugs it into the store.
pub trait FormReader: Send + Sync {
    /// Sheet `id` numbered `number` made from `form` on `day` (`yyyy-mm-dd`): its head and elements as the form has
    /// them, without the devices of the form.
    fn sheet(&self, form: &FormDef, id: u32, number: i64, day: &str) -> Result<SheetFile, EditError>;
}

fn read_error(e: crate::io::ReadError) -> EditError {
    EditError::Refused(e.to_string())
}

/// The key of a data field.
fn field_key(i: &Item) -> Option<&str> {
    match i {
        Item::Form { form: FormKind::Field(k), .. } => Some(k.trim()),
        _ => None,
    }
}

/// The text of the field `key` on `f`, if the sheet has one.
fn field_on<'a>(f: &'a SheetFile, key: &str) -> Option<&'a str> {
    f.items.iter().find(|i| field_key(i) == Some(key)).and_then(|i| match i {
        Item::Form { text, .. } => text.as_deref(),
        _ => None,
    })
}

/// The facts of a sheet; a sheet written before the head kept title, index and created date has the first two
/// estimated from its fields.
fn sheet_facts(f: &SheetFile, number: i64) -> SheetFacts {
    let h = &f.head;
    let old = h.title.is_empty() && h.index.is_empty() && h.created.is_empty();
    let or_field = |own: &str, key: &str| if old { field_on(f, key).unwrap_or_default().to_string() } else { own.to_string() };
    SheetFacts { number, title: or_field(&h.title, "Pge_tit_0"), plant: h.plant.clone(), place: h.place.clone(), index: or_field(&h.index, "Pge_idx"), created: h.created.clone() }
}

impl Project {
    /// Plugs in the reader of the forms for new sheets.
    pub fn set_forms(&mut self, forms: Option<std::sync::Arc<dyn FormReader>>) {
        self.forms = forms;
    }

    /// The three project texts; a project written before they were kept has them from the fields of its first sheet
    /// that shows them.
    fn project_texts(&self) -> [String; 3] {
        let own = &self.folder.data.project.texts;
        if own.iter().any(|t| !t.is_empty()) {
            return own.clone();
        }
        let keys = ["Pro_0", "Pro_1", "Pro_2"];
        let shows = self.folder.data.project.sheets.iter().filter_map(|s| self.folder.loaded(s.id)).find(|f| keys.iter().any(|k| field_on(f, k).is_some()));
        shows.map(|f| keys.map(|k| field_on(f, k).unwrap_or_default().to_string())).unwrap_or_default()
    }

    /// Fills the data fields of every sheet from the book; only fields whose text differs change. Every sheet is read.
    fn refresh_fields(&mut self) -> Result<(), EditError> {
        self.load_all().map_err(read_error)?;
        let book = BookFacts { numbers: self.folder.data.project.sheets.iter().map(|s| s.number).collect(), project: self.project_texts() };
        let entries = self.folder.data.project.sheets.clone();
        for e in entries {
            let f = self.folder.sheet(e.id).map_err(read_error)?;
            let facts = sheet_facts(f, e.number);
            let header = map::header(&f.head.header);
            for item in f.items.iter_mut() {
                let Item::Form { form: FormKind::Field(key), text, outline, .. } = item else { continue };
                let key = key.trim();
                let want = match key {
                    "Pge_path" => match outline {
                        Some(o) => form::path_text(e.number, &header, (o[0] + o[2]) / 2.0),
                        None => continue,
                    },
                    // a sheet without its created date keeps the date its fields show
                    k if k.starts_with("Pge_cre_") && facts.created.is_empty() => continue,
                    k => match form::field_text(k, &facts, &book) {
                        Some(t) => t,
                        None => continue,
                    },
                };
                // an empty field has no text, as in EWF
                if text.as_deref().unwrap_or_default() != want {
                    *text = (!want.is_empty()).then_some(want);
                }
            }
        }
        self.forget_all();
        Ok(())
    }

    fn add_sheet(&mut self, number: i64, title: &str, form: &FormDef) -> Result<SheetId, EditError> {
        let reader = self.forms.clone().ok_or_else(|| refused("Blätter aus einem Formular anlegen"))?;
        let sheets = &self.folder.data.project.sheets;
        if sheets.iter().any(|s| s.number == number) {
            return Err(EditError::Refused(format!("Blatt {number} existiert bereits")));
        }
        if !(1..=9999).contains(&number) {
            return Err(EditError::Refused("Blattnummer 1…9999".into()));
        }
        // the fields of every sheet follow: read them all before anything changes
        self.load_all().map_err(read_error)?;
        let sheets = &self.folder.data.project.sheets;
        // plant and place like the sheet before the new one (or the first sheet)
        let before = sheets.iter().filter(|s| s.number < number).max_by_key(|s| s.number).or(sheets.first()).map(|s| (s.id, s.number));
        let (plant, place) = match before {
            Some((id, n)) => {
                let facts = sheet_facts(self.folder.sheet(id).map_err(read_error)?, n);
                (facts.plant, facts.place)
            }
            None => Default::default(),
        };
        let day = form::today();
        let id = self.folder.data.project.next_sheet;
        let mut f = reader.sheet(form, id, number, &day)?;
        f.head.title = title.to_string();
        f.head.index = "-".into();
        f.head.created = day;
        f.head.plant = plant;
        f.head.place = place;
        let p = &mut self.folder.data.project;
        p.next_sheet += 1;
        let at = p.sheets.iter().position(|s| s.number > number).unwrap_or(p.sheets.len());
        p.sheets.insert(at, SheetEntry { id, number });
        self.folder.put_sheet(f);
        self.refresh_fields()?;
        Ok(SheetId::from_u32(id))
    }

    fn delete_sheet(&mut self, sheet: SheetId) -> Result<(), EditError> {
        let id = sheet.as_u32();
        if !self.folder.data.project.sheets.iter().any(|s| s.id == id) {
            return Err(EditError::NoSheet(sheet));
        }
        self.load_all().map_err(read_error)?;
        let on_sheet = |f: &SheetFile| f.items.iter().filter_map(|i| if let Item::Device(d) = i { d.placement } else { None }).collect::<Vec<i64>>();
        let mut gone: HashSet<i64> = self.folder.data.placements.iter().filter(|p| p.sheet == id).map(|p| p.id).collect();
        gone.extend(self.folder.loaded(id).map(on_sheet).unwrap_or_default());
        // parts on other sheets whose main symbol goes lose the link and their reference text
        let location = map::field_rec(&Field::Location);
        let others: Vec<u32> = self.folder.data.project.sheets.iter().map(|s| s.id).filter(|s| *s != id).collect();
        for other in others {
            let f = self.folder.sheet(other).map_err(read_error)?;
            for item in f.items.iter_mut() {
                let Item::Device(d) = item else { continue };
                if !d.master.is_some_and(|m| gone.contains(&m)) {
                    continue;
                }
                d.master = None;
                for part in d.parts.iter_mut() {
                    if let Part::Text { field, text, .. } = part {
                        if *field == location {
                            text.clear();
                        }
                    }
                }
            }
        }
        let data = &mut self.folder.data;
        data.placements.retain(|p| !gone.contains(&p.id));
        unlink(&mut data.placements, &gone);
        data.project.sheets.retain(|s| s.id != id);
        self.folder.drop_sheet(id);
        self.refresh_fields()
    }
}

impl Book for Project {
    fn sheets(&self) -> Vec<SheetInfo> {
        let title = |e: &SheetEntry| match self.folder.loaded(e.id) {
            Some(f) => sheet_facts(f, e.number).title,
            None => self.folder.stored(e.id).map(|f| sheet_facts(&f, e.number).title).unwrap_or_default(),
        };
        self.folder.data.project.sheets.iter().map(|e| SheetInfo { number: e.number, title: title(e) }).collect()
    }

    fn open_sheet(&mut self, number: i64) -> Option<SheetId> {
        let id = self.folder.data.project.sheets.iter().find(|s| s.number == number)?.id;
        self.folder.sheet(id).ok()?;
        Some(SheetId::from_u32(id))
    }

    fn apply_sheet(&mut self, edit: &SheetEdit) -> Result<Option<SheetId>, EditError> {
        match edit {
            SheetEdit::Add { number, title, form } => self.add_sheet(*number, title, form).map(Some),
            SheetEdit::Delete { sheet } => self.delete_sheet(*sheet).map(|_| None),
        }
    }
}
