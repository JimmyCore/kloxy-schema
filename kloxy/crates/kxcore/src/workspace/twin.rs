//! A document that works on the kloxy twin of an EWF project: opening it, and writing the EWF project back when saving.

use super::{Document, Workspace};
use crate::base::symbols::{library_paths, SymbolBook};
use crate::check::pipeline::GATE_MARK;
use kxadapter::ewf::{Choice, Conflict, EwfLink, LossList, Reread, SheetChange, TwinState, WriteBack};
use kxmodel::pipeline::Trigger;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What a document keeps of the EWF project its kloxy project is the twin of.
pub struct TwinLink {
    /// the EWF project: what the user opened, and what saving writes back to
    pub ewf: PathBuf,
    pub link: EwfLink,
    pub state: TwinState,
    /// sheets changed in MacSchema and in kloxy that wait for a choice; the EWF project is not written meanwhile
    pub pending: Vec<Conflict>,
    /// the terminal plan of the EWF project is rebuilt from the wiring with the next write-back
    pub plan_due: bool,
    /// the kloxy project was saved and waits to be written into the EWF project
    pub write_due: bool,
    /// how many write-backs came back since the twin was opened
    pub written: u64,
    /// a write-back runs on a worker ([`WriteBackJob`]); the next one waits for it
    pub writing: bool,
}

/// A write-back of the twin into its EWF project for a worker thread: a read copy of the twin as it was saved, and the
/// link as it was then. What it did comes back to the core thread as [`WrittenBack`].
pub struct WriteBackJob {
    project: kxkxp::store::Project,
    link: EwfLink,
    lookup: Option<kxadapter::ewf::SymbolLookupFn>,
    plan: bool,
}

/// What a write-back did, for [`Workspace::take_write_back`].
pub struct WrittenBack {
    /// the twin it was made for
    kxs: PathBuf,
    /// the link as the write-back left it on disk
    link: EwfLink,
    plan: bool,
    result: Result<WriteBack, String>,
}

impl WriteBackJob {
    /// Writes the EWF project; runs on any thread.
    pub fn run(mut self) -> WrittenBack {
        let kxs = self.project.folder.dir().to_path_buf();
        let result = kxadapter::ewf::write_back_with(&mut self.project, &mut self.link, self.lookup, self.plan);
        WrittenBack { kxs, link: self.link, plan: self.plan, result }
    }

    /// The twin it writes.
    pub fn kxs(&self) -> &Path {
        self.project.folder.dir()
    }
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
    Some(format!("Im EWF-Schema fehlen {} Angaben, die EWF nicht halten kann: {shown}{tail}.", left.len()))
}

