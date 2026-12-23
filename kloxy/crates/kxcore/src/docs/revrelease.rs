//! Releasing a revision and taking back an interrupted release: the undo step, saving and reloading around the release
//! files of `kxdocs::revisions`. Kept apart because it is the only step that swaps schema and revision store on disk
//! together.

use crate::workspace::Workspace;
use kxdocs::revisions::{self as rev, open_index, RevOut};
use kxdocs::versions::{Note, VerKind};
use kxmodel::edit::EditError;
use kxmodel::pipeline::Trigger;

/// What a release says it wrote.
fn release_message(index: &str, prepared: &rev::Prepared, note: Option<String>) -> String {
    format!(
        "Revision {} freigegeben: {} Blätter mit neuem Index, {} Schriftfelder ergänzt{}, Stand gesichert.{}",
        index,
        prepared.pages,
        prepared.title_blocks,
        if prepared.clouds > 0 { format!(", {} Wolken", prepared.clouds) } else { String::new() },
        note.map(|n| format!(" {n}")).unwrap_or_default()
    )
}

impl Workspace {
    /// Releases the open revision: records the changes, index on the sheets, change sheet, clouds, title block, saves
    /// the schema and keeps the state. One undo step for the schema.
    ///
    /// Atomic: first everything is prepared in memory and the schema on disk is backed up, then written (schema, new
    /// state staged, swapped in, last the store). When a step fails, disk (schema files and old state) and memory go
    /// back to the state before; the revision stays open.
    pub fn rev_release(&mut self) -> Result<RevOut, String> {
        self.rev_release_with(None)
    }

    /// [`Workspace::rev_release`] with the reason a red check gate is passed. The release keeps the report of the check
    /// (and the reason) with the revision.
    pub fn rev_release_with(&mut self, reason: Option<&str>) -> Result<RevOut, String> {
        self.release_revision(reason, false)
    }

    /// Inspect current pages and output sources without freezing or writing a release.
    pub fn preview_workshop(&mut self) -> Result<serde_json::Value, String> {
        let folder = self.doc.rev_guard()?;
        let mut store = folder.store()?;
        let i = open_index(&store).ok_or("Keine offene Revision.")?;
        self.doc.rev_refresh_in(&mut store)?;
        let revision = &store.revisions[i];
        let bytes = self.workshop_files(revision)?;
        let archive = kxcatalog::zip::Archive::open(&bytes, "Werkstattvorschau")?;
        let raw = archive.text("Freigabe.json")?.ok_or("Nachweis fehlt.")?;
        let mut result: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        result["issued"] = false.into();
        result["draft"] = true.into();
        result["issued_by"] = serde_json::Value::Null;
        result["projectRevision"] = self.doc.project_revision().into();
        result["generation"] = self.doc.gen.into();
        Ok(result)
    }

    /// A workshop issue needs a configured release check. Ordinary revision tracking remains available without it.
    pub fn release_revision(&mut self, reason: Option<&str>, workshop: bool) -> Result<RevOut, String> {
        let f = self.doc.rev_guard()?;
        let mut st = f.store()?;
        let i = open_index(&st).ok_or("Keine offene Revision.")?;
        f.release_ready(&st)?;
        let mut check = self.doc.check_gate(Trigger::Release, reason)?;
        if workshop {
            require_issue_check(check.as_ref())?;
        }
        self.doc.rev_refresh_in(&mut st)?;
        let id = st.revisions[i].id.clone();
        let form = if st.settings.sheet_enabled { Some(self.doc.form_def_for(kxmodel::form::SheetType::Revisions)?) } else { None };
        let mut files = f.release_begin(&id, &self.doc.rev_project_dir()?)?;
        let before = self.doc.kloxy_mark();
        let mut st2 = st.clone();
        let first = self.doc.page_nums().first().copied().unwrap_or(0);
        let prepared = match self.doc.edit_kloxy(first, false, |k| rev::release_prepare(k, &mut st2, i, form.as_ref()).map_err(EditError::Refused)) {
            Ok(e) => e.value,
            Err(e) => {
                files.discard();
                return Err(format!("Die Freigabe liess sich nicht vorbereiten: {e}"));
            }
        };
        let step: Result<(), String> = (|| {
            if workshop {
                if !self.settle_for_save() {
                    return Err("Verknüpfte Texte vor der Werkstattausgabe aktualisieren.".into());
                }
                check = self.doc.check_gate(Trigger::Release, reason)?;
                require_issue_check(check.as_ref())?;
            }
            let r = &mut st2.revisions[i];
            r.frozen = true;
            r.check = check.clone();
            r.date = kxmodel::form::today();
            r.status = st2.settings.statuses.last().cloned().unwrap_or_default();
            let archive = if workshop { Some(self.workshop_files(r)?) } else { None };
            if let Some(bytes) = archive.as_deref() {
                kxdocs::revisions::issue::verify(bytes, r)?;
            }
            (if workshop { self.save_settled(None) } else { self.save() }).map_err(|e| format!("Schema konnte nicht gespeichert werden: {e}"))?;
            r.workshop_digest = archive.as_deref().map(kxdocs::versions::digest);
            files.swap_in_with_issue(archive.as_deref())?;
            f.write(&st2)
        })();
        match step {
            Ok(()) => {
                files.finish();
                self.doc.rev_forget_old();
                self.doc.touch_all();
                let ch = self.doc.page_nums();
                let index = st2.revisions[i].index.clone();
                let note = self.ver_note(Note { tag: Some(index.clone()), ..Note::new(VerKind::Freigabe, &format!("Revision {index} freigegeben"), &crate::docs::versions::who()) });
                let msg = release_message(&index, &prepared, note);
                Ok(self.doc.rev_out(msg, ch))
            }
            Err(e) => {
                let notes = files.undo();
                if self.doc.kloxy_mark() != before {
                    self.doc.rollback_kloxy();
                }
                Err(if notes.is_empty() { format!("{e} Nichts wurde verändert.") } else { format!("{e} Zurückrollen unvollständig: {}", notes.join("; ")) })
            }
        }
    }

