//! Listen, Auswertungen, Revisionen und Projektdaten: alles, was aus dem Projekt Dokumente, Tabellen und
//! Stammdaten der Firma ableitet (Listen, Revisionen, Makros, Schrank, Artikel, Begriffe, Ausgabe).

pub mod lists;
pub mod revisions;
pub(crate) mod revrelease;
pub mod revview;
pub mod versions;
pub mod evaluations;
pub mod macros;
pub mod projdata;
pub(crate) mod pathguard;
pub(crate) mod projtrans;
pub mod cabinet;
pub mod articles;
pub mod terms;
pub mod output;
