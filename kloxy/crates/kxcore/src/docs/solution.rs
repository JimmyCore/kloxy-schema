//! The open schematic in its project (`<Name>.kxp`): found by searching upward when the schematic opens, project
//! changes taken over as one step, deviations asked for, a project made or joined from the status bar. The domain
//! logic is `kxsdk::project::solution`; the project file and sidecar are saved at once, like the project data.

use crate::commands::CommandOut;
use crate::out::out;
use crate::docs::own_objects::OwnPointRow;
use crate::workspace::{Document, Workspace, PROPOSAL_OPEN};
use kxdocs::project as pd;
use kxproject::{find_project, Id, Project, Schematic};
use kxsdk::project::sidecar::{sidecar_path, KProject};
use kxsdk::project::solution::{self as so, Choice, Fact, Reconcile};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The project the open schematic belongs to.
#[derive(Clone, Debug)]
pub struct ProjectLink {
    /// the project file
    pub file: PathBuf,
    pub project: Project,
    /// the open schematic in it
    pub schematic: Id<Schematic>,
}

/// A schematic of the project, for the status bar.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SchematicRow {
    pub name: String,
    pub path: String,
    /// the open one
    pub this: bool,
    /// its file is there
    pub found: bool,
}

/// A deviation, for the dialog.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct DeviationRow {
    /// sent back unchanged with the choice
    pub fact: Fact,
    pub label: String,
    pub schematic: String,
    /// `None`: the project does not know the plant or place yet
    pub project: Option<String>,
    /// differs from `project` when the project changed too
    pub received: Option<String>,
}

/// How the open schematic stands to its project.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct ProjectState {
    /// a schematic is open
    pub open: bool,
    /// the project file; `None`: the schematic is on its own
    pub file: Option<String>,
    pub name: String,
    /// a project file on the way could not be read
    pub error: Option<String>,
    pub schematics: Vec<SchematicRow>,
    pub deviations: Vec<DeviationRow>,
    /// own data points the project file holds differently
    pub own_points: Vec<OwnPointRow>,
    /// on its own, but it once received project values: what it changes differs from the project
    pub was_in_project: bool,
    /// project values taken over when the schematic opened (one undo step)
    pub taken: usize,
}

impl Document {
    /// Searches the project of the open schematic; a project file that cannot be read is remembered as an error.
    pub(crate) fn find_link(&mut self) {
        self.project = None;
        self.project_error = None;
        let Some(path) = self.path.clone() else { return };
        let project = find_project(&path).and_then(|found| match (found, &self.twin) {
            (None, Some(twin)) => find_project(&twin.ewf),
            (found, _) => Ok(found),
        });
        match project {
            Ok(Some(f)) => self.project = Some(ProjectLink { file: f.file, project: f.project, schematic: f.schematic }),
            Ok(None) => {}
            Err(e) => self.project_error = Some(e.to_string()),
        }
    }

    /// The sidecar of the open schematic, read or made when there is none yet.
    fn sidecar(&mut self) -> &mut KProject {
        if self.kp.is_none() {
            let read = self.path.as_ref().and_then(|p| KProject::load(&sidecar_path(p)));
            self.kp = read.or_else(|| self.ensure_kp().cloned()).or_else(|| Some(KProject::default()));
        }
        self.kp.as_mut().expect("the sidecar was just made")
    }

    /// The project records the solution logic works on: the sidecar on EWF; on kloxy a copy derived from the project
    /// values of the schematic (texts, attributes, names of plants and places, what it received).
    fn kp_copy(&mut self) -> KProject {
        if self.session.is_some() || self.kloxy.is_none() {
            return self.sidecar().clone();
        }
        let first = self.page_nums().first().and_then(|n| self.model(*n));
        let k = self.kloxy.as_ref().expect("checked above");
        let mut kp = crate::plant::structure::names_of(k.levels());
        kp.attributes = pd::kloxy_data(k.project_texts(), k.attributes(), first.as_deref(), None).attributes;
        kp.received = kxadapter::ewf::received_of(k.received());
        kp
    }

