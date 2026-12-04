//! Zeichnen und Bearbeiten auf dem Blatt: Werkzeuge, Leitungen, Formen, Klemmen, Einfügen, Verschieben,
//! Ändern, Zwischenablage, Suchen und Querverweise. Alles, was Blattobjekte erzeugt oder verändert.

pub mod snap;
pub(crate) mod align;
pub(crate) mod feedback;
pub mod linetool;
#[cfg(test)]
mod line_tests;
#[cfg(test)]
mod snap_tests;
pub mod tools;
pub(crate) mod tools_place;
pub mod place;
#[cfg(test)]
mod place_tests;
pub mod wire;
pub mod wires;
pub mod shapes;
pub mod terminals;
pub mod array;
pub mod modify;
pub mod moving;
pub mod insert;
pub mod autoconnect;
pub mod protect;
pub mod clipboard;
pub mod search;
pub mod xlink;
