//! The keys of the data fields of a form, typed. A form file names a field by a short key (`Pge_num`); the model reads it
//! into one of these, and what it does not know stays as it was written.

use super::FREE_FIELD;

/// What a field of a title block shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKey {
    /// number of the sheet
    SheetNumber,
    /// number of the last sheet of the book
    SheetLast,
    SheetNext,
    SheetPrevious,
    /// line `n` of the title (`0` is the title of the sheet)
    SheetTitle(u8),
    /// plant (`=`)
    Plant,
    /// place (`+`)
    Place,
    /// revision index
    RevisionIndex,
    /// line `n` of the project text
    Project(u8),
    /// the number of a path (`1.4`) over its column
    PathLabel,
    /// the day the sheet was made, in this date format (`dd.MM.yyyy`)
    Created(String),
    /// the day the sheet was changed last, in this date format
    Modified(String),
    /// a field the person fills in (author, checked by …)
    Free,
    /// a key this model has no meaning for, as written
    Other(String),
}

const CREATED: &str = "Pge_cre_";
const MODIFIED: &str = "Pge_mod_";
const TITLE: &str = "Pge_tit_";
const PROJECT: &str = "Pro_";

impl FieldKey {
    /// The key as a form file writes it.
    pub fn code(&self) -> String {
        match self {
            FieldKey::SheetNumber => "Pge_num".into(),
            FieldKey::SheetLast => "Pge_lst".into(),
            FieldKey::SheetNext => "Pge_nxt".into(),
            FieldKey::SheetPrevious => "Pge_prv".into(),
            FieldKey::SheetTitle(n) => format!("{TITLE}{n}"),
            FieldKey::Plant => "Pge_anl".into(),
            FieldKey::Place => "Pge_ort".into(),
            FieldKey::RevisionIndex => "Pge_idx".into(),
            FieldKey::Project(n) => format!("{PROJECT}{n}"),
            FieldKey::PathLabel => "Pge_path".into(),
            FieldKey::Created(f) => format!("{CREATED}{f}"),
            FieldKey::Modified(f) => format!("{MODIFIED}{f}"),
            FieldKey::Free => FREE_FIELD.into(),
            FieldKey::Other(k) => k.clone(),
        }
    }

    /// The field a key written in a form stands for.
    pub fn parse(key: &str) -> FieldKey {
        match key {
            "Pge_num" => FieldKey::SheetNumber,
            "Pge_lst" => FieldKey::SheetLast,
            "Pge_nxt" => FieldKey::SheetNext,
            "Pge_prv" => FieldKey::SheetPrevious,
            "Pge_path" => FieldKey::PathLabel,
            "Pge_anl" => FieldKey::Plant,
            "Pge_ort" => FieldKey::Place,
            "Pge_idx" => FieldKey::RevisionIndex,
            FREE_FIELD => FieldKey::Free,
            k => {
                // one digit, as written: `Pro_01` is not line 1
                let line = |prefix: &str| k.strip_prefix(prefix).filter(|n| n.len() == 1).and_then(|n| n.parse::<u8>().ok());
                if let Some(f) = k.strip_prefix(CREATED) {
                    FieldKey::Created(f.to_string())
                } else if let Some(f) = k.strip_prefix(MODIFIED) {
                    FieldKey::Modified(f.to_string())
                } else if let Some(n) = line(TITLE) {
                    FieldKey::SheetTitle(n)
                } else if let Some(n) = line(PROJECT) {
                    FieldKey::Project(n)
                } else {
                    FieldKey::Other(k.to_string())
                }
            }
        }
    }

    /// Does the book fill the field (the person does not)?
    pub fn is_data(&self) -> bool {
        !matches!(self, FieldKey::Free | FieldKey::Other(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_reads_into_a_field_and_writes_back_as_it_was() {
        for k in [
            "Pge_num",
            "Pge_lst",
            "Pge_nxt",
            "Pge_prv",
            "Pge_tit_0",
            "Pge_tit_1",
            "Pge_anl",
            "Pge_ort",
            "Pge_idx",
            "Pro_0",
            "Pro_1",
            "Pro_2",
            "Pro_3",
            "Pro_01",
            "Pro_",
            "Pge_path",
            "0",
            "Pge_cre_dd.MM.yyyy",
            "Pge_cre_",
            "Pge_mod_dd.MM.yyyy",
            "Pge_vis",
            "Pge_cnt",
            "Seite",
            "",
        ] {
            assert_eq!(FieldKey::parse(k).code(), k, "{k}");
        }
        assert_eq!(FieldKey::parse("Pge_cre_d.M.yy"), FieldKey::Created("d.M.yy".into()));
        assert_eq!(FieldKey::parse("Pro_3"), FieldKey::Project(3));
        assert_eq!(FieldKey::parse("Pge_tit_1"), FieldKey::SheetTitle(1));
        assert_eq!(FieldKey::parse("Pro_01"), FieldKey::Other("Pro_01".into()));
        assert_eq!(FieldKey::parse("Pge_vis"), FieldKey::Other("Pge_vis".into()));
    }

    #[test]
    fn the_book_fills_data_fields_only() {
        assert!(FieldKey::parse("Pge_num").is_data());
        assert!(FieldKey::parse("Pge_cre_yyyy").is_data());
        assert!(!FieldKey::parse("0").is_data());
        assert!(FieldKey::parse("Pge_path").is_data());
        assert!(!FieldKey::parse("Seite").is_data());
    }
}
