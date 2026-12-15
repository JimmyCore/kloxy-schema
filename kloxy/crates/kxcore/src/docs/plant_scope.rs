//! Where a plant code must be unique: in its schematic (another schematic of the project may use it) or in the whole
//! project. The company sets the value new projects start with; a project keeps its own in its head.

use crate::base::settings::PLANTS_CODE_SCOPE;
use crate::workspace::{Document, Workspace};
use kxproject::{Edit, PlantScope};

impl Document {
    /// The rule a new project of this schematic starts with: the company's.
    pub(crate) fn plant_scope_for_new(&self) -> PlantScope {
        PlantScope::from_code(&PLANTS_CODE_SCOPE.value_in(self)).unwrap_or_default()
    }
}

impl Workspace {
    /// Sets the rule of the open project (`None`: the company's). Refused with the codes used twice when the project
    /// has plants that would break it.
    pub(crate) fn set_plant_scope(&mut self, v: Option<&str>) -> Result<String, String> {
        if self.doc.project.is_none() {
            return Err("Das Schema gehört zu keinem Projekt: die Regel gilt für ein Projekt.".into());
        }
        let scope = match v {
            Some(code) => PlantScope::from_code(code).ok_or_else(|| format!("«{code}» ist keine Regel für Anlagenkennzeichen: schema oder projekt."))?,
            None => self.doc.plant_scope_for_new(),
        };
        let out = self.project_change(|p| {
            if p.head().plant_scope == scope {
                return Ok((vec![], format!("Anlagenkennzeichen: {} gilt schon.", scope.label())));
            }
            let clashes = p.plant_clashes(scope);
            if !clashes.is_empty() {
                return Err(format!("Nicht möglich, diese Anlagenkennzeichen kommen mehrfach vor: {}. Zuerst umbenennen.", clashes.join("; ")));
            }
            let mut head = p.head().clone();
            head.plant_scope = scope;
            let a = p.apply(&Edit::SetHead(head)).map_err(|e| e.to_string())?;
            Ok((vec![a.delta], format!("Anlagenkennzeichen eindeutig: {}.", scope.label())))
        });
        if out.ok {
            Ok(out.message)
        } else {
            Err(out.message)
        }
    }
}