    /// Takes back an interrupted release (crash) and loads the schema again from disk. Unsaved changes in memory and
    /// undo steps are lost (it is the state after the crash); the revision stays open. When restoring fails, the
    /// leftovers stay as they are.
    pub fn rev_recover(&mut self) -> Result<RevOut, String> {
        let f = self.doc.rev_guard()?;
        let st = f.store()?;
        let proj_dir = self.doc.rev_project_dir()?;
        if self.doc.path.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        let (ids, files) = f.recover(&st, &proj_dir)?;
        // the schema in memory no longer matches the restored files
        let fresh = self.reopen();
        if !fresh.doc.is_open() {
            return Err(format!("Stand zurückgespielt, das Schema liess sich aber nicht neu laden: {}", fresh.doc.error.clone().unwrap_or_default()));
        }
        self.replace_with(fresh);
        self.doc.touch_all();
        let ch = self.doc.page_nums();
        Ok(self.doc.rev_out(
            format!("Unterbrochene Freigabe ({}) zurückgenommen: Stand vor der Freigabe zurückgespielt ({files} Schemadateien), Reste aufgeräumt. Die Revision ist weiter offen; erneut freigeben, wenn alles stimmt.", ids.join(", ")),
            ch,
        ))
    }
}

fn require_issue_check(check: Option<&kxmodel::pipeline::Report>) -> Result<(), String> {
    let report = check.filter(|r| !r.steps.is_empty()).ok_or("Für die Werkstatt einen Prüfablauf mit Auslöser Freigabe einrichten.")?;
    use kxmodel::pipeline::StepStatus;
    if !report.steps.iter().any(|s| s.status == StepStatus::Ran) || report.steps.iter().any(|s| s.status == StepStatus::NotRun) {
        return Err("Die Freigabeprüfung konnte nicht vollständig ausgeführt werden.".into());
    }
    if report.red && (report.overridden.as_ref().is_none_or(|r| r.trim().is_empty()) || !crate::users::may(crate::users::Role::Standard) || crate::docs::projdata::ai_origin()) {
        return Err("Werkstattausnahmen erfordern die Standardverwaltung und eine Begründung.".into());
    }
    Ok(())
}

