//! Saving and saving as (with project agents).

use super::Workspace;
use std::path::{Path, PathBuf};

/// How often saving follows up the linked texts and writes again; a settled schematic needs one round at most.
const FOLLOW_ROUNDS: usize = 3;

struct CopyTarget {
    path: PathBuf,
    old: Option<PathBuf>,
    warnings: Vec<String>,
}
struct FormSnapshot {
    path: PathBuf,
    read: kxadapter::ewf::FormRead,
    project: kxkxp::store::Project,
    lost: Vec<String>,
}
struct SaveContext {
    target: Option<CopyTarget>,
    form: Option<Box<FormSnapshot>>,
    gen: u64,
    back: bool,
    page: i64,
    handles: Vec<u64>,
    reason: Option<String>,
}
pub struct DesktopSave(kxkxp::FileSave, SaveContext);
pub struct DesktopCommit(kxkxp::FileCommit, SaveContext);
impl DesktopSave {
    pub fn run(mut self) -> Result<DesktopCommit, String> {
        if let Some(f) = &self.1.form {
            if std::fs::read(&f.path).map_err(|e| e.to_string())? != f.read.original {
                return Err("Formular wurde extern geändert. Bitte neu öffnen.".into());
            }
        }
        let write = if let Some(t) = &mut self.1.target {
            let files = self.0.run_as(&t.path).map_err(|e| format!("Speichern unter fehlgeschlagen: {e}"))?;
            t.warnings = copy_companion(t.old.as_deref(), &t.path);
            files
        } else {
            self.0.run().map_err(|e| format!("Speichern fehlgeschlagen: {e}"))?
        };
        if let Some(f) = &mut self.1.form {
            f.lost = kxadapter::ewf::save_form(&f.project, &f.read, &f.path)?;
            f.read = kxadapter::ewf::read_form(&f.path)?;
        }
        Ok(DesktopCommit(write, self.1))
    }
}
impl Workspace {
    pub fn is_form_document(&self) -> bool {
        self.doc.form_file.is_some()
    }
    pub fn save_failure(&self, error: String) -> crate::CommandOut {
        crate::out::no(self, error)
    }

    /// Perform the same checks as a foreground save before handing an immutable snapshot to the writer.
    pub fn begin_desktop_save(&mut self, reason: Option<String>) -> Result<DesktopSave, String> {
        self.begin_write(reason, None)
    }
    pub fn begin_desktop_save_as(&mut self, arg: Option<String>) -> Result<DesktopSave, String> {
        let path = arg.as_deref().filter(|v| !v.trim().is_empty()).ok_or("Kein Ziel angegeben.")?;
        crate::docs::projdata::path_guard(self, path)?;
        let target = destination(Path::new(path));
        self.begin_write(arg, Some(target))
    }
    fn begin_write(&mut self, reason: Option<String>, path: Option<PathBuf>) -> Result<DesktopSave, String> {
        self.doc.proposal.guard()?;
        let target = path.map(|path| CopyTarget { path, old: self.doc.path.clone(), warnings: vec![] });
        let page = self.view.page();
        self.studio_trigger("save", page)?;
        self.settle_follow();
        self.doc.proposal.guard()?;
        let handles = self.view.selection().iter().copied().map(kxmodel::handle).collect();
        self.settle_for_save();
        let back = target.is_none() && self.prepare_write_back(reason.as_deref());
        let k = self.doc.kloxy.as_mut().ok_or("Kein Schema geöffnet.")?;
        let form = self.doc.form_file.as_ref().filter(|_| target.is_none()).map(|f| Box::new(FormSnapshot { path: f.path.clone(), read: f.read.clone(), project: k.read_view(), lost: vec![] }));
        let files = k.folder.begin_save().map_err(|e| e.to_string())?;
        Ok(DesktopSave(files, SaveContext { target, form, gen: self.doc.gen, back, page, handles, reason }))
    }

    pub fn finish_desktop_save(&mut self, DesktopCommit(files, context): DesktopCommit) -> crate::CommandOut {
        if !self.doc.kloxy.as_mut().is_some_and(|k| k.folder.accept_save(files)) {
            return crate::out::no(self, "Das geöffnete Schema hat gewechselt. Bitte erneut speichern.");
        }
        let newer = self.doc.gen != context.gen;
        if let Some(f) = context.form {
            if let Some(link) = &mut self.doc.form_file {
                link.read = f.read;
            }
            if !f.lost.is_empty() {
                self.doc.notes.push(format!("Im Formular nicht gespeichert: {}.", f.lost.join(", ")));
            }
        }
        if let Some(t) = context.target {
            if !newer {
                self.doc.kloxy_saved();
            }
            self.adopt_destination(&t.path, t.warnings);
            if newer {
                self.doc.kloxy_steps.dirty = true;
            }
            let suffix = if newer { " Neuere Änderungen bitte erneut speichern." } else { "" };
            let message = format!("Gespeichert unter {}.{suffix} {}", t.path.display(), self.take_message());
            let out = crate::out::ok(self, message.trim_end(), vec![]);
            return self.finish_studio_command("file.saveas", context.reason.as_deref(), context.handles, context.page, out);
        }
        if newer {
            self.doc.kloxy_steps.dirty = true;
            return crate::out::ok(self, "Zwischenstand gespeichert. Neuere Änderungen bitte erneut speichern.", vec![]);
        }
        self.doc.kloxy_saved();
        if context.back {
            self.write_back_twin();
        }
        let notes = std::mem::take(&mut self.doc.notes);
        let mut out = crate::out::ok(self, format!("Gespeichert. {}", notes.join(" ")).trim_end(), vec![]);
        let follow = self.follow_after();
        out.changed = follow.pages;
        if !follow.message.is_empty() {
            out.message.push(' ');
            out.message.push_str(&follow.message);
        }
        self.finish_studio_command("file.save", context.reason.as_deref(), context.handles, context.page, out)
    }