/// What reading the EWF project again says to the user; `None` when nothing changed that matters.
fn reread_note(r: &Reread) -> Option<String> {
    let sheets = |v: Vec<i64>| match v.as_slice() {
        [one] => format!("Blatt {one}"),
        many => format!("Blätter {}", many.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")),
    };
    let mut parts = Vec::new();
    if !r.taken.is_empty() {
        parts.push(format!("Aus MacSchema übernommen: {}.", sheets(r.taken.iter().map(|t| t.number).collect())));
    }
    if !r.project_taken.is_empty() {
        parts.push(format!("Aus MacSchema übernommen: {}.", r.project_taken.join(", ")));
    }
    if !r.kept.is_empty() {
        parts.push(format!("Nur in KXS geändert, geht beim Speichern ins EWF-Schema: {}.", sheets(r.kept.clone())));
    }
    if !r.conflicts.is_empty() {
        parts.push(format!("In MacSchema und in KXS geändert, bitte wählen: {}.", sheets(r.conflicts.iter().map(|c| c.number).collect())));
    }
    if !r.left.is_empty() {
        parts.push(format!("Nicht übernommen: {}.", r.left.iter().take(NAMED).cloned().collect::<Vec<_>>().join("; ")));
    }
    (!parts.is_empty()).then(|| format!("Das EWF-Schema wurde ausserhalb geändert. {}", parts.join(" ")))
}

/// The choice a command argument names: `<sheet number> ewf` or `<sheet number> kloxy`.
fn parse_choice(arg: &str) -> Result<(i64, Choice), String> {
    let (number, word) = arg.trim().split_once(' ').ok_or("Es fehlt das Blatt und die Wahl (z. B. «102 ewf»).")?;
    let number = number.parse::<i64>().map_err(|_| format!("«{number}» ist keine Blattnummer."))?;
    match word.trim() {
        "ewf" => Ok((number, Choice::Ewf)),
        "kloxy" => Ok((number, Choice::Kloxy)),
        other => Err(format!("«{other}» ist keine Wahl (ewf oder kloxy).")),
    }
}

impl Workspace {
    /// Offer a link change only for a renamed pair with the same source records.
    pub fn relink_preview(path: &Path) -> Result<Option<String>, String> {
        if !path.is_dir() || !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ewf")) {
            return Ok(None);
        }
        let kxs = kxadapter::ewf::twin_path(path);
        let Some(link) = EwfLink::read(&kxs)? else { return Ok(None) };
        if Path::new(&link.ewf).file_name() != Some(std::ffi::OsStr::new(&link.ewf)) || link.ewf_of(&kxs) == path || link.ewf_of(&kxs).try_exists().map_err(|e| e.to_string())? {
            return Ok(None);
        }
        if link.hashes.is_empty() || kxadapter::ewf::hash_files(path)? != link.hashes {
            return Err("Die verschobene EWF-Quelle weicht von der letzten Synchronisation ab. Bitte zuerst vergleichen.".into());
        }
        Ok(Some(Self::link_revision(path, &link)?))
    }

    fn link_revision(path: &Path, link: &EwfLink) -> Result<String, String> {
        use sha2::{Digest, Sha256};
        let bytes = kxkxp::io::canonical(&(path.to_str().ok_or("Ungültiger Schemapfad.")?, link));
        Ok(format!("{:x}", Sha256::digest(bytes)))
    }

    pub fn relink_pair(path: &Path, reviewed: &str) -> Result<(), String> {
        let kxs = kxadapter::ewf::twin_path(path);
        let mut link = EwfLink::read(&kxs)?.ok_or("Verknüpfung fehlt.")?;
        if Self::link_revision(path, &link)? != reviewed {
            return Err("Verknüpfung inzwischen geändert.".into());
        }
        kxadapter::native::open_kxs(&kxs, None)?;
        link.relink(&kxs, path)
    }

    /// Opens what `path` names as a kloxy twin: an EWF project (its folder or its main file) beside its `.kxs`, made first
    /// when there is none, or a sheet file of its own in a working folder.
    pub(super) fn open_twin(path: &Path) -> Result<Workspace, String> {
        if path.is_dir() {
            return Workspace::open_project_twin(path);
        }
        if !path.is_file() {
            return Err("Die Datei gibt es nicht.".into());
        }
        if path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("main.ewm")) {
            return Workspace::open_project_twin(path.parent().unwrap_or(path));
        }
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ewd")) {
            return Err("Das Format wird nicht geöffnet (erwartet: EWF-Schema, Blatt oder KXS-Schema).".into());
        }
        Workspace::open_sheet_twin(path)
    }

    /// Opens the sheet file `ewd` as the kloxy project of one sheet; saving writes the sheet file.
    fn open_sheet_twin(ewd: &Path) -> Result<Workspace, String> {
        let t = Instant::now();
        let mut w = Workspace::default();
        w.doc.book = SymbolBook::load(&library_paths());
        let twin = kxadapter::ewf::open_sheet_twin(ewd, Some(w.doc.book.lookup()))?;
        w.doc.kloxy = Some(twin.project);
        w.doc.path = Some(twin.kxs);
        w.doc.twin = Some(TwinLink { ewf: ewd.to_path_buf(), link: twin.link, state: twin.state, pending: Vec::new(), plan_due: false, write_due: false, written: 0, writing: false });
        w.link_project();
        crate::plant::structure::recent_add(ewd);
        w.doc.open_ms = t.elapsed().as_secs_f64() * 1000.0;
        w.doc.gen = 1;
        Ok(w)
    }

    /// Opens the EWF project `ewf` as its kloxy twin, made first when there is none.
    fn open_project_twin(ewf: &Path) -> Result<Workspace, String> {
        let t = Instant::now();
        let mut w = Workspace::default();
        w.doc.book = SymbolBook::load(&library_paths());
        let mut twin = kxadapter::ewf::open_twin(ewf, Some(w.doc.book.lookup()))?;
        let mut pending = Vec::new();
        let mut unsaved = false;
        if twin.state == TwinState::ChangedOutside {
            // edited in MacSchema since the last sync: what only changed there comes over, the rest waits or stays
            match kxadapter::ewf::reread(&mut twin.project, &mut twin.link, Some(w.doc.book.lookup())) {
                Ok(r) => {
                    w.doc.open_notice = reread_note(&r);
                    unsaved = !r.taken.is_empty() || !r.kept.is_empty() || !r.project_taken.is_empty();
                    pending = r.conflicts;
                }
                Err(e) => {
                    w.doc.open_notice =
                        Some(format!("Das EWF-Schema wurde ausserhalb geändert (z. B. in MacSchema) und liess sich nicht neu einlesen: {e} Beim Speichern bleibt das EWF-Schema unverändert."))
                }
            }
        }
        w.doc.kloxy = Some(twin.project);
        w.doc.path = Some(twin.kxs);
        w.doc.twin = Some(TwinLink { ewf: ewf.to_path_buf(), link: twin.link, state: twin.state, pending, plan_due: false, write_due: false, written: 0, writing: false });
        // what came over is not on disk yet
        w.doc.kloxy_steps.dirty = unsaved;
        w.link_project();
        crate::plant::structure::recent_add(ewf);
        w.doc.open_ms = t.elapsed().as_secs_f64() * 1000.0;
        w.doc.gen = 1;
        Ok(w)
    }

    /// The check gate in front of the write-back into the EWF project. When it is red and `reason` does not pass it, the
    /// write-back is left out and a note says so; the report is kept with the project that is saved right after.
    pub(super) fn write_back_gate(&mut self, reason: Option<&str>) -> bool {
        if self.doc.twin.is_none() {
            return true;
        }
        match self.doc.check_gate(Trigger::WriteBack, reason) {
            Ok(_) => true,
            Err(e) => {
                self.doc.notes.push(format!("{GATE_MARK}Das EWF-Schema bleibt unverändert, gespeichert ist nur das KXS-Schema. {}", e.strip_prefix(GATE_MARK).unwrap_or(&e)));
                false
            }
        }
    }

    /// After the kloxy project was saved: it is to be written into the EWF project it is the twin of. With
    /// [`Workspace::write_behind`] a worker does that ([`Workspace::write_back_job`]), else it is written here. What EWF
    /// cannot keep, or could not be written, goes to the notes of the document; the saved kloxy project stays in every case.
    pub(super) fn write_back_twin(&mut self) {
        let Some(t) = self.doc.twin.as_mut() else { return };
        if !t.pending.is_empty() {
            let sheets: Vec<String> = t.pending.iter().map(|c| c.number.to_string()).collect();
            self.doc.notes.push(format!("Das EWF-Schema bleibt unverändert, bis die Blätter {} gewählt sind (in MacSchema und in KXS geändert).", sheets.join(", ")));
            return;
        }
        t.write_due = true;
        if self.write_behind {
            return;
        }
        if let Some(job) = self.write_back_job() {
            let done = job.run();
            self.take_write_back(done);
        }
    }

    /// The write-back that is due, for a worker: none while another one runs. The twin must be saved as it is now, the
    /// job reads that state.
    pub fn write_back_job(&mut self) -> Option<WriteBackJob> {
        let lookup = Some(self.doc.book.lookup());
        let (Some(k), Some(t)) = (self.doc.kloxy.as_ref(), self.doc.twin.as_mut()) else { return None };
        if !t.write_due || t.writing || !t.pending.is_empty() {
            return None;
        }
        (t.write_due, t.writing) = (false, true);
        let plan = std::mem::take(&mut t.plan_due);
        Some(WriteBackJob { project: k.read_view(), link: t.link.clone(), lookup, plan })
    }

    /// Takes what a write-back did: the link it left, and a note for the user. A result for another schematic than the open
    /// one is dropped (it was opened again or saved as something else meanwhile).
    pub fn take_write_back(&mut self, done: WrittenBack) {
        if self.doc.path.as_deref() != Some(done.kxs.as_path()) {
            return;
        }
        let Some(t) = self.doc.twin.as_mut() else { return };
        t.writing = false;
        t.written += 1;
        t.link = done.link;
        let note = match done.result {
            Ok(WriteBack::Done { losses, .. }) => left_note(&losses.lines()),
            Ok(WriteBack::Outside) => {
                t.plan_due |= done.plan;
                Some("Das EWF-Schema wurde seit dem letzten Abgleich ausserhalb geändert (z. B. in MacSchema) und bleibt unverändert; gespeichert ist nur das KXS-Schema.".into())
            }
            Err(e) => {
                t.plan_due |= done.plan;
                Some(format!("Das KXS-Schema ist gespeichert, das EWF-Schema liess sich aber nicht schreiben: {e}"))
            }
        };
        self.doc.notes.extend(note);
    }

    /// A write-back that ended without a result (the worker failed): the next save writes again.
    pub fn write_back_lost(&mut self, kxs: &Path) {
        if self.doc.path.as_deref() != Some(kxs) {
            return;
        }
        if let Some(t) = self.doc.twin.as_mut() {
            (t.writing, t.write_due) = (false, true);
            self.doc.notes.push("Das KXS-Schema ist gespeichert, das EWF-Schema liess sich aber nicht schreiben.".into());
        }
    }

    /// How many write-backs into the EWF project came back since it was opened: a new value means tell the UI.
    pub fn write_backs_done(&self) -> u64 {
        self.doc.twin.as_ref().map_or(0, |t| t.written)
    }

    /// Is a write-back into the EWF project due or under way?
    pub fn write_back_busy(&self) -> bool {
        self.doc.twin.as_ref().is_some_and(|t| t.writing || t.write_due)
    }

    /// When the terminal plan the EWF project keeps is behind the wiring of the twin as it stands: has the next save rebuild
    /// it and says so.
    pub(crate) fn twin_plan_due(&mut self) -> bool {
        let lookup = Some(self.doc.book.lookup());
        let (Some(k), Some(t)) = (self.doc.kloxy.as_mut(), self.doc.twin.as_mut()) else { return false };
        let stale = kxadapter::ewf::terminal_plan_stale(k, &t.link, lookup).unwrap_or(false);
        if stale {
            t.plan_due = true;
            self.doc.kloxy_steps.dirty = true;
        }
        stale
    }

    /// The sheets changed in MacSchema and in kloxy that wait for a choice.
    pub fn twin_conflicts(&self) -> &[Conflict] {
        self.doc.twin.as_ref().map(|t| t.pending.as_slice()).unwrap_or(&[])
    }

    /// Settles the conflict of one sheet: `ewf` takes the sheet as the EWF project has it, `kloxy` keeps it (it goes into
    /// the EWF project with the next save). With the last choice the EWF project is written again when saving.
    pub fn twin_resolve(&mut self, number: i64, choice: Choice) -> Result<String, String> {
        let lookup = Some(self.doc.book.lookup());
        let (Some(k), Some(t)) = (self.doc.kloxy.as_mut(), self.doc.twin.as_mut()) else { return Err("Das Schema ist kein Zwilling eines EWF-Schemas.".into()) };
        let left = kxadapter::ewf::resolve(k, &mut t.link, &mut t.pending, number, choice, lookup)?;
        self.doc.kloxy_steps.dirty = true;
        self.doc.touch_all();
        let what = match choice {
            Choice::Ewf => "wie im EWF-Schema",
            Choice::Kloxy => "wie in KXS",
        };
        let rest = if left.is_empty() { String::new() } else { format!(" Nicht übernommen: {}.", left.iter().take(NAMED).cloned().collect::<Vec<_>>().join("; ")) };
        Ok(format!("Blatt {number} gilt {what}.{rest}"))
    }

    /// What the dialog for the open conflicts offers, as (argument of `twin.resolve`, label, hint) for each sheet and side.
    pub fn twin_conflict_choices(&self) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for c in self.twin_conflicts() {
            let name = format!("Blatt {} {}", c.number, c.title).trim().to_string();
            let theirs = match c.ewf {
                SheetChange::Deleted => "gelöscht",
                SheetChange::Added => "neu",
                SheetChange::Changed => "geändert",
            };
            out.push((format!("{} ewf", c.number), format!("{name}: EWF-Stand übernehmen"), format!("in MacSchema {theirs}")));
            out.push((format!("{} kloxy", c.number), format!("{name}: KXS-Stand behalten"), "geht beim Speichern ins EWF-Schema".into()));
        }
        out
    }
}

