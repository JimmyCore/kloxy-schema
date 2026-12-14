//! What the project keeps about its forms besides their drawing: the list areas a company set.

use super::Project;
use kxmodel::form::layout::ListArea;
use kxmodel::SheetId;

impl Project {
    /// The name of the form `sheet` is drawn on.
    pub fn form_name(&self, sheet: SheetId) -> Option<String> {
        let id = sheet.as_u32();
        match self.folder.loaded(id) {
            Some(f) => f.head.form.clone(),
            None => self.folder.stored(id)?.head.form,
        }
    }

    /// The list areas set for the form `name`; empty while the form has none (lists use the area made from its drawing).
    pub fn form_list_areas(&self, name: &str) -> &[ListArea] {
        self.folder.data.forms.iter().find(|f| f.name == name).map(|f| f.list_areas.as_slice()).unwrap_or_default()
    }

    /// Sets the list areas of the form `name`; returns whether that changed anything. A form the project does not have
    /// changes nothing.
    pub fn set_form_list_areas(&mut self, name: &str, areas: Vec<ListArea>) -> bool {
        match self.folder.data.forms.iter_mut().find(|f| f.name == name) {
            Some(f) if f.list_areas != areas => {
                f.list_areas = areas;
                true
            }
            _ => false,
        }
    }
}
