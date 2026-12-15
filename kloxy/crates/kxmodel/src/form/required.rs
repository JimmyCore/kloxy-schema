//! The fields a title block has to show after ISO 7200 (data fields in title blocks of technical documents): who owns
//! the document, its number, title and type, who made and who approved it, the date, the revision and the sheet.

use super::keys::{FieldFormat, FieldKey};
use super::layout::Form;

/// A field ISO 7200 asks of a title block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TitleField {
    Owner,
    Identifier,
    Title,
    DocumentType,
    Creator,
    Approver,
    Date,
    Revision,
    SheetNumber,
}

impl TitleField {
    pub const ALL: [TitleField; 9] = [
        TitleField::Owner,
        TitleField::Identifier,
        TitleField::Title,
        TitleField::DocumentType,
        TitleField::Creator,
        TitleField::Approver,
        TitleField::Date,
        TitleField::Revision,
        TitleField::SheetNumber,
    ];

    /// The id a profile stores the field under.
    pub fn id(self) -> &'static str {
        match self {
            TitleField::Owner => "owner",
            TitleField::Identifier => "identifier",
            TitleField::Title => "title",
            TitleField::DocumentType => "document_type",
            TitleField::Creator => "creator",
            TitleField::Approver => "approver",
            TitleField::Date => "date",
            TitleField::Revision => "revision",
            TitleField::SheetNumber => "sheet_number",
        }
    }

    /// The field of an id.
    pub fn from_id(id: &str) -> Option<TitleField> {
        TitleField::ALL.into_iter().find(|f| f.id() == id.trim())
    }

    /// The name the user reads. German.
    pub fn label(self) -> &'static str {
        match self {
            TitleField::Owner => "Eigentümer (Firma oder Logo)",
            TitleField::Identifier => "Dokumentnummer",
            TitleField::Title => "Titel",
            TitleField::DocumentType => "Dokumentart (DCC)",
            TitleField::Creator => "Ersteller",
            TitleField::Approver => "Freigabe",
            TitleField::Date => "Ausgabedatum",
            TitleField::Revision => "Revisionsindex",
            TitleField::SheetNumber => "Blattnummer",
        }
    }

    /// Does the data field `key` show this?
    fn shown_by(self, key: &FieldKey) -> bool {
        let data = |paths: &[&str]| matches!(key, FieldKey::Data(d) if paths.contains(&d.path.as_str()));
        match self {
            TitleField::Owner => matches!(key, FieldKey::Data(d) if d.path.starts_with("project.own.") || d.path.starts_with("project.installer.")),
            TitleField::Identifier => matches!(key, FieldKey::Project(_)) || data(&["project.number", "document.number"]),
            TitleField::Title => *key == FieldKey::SheetTitle(0) || data(&["title", "document.title"]),
            TitleField::DocumentType => data(&["document.dcc", "document.kind"]),
            TitleField::Creator | TitleField::Approver => false,
            TitleField::Date => matches!(key, FieldKey::Created(_) | FieldKey::Modified(_)) || matches!(key, FieldKey::Data(d) if matches!(d.format, FieldFormat::Date(_))),
            TitleField::Revision => *key == FieldKey::RevisionIndex || data(&["revision", "document.revision"]),
            TitleField::SheetNumber => *key == FieldKey::SheetNumber || data(&["number"]),
        }
    }

    /// The words of a printed label that name a field the person fills in (`Bearb.`, `Gepr.`).
    fn label_words(self) -> &'static [&'static str] {
        match self {
            TitleField::Creator => &["bearb", "gez", "erstellt", "zeichner", "drawn", "created"],
            TitleField::Approver => &["gepr", "freig", "genehm", "approved", "checked"],
            _ => &[],
        }
    }
}

/// The fields of ISO 7200 the title block of `form` lacks, in the order of [`TitleField::ALL`]. A field the person fills
/// in counts by its printed label; the owner also by a logo.
pub fn missing(form: &Form) -> Vec<TitleField> {
    let tb = &form.title_block;
    let keys: Vec<&FieldKey> = tb.fields.iter().chain(form.zones.fields.iter()).map(|f| &f.key).collect();
    let labelled = |f: TitleField| {
        let free = tb.fields.iter().any(|x| x.key == FieldKey::Free);
        free && tb.texts.iter().any(|(_, t)| {
            let t = t.to_lowercase();
            f.label_words().iter().any(|w| t.contains(w))
        })
    };
    TitleField::ALL
        .into_iter()
        .filter(|f| {
            let shown = keys.iter().any(|k| f.shown_by(k)) || labelled(*f) || (*f == TitleField::Owner && tb.logo.is_some());
            !shown
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::layout::{FormField, TitleBlock};

    fn field(code: &str) -> FormField {
        FormField { key: FieldKey::parse(code), rect: [0.0; 4], text: String::new() }
    }

    fn form(fields: &[&str], texts: &[&str], logo: bool) -> Form {
        let mut f = Form::of("Test", &crate::Sheet::default());
        f.title_block =
            TitleBlock { fields: fields.iter().map(|c| field(c)).collect(), texts: texts.iter().map(|t| ([0.0; 4], t.to_string())).collect(), logo: logo.then_some([0.0; 4]), ..TitleBlock::default() };
        f
    }

    #[test]
    fn a_title_block_without_a_revision_index_is_flagged() {
        let full = ["Pro_0", "Pge_tit_0", "kx:document.dcc", "0", "Pge_cre_dd.MM.yyyy", "Pge_idx", "Pge_num"];
        let texts = ["Bearb.", "Gepr."];
        assert!(missing(&form(&full, &texts, true)).is_empty());
        let without: Vec<&str> = full.iter().copied().filter(|c| *c != "Pge_idx").collect();
        assert_eq!(missing(&form(&without, &texts, true)), vec![TitleField::Revision]);
        assert_eq!(missing(&form(&full, &["Bearb."], false)), vec![TitleField::Owner, TitleField::Approver]);
        assert!(!missing(&form(&["Pro_0"], &[], false)).contains(&TitleField::Identifier));
        assert!(missing(&form(&["kx:revision|index", "kx:project.handover|date:dd.MM.yyyy"], &[], false)).iter().all(|f| *f != TitleField::Revision && *f != TitleField::Date));
    }
}
