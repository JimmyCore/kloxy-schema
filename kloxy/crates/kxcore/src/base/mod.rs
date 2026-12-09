//! Grundlagen ohne Befehle: Zahlen, Geometrie, Befehlsargumente, Einstellungen und Symbolbibliothek.
//! Hierher gehört, was von allen Bereichen gebraucht wird und selbst keinen Befehl ausführt.

pub(crate) mod args;
pub(crate) mod edits;
#[cfg(test)]
mod edits_tests;
pub mod geometry;
pub mod num;
pub mod settings;
pub mod symbols;
pub mod symlibs;
pub mod symtree;
