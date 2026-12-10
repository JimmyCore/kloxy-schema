//! The columns of the lists and evaluations as paths of the field catalog: what each column shows, read from which
//! subject. The headers of the lists come from here, so a list column without a catalog field cannot be added.

use kxproject::fields::{catalog, PathError, Subject};

/// Where the value of a column comes from, relative to the row's subject.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Field(&'static str),
    /// several fields shown one after the other, separated by a blank
    Fields(&'static [&'static str]),
    /// the number of objects in a grouped row
    Count,
    /// the sum of a field over a grouped row
    Sum(&'static str),
    /// the values of a field over a grouped row, joined
    Join(&'static str),
}

impl Source {
    /// The catalog paths the column reads.
    pub fn paths(self) -> Vec<&'static str> {
        match self {
            Source::Field(p) | Source::Sum(p) | Source::Join(p) => vec![p],
            Source::Fields(ps) => ps.to_vec(),
            Source::Count => Vec::new(),
        }
    }
}

/// A column of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column {
    pub header: &'static str,
    pub source: Source,
}

/// The rows of a list are objects of `subject`, shown in `columns`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListColumns {
    pub subject: Subject,
    pub columns: &'static [Column],
}

const fn col(header: &'static str, source: Source) -> Column {
    Column { header, source }
}

use Source::{Count, Field, Fields, Join, Sum};

const DEVICES: &[Column] = &[
    col("Kennzeichen", Field("tag")),
    col("Anlage", Field("plant.code")),
    col("Ort", Field("place.code")),
    col("Bezeichnung", Field("description")),
    col("Artikel", Field("article")),
    col("Lage", Field("locations")),
    col("Symbol", Field("symbol")),
    col("Teile", Field("parts")),
];

const BILL: &[Column] = &[col("Artikel", Field("article")), col("Anzahl", Count), col("Benennung", Field("symbol")), col("Kennzeichen", Join("tag"))];

const TERMINALS: &[Column] = &[
    col("Leiste", Field("strip.tag")),
    col("Klemme", Field("number")),
    col("Typ", Field("article")),
    col("Ziel innen", Field("inner.device.tag")),
    col("Anschluss", Field("inner.name")),
    col("Ziel aussen", Field("outer.device.tag")),
    col("Anschluss", Field("outer.name")),
    col("Kabel", Field("cable.tag")),
    col("Ader", Field("core.name")),
    col("Lage", Field("location")),
];

const IO: &[Column] = &[
    col("Anlage", Field("plant.code")),
    col("Aggregat", Field("aggregate")),
    col("Datenpunkt", Field("code")),
    col("Funktion", Field("function")),
    col("Gerät", Field("device.designation")),
    col("Kanal", Fields(&["channel", "controller_pin"])),
    col("Blatt", Field("sheet.number")),
];

const PLANTS: &[Column] = &[
    col("Anlage", Field("sheet.plant.code")),
    col("Bezeichnung", Field("sheet.plant.name")),
    col("Ort", Field("sheet.location.code")),
    col("Blatt", Field("sheet.number")),
    col("Blatttitel", Field("sheet.title")),
    col("Spalte", Field("column")),
    col("Funktion / Aggregat", Field("title")),
];

const PARTS: &[Column] = &[
    col("Schrank", Field("place.designation")),
    col("Anzahl", Count),
    col("Typ", Field("article")),
    col("Bezeichnung", Field("article_data.name")),
    col("Hersteller", Field("article_data.maker")),
    col("Lieferant", Field("article_data.supplier")),
    col("Preis", Field("article_data.price")),
    col("Gesamt", Sum("article_data.price")),
    col("Breite mm", Field("article_data.width_mm")),
    col("Masse kg", Field("article_data.mass_kg")),
    col("Kennzeichen", Join("tag")),
    col("ETIM", Field("article_data.etim")),
    col("Artikelnr.", Field("article_data.order_number")),
];

const CORES: &[Column] = &[
    col("Kabel", Field("cable.tag")),
    col("Typ", Field("cable.article")),
    col("Querschnitt", Field("cross_section_mm2")),
    col("Ader", Field("name")),
    col("Farbe", Field("color")),
    col("Von", Field("from.designation")),
    col("Nach", Field("to.designation")),
    col("Potential", Field("potential.name")),
    col("Blatt", Field("sheet.number")),
];