    /// Saves. Returns the path of the backup copy of the original if one was made.
    pub fn save(&mut self) -> Result<Option<PathBuf>, String> {
        self.save_with(None)
    }

    /// [`Workspace::save`] with the reason a red check gate in front of the write-back into the EWF project is passed.
    pub fn save_with(&mut self, reason: Option<&str>) -> Result<Option<PathBuf>, String> {
        if self.doc.kloxy.is_none() {
            return Err("Kein Schema geöffnet".into());
        }
        self.doc.proposal.guard()?;
        self.settle_for_save();
        self.save_settled(reason)
    }

    /// Workshop reports and saved sheets must see the same linked texts.
    pub(crate) fn settle_for_save(&mut self) -> bool {
        for _ in 0..FOLLOW_ROUNDS {
            if !self.follow_pending() {
                return true;
            }
        }
        false
    }

    pub(crate) fn save_settled(&mut self, reason: Option<&str>) -> Result<Option<PathBuf>, String> {
        self.doc.proposal.guard()?;
        let back = self.prepare_write_back(reason);
        self.doc.save_kloxy()?;
        if back {
            self.write_back_twin();
        }
        self.write_form_file()?;
        Ok(None)
    }

    fn prepare_write_back(&mut self, reason: Option<&str>) -> bool {
        self.run_pipeline_on_save();
        self.write_back_gate(reason)
    }

    /// Writes the open form into its form file, locked; what could not be written goes to the notes.
    fn write_form_file(&mut self) -> Result<(), String> {
        let (Some(f), Some(k)) = (self.doc.form_file.as_mut(), self.doc.kloxy.as_ref()) else { return Ok(()) };
        let lost = kxadapter::ewf::save_form(k, &f.read, &f.path)?;
        // what is written is what the next save compares with
        f.read = kxadapter::ewf::read_form(&f.path)?;
        if !lost.is_empty() {
            self.doc.notes.push(format!("Im Formular nicht gespeichert: {}.", lost.join(", ")));
        }
        Ok(())
    }

    /// Save as: copy of the schematic at `target` (a `.kxs` folder, must not exist); afterwards the copy is the open
    /// schematic, the original stays unchanged. The folder beside the schematic (versions, revisions) goes along.
    pub fn save_as(&mut self, target: &Path) -> Result<PathBuf, String> {
        self.doc.proposal.guard()?;
        let target = destination(target);
        let k = self.doc.kloxy.as_mut().ok_or("Kein Schema geöffnet")?;
        k.folder.save_as(&target).map_err(|e| e.to_string())?;
        self.doc.kloxy_saved();
        let warn = copy_companion(self.doc.path.as_deref(), &target);
        self.adopt_destination(&target, warn);
        Ok(target)
    }
    fn adopt_destination(&mut self, target: &Path, mut warn: Vec<String>) {
        let old_key = self.doc.project_path().map(|p| p.to_string_lossy().to_string());
        // the copy is a kloxy project of its own
        self.doc.twin = None;
        self.doc.form_file = None;
        // from here the copy is the open schematic; errors with the side data become a warning, not a failure
        self.doc.path = Some(target.to_path_buf());
        self.doc.lock_cache.replace(None);
        // project agents (and their sessions) move with the schematic

        if let Some(old_key) = old_key {
            if let Err(e) = self.agents_follow_project(&old_key, &target.to_string_lossy()) {
                warn.push(e);
            }
        }
        crate::plant::structure::recent_add(target);
        self.doc.touch_all();
        if !warn.is_empty() {
            self.view.set_message(format!("Gespeichert, aber: {}", warn.join(" ")));
        }
    }
}
fn copy_companion(old: Option<&Path>, target: &Path) -> Vec<String> {
    let mut warnings = Vec::new();
    if let Some(old) = old {
        let from = kxsdk::api::files::companion_dir(old);
        let to = kxsdk::api::files::companion_dir(target);
        if from.is_dir() && from != to {
            if to.exists() {
                warnings.push(format!("Zusatzdaten unter {} bleiben unverändert.", to.display()));
            } else if let Err(e) = kxmodel::files::copy_dir(&from, &to) {
                warnings.push(format!("Zusatzdaten konnten nicht kopiert werden: {e}"));
            }
        }
    }
    warnings
}
fn destination(target: &Path) -> PathBuf {
    let mut target = target.to_path_buf();
    if target.extension().map(|e| !e.eq_ignore_ascii_case("kxs")).unwrap_or(true) {
        let mut n = target.as_os_str().to_owned();
        n.push(".kxs");
        target = PathBuf::from(n);
    }
    target
}