impl Document {
    /// What the EWF project would not keep if it were written now (nothing is written). Empty without a twin.
    pub fn twin_losses(&mut self) -> Result<LossList, String> {
        let lookup = Some(self.book.lookup());
        let (Some(k), Some(t)) = (self.kloxy.as_mut(), self.twin.as_ref()) else { return Ok(LossList::default()) };
        kxadapter::ewf::losses(k, &t.link, lookup)
    }
}
/// `twin.resolve`: settles one conflict, argument `<sheet number> ewf|kloxy`.
pub fn resolve_cmd(w: &mut Workspace, arg: Option<&str>) -> crate::commands::CommandOut {
    let result = parse_choice(arg.unwrap_or("")).and_then(|(number, choice)| w.twin_resolve(number, choice).map(|m| (number, m)));
    match result {
        Ok((number, m)) => crate::out::ok(w, m, vec![number]),
        Err(e) => crate::out::no(w, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxadapter::ewf::Taken;

    #[test]
    fn the_note_names_the_first_things_and_counts_the_rest() {
        assert_eq!(left_note(&[]), None);
        let one = left_note(&["Blatt 1: a".into()]).unwrap();
        assert!(one.contains("1 Angaben") && one.ends_with("a."), "{one}");
        let many: Vec<String> = (1..=5).map(|i| format!("x{i}")).collect();
        let n = left_note(&many).unwrap();
        assert!(n.contains("x1; x2; x3 (und 2 weitere)"), "{n}");
    }

    #[test]
    fn reading_again_tells_what_came_over_what_stays_and_what_waits() {
        let r = Reread {
            taken: vec![Taken { number: 102, change: SheetChange::Changed }, Taken { number: 104, change: SheetChange::Added }],
            kept: vec![103],
            conflicts: vec![Conflict { number: 105, title: "x".into(), sheet: None, ewf: SheetChange::Changed }],
            project_taken: vec!["Logo".into()],
            left: vec![],
        };
        let n = reread_note(&r).unwrap();
        assert!(
            n.contains("übernommen: Blätter 102, 104.")
                && n.contains("KXS geändert, geht beim Speichern ins EWF-Schema: Blatt 103.")
                && n.contains("bitte wählen: Blatt 105.")
                && n.contains("übernommen: Logo."),
            "{n}"
        );
        assert_eq!(reread_note(&Reread::default()), None);
    }

    #[test]
    fn a_choice_names_a_sheet_and_a_side() {
        assert_eq!(parse_choice("102 ewf"), Ok((102, Choice::Ewf)));
        assert_eq!(parse_choice(" 7  kloxy "), Ok((7, Choice::Kloxy)));
        assert!(parse_choice("102").is_err() && parse_choice("x ewf").is_err() && parse_choice("102 beide").is_err());
    }
}
