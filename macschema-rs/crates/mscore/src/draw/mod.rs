//! Zeichnen und Bearbeiten auf dem Blatt: Werkzeuge, Leitungen, Formen, Klemmen, Einfügen, Verschieben,
//! Ändern, Zwischenablage, Suchen und Querverweise. Alles, was Blattobjekte erzeugt oder verändert.

pub(crate) mod align;
pub mod array;
pub mod autoconnect;
pub mod clipboard;
pub(crate) mod feedback;
pub mod insert;
#[cfg(test)]
mod line_tests;
pub mod linetool;
pub mod modify;
pub mod moving;
pub mod pagejob;
#[cfg(test)]
mod pagejob_tests;
pub mod place;
#[cfg(test)]
mod place_tests;
pub mod protect;
pub mod search;
pub mod shapes;
pub mod snap;
#[cfg(test)]
mod snap_tests;
pub mod terminals;
pub mod tools;
pub(crate) mod tools_place;
pub mod wire;
pub mod wires;
pub mod xlink;