impl Workspace {
    fn workshop_files(&mut self, revision: &rev::Revision) -> Result<Vec<u8>, String> {
        let mut files = Vec::new();
        if self.doc.project.as_ref().is_some_and(|l| kxproject::Project::read(&l.file).as_ref().ok() != Some(&l.project)) {
            return Err("Projektdatei geändert. Vor der Werkstattausgabe neu öffnen.".into());
        }
        files.push(("Aenderungen.json".into(), serde_json::to_vec(&rev::issue::change_record(revision)).map_err(|e| e.to_string())?));
        let mut tables = Vec::new();
        for kind in ["klemmen", "kabel", "stueck", "datenpunkte"] {
            let data = self.doc.table_data(kind)?;
            tables.push(rev::issue::list_evidence(&revision.id, kind, &data)?);
            files.push((format!("{kind}.csv"), kxdocs::lists::csv_text(&data).into_bytes()));
        }
        let mut pages = Vec::new();
        let numbers = self.doc.page_nums();
        files.push(("Schema.pdf".into(), self.doc.pdf_bytes(&numbers)?));
        files.push(("Schaltschrank.json".into(), serde_json::to_vec(&self.doc.cabinet_overview()).map_err(|e| e.to_string())?));
        let mut ede_sources = None;
        let mut scope = None;
        if let Some(project) = self.doc.objects_project() {
            let mut plants = Vec::new();
            ede_sources = Some(rev::issue::ede::source(&project)?);
            let (ede, gaps) = super::engineering_bus::ede_tables(&project, None)?;
            files.push(("EDE.csv".into(), ede.into_bytes()));
            files.push(("EDE-Offen.csv".into(), gaps.into_bytes()));
            files.push(("Register.json".into(), serde_json::to_vec(&self.doc.engineering_value_list(None)?).map_err(|e| e.to_string())?));
            for (id, plant) in project.objects().plants.iter() {
                plants.push(serde_json::json!({"id":id.as_u32(),"code":plant.code}));
                let folder = format!("Anlagen/{}", id.as_u32());
                files.push((format!("{folder}/Funktionen.json"), serde_json::to_vec(&plant.description).map_err(|e| e.to_string())?));
                files.push((format!("{folder}/Pruefungen.json"), serde_json::to_vec(&self.ga_board(id)?).map_err(|e| e.to_string())?));
            }
            scope = Some(plants);
        }
        for number in numbers {
            let id = self.doc.sheet_id(number).ok_or("Blatt-ID fehlt.")?;
            let paper = self.doc.header(number).ok_or("Blattrahmen fehlt.")?.paper;
            let name = format!("Blaetter/{number}.svg");
            let items = self.doc.page_items(number);
            let svg = kxprint::svg::items_svg(paper[2], paper[3], items.iter().cloned());
            let sheet = self.doc.model(number).ok_or("Blatt fehlt")?;
            let warnings = crate::check::readability::print_warnings(&self.doc.devices(), &sheet, &items, 1., 4.);
            pages.push(serde_json::json!({"print_warnings":warnings,"id":id.as_u32(),"number":number,"file":name}));
            files.push((name, svg.into_bytes()));
        }
        let standard = if let Some(profile) = self.doc.std_load() {
            let bytes = serde_json::to_vec(&profile).map_err(|e| e.to_string())?;
            let findings = self.doc.std_findings(&profile)?;
            Some(serde_json::json!({"name":profile.name,"version":profile.version,"digest":kxdocs::versions::digest(&bytes),
                "revision":revision.id,"findings":findings.len()}))
        } else {
            None
        };
        let profiles = self.doc.kloxy.as_ref().map(|k| k.settings().iter().filter(|(key, _)| key.starts_with("profiles.")).collect::<std::collections::BTreeMap<_, _>>());
        let outputs: Vec<_> = files.iter().map(|(name, data)| serde_json::json!({"file":name,"digest":kxdocs::versions::digest(data),"revision":revision.id})).collect();
        let manifest = serde_json::json!({"format":5,"ede":ede_sources,"plants":scope,"outputs":outputs,"exception":revision.check.as_ref().is_some_and(|r|r.red||r.overridden.is_some()),"drawing_standard":standard,"project_profiles":profiles,"revision":revision,"issued_by":crate::users::author(),
            "sheets":pages,"lists":tables,"channels":self.doc.point_bindings()});
        files.push(("Freigabe.json".into(), serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?));
        Ok(kxcatalog::zip::write(&files))
    }
}

/// Neither GA nor workshop exports may replace archived files, even in another project.
pub(super) fn check_export_path(path: &std::path::Path) -> Result<(), String> {
    use std::path::Path;
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let target = parent.canonicalize().map_err(|e| format!("Zielordner nicht verfügbar: {e}"))?;
    if target.ancestors().any(|p| {
        p.extension().is_some_and(|s| s.eq_ignore_ascii_case("as-built"))
            || (p.file_name().is_some_and(|s| s.eq_ignore_ascii_case("snapshots")) && p.parent().and_then(Path::extension).is_some_and(|s| s.eq_ignore_ascii_case("kx")))
    }) {
        return Err("Für die Exportkopie einen Ort ausserhalb des Archivs wählen.".into());
    }
    Ok(())
}

impl crate::workspace::Document {
    pub fn export_workshop(&self, id: &str, path: &std::path::Path) -> Result<(), String> {
        if !path.extension().is_some_and(|s| s.eq_ignore_ascii_case("zip")) {
            return Err("ZIP-Datei für die Werkstatt wählen.".into());
        }
        check_export_path(path)?;
        let bytes = self.rev_required()?.workshop(id)?;
        kxmodel::files::write_atomic(path, &bytes).map_err(|e| e.to_string())
    }
}