    /// Runs `f` on the project records. On kloxy the changes go back into the schematic's project values, joined into
    /// the undo step that is running.
    fn with_kp<R>(&mut self, f: impl FnOnce(&mut KProject) -> R) -> Result<R, String> {
        if self.session.is_some() || self.kloxy.is_none() {
            return Ok(f(self.sidecar()));
        }
        let before = self.kp_copy();
        let mut kp = before.clone();
        let r = f(&mut kp);
        if kp != before {
            self.keep_kp(&kp)?;
        }
        Ok(r)
    }

    /// Writes project records into the project values of a kloxy schematic and the attributes with a free field into
    /// that field of every sheet.
    fn keep_kp(&mut self, kp: &KProject) -> Result<(), String> {
        let (texts, rows) = pd::kloxy_attributes(&kp.attributes)?;
        let values: Vec<([f64; 4], String)> = rows.iter().filter_map(|r| r.field.as_ref().map(|f| (f.rect, r.value.trim().to_string()))).collect();
        let levels = crate::plant::structure::levels_of(kp);
        let received = kxadapter::ewf::received_rec(kp).unwrap_or_default();
        let page = self.page_nums().first().copied().unwrap_or(0);
        self.edit_kloxy(page, true, |k| {
            let mut changed = k.set_project_texts(texts)?;
            changed |= k.set_attributes(rows);
            changed |= k.set_levels(levels);
            changed |= k.set_received(received);
            changed |= super::projdata::write_fields(k, &values)?;
            Ok(changed)
        })
        .map(|_| ())
        .map_err(|e| format!("Projektwerte konnten nicht ins Schema geschrieben werden: {e}"))
    }

    /// What the open schematic shows of its project values, on either store.
    fn shown(&mut self) -> Option<so::Shown> {
        match (self.session.as_ref(), self.kloxy.as_mut()) {
            (Some(s), _) => Some(so::Shown::of_session(s)),
            (None, Some(k)) => {
                let texts = k.folder.data.project.texts.clone();
                Some(so::Shown::of(k, Some(texts)))
            }
            _ => None,
        }
    }

    fn reconcile(&mut self) -> Reconcile {
        let Some(link) = &self.project else { return Reconcile::default() };
        let (project, schematic) = (link.project.clone(), link.schematic);
        let kp = self.kp_copy();
        let shown = self.shown();
        so::reconcile(&project, Some(schematic), &kp, shown.as_ref())
    }

    pub(crate) fn save_project(&self) -> Result<(), String> {
        let Some(link) = &self.project else { return Ok(()) };
        link.project.save(&link.file).map_err(|e| format!("Die Projektdatei {} konnte nicht gespeichert werden: {e}", link.file.display()))
    }

    /// Undo (`back`) or redo of the step that made the project file `file`: the schematic leaves the project and the file
    /// is deleted at the next save, or the schematic joins it again and the file is written again.
    pub(crate) fn project_created_step(&mut self, file: &Path, back: bool) {
        if back {
            if self.project.as_ref().is_some_and(|l| l.file == file) {
                self.project_left = self.project.take();
            }
            if !self.project_files_gone.iter().any(|f| f == file) {
                self.project_files_gone.push(file.to_path_buf());
            }
        } else {
            self.project_files_gone.retain(|f| f != file);
            if self.project_left.as_ref().is_some_and(|l| l.file == file) {
                self.project = self.project_left.take();
            }
            if let Err(e) = self.save_project() {
                self.notes.push(e);
            }
        }
        self.refresh_numbering();
    }

    /// Deletes the project files whose creation was undone.
    pub(crate) fn delete_project_files_gone(&mut self) {
        for file in std::mem::take(&mut self.project_files_gone) {
            if let Err(e) = std::fs::remove_file(&file) {
                if file.exists() {
                    self.notes.push(format!("Die Projektdatei {} konnte nicht gelöscht werden: {e}", file.display()));
                }
            }
        }
    }

