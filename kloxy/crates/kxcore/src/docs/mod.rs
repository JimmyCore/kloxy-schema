//! Listen, Auswertungen, Revisionen und Projektdaten: alles, was aus dem Projekt Dokumente, Tabellen und
//! Stammdaten der Firma ableitet (Listen, Revisionen, Makros, Schrank, Artikel, Begriffe, Ausgabe).

pub mod articles;
pub mod cabinet;
pub mod evaluations;
pub mod lists;
pub mod listtable;
pub mod macros;
pub mod output;
pub(crate) mod pathguard;
pub mod projdata;
pub(crate) mod projtrans;
pub mod revisions;
pub(crate) mod revrelease;
pub mod revview;
pub mod terms;
pub mod versions;
