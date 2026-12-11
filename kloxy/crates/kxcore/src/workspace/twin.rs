//! A document that works on the kloxy twin of an EWF project: opening it, and writing the EWF project back when saving.

use super::Workspace;
use crate::base::symbols::{library_paths, SymbolBook};
use kxadapter::ewf::{EwfLink, TwinState, WriteBack};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What a document keeps of the EWF project its kloxy project is the twin of.
pub struct TwinLink {
    /// the EWF project: what the user opened, and what saving writes back to
    pub ewf: PathBuf,
    pub link: EwfLink,
    pub state: TwinState,
}

/// How many things EWF cannot keep a message names before it counts the rest.
const NAMED: usize = 3;

/// The note for the user about what EWF could not keep.
fn left_note(left: &[String]) -> Option<String> {
    if left.is_empty() {
        return None;
    }
    let shown = left.iter().take(NAMED).cloned().collect::<Vec<_>>().join("; ");
    let more = left.len().saturating_sub(NAMED);
    let tail = if more > 0 { format!(" (und {more} weitere)") } else { String::new() };
    Some(format!("Im EWF-Projekt fehlen {} Angaben, die EWF nicht halten kann: {shown}{tail}.", left.len()))
}

impl Workspace {
    /// Opens the EWF project `ewf` as its kloxy twin, made first when there is none.
    pub(super) fn open_twin(ewf: &Path) -> Result<Workspace, String> {
        let t = Instant::now();
        let mut w = Workspace::default();
        w.doc.book = SymbolBook::load(&library_paths());
        let twin = kxadapter::ewf::open_twin(ewf, Some(w.doc.book.lookup()))?;
        if twin.state == TwinState::ChangedOutside {
            w.doc.open_notice = Some("Das EWF-Projekt wurde seit dem letzten Abgleich ausserhalb geändert (z. B. in MacSchema). Diese Änderungen sind noch nicht übernommen; beim Speichern bleibt das EWF-Projekt unverändert.".into());
        }
        w.doc.kloxy = Some(twin.project);
        w.doc.path = Some(twin.kxs);
        w.doc.twin = Some(TwinLink { ewf: ewf.to_path_buf(), link: twin.link, state: twin.state });
        w.link_project();
        crate::plant::structure::recent_add(ewf);
        w.doc.open_ms = t.elapsed().as_secs_f64() * 1000.0;
        w.doc.gen = 1;
        Ok(w)
    }

    /// After the kloxy project was saved: writes it into the EWF project it is the twin of. What EWF cannot keep, or
    /// could not be written, goes to the notes of the document; the saved kloxy project stays in every case.
    pub(super) fn write_back_twin(&mut self) {
        let lookup = Some(self.doc.book.lookup());
        let (Some(k), Some(t)) = (self.doc.kloxy.as_mut(), self.doc.twin.as_mut()) else { return };
        let note = match kxadapter::ewf::write_back(k, &mut t.link, lookup) {
            Ok(WriteBack::Done { left, .. }) => left_note(&left),
            Ok(WriteBack::Outside) => {
                Some("Das EWF-Projekt wurde seit dem letzten Abgleich ausserhalb geändert (z. B. in MacSchema) und bleibt unverändert; gespeichert ist nur das kloxy-Schema.".into())
            }
            Err(e) => Some(format!("Das kloxy-Schema ist gespeichert, das EWF-Projekt liess sich aber nicht schreiben: {e}")),
        };
        self.doc.notes.extend(note);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_note_names_the_first_things_and_counts_the_rest() {
        assert_eq!(left_note(&[]), None);
        let one = left_note(&["Blatt 1: a".into()]).unwrap();
        assert!(one.contains("1 Angaben") && one.ends_with("a."), "{one}");
        let many: Vec<String> = (1..=5).map(|i| format!("x{i}")).collect();
        let n = left_note(&many).unwrap();
        assert!(n.contains("x1; x2; x3 (und 2 weitere)"), "{n}");
    }
}
