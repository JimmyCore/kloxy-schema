//! The types of sheets a book has. Each has a form and a document kind class (DCC after IEC 61355) in the company
//! standard; a sheet tells its type by its kind and, for a list sheet, by the list it holds.

use crate::SheetKind;

/// What a sheet of the book is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum SheetType {
    Cover,
    Contents,
    Revisions,
    Legend,
    Overview,
    Circuit,
    Principle,
    Cabinet,
    PlcOverview,
    TerminalPlan,
    CablePlan,
    PartsList,
    List,
}

impl SheetType {
    pub const ALL: [SheetType; 13] = [
        SheetType::Cover,
        SheetType::Contents,
        SheetType::Revisions,
        SheetType::Legend,
        SheetType::Overview,
        SheetType::Circuit,
        SheetType::Principle,
        SheetType::Cabinet,
        SheetType::PlcOverview,
        SheetType::TerminalPlan,
        SheetType::CablePlan,
        SheetType::PartsList,
        SheetType::List,
    ];

    /// The name the user reads. German.
    pub fn label(self) -> &'static str {
        match self {
            SheetType::Cover => "Deckblatt",
            SheetType::Contents => "Inhaltsverzeichnis",
            SheetType::Revisions => "Revisionen",
            SheetType::Legend => "Legende",
            SheetType::Overview => "Übersicht",
            SheetType::Circuit => "Stromlaufplan",
            SheetType::Principle => "Prinzipschema",
            SheetType::Cabinet => "Schaltschrank",
            SheetType::PlcOverview => "SPS-Übersicht",
            SheetType::TerminalPlan => "Klemmenplan",
            SheetType::CablePlan => "Kabelplan",
            SheetType::PartsList => "Stückliste",
            SheetType::List => "Liste",
        }
    }

    /// The document kind class a sheet of this type usually has; empty when there is no usual one.
    pub fn usual_dcc(self) -> &'static str {
        match self {
            SheetType::Contents => "BAB",
            SheetType::PartsList => "EPC",
            SheetType::Circuit => "EFS",
            _ => "",
        }
    }

    /// The type of a sheet of `kind` that holds the list `list` (`inhalt`, `klemmen` …), if any.
    pub fn of(kind: SheetKind, list: Option<&str>) -> SheetType {
        match (kind, list) {
            (_, Some("inhalt")) => SheetType::Contents,
            (_, Some("stueck")) => SheetType::PartsList,
            (_, Some("klemmen")) => SheetType::TerminalPlan,
            (_, Some("kabel")) => SheetType::CablePlan,
            (_, Some("schrank")) => SheetType::Cabinet,
            (_, Some(_)) | (SheetKind::List, None) => SheetType::List,
            (SheetKind::Principle, None) => SheetType::Principle,
            (SheetKind::Electrical, None) => SheetType::Circuit,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_tells_its_type_by_its_kind_and_its_list() {
        assert_eq!(SheetType::of(SheetKind::Electrical, None), SheetType::Circuit);
        assert_eq!(SheetType::of(SheetKind::Principle, None), SheetType::Principle);
        assert_eq!(SheetType::of(SheetKind::List, Some("klemmen")), SheetType::TerminalPlan);
        assert_eq!(SheetType::of(SheetKind::Electrical, Some("geraete")), SheetType::List);
        assert_eq!(SheetType::of(SheetKind::List, Some("inhalt")).usual_dcc(), "BAB");
        assert_eq!(SheetType::TerminalPlan.usual_dcc(), "");
    }
}
