//! The rules of the catalogue that need a profile or the sheets of the whole book: conductor colours by potential,
//! cross references and contact mirrors, the documents and the title block. Each reads the model, so both stores give
//! the same findings.

use crate::base::settings::{NORM_CONDUCTOR_COLOURS, NORM_COVER_WORDS, NORM_DOCUMENT_ORDER, NORM_FREE_TITLE_FIELDS, NORM_REQUIRED_DOCUMENTS, NORM_TITLE_BLOCK_FIELDS};
use crate::workspace::Document;
use kxmodel::norm::Finding;
use kxmodel::norm_rules::{conductor_colour_findings, core_colour_findings, form_findings, order_findings, title_block_findings, ConductorColours, CoreColour, DocKind, DocumentProfile, SheetDoc};
use kxmodel::{CoreColor, FormKind, PotentialKind, Sheet};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The colour one potential has to carry, as a setting stores it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColourRule {
    /// the potential by name (`L1`, `N`, `PE`, `L+`, `0V`)
    pub potential: String,
    /// the colour by its IEC 60757 code (`BN`, `BU`, `GNYE`)
    pub colour: String,
}

/// The colours of IEC 60445 as rows, the table of a company that sets nothing.
pub fn default_colour_rules() -> Vec<ColourRule> {
    let table = ConductorColours::default();
    ["L1", "L2", "L3", "N", "PE", "PEN"].into_iter().filter_map(|n| Some(ColourRule { potential: n.into(), colour: table.expected_for_name(n)?.code().into() })).collect()
}

/// The table the rows describe; a row with an unknown potential or colour says nothing.
pub fn colour_table(rows: &[ColourRule]) -> ConductorColours {
    ConductorColours::new(rows.iter().filter_map(|r| Some((PotentialKind::from_name(&r.potential)?, CoreColor::from_code(&r.colour)?))).collect())
}

/// The order of the document kinds the default profile asks for, as ids.
pub fn default_document_order() -> Vec<Vec<String>> {
    DocumentProfile::default().order.iter().map(|g| g.iter().map(|k| k.id().to_string()).collect()).collect()
}

pub fn default_required_documents() -> Vec<String> {
    DocumentProfile::default().required.iter().map(|k| k.id().to_string()).collect()
}

/// The fields ISO 7200 asks of a title block, as ids.
pub fn default_title_block_fields() -> Vec<String> {
    DocumentProfile::default().title_block.iter().map(|f| f.id().to_string()).collect()
}

pub fn default_cover_words() -> Vec<String> {
    DocumentProfile::default().cover_words
}

impl Document {
    /// The colours the potentials ask for: the setting, the colours of IEC 60445 until a company or project sets its own.
    pub fn conductor_colours(&self) -> ConductorColours {
        colour_table(&NORM_CONDUCTOR_COLOURS.value_in(self))
    }

    /// What the book of documents has to look like, from the settings.
    pub fn document_profile(&self) -> DocumentProfile {
        let kinds = |ids: Vec<String>| ids.iter().filter_map(|i| DocKind::from_id(i)).collect::<Vec<_>>();
        DocumentProfile {
            order: NORM_DOCUMENT_ORDER.value_in(self).into_iter().map(kinds).filter(|g| !g.is_empty()).collect(),
            required: kinds(NORM_REQUIRED_DOCUMENTS.value_in(self)),
            cover_words: NORM_COVER_WORDS.value_in(self),
            free_fields: NORM_FREE_TITLE_FIELDS.value_in(self),
            title_block: NORM_TITLE_BLOCK_FIELDS.value_in(self).iter().filter_map(|i| kxmodel::form::required::TitleField::from_id(i)).collect(),
            ..DocumentProfile::default()
        }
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
                let title_field = m.form_items.iter().find(|f| matches!(&f.kind, FormKind::Field(k) if kxmodel::kindcode::is_title_field(k))).map(|f| f.id);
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
