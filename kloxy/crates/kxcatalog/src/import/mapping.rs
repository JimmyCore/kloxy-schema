//! Which column holds what: fields, technical-data columns and remembered mappings.

use crate::model::{AggregateType, ParamDef};
use std::collections::BTreeMap;

/// Whether a column title names the parameter (by key or label; case, umlauts and units in brackets ignored).
pub fn header_matches(header: &str, p: &ParamDef) -> bool {
    let nh = norm(header);
    !nh.is_empty() && (norm(&p.key) == nh || norm(&p.label) == nh)
}

/// The header row of a list: the first of the top 30 rows with maker and type columns, else the first with at least
/// two recognised columns, else the first non-empty row.
pub fn guess_header(rows: &[Vec<String>]) -> usize {
    let top = rows.iter().take(30).enumerate();
    let both = |r: &Vec<String>| {
        let m = auto_mapping(r);
        m.fields.values().any(|f| *f == Field::Maker) && m.fields.values().any(|f| *f == Field::Typ)
    };
    top.clone()
        .find(|(_, r)| both(r))
        .or_else(|| top.clone().find(|(_, r)| auto_mapping(r).fields.len() >= 2))
        .or_else(|| top.clone().find(|(_, r)| r.iter().any(|c| !c.is_empty())))
        .map(|(i, _)| i)
        .unwrap_or(0)
}

/// What a column holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Maker,
    Typ,
    ArticleNo,
    Gtin,
    OrderNumber,
    Price,
    Supplier,
    Etim,
    Datasheet,
    /// AKS code of the aggregate type
    AggregateCode,
    /// designation
    Name,
    /// article group (`K3L-10`)
    Group,
    /// remark
    Note,
}

impl Field {
    pub const ALL: [Field; 13] = [
        Field::Maker,
        Field::Typ,
        Field::AggregateCode,
        Field::ArticleNo,
        Field::Gtin,
        Field::OrderNumber,
        Field::Name,
        Field::Group,
        Field::Price,
        Field::Supplier,
        Field::Etim,
        Field::Datasheet,
        Field::Note,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Field::Maker => "Hersteller",
            Field::Typ => "Typ",
            Field::ArticleNo => "Artikel-Nr.",
            Field::Gtin => "GTIN",
            Field::OrderNumber => "Herstellerbestellnummer",
            Field::Price => "Preis",
            Field::Supplier => "Lieferant",
            Field::Etim => "ETIM-Klasse",
            Field::Datasheet => "Datenblatt",
            Field::AggregateCode => "Aggregat (AKS-Code)",
            Field::Name => "Bezeichnung",
            Field::Group => "Artikelgruppe",
            Field::Note => "Bemerkung",
        }
    }
}

/// Column index → field. Columns that are not listed may still become technical data (see module text).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mapping {
    pub fields: BTreeMap<usize, Field>,
    /// column → parameter key, chosen by hand (a column "P2 [kW]" for the parameter "Leistung");
    /// used for rows whose type has that parameter
    pub params: BTreeMap<usize, String>,
    /// columns that are neither a field nor technical data, even when named like a parameter
    pub skip: std::collections::BTreeSet<usize>,
}

impl Mapping {
    /// Parameter that column `i` fills for rows of type `ty`: chosen by hand, else by its name.
    pub fn param_of<'t>(&self, i: usize, header: &str, ty: &'t AggregateType) -> Option<&'t ParamDef> {
        if self.fields.contains_key(&i) || self.skip.contains(&i) {
            return None;
        }
        match self.params.get(&i) {
            Some(k) => ty.params.iter().find(|p| &p.key == k),
            None => ty.params.iter().find(|p| header_matches(header, p)),
        }
    }
}

/// Header text for comparison: lower case, umlauts spelled out, units in brackets and everything but letters/digits removed.
fn norm(h: &str) -> String {
    let h = h.split(['(', '[']).next().unwrap_or(h).to_lowercase();
    h.chars()
        .flat_map(|c| match c {
            'ä' => "ae".chars().collect::<Vec<_>>(),
            'ö' => "oe".chars().collect(),
            'ü' => "ue".chars().collect(),
            'ß' => "ss".chars().collect(),
            c if c.is_alphanumeric() => vec![c],
            _ => vec![],
        })
        .collect()
}