    fn save_sidecar(&self) {
        self.kp_changed();
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

impl Workspace {
    /// After opening: finds the project and lets its changes reach the schematic as one step; deviations stay for
    /// the dialog.
    pub(crate) fn link_project(&mut self) {
        self.doc.find_link();
        self.doc.refresh_numbering();
        let followed = [self.project_follow_book(), self.project_follow_attributes()].join(" ").trim().to_string();
        if !followed.is_empty() {
            self.set_message(followed);
        }
        if self.doc.project.is_some() {
            let r = self.doc.reconcile();
            if !r.updates.is_empty() {
                let n = r.updates.len();
                self.take_updates(&r);
                self.doc.project_taken = n;
                self.set_message(format!("{n} Projektwerte ins Schema übernommen."));
            }
        }
    }

    /// The project values the schematic has not seen go into its sidecar and title block, as one undo step.
    fn take_updates(&mut self, r: &Reconcile) {
        let stepped = self.begin_project_step();
        if let Err(e) = self.take_updates_here(r) {
            if stepped {
                self.doc.rollback_project_step();
            }
            self.doc.notes.push(e);
        }
    }

    /// `take_updates` inside the running step.
    fn take_updates_here(&mut self, r: &Reconcile) -> Result<(), String> {
        let Some(project) = self.doc.project.as_ref().map(|l| l.project.clone()) else { return Ok(()) };
        self.doc.with_kp(|kp| so::take_updates(&project, kp, &r.updates))?;
        self.doc.save_sidecar();
        if r.updates.iter().any(|u| matches!(u.fact, Fact::Attribute(_))) {
            self.apply_title_block()?;
        }
        Ok(())
    }

    /// Starts the undo step of a change of project values: the changes of the project file and, on EWF, the sidecar's
    /// project values go with it.
    pub(crate) fn begin_project_step(&mut self) -> bool {
        self.doc.begin_project_step()
    }

    /// Writes the attributes of the sidecar into the title blocks of the schematic, inside the running step.
    fn apply_title_block(&mut self) -> Result<usize, String> {
        // on kloxy the project values already went into the title blocks with the records
        let Some(kp) = self.doc.kp.clone() else { return Ok(0) };
        let Some(s) = self.doc.session.as_mut() else { return Ok(0) };
        let n = kp.apply(s).map_err(|e| format!("Projektwerte konnten nicht ins Schema geschrieben werden: {e}"))?;
        if n > 0 {
            self.doc.touch_all();
        }
        Ok(n)
    }

    /// The project of the open schematic and what differs, for the status bar and the dialog.
    pub fn project_state(&mut self) -> ProjectState {
        if self.doc.path.is_none() || (self.doc.session.is_none() && self.doc.kloxy.is_none()) {
            return ProjectState::default();
        }
        let r = self.doc.reconcile();
        let was_in_project = self.doc.project.is_none() && !self.doc.kp_copy().received.is_empty();
        let mut st = ProjectState { open: true, error: self.doc.project_error.clone(), was_in_project, taken: self.doc.project_taken, ..Default::default() };
        if let Some(link) = &self.doc.project {
            let dir = link.file.parent().unwrap_or(Path::new("."));
            st.file = Some(link.file.display().to_string());
            st.name = if link.project.head().name.is_empty() { stem(&link.file) } else { link.project.head().name.clone() };
            st.schematics =
                link.project.objects().schematics.iter().map(|(id, s)| SchematicRow { name: s.name.clone(), path: s.file(), this: id == link.schematic, found: dir.join(s.file()).exists() }).collect();
            st.deviations = r.deviations.into_iter().map(|d| DeviationRow { label: d.fact.label(), fact: d.fact, schematic: d.schematic, project: d.project, received: d.received }).collect();
        }
        st.own_points = self.doc.own_point_rows();
        st
    }

    /// Makes a project `<Name>.kxp` beside the open schematic from its project data, and lists the schematic in it.
    pub fn project_create(&mut self) -> CommandOut {
        if let Some(e) = self.project_guard() {
            return e;
        }
        if let Some(link) = &self.doc.project {
            let m = format!("Das Schema gehört schon zum Projekt {}.", file_name(&link.file));
            return out(self, false, m, vec![]);
        }
        let path = self.doc.path.clone().expect("checked by the guard");
        let file = path.with_extension(kxproject::file::EXTENSION);
        // a file whose creation was undone is still there until the next save: it is made anew
        if file.exists() && !self.doc.project_files_gone.contains(&file) {
            return out(self, false, format!("{} gibt es schon: Schema mit «Zu Projekt hinzufügen» aufnehmen.", file_name(&file)), vec![]);
        }
        let name = stem(&path);
        let shown = self.doc.shown();
        // on kloxy the records are part of the schematic: the change joins a step of its own
        let stepped = self.doc.session.is_none() && self.begin_project_step();
        if stepped {
            let step = self.doc.kloxy_mark();
            self.doc.kloxy_steps_created(step, &file);
        }
        let scope = self.doc.plant_scope_for_new();
        let made = self.doc.with_kp(|kp| so::take_over(kp, shown.as_ref(), &name, &file_name(&path), scope));
        let (project, report) = match made.and_then(|m| m.map_err(|e| e.to_string())) {
            Ok(x) => x,
            Err(e) => {
                if stepped {
                    self.doc.rollback_project_step();
                }
                return out(self, false, format!("Das Projekt konnte nicht angelegt werden: {e}"), vec![]);
            }
        };
        let schematic = project.objects().schematics.iter().next().map(|(i, _)| i).expect("the new project lists the schematic");
        self.doc.project = Some(ProjectLink { file: file.clone(), project, schematic });
        self.doc.project_error = None;
        self.doc.project_files_gone.retain(|f| f != &file);
        // the own project articles and data points go along; the new file is the undo, so its changes need no record
        let page = self.doc.page_nums().first().copied().unwrap_or(1);
        let own = if stepped { self.doc.take_own_objects(page).map(|(_, note)| note) } else { Ok(String::new()) };
        let note = match own.and_then(|note| self.doc.save_project().map(|_| self.doc.save_sidecar()).map(|_| note)) {
            Ok(note) => note,
            Err(e) => {
                self.doc.project = None;
                if stepped {
                    self.doc.rollback_project_step();
                }
                return out(self, false, e, vec![]);
            }
        };
        out(self, true, format!("Projekt {} angelegt. {} {note}", file_name(&file), report.text()).trim().to_string(), vec![])
    }

    /// Lists the open schematic in the project `file`. It must lie in the folder of the project or below, so it finds
    /// the project when it opens. Project values it has none of come in at once; deviations are asked for.
    pub fn project_add_to(&mut self, file: &Path) -> CommandOut {
        if let Some(e) = self.project_guard() {
            return e;
        }
        if let Some(link) = &self.doc.project {
            let m = format!("Das Schema gehört schon zum Projekt {}.", file_name(&link.file));
            return out(self, false, m, vec![]);
        }
        let path = self.doc.path.clone().expect("checked by the guard");
        let mut project = match Project::read(file) {
            Ok(p) => p,
            Err(e) => return out(self, false, e.to_string(), vec![]),
        };
        let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let dir = real(file.parent().unwrap_or(Path::new(".")));
        let Ok(rel) = real(&path).strip_prefix(&dir).map(Path::to_path_buf) else {
            return out(self, false, "Das Schema muss im Ordner des Projekts oder darunter liegen, damit es sein Projekt beim Öffnen findet.", vec![]);
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let mut name = stem(&path);
        let taken = |p: &Project, n: &str| p.objects().schematics.iter().any(|(_, s)| s.name == n);
        let mut i = 2;
        while taken(&project, &name) {
            name = format!("{} ({i})", stem(&path));
            i += 1;
        }
        let added = match so::add_schematic(&mut project, &name, &rel) {
            Ok(a) => a,
            Err(e) => return out(self, false, format!("Das Schema kann nicht ins Projekt: {e}"), vec![]),
        };
        let Some(kxproject::ObjectId::Schematic(schematic)) = added.new else { unreachable!("adding a schematic gives a schematic") };
        // one undo step: undo takes the schematic out of the project again
        let stepped = self.begin_project_step();
        self.doc.project = Some(ProjectLink { file: file.to_path_buf(), project, schematic });
        self.doc.project_left = None;
        self.doc.project_error = None;
        if let Err(e) = self.doc.save_project() {
            self.doc.project = None;
            if stepped {
                self.doc.drop_project_step();
            }
            return out(self, false, e, vec![]);
        }
        self.doc.refresh_numbering();
        self.doc.record_project([added.delta]);
        // the own project articles and data points go along, in the same step
        let page = self.doc.page_nums().first().copied().unwrap_or(1);
        let own = self.doc.take_own_objects(page).and_then(|(deltas, note)| {
            self.doc.save_project()?;
            self.doc.record_project(deltas);
            Ok(note)
        });
        let own_note = match own {
            Ok(n) => n,
            Err(e) => {
                if stepped {
                    self.doc.rollback_project_step();
                }
                return out(self, false, e, vec![]);
            }
        };
        let r = self.doc.reconcile();
        let joined = self.take_updates_here(&r).and_then(|_| {
            // what matches now counts as received; what differs stays a deviation
            let project = self.doc.project.as_ref().map(|l| l.project.clone()).expect("linked above");
            let shown = self.doc.shown();
            self.doc.with_kp(|kp| so::mark_received(&project, Some(schematic), kp, shown.as_ref()))?;
            self.doc.save_sidecar();
            Ok(())
        });
        if let Err(e) = joined {
            if stepped {
                self.doc.rollback_project_step();
            }
            return out(self, false, e, vec![]);
        }
        let open = r.deviations.len();
        let ask = if open == 0 { String::new() } else { format!(" {open} Abweichungen zum Abgleichen.") };
        let changed = self.doc.page_nums();
        let note = if own_note.is_empty() { String::new() } else { format!(" {own_note}") };
        out(self, true, format!("Schema ins Projekt {} aufgenommen.{ask}{note}", file_name(file)), changed)
    }

    /// Carries out the drafter's choice for one deviation.
    pub fn project_resolve(&mut self, fact: &Fact, choice: Choice) -> CommandOut {
        if let Some(e) = self.project_guard() {
            return e;
        }
        if self.doc.project.is_none() {
            return out(self, false, "Das Schema gehört zu keinem Projekt.", vec![]);
        }
        let r = self.doc.reconcile();
        let Some(d) = r.deviations.iter().find(|d| d.fact == *fact).cloned() else {
            return out(self, false, format!("«{}» weicht nicht mehr ab.", fact.label()), vec![]);
        };
        let stepped = choice != Choice::Later && self.begin_project_step();
        let mut project = self.doc.project.as_ref().map(|l| l.project.clone()).expect("checked above");
        let schematic = self.doc.project.as_ref().map(|l| l.schematic);
        let applied = match self.doc.with_kp(|kp| so::resolve(&mut project, schematic, kp, &d, choice)).and_then(|a| a.map_err(|e| e.to_string())) {
            Ok(a) => a,
            Err(e) => {
                if stepped {
                    self.doc.drop_project_step();
                }
                return out(self, false, format!("Nicht möglich: {e}"), vec![]);
            }
        };
        if let Some(link) = self.doc.project.as_mut() {
            link.project = project;
        }
        self.doc.record_project(applied.into_iter().map(|a| a.delta));
        let done = match choice {
            Choice::IntoProject => self.doc.save_project().map(|_| self.doc.save_sidecar()),
            Choice::UseProject => {
                self.doc.save_sidecar();
                if matches!(d.fact, Fact::Attribute(_)) {
                    self.apply_title_block().map(|_| ())
                } else {
                    Ok(())
                }
            }
            Choice::Later => Ok(()),
        };
        if let Err(e) = done {
            if stepped {
                self.doc.rollback_project_step();
            }
            return out(self, false, e, vec![]);
        }
        let changed = if choice == Choice::UseProject && matches!(d.fact, Fact::Attribute(_)) { self.doc.page_nums() } else { Vec::new() };
        let n = self.doc.project.as_ref().map(|l| l.project.objects().schematics.iter().count()).unwrap_or(0);
        let m = match choice {
            Choice::IntoProject => format!("«{}» ins Projekt übernommen; gilt für {}.", d.fact.label(), schematics(n)),
            Choice::UseProject => format!("«{}»: Projektwert übernommen.", d.fact.label()),
            Choice::Later => format!("«{}» bleibt als Abweichung markiert.", d.fact.label()),
        };
        out(self, true, m, changed)
    }

    /// What a changed project field in the project data does, in one sentence; empty when it is no project field.
    /// With the project open the change goes into the project at once, in the step the caller started.
    pub(crate) fn project_fields_changed(&mut self, labels: &[String]) -> String {
        if labels.is_empty() {
            return String::new();
        }
        if self.doc.project.is_none() {
            let received = self.doc.kp_copy().received;
            let mine: Vec<&String> = labels.iter().filter(|l| received.get(&Fact::Attribute((*l).clone())).is_some()).collect();
            if mine.is_empty() {
                return String::new();
            }
            return format!(" Projektfeld {} weicht jetzt vom Projekt ab, bis das Schema wieder im Projekt geöffnet und abgeglichen ist.", quoted(&mine));
        }
        let r = self.doc.reconcile();
        let mut project = self.doc.project.as_ref().map(|l| l.project.clone()).expect("checked above");
        let schematic = self.doc.project.as_ref().map(|l| l.schematic);
        let mut done: Vec<&String> = Vec::new();
        for l in labels {
            if let Some(d) = r.deviations.iter().find(|d| d.fact == Fact::Attribute(l.clone())) {
                if let Ok(Ok(applied)) = self.doc.with_kp(|kp| so::resolve(&mut project, schematic, kp, d, Choice::IntoProject)) {
                    self.doc.record_project(applied.into_iter().map(|a| a.delta));
                    done.push(l);
                }
            }
        }
        if done.is_empty() {
            return String::new();
        }
        let n = project.objects().schematics.iter().count();
        if let Some(link) = self.doc.project.as_mut() {
            link.project = project;
        }
        if let Err(e) = self.doc.save_project().map(|_| self.doc.save_sidecar()) {
            return format!(" {e}");
        }
        format!(" Projektfeld {} ändert das Projekt, betrifft {}.", quoted(&done), schematics(n))
    }

    pub(crate) fn project_guard(&self) -> Option<CommandOut> {
        if self.doc.path.is_none() || (self.doc.session.is_none() && self.doc.kloxy.is_none()) {
            return Some(out(self, false, "Kein Schema geöffnet.", vec![]));
        }
        if self.doc.proposal.project_work_waits() {
            return Some(out(self, false, PROPOSAL_OPEN, vec![]));
        }
        None
    }
}

fn schematics(n: usize) -> String {
    if n == 1 {
        "1 Schema".into()
    } else {
        format!("{n} Schemas")
    }
}

fn quoted(labels: &[&String]) -> String {
    labels.iter().map(|l| format!("«{l}»")).collect::<Vec<_>>().join(", ")
}
