//! A sheet template: what a new sheet takes from it, kept as a file of its own. The form (frame, title block), the
//! elements drawn on it and the kind and title the sheet starts with. A template is not tied to a project: the devices
//! and symbols it names travel with it as in a [`Drawing`].

use crate::drawing::Drawing;
use crate::file::{FormRec, Origin, SheetKind};
use crate::store::Project;
use kxmodel::{ElementId, SheetId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Extension of a template kept as a file.
pub const EXTENSION: &str = "kxt";

/// The value of `format` in a template file.
pub const FORMAT: &str = "kloxy-sheet-template";

/// The version this crate writes and reads.
pub const VERSION: u32 = 1;

/// A sheet template (`<name>.kxt`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SheetTemplate {
    /// always `kloxy-sheet-template`
    pub format: String,
    pub version: u32,
    /// title a new sheet gets when none is given
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// the kind the person chose for the sheet; without it the kind is estimated from what is drawn
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<SheetKind>,
    /// the form the sheet is drawn on; without one a new sheet takes the form of the company
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<FormRec>,
    /// everything on the sheet except the form
    pub drawing: Drawing,
}

impl Default for SheetTemplate {
    fn default() -> Self {
        SheetTemplate { format: FORMAT.into(), version: VERSION, title: String::new(), kind: None, form: None, drawing: Drawing::default() }
    }
}

impl SheetTemplate {
    /// The template as the text of its file.
    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// The template of a file's text. Text over the limits of the files, of another format or of a newer version is
    /// refused with a message.
    pub fn from_text(text: &str) -> Result<SheetTemplate, String> {
        crate::io::check_text(text, "Vorlage")?;
        let t: SheetTemplate = serde_json::from_str(text).map_err(|e| format!("Die Vorlage ist nicht lesbar: {e}"))?;
        if t.format != FORMAT {
            return Err("Die Datei ist keine kloxy-Blattvorlage.".into());
        }
        if t.version > VERSION {
            return Err(format!("Die Vorlage hat die Version {}, dieses Programm liest bis Version {VERSION}.", t.version));
        }
        Ok(t)
    }

    /// The template of a file, read within the limits of the files.
    pub fn load(path: &std::path::Path) -> Result<SheetTemplate, String> {
        let data = crate::io::read_limited(path).map_err(|e| format!("{}: {e}", path.display()))?;
        SheetTemplate::from_text(&String::from_utf8(data).map_err(|_| "Die Vorlage ist kein gültiger UTF-8-Text.".to_string())?)
    }

    /// Writes the template to `path`; the folder must exist.
    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        std::fs::write(path, self.to_text())
    }

    /// The sheet `sheet` of project `p` as a template; `None` when the sheet is not there.
    pub fn capture(p: &mut Project, sheet: SheetId) -> Option<SheetTemplate> {
        let (f, data) = p.folder.sheet_and_data(sheet.as_u32()).ok()?;
        let ids: Vec<ElementId> = f.head.order.iter().map(|i| ElementId::from_u32(*i)).collect();
        let form = f.head.form.as_ref().and_then(|name| data.forms.iter().find(|x| &x.name == name)).cloned();
        let kind = (f.head.kind.origin == Origin::Set).then_some(f.head.kind.value);
        Some(SheetTemplate { title: f.head.title.clone(), kind, form, drawing: Drawing::of(f, data, &ids), ..Default::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_reads_back_from_its_text_and_refuses_what_is_not_one() {
        let t = SheetTemplate { title: "Motorabgang".into(), kind: Some(SheetKind::Electrical), ..Default::default() };
        assert_eq!(SheetTemplate::from_text(&t.to_text()), Ok(t.clone()));
        assert!(SheetTemplate::from_text("no").is_err());
        let other = t.to_text().replace(FORMAT, "kloxy");
        assert!(SheetTemplate::from_text(&other).unwrap_err().contains("keine kloxy-Blattvorlage"));
        let newer = t.to_text().replace("\"version\": 1", "\"version\": 9");
        assert!(SheetTemplate::from_text(&newer).unwrap_err().contains("Version 9"));
    }
}
