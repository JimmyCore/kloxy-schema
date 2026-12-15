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
    /// a value of the field catalog, read from the sheet (`title`, `plant.code`, `project.client.company.name`)
    Data(DataField),
    /// a key this model has no meaning for, as written
    Other(String),
}

const CREATED: &str = "Pge_cre_";
const MODIFIED: &str = "Pge_mod_";
const TITLE: &str = "Pge_tit_";
const PROJECT: &str = "Pro_";
const DATA: &str = "kx:";

/// A field that shows a value of the field catalog: its path from the sheet and how the value is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataField {
    pub path: String,
    pub format: FieldFormat,
}

/// How a data field writes its value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FieldFormat {
    /// as the catalog gives it
    #[default]
    Plain,
    Upper,
    /// a date in this pattern (`dd.MM.yyyy`)
    Date(String),
    /// a revision index: `-` while there is none
    Index,
}

impl FieldFormat {
    fn code(&self) -> String {
        match self {
            FieldFormat::Plain => String::new(),
            FieldFormat::Upper => "|upper".into(),
            FieldFormat::Date(p) => format!("|date:{p}"),
            FieldFormat::Index => "|index".into(),
        }
    }

    fn parse(s: &str) -> Option<FieldFormat> {
        Some(match s {
            "" => FieldFormat::Plain,
            "upper" => FieldFormat::Upper,
            "index" => FieldFormat::Index,
            d => FieldFormat::Date(d.strip_prefix("date:")?.to_string()),
        })
    }

    /// `value` written in this format. A date is read as `yyyy-mm-dd` or `dd.mm.yyyy`.
    pub fn apply(&self, value: &str) -> String {
        match self {
            FieldFormat::Plain => value.to_string(),
            FieldFormat::Upper => value.to_uppercase(),
            FieldFormat::Index => {
                if value.trim().is_empty() {
                    "-".into()
                } else {
                    value.to_string()
                }
            }
            FieldFormat::Date(p) => {
                let parts: Vec<&str> = value.trim().split('.').collect();
                let iso = match parts.as_slice() {
                    [d, m, y] if y.len() == 4 => format!("{y}-{m}-{d}"),
                    _ => value.trim().to_string(),
                };
                super::format_date(&iso, p)
            }
        }
    }
}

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
            FieldKey::Data(d) => format!("{DATA}{}{}", d.path, d.format.code()),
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
                let data = k.strip_prefix(DATA).and_then(|d| {
                    let (path, format) = d.split_once('|').unwrap_or((d, ""));
                    let format = FieldFormat::parse(format)?;
                    (!path.is_empty() && !path.contains(char::is_whitespace)).then(|| DataField { path: path.to_string(), format })
                });
                if let Some(d) = data {
                    FieldKey::Data(d)
                } else if let Some(f) = k.strip_prefix(CREATED) {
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
            "kx:project.client.company.name",
            "kx:title|upper",
            "kx:project.handover|date:dd.MM.yy",
            "kx:revision|index",
            "kx:title|fett",
            "kx:",
        ] {
            assert_eq!(FieldKey::parse(k).code(), k, "{k}");
        }
        assert_eq!(FieldKey::parse("Pge_cre_d.M.yy"), FieldKey::Created("d.M.yy".into()));
        assert_eq!(FieldKey::parse("Pro_3"), FieldKey::Project(3));
        assert_eq!(FieldKey::parse("Pge_tit_1"), FieldKey::SheetTitle(1));
        assert_eq!(FieldKey::parse("Pro_01"), FieldKey::Other("Pro_01".into()));
        assert_eq!(FieldKey::parse("Pge_vis"), FieldKey::Other("Pge_vis".into()));
        assert_eq!(FieldKey::parse("kx:plant.attr.warranty_until|date:d.M.yyyy"), FieldKey::Data(DataField { path: "plant.attr.warranty_until".into(), format: FieldFormat::Date("d.M.yyyy".into()) }));
        assert_eq!(FieldKey::parse("kx:title|fett"), FieldKey::Other("kx:title|fett".into()), "an unknown format stays as written");
    }

    #[test]
    fn a_format_writes_the_value() {
        assert_eq!(FieldFormat::Upper.apply("Heizung Nord"), "HEIZUNG NORD");
        assert_eq!(FieldFormat::Date("dd.MM.yy".into()).apply("30.06.2028"), "30.06.28");
        assert_eq!(FieldFormat::Date("d.M.yyyy".into()).apply("2026-03-07"), "7.3.2026");
        assert_eq!(FieldFormat::Index.apply(""), "-");
        assert_eq!(FieldFormat::Index.apply("B"), "B");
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
