//! The rules of the catalogue that need a profile or the sheets of the whole book: conductor colours by potential,
//! cross references and contact mirrors, the documents and the title block. Each reads the model, so both stores give
//! the same findings.

use crate::workspace::Document;
use kxmodel::norm::Finding;
use kxmodel::norm_rules::{conductor_colour_findings, core_colour_findings, form_findings, order_findings, title_block_findings, ConductorColours, CoreColour, DocumentProfile, SheetDoc};
use kxmodel::{FormKind, Sheet};
use std::sync::Arc;

impl Document {
    /// The colours the potentials ask for. A profile of a norm or a client will set them; until then the colours of
    /// IEC 60445.
    pub(crate) fn conductor_colours(&self) -> ConductorColours {
        ConductorColours::default()
    }

    /// What the book of documents has to look like. A profile will set it; until then the order of the document kinds.
    pub(crate) fn document_profile(&self) -> DocumentProfile {
        DocumentProfile::default()
    }

    /// The conductors and cable cores whose chosen colour does not fit their potential.
    pub(crate) fn colour_findings(&mut self) -> Vec<Finding> {
        if !self.has_project() {
            return vec![];
        }
        let table = self.conductor_colours();
        let sheets: Vec<(i64, Arc<Sheet>)> = self.sheet_models().into_iter().filter(|(_, n, _)| !self.is_principle_sheet(*n)).map(|(_, n, m)| (n, m)).collect();
        let mut out = conductor_colour_findings(&table, &sheets);
        let overrides = self.core_overrides();
        let cores: Vec<CoreColour> = self
            .cable_cores(&overrides)
            .into_iter()
            .map(|c| CoreColour { objs: self.locate_symbol(c.page, c.sym), label: c.key(), page: c.page, potential: c.potential, colour: c.core_color })
            .collect();
        out.extend(core_colour_findings(&table, &cores));
        out
    }

    /// The cross references and contact mirrors of all sheets that do not show what the register says.
    pub(crate) fn reference_findings(&self) -> Vec<Finding> {
        if !self.has_project() {
            return vec![];
        }
        let devices = self.devices();
        self.sheet_models().into_iter().flat_map(|(_, n, m)| kxmodel::references::reference_findings(n, &m, &devices)).collect()
    }

    /// The order of the documents and the kinds the profile requires.
    pub(crate) fn document_findings(&self) -> Vec<Finding> {
        let profile = self.document_profile();
        let titles: std::collections::HashMap<i64, String> = self.book().map(|b| b.sheets().into_iter().map(|s| (s.number, s.title)).collect()).unwrap_or_default();
        let sheets = self.sheet_models();
        let book: Vec<SheetDoc> = sheets
            .iter()
            .map(|(_, n, m)| {
                let title = titles.get(n).cloned().unwrap_or_default();
                let title_field = m.form_items.iter().find(|f| matches!(&f.kind, FormKind::Field(k) if kxewf::model::is_title_field(k))).map(|f| f.id);
                SheetDoc { page: *n, kind: profile.kind_of(m, &title, self.is_principle_sheet(*n)), title, title_field }
            })
            .collect();
        order_findings(&profile, &book)
    }

    /// The title blocks: the forms that lack a field of ISO 7200, and the fields the profile asks to be filled.
    pub(crate) fn form_findings(&self) -> Vec<Finding> {
        let profile = self.document_profile();
        let sheets = self.sheet_models();
        let forms: Vec<(i64, kxmodel::form::layout::Form)> = match self.book() {
            Some(b) => sheets.iter().filter_map(|(id, n, _)| Some((*n, b.form(*id)?))).collect(),
            None => vec![],
        };
        let mut out = form_findings(&profile, &forms.iter().map(|(n, f)| (*n, f)).collect::<Vec<_>>());
        for (_, n, m) in &sheets {
            out.extend(title_block_findings(&profile, *n, m));
        }
        out
    }
}