const CONNECTIONS: &[Column] = &[
    col("Blatt", Field("sheet.number")),
    col("Nr.", Field("number")),
    col("Potential", Field("potential.name")),
    col("Von", Field("from.designation")),
    col("Nach", Field("to.designation")),
    col("Adern", Field("cores")),
];

const DATA_POINTS: &[Column] = &[
    col("Anlage", Field("plant.code")),
    col("Ort", Field("location.code")),
    col("Aggregat", Field("aggregate")),
    col("Datenpunkt", Field("code")),
    col("Funktion", Field("function")),
    col("Gerät", Field("device.tag")),
    col("Benennung", Field("device.description")),
    col("Blatt", Field("sheet.number")),
    col("Kanal", Field("channel")),
    col("Steuergerät:Anschluss", Field("controller_pin")),
    col("Klemmen", Field("terminals")),
];

const CONTENTS: &[Column] = &[col("Blatt", Field("number")), col("Index", Field("revision")), col("Anlage", Field("plant.code")), col("Ort", Field("location.code")), col("Titel", Field("title"))];

/// Every list and evaluation with columns, by id.
pub const LISTS: &[&str] = &["geraete", "kabel", "stueck", "klemmen", "eingabe", "anlagen", "bauteile", "adern", "verbindungen", "datenpunkte", "inhalt"];

/// The columns of a list or evaluation.
pub fn columns(kind: &str) -> Option<ListColumns> {
    let (subject, columns) = match kind {
        "geraete" | "kabel" => (Subject::Device, DEVICES),
        "stueck" => (Subject::Device, BILL),
        "klemmen" => (Subject::Terminal, TERMINALS),
        "eingabe" => (Subject::DataPoint, IO),
        "anlagen" => (Subject::SheetFunction, PLANTS),
        "bauteile" => (Subject::Device, PARTS),
        "adern" => (Subject::Core, CORES),
        "verbindungen" => (Subject::Conductor, CONNECTIONS),
        "datenpunkte" => (Subject::DataPoint, DATA_POINTS),
        "inhalt" => (Subject::Sheet, CONTENTS),
        _ => return None,
    };
    Some(ListColumns { subject, columns })
}

/// The headers of a list or evaluation; empty for a kind without columns.
pub fn headers(kind: &str) -> Vec<String> {
    columns(kind).map(|c| c.columns.iter().map(|x| x.header.to_string()).collect()).unwrap_or_default()
}

/// Every path of a list that does not resolve in the field catalog, with the reason.
pub fn unresolved(kind: &str) -> Vec<(&'static str, PathError)> {
    let Some(list) = columns(kind) else { return Vec::new() };
    let c = catalog();
    list.columns.iter().flat_map(|col| col.source.paths()).filter_map(|p| c.resolve(list.subject, p).err().map(|e| (p, e))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_column_of_todays_lists_is_a_catalog_field() {
        for kind in LISTS {
            assert!(columns(kind).is_some(), "{kind} has no columns");
            let bad = unresolved(kind);
            assert!(bad.is_empty(), "{kind}: {}", bad.iter().map(|(p, e)| format!("{p}: {e}")).collect::<Vec<_>>().join("; "));
        }
    }

    #[test]
    fn every_list_with_data_has_columns() {
        for k in super::super::list_kinds().iter().filter(|k| k.has_data) {
            assert!(LISTS.contains(&k.id), "list {} has no columns", k.id);
        }
        for k in crate::evaluations::eval_kinds() {
            assert!(LISTS.contains(&k.id), "evaluation {} has no columns", k.id);
        }
    }

    #[test]
    fn the_data_point_list_has_the_columns_of_its_rows() {
        assert_eq!(headers("datenpunkte"), kxewf::session::datapoints::rows_for_csv(&[])[0]);
    }

    #[test]
    fn a_grouped_column_counts_or_joins() {
        let bill = columns("stueck").expect("bill of materials");
        assert!(bill.columns.iter().any(|c| c.source == Source::Count));
        assert!(bill.columns.iter().any(|c| c.source == Source::Join("tag")));
    }
}
