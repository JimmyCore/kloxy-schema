//! What the project structure keeps besides the sheets' contents: the names of plants and places, the project texts and
//! the kind of a sheet the user chose.

use super::Project;
use crate::file::{AttributeRec, GeneratedRec, Levels, LogoRec};
use crate::map;
use kxmodel::edit::EditError;
use kxmodel::{Known, SheetId, SheetKind};
use std::collections::BTreeMap;

impl Project {
    /// The names of the plants and places.
    pub fn levels(&self) -> &Levels {
        &self.folder.data.project.levels
    }

    /// Replaces the names of the plants and places; returns whether that changed anything.
    pub fn set_levels(&mut self, levels: Levels) -> bool {
        std::mem::replace(&mut self.folder.data.project.levels, levels.clone()) != levels
    }

    /// The letter profile the tags follow (`din40719`, `81346-2009`); empty is DIN 40719.
    pub fn tag_profile(&self) -> &str {
        &self.folder.data.project.tag_profile
    }

    /// Sets the letter profile; returns whether that changed anything.
    pub fn set_tag_profile(&mut self, id: &str) -> bool {
        std::mem::replace(&mut self.folder.data.project.tag_profile, id.to_string()) != id
    }

    /// The values of the project's own settings, by key.
    pub fn settings(&self) -> &BTreeMap<String, serde_json::Value> {
        &self.folder.data.project.settings
    }

    /// Sets the value of a setting, or takes it away (`None`: the setting follows the level above); returns whether
    /// that changed anything.
    pub fn set_setting(&mut self, key: &str, value: Option<serde_json::Value>) -> bool {
        let settings = &mut self.folder.data.project.settings;
        match value {
            Some(v) => settings.insert(key.to_string(), v.clone()) != Some(v),
            None => settings.remove(key).is_some(),
        }
    }

    /// Replaces all settings as they are (what another store holds); returns whether that changed anything.
    pub fn put_settings(&mut self, settings: BTreeMap<String, serde_json::Value>) -> bool {
        std::mem::replace(&mut self.folder.data.project.settings, settings.clone()) != settings
    }

    /// The three project texts the forms show (project number, name, and addition).
    pub fn project_texts(&self) -> &[String; 3] {
        &self.folder.data.project.texts
    }

    /// Replaces the project texts; the fields of every form show them. Returns whether that changed anything.
    pub fn set_project_texts(&mut self, texts: [String; 3]) -> Result<bool, EditError> {
        if self.folder.data.project.texts == texts {
            return Ok(false);
        }
        self.folder.data.project.texts = texts;
        self.load_all().map_err(super::book::read_error)?;
        self.refresh_fields(None)?;
        Ok(true)
    }

    /// The attributes of the project besides its three texts; `None` while the project has set none.
    pub fn attributes(&self) -> Option<&[AttributeRec]> {
        self.folder.data.project.attributes.as_deref()
    }

    /// Replaces the attributes; returns whether that changed anything. Writing them into the free fields of the forms is
    /// the caller's: it names the field and the text through the operations.
    pub fn set_attributes(&mut self, attributes: Vec<AttributeRec>) -> bool {
        let new = Some(attributes);
        std::mem::replace(&mut self.folder.data.project.attributes, new.clone()) != new
    }

    /// What the schematic received from its project file; `None` while it never received any.
    pub fn received(&self) -> Option<&crate::file::ReceivedRec> {
        self.folder.data.project.received.as_ref()
    }

    /// Sets what the schematic received (an empty record takes it away); returns whether that changed anything.
    pub fn set_received(&mut self, received: crate::file::ReceivedRec) -> bool {
        let new = Some(received).filter(|r| *r != Default::default());
        std::mem::replace(&mut self.folder.data.project.received, new.clone()) != new
    }

    /// The project articles and data points of a schematic that belongs to no project, as the text of a project file;
    /// empty while it has none.
    pub fn own_objects(&self) -> &str {
        &self.folder.data.objects
    }

