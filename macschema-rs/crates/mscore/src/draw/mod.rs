//! Zeichnen und Bearbeiten auf dem Blatt: Werkzeuge, Leitungen, Formen, Klemmen, Einfügen, Verschieben,
//! Ändern, Zwischenablage, Suchen und Querverweise. Alles, was Blattobjekte erzeugt oder verändert.

pub(crate) mod align;
pub mod array;
pub mod autoconnect;
mod bounds;
pub mod clipboard;
pub(crate) mod feedback;
pub mod insert;
#[cfg(test)]
mod line_tests;
/// Die Fälle zeichnen auch auf einer Testfläche weit neben dem Formular (ab 4000) und dicht am Rand. Das Blatt ist die
/// Seite (Regel `OffSheet` in `msproject::rules`, dort an der echten Seite geprüft); das Testblatt bekommt darum eine
/// Seite, die Formular und Testfläche fasst.
#[cfg(test)]
pub(crate) fn big_test_page(w: &mut crate::workspace::Workspace, page: i64) {
    let s = w.session.as_mut().expect("Projekt offen");
    s.ensure_loaded(page).expect("Blatt");
    s.doc_mut(page).expect("Blatt").set_header("paper", "-10000 -10000 30000 30000");
    w.touch(page);
}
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