/// Column mappings chosen by hand, by header (`<catalog>/import-spalten.json`): a supplier's next price list with the same
/// header is read the same way. Values are the keys of the import dialog (`typ`, `preis`, `skip` …).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MappingMemory {
    pub by_header: BTreeMap<String, BTreeMap<usize, String>>,
}

const MEMORY_FILE: &str = "import-spalten.json";

impl MappingMemory {
    /// The header as a key: normalized titles, so case and units do not matter.
    pub fn signature(headers: &[String]) -> String {
        headers.iter().map(|h| norm(h)).collect::<Vec<_>>().join("|")
    }

    pub fn load(dir: &std::path::Path) -> MappingMemory {
        std::fs::read_to_string(dir.join(MEMORY_FILE)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn get(&self, headers: &[String]) -> Option<&BTreeMap<usize, String>> {
        self.by_header.get(&Self::signature(headers))
    }

    /// Remembers the mapping for this header and saves the file (through a temporary file).
    pub fn remember(dir: &std::path::Path, headers: &[String], columns: BTreeMap<usize, String>) -> Result<(), String> {
        Self::remember_source(dir, "", headers, columns)
    }

    fn source_key(source: &str, headers: &[String]) -> String {
        let header = Self::signature(headers);
        if source.is_empty() {
            header
        } else {
            format!("{source}::{header}")
        }
    }

    pub fn for_source(&self, source: &str, headers: &[String]) -> Option<&BTreeMap<usize, String>> {
        self.by_header.get(&Self::source_key(source, headers)).or_else(|| self.get(headers))
    }

    pub fn remember_source(dir: &std::path::Path, source: &str, headers: &[String], columns: BTreeMap<usize, String>) -> Result<(), String> {
        let mut m = Self::load(dir);
        m.by_header.insert(Self::source_key(source, headers), columns);
        std::fs::create_dir_all(dir).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
        let tmp = dir.join(format!("{MEMORY_FILE}.tmp"));
        let json = serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, json).map_err(|e| format!("Zuordnung nicht speicherbar: {e}"))?;
        std::fs::rename(&tmp, dir.join(MEMORY_FILE)).map_err(|e| format!("Zuordnung nicht speicherbar: {e}"))
    }
}

/// Finds the columns by their names.
pub fn auto_mapping(headers: &[String]) -> Mapping {
    let mut m = Mapping::default();
    for (i, h) in headers.iter().enumerate() {
        let n = norm(h);
        let is = |names: &[&str]| names.contains(&n.as_str());
        let f = if is(&["hersteller", "fabrikat", "marke", "maker", "manufacturer"]) {
            Field::Maker
        } else if is(&["typ", "type", "typenbezeichnung", "typenbez", "modell", "produkt", "artikeltyp", "artikel"]) {
            Field::Typ
        } else if is(&["gtin", "ean", "ean13"]) {
            Field::Gtin
        } else if is(&["herstellerbestellnummer", "herstellerartikelnummer", "manufacturerpartnumber", "mpn"]) {
            Field::OrderNumber
        } else if is(&["artikelnummer", "artikelnr", "artnr", "bestellnummer", "bestellnr", "nummer", "eno", "enr", "materialnummer", "matnr", "sachnummer"]) {
            Field::ArticleNo
        } else if (n.contains("preis") && !["einheit", "gruppe", "basis", "datum", "stand"].iter().any(|x| n.contains(x))) || is(&["price", "netto", "brutto"]) {
            Field::Price
        } else if is(&["lieferant", "supplier", "haendler", "grosshaendler"]) {
            Field::Supplier
        } else if n.starts_with("etim") {
            Field::Etim
        } else if is(&["datenblatt", "datasheet", "link", "url"]) {
            Field::Datasheet
        } else if is(&["aggregat", "aggregatcode", "aks", "akscode", "code", "aggregattyp"]) {
            Field::AggregateCode
        } else if is(&["bezeichnung", "artikelbezeichnung", "beschreibung", "kurztext", "name", "description", "designation"]) {
            Field::Name
        } else if is(&["artikelgruppe", "gruppe", "warengruppe", "group"]) {
            Field::Group
        } else if is(&["bemerkung", "notiz", "kommentar", "note", "remark"]) {
            Field::Note
        } else {
            continue;
        };
        // the first column of a kind wins
        if !m.fields.values().any(|v| *v == f) {
            m.fields.insert(i, f);
        }
    }
    m
}