    /// Sets the own objects (an empty text takes them away); returns whether that changed anything.
    pub fn set_own_objects(&mut self, text: String) -> bool {
        let new = if text.trim().is_empty() { String::new() } else { text };
        std::mem::replace(&mut self.folder.data.objects, new.clone()) != new
    }

    /// The PLC record of the project; `None` while it has none.
    pub fn plc(&self) -> Option<&kxmodel::PlcRecord> {
        self.folder.data.project.plc.as_ref()
    }

    /// Sets the PLC record (an empty one takes it away); returns whether that changed anything.
    pub fn set_plc(&mut self, plc: kxmodel::PlcRecord) -> bool {
        let new = (!plc.is_empty()).then_some(plc);
        std::mem::replace(&mut self.folder.data.project.plc, new.clone()) != new
    }

    /// The sheets the list `key` was written on (`devices`, `io`, `parts`), in order; a sheet the book no longer has is left out.
    pub fn table_sheets(&self, key: &str) -> Vec<SheetId> {
        let book = &self.folder.data.project.sheets;
        self.folder.data.project.tables.get(key).into_iter().flatten().filter(|id| book.iter().any(|s| s.id == **id)).map(|id| SheetId::from_u32(*id)).collect()
    }

    /// Sets the sheets of the list `key` (none takes the list away); returns whether that changed anything.
    pub fn set_table_sheets(&mut self, key: &str, sheets: &[SheetId]) -> bool {
        let tables = &mut self.folder.data.project.tables;
        let ids: Vec<u32> = sheets.iter().map(|s| s.as_u32()).collect();
        if ids.is_empty() {
            return tables.remove(key).is_some();
        }
        tables.insert(key.to_string(), ids.clone()).as_ref() != Some(&ids)
    }

    /// The cabinet views and the sizes of the device types of the project; `None` while it has none.
    pub fn cabinets(&self) -> Option<&kxmodel::Cabinets> {
        self.folder.data.project.cabinets.as_ref()
    }

    /// Sets the cabinet views (empty ones take them away); returns whether that changed anything.
    pub fn set_cabinets(&mut self, cabinets: kxmodel::Cabinets) -> bool {
        let new = (!cabinets.is_empty()).then_some(cabinets);
        std::mem::replace(&mut self.folder.data.project.cabinets, new.clone()) != new
    }

    /// The logo the forms show; `None` while the project has none.
    pub fn logo(&self) -> Option<&LogoRec> {
        self.folder.data.project.logo.as_ref()
    }

    /// Sets the logo (`None` takes it away); returns whether that changed anything. The caller has the sheets drawn again.
    pub fn set_logo(&mut self, logo: Option<LogoRec>) -> bool {
        std::mem::replace(&mut self.folder.data.project.logo, logo.clone()) != logo
    }

    /// What the generator drew; `None` while nothing was generated.
    pub fn generated(&self) -> Option<&GeneratedRec> {
        self.folder.data.project.generated.as_ref()
    }

    /// Sets what the generator drew (`None` takes it away); returns whether that changed anything.
    pub fn set_generated(&mut self, generated: Option<GeneratedRec>) -> bool {
        std::mem::replace(&mut self.folder.data.project.generated, generated.clone()) != generated
    }

    /// Sets the kind of `sheet` by choice (`Some`) or leaves it to be estimated from the drawing (`None`); returns
    /// whether that changed anything.
    pub fn set_sheet_kind(&mut self, sheet: SheetId, kind: Option<SheetKind>) -> Result<bool, EditError> {
        let id = sheet.as_u32();
        let value = match kind {
            Some(k) => Known::set(k),
            None => Known::estimated(kxmodel::edit::Store::sheet(self, sheet).ok_or(EditError::NoSheet(sheet))?.estimated_kind().value),
        };
        let head = &mut self.folder.sheet(id).map_err(super::book::read_error)?.head;
        let new = map::known_rec(&value, |k| map::sheet_kind_rec(*k));
        let changed = std::mem::replace(&mut head.kind, new.clone()) != new;
        self.forget(id);
        Ok(changed)
    }
}
