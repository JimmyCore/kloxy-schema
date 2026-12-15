//! The kinds of lists.

use kxmodel::ListOf;
use serde::Serialize;

pub const NOT_A_PROJECT: &str = "Listen gibt es nur für Projekte (.ewf).";

/// A kind of list.
#[derive(Serialize, Clone, Debug)]
pub struct ListKindInfo {
    pub id: &'static str,
    pub title: &'static str,
    /// "objekt": EWF list object, rows follow the project; "tabelle": sheet of text and lines (replaced)
    pub how: &'static str,
    /// family of the list object (start of `kind`: Pge, Stk, Kle, Kab, Dev), empty for tables
    pub family: &'static str,
    /// key in `table_pages` of the sidecar (table sheets)
    pub table_key: &'static str,
    /// can be added as a new sheet
    pub can_create: bool,
    /// has data for CSV and display
    pub has_data: bool,
    pub description: &'static str,
}

/// All kinds of lists.
pub fn list_kinds() -> Vec<ListKindInfo> {
    let k = |id, title, how, family, table_key, can_create, has_data, description| ListKindInfo { id, title, how, family, table_key, can_create, has_data, description };
    vec![
        k("inhalt", "Inhaltsverzeichnis", "objekt", "Pge", "", true, true, "Blätter des Projekts mit Nummer, Index, Anlage, Ort, Titel (feste Zeilen: Blattnummern)"),
        k("stueck", "Stückliste", "objekt", "Stk", "", true, true, "Artikel mit Anzahl und Bezeichnung"),
        k("klemmen", "Klemmenplan", "objekt", "Kle", "", true, true, "Klemmen mit Kabeladern und Zielen (Klemmenplan aufbauen: term.plan)"),
        k("kabel", "Kabelliste", "objekt", "Kab", "", true, true, "ein Eintrag je Kabel mit Typ und Lage"),
        k("schrank", "Schaltschrank", "objekt", "Dev", "", false, false, "Geräteliste der Schaltschrank-Ansicht (Schaltkasten-Blatt mit Gehäuse und Tragschienen)"),
        k("geraete", "Geräteliste", "tabelle", "", "devices", true, true, "ein Eintrag je Kennzeichen mit voller Kennzeichnung"),
        k("eingabe", "E/A-Liste", "tabelle", "", "io", true, true, "Datenpunkte je Steuergerät und Kanal"),
        k("bauteile", "Bauteilliste", "tabelle", "", "parts", true, true, "Bauteile je Schaltschrank mit Preis, Breite und Masse (Artikeldaten der Hersteller und Artikelstamm)"),
        k("anlagen", "Anlagenliste", "csv", "", "", false, true, "Anlagen, Orte, Blätter und Funktionen (nur als CSV)"),
    ]
}

/// The kind of the list objects that list `of`.
pub(super) fn kind_of(kinds: &[ListKindInfo], of: ListOf) -> Option<&ListKindInfo> {
    kinds.iter().find(|k| k.how == "objekt" && !k.family.is_empty() && kxmodel::kindcode::list_of(k.family) == of)
}

pub fn kind_by_id(id: &str) -> Option<ListKindInfo> {
    let q = id.trim().to_lowercase();
    let alias = match q.as_str() {
        "inhaltsverzeichnis" | "pge" => "inhalt",
        "stückliste" | "stueckliste" | "stk" | "bom" => "stueck",
        "klemmenplan" | "klemmenliste" | "kle" => "klemmen",
        "kabelliste" | "kab" => "kabel",
        "schaltschrank" | "dev" => "schrank",
        "geräteliste" | "geraeteliste" | "devices" => "geraete",
        "e/a-liste" | "ealiste" | "io" | "datenpunktliste" => "eingabe",
        "bauteilliste" | "parts" => "bauteile",
        "anlagenliste" => "anlagen",
        x => x,
    };
    list_kinds().into_iter().find(|k| k.id == alias)
}
