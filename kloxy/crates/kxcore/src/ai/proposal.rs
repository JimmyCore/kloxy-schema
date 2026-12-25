//! The check gate and the AI proposal: accept as one undo step, or discard only the AI's changes.

use crate::workspace::Workspace;
use kxagents::agents::{Status, Who};
use kxagents::requests::ItemState;
use kxai::Message;
use kxdocs::versions::{Note, VerKind};
use kxsdk::api::tools::Proposal;
use std::time::Instant;

/// Some field devices have several unnamed terminals. Keep those distinct in both search and verification.
pub(super) fn pin_key(name: &str, id: kxmodel::ElementId) -> String {
    if name.trim().is_empty() {
        format!("@{}", id.as_u32())
    } else {
        name.to_owned()
    }
}

impl Workspace {
    fn reviewed_owner(&self, revision: &str) -> Result<u64, String> {
        let task = self.doc.proposal.current.as_ref().ok_or("Kein Vorschlag offen.")?.session_id;
        if self.repair_revision(task) != revision {
            return Err("Vorschlag geändert. Bitte erneut prüfen.".into());
        }
        Ok(task)
    }

    pub fn decide_reviewed_proposal(&mut self, revision: &str, accept: bool, force: bool) -> Result<String, String> {
        self.reviewed_owner(revision)?;
        if accept {
            self.accept_proposal_with(force)
        } else {
            self.discard_proposal().ok_or_else(|| "Kein Vorschlag offen.".into())
        }
    }

    /// The planner can request one advertised correction without starting a model run.
    pub fn repair_reviewed_proposal(&mut self, revision: &str, reference: &str) -> Result<String, String> {
        let task = self.reviewed_owner(revision)?;
        if self.ai.sessions.iter().any(|s| s.id == task && s.status == Status::Running) {
            return Err("Auftrag läuft noch.".into());
        }
        if !self.reviewed_evidence(task).iter().any(|f| f.reference == reference && f.action == "request_repair") {
            return Err("Keine eindeutige Korrektur verfügbar.".into());
        }
        let input = serde_json::json!({"reference":reference,"revision":revision});
        self.ai_tool(task, "engineering_repair", &input).map(|(_, message)| message)
    }

    /// Called explicitly by a reviewer after correcting a proposed point rename.
    /// The current project must independently confirm the requested key.
    pub fn review_point_correction(&mut self, proposal: &kxproject::points::Change, wanted: &str, start_revision: u64, proposal_revision: u64) -> bool {
        use kxagents::corrections::{Correction, Review};
        if !self.doc.corrections.enabled || self.proposal_open() {
            return false;
        }
        let (kxproject::ObjectId::DataPoint(id), Some(old), Some(next)) = (proposal.id, &proposal.old, &proposal.next) else {
            return false;
        };
        let Some(current) = self.doc.objects_project().and_then(|p| p.point_state(id)) else {
            return false;
        };
        let revisions = [start_revision, proposal_revision, self.doc.project_revision()];
        self.doc.corrections.capture(
            proposal_revision,
            Correction { start: old, requested: wanted, proposed: &next.key, manual_from: &next.key, manual_to: &current.key, saved: &current.key, revisions, review: Review::Reviewed },
        )
    }

    /// An AI proposal is open (see [`crate::workspace::ProposalSlot`]).
    pub fn proposal_open(&self) -> bool {
        self.doc.proposal.is_open()
    }

    /// What the gate says before accepting: `Ok` = nothing new, `Err` = the new findings.
    pub fn gate_state(&mut self) -> Result<(), Vec<String>> {
        let new = match self.doc.proposal.current.take() {
            Some(p) => {
                let new = self.gate_findings(&p);
                self.doc.proposal.current = Some(p);
                new
            }
            None => Vec::new(),
        };
        if new.is_empty() {
            Ok(())
        } else {
            Err(new)
        }
    }

    /// What blocks accepting `p`: the new findings of the checks and every item its task was asked to place and has not
    /// placed.
    fn gate_findings(&mut self, p: &Proposal) -> Vec<String> {
        let mut new = self.doc.proposal_findings(p);
        if let Err(e) = self.verify_point_edits(p) {
            new.push(e);
        }
        new.extend(self.engineering_findings(p));
        if let Some(i) = self.session_index(p.session_id) {
            self.refresh_requests(i);
            new.extend(self.ai.sessions[i].requests.open().filter_map(|r| r.open_line()));
        }
        new
    }

    /// The requested items of task `i` whose elements are all gone (discarded, undone, deleted) count as pending again.
    /// Without an open schematic nothing is compared.
    pub(crate) fn refresh_requests(&mut self, i: usize) {
        if !self.doc.is_open() {
            return;
        }
        let pages: Vec<i64> = self.ai.sessions[i].requests.items.iter().filter_map(|r| if let ItemState::Placed { page, .. } = r.state { Some(page) } else { None }).collect();
        // a sheet not read yet is read first, so its elements count
        let there_pages: Vec<i64> = pages.into_iter().filter(|p| self.doc.have_page(*p)).collect();
        let doc = &self.doc;
        let there = |page: i64, h: u64| there_pages.contains(&page) && doc.model(page).zip(kxmodel::from_handle(h)).is_some_and(|(m, id)| m.has(id));
        self.ai.sessions[i].requests.forget_gone(there);
    }

    pub(crate) fn gate_note(&mut self, session: usize) -> String {
        let plan = kxagents::plan::progress(&self.ai.sessions[session].plan);
        let plan_line = if plan.1 > 0 && plan.0 < plan.1 { format!(" Vom Plan sind {} von {} Schritten erledigt.", plan.0, plan.1) } else { String::new() };
        let std_part = if self.doc.std_load().is_some() { ", Firmenstandard" } else { "" };
        match self.gate_state() {
            Ok(()) => format!("Prüf-Tor: keine neuen Befunde (Konsistenz, Verbindungen{std_part}). Bereit zum Übernehmen.{plan_line}"),
            Err(new) => {
                let shown: Vec<String> = new.iter().take(4).cloned().collect();
                let more = if new.len() > shown.len() { format!(" … und {} weitere", new.len() - shown.len()) } else { String::new() };
                format!(
                    "Prüf-Tor: Übernehmen gesperrt, {} neue Befunde:\n• {}{more}\nDer Agent kann sie beheben (Nachricht an ihn) oder du verwirfst den Vorschlag.{plan_line}",
                    new.len(),
                    shown.join("\n• ")
                )
            }
        }
    }

    /// Accepts the proposal as one undo step, but only when the gate reports nothing new.
    pub fn accept_proposal(&mut self) -> Result<String, String> {
        self.accept_proposal_with(false)
    }

    /// Accepts; with `force` also when the check gate reports new findings (the user decides, the findings
    /// then stand in the history and in the check).
    pub fn accept_proposal_with(&mut self, force: bool) -> Result<String, String> {
        self.accept_checked(force, true)
    }

    pub(super) fn accept_checked(&mut self, force: bool, version: bool) -> Result<String, String> {
        let Some(p) = self.doc.proposal.current.take() else { return Err("Kein Vorschlag offen.".into()) };
        if let Err(reason) = self.verify_authorities(&p).and_then(|()| self.review_settings(&p)).and_then(|()| self.verify_point_edits(&p)).and_then(|()| self.verify_drawing_basis(&p)) {
            self.doc.proposal.current = Some(p);
            return Err(reason);
        }
        if force {
            let protected = self
                .ai
                .sessions
                .iter()
                .find(|s| s.id == p.session_id)
                .and_then(|s| s.intent.as_ref())
                .map(|intent| intent.clauses.iter().filter(|c| c.origin == kxagents::intent::Origin::Protected).cloned().collect::<Vec<_>>())
                .unwrap_or_default();
            if let Some(reason) = self.check_clauses(&protected).into_iter().flat_map(|row| row.reasons).next() {
                self.doc.proposal.current = Some(p);
                return Err(format!("Geschützte Vorgabe verletzt · {reason}"));
            }
        }
        let new = self.gate_findings(&p);
        if force && !new.is_empty() {
            if let Some(i) = self.session_index(p.session_id) {
                self.ai.sessions[i].draft.override_gate();
            }
        }
        let forced = if force && !new.is_empty() { format!(" Trotz {} neuer Befunde übernommen (z. B. {}); sie stehen in der Prüfung.", new.len(), new[0]) } else { String::new() };
        if !new.is_empty() && !force {
            let msg = format!("Übernehmen gesperrt: die Prüfung meldet {} neue Befunde, z. B. {}", new.len(), new[0]);
            if let Some(s) = self.ai.sessions.iter_mut().find(|s| s.id == p.session_id) {
                s.push(Who::System, msg.clone(), vec![]);
            }
            self.doc.proposal.current = Some(p);
            self.ai.bump();
            return Err(msg);
        }
        let c = self.doc.proposal_count(&p);
        let page = p.page;
        let (agent, session_id) = (p.agent.clone(), p.session_id);
        // what the AI changed in the project file belongs to the same step
        let project = std::mem::take(&mut self.doc.proposal.project);
        if !force {
            self.observe_point(&p);
        }
        self.doc.accept_steps(p, project);
        let n = c.added;
        let extra = match (c.removed, c.changed) {
            (0, 0) => String::new(),
            (r, m) => format!(", {r} gelöscht, {m} geändert"),
        };
        self.finish_proposal_session(session_id, "Vorschlag übernommen.");
        self.doc.touch(page);
        self.automations.accepted(session_id, self.doc.gen);
        self.ai.changed_pages.insert(page);
        // accepting is a version with the task's title (saves the schema)
        let title = self.task_title(session_id);
        let note = version.then(|| self.ver_note(Note { ai: true, ..Note::new(VerKind::Ki, &title, &agent) })).flatten();
        self.ai.bump();
        self.release_write_waiters();
        Ok(format!("Vorschlag von {agent} übernommen ({n} neu{extra}).{forced} Rückgängig mit Strg+Z.{}", note.map(|n| format!(" {n}")).unwrap_or_default()))
    }

    /// Discards: takes back only the AI's changes; what the user drew beside them stays,
    /// also on the same pages. If the user edited objects of the AI, they stay as the user left them.
    pub fn discard_proposal(&mut self) -> Option<String> {
        let p = self.doc.proposal.current.take()?;
        let (agent, session_id) = (p.agent.clone(), p.session_id);
        let selection = (self.view.sel_page(), self.view.selection().to_vec());
        // An annotation has no shared register or cross-sheet dependencies.
        let local = (!p.authorities.is_empty() && p.authorities.iter().all(|a| a.tool == "add_text") && p.settings.is_empty() && p.point_edits.is_empty() && self.doc.proposal.project.is_empty())
            .then(|| p.touched().into_iter().map(|(page, _)| page).collect::<std::collections::BTreeSet<_>>());
        // the discarded proposal stays as a side branch (from memory, the file stays untouched)
        let title = self.task_title(session_id);
        let warn = self.ver_note(Note { ai: true, move_head: false, ..Note::new(VerKind::Verworfen, &title, &agent) }).map(|n| format!(" {n}"));
        self.observe_point(&p);
        let kept = self.doc.proposal_discard(p);
        self.doc.refresh_numbering();
        self.doc.kloxy_unchanged_since(self.doc.proposal.started_at, self.doc.proposal.started_unsaved);
        let project = std::mem::take(&mut self.doc.proposal.project);
        self.doc.merge_project(&project, false);
        self.select_ids(selection.0, selection.1);
        self.finish_proposal_session(session_id, "Vorschlag verworfen.");
        let affected = local.filter(|pages| !pages.is_empty()).map(|pages| pages.into_iter().collect()).unwrap_or_else(|| self.doc.loaded_pages());
        for n in affected {
            self.doc.touch(n);
            self.ai.changed_pages.insert(n);
        }
        self.ai.bump();
        self.release_write_waiters();
        let kept = match kept {
            0 => String::new(),
            1 => " Ein Teil, den du danach selbst geändert hast, bleibt, wie du ihn hinterlassen hast.".into(),
            n => format!(" {n} Teile, die du danach selbst geändert hast, bleiben, wie du sie hinterlassen hast."),
        };
        Some(format!("Vorschlag von {agent} verworfen.{kept}{}", warn.unwrap_or_default()))
    }

    /// The task's title (for the version), else "Vorschlag der KI".
    pub(crate) fn task_title(&self, session_id: u64) -> String {
        // the first sentence of the first request (the title is already shortened), else the title
        self.ai
            .sessions
            .iter()
            .find(|s| s.id == session_id)
            .map(|s| s.msgs.iter().find(|m| matches!(m.who, Who::User) && !m.text.trim().is_empty()).map(|m| m.text.as_str()).unwrap_or(&s.title))
            .map(kxdocs::versions::headline)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Vorschlag der KI".into())
    }

    pub(crate) fn finish_proposal_session(&mut self, session_id: u64, note: &str) {
        if let Some(s) = self.ai.sessions.iter_mut().find(|s| s.id == session_id) {
            s.push(Who::System, note, vec![]);
            if s.status == Status::Waiting {
                s.status = Status::Done;
                s.done_at = Some(Instant::now());
            }
            // the model has seen the proposal: tell it how it ended
            s.conversation.push(Message::user_text(format!("[System] {note}")));
        }
    }
}

impl Workspace {
    fn verify_authorities(&self, p: &Proposal) -> Result<(), String> {
        for a in &p.authorities {
            let i = self.session_index(a.task).ok_or("Auftrag für Änderung fehlt.")?;
            self.ensure_task_project(i)?;
            let s = &self.ai.sessions[i];
            if self.owner_of(i) != p.session_id || (s.agent, s.parent, s.area) != (a.agent, a.parent, a.area) {
                return Err("Zuständigkeit oder Bereich für Änderung geändert.".into());
            }
            self.may_call(i, &a.tool, &serde_json::Value::Null)?;
            if let Some(id) = &a.command {
                self.allowed_command(i, id)?;
            }
        }
        Ok(())
    }

    fn verify_point_edits(&self, p: &Proposal) -> Result<(), String> {
        if p.point_edits.is_empty() {
            return Ok(());
        }
        let project = self.doc.objects_project().ok_or("Projekt nicht mehr geöffnet.")?;
        let disk = self.doc.project.as_ref().map(|link| kxproject::Project::read(&link.file)).transpose().map_err(|e| e.to_string())?;
        let bindings = self.doc.point_bindings();
        let mut seen = std::collections::BTreeSet::new();
        for change in p.point_edits.iter().rev() {
            if !seen.insert(change.id) {
                continue;
            }
            let kxproject::ObjectId::DataPoint(id) = change.id else { return Err("Ungültige Datenpunkt-ID.".into()) };
            if project.point_state(id) != change.next || disk.as_ref().is_some_and(|d| d.point_state(id) != change.next) {
                return Err(format!("{} wurde inzwischen geändert. Vorschlag neu prüfen.", change.id.code()));
            }
            if let Some(channel) = &change.channel {
                let matches = match &change.next {
                    Some(next) => bindings.get(&next.key).is_some_and(|b| b.as_slice() == std::slice::from_ref(channel)),
                    None => !bindings.values().flatten().any(|c| c == channel),
                };
                if !matches {
                    return Err(format!("{} · Kanal inzwischen geändert.", change.id.code()));
                }
            }
        }
        Ok(())
    }

    fn verify_drawing_basis(&self, p: &Proposal) -> Result<(), String> {
        if p.planning.is_empty() {
            return Ok(());
        }
        let project = self.doc.objects_project().ok_or("Planungsgrundlage fehlt.")?;
        for (code, (id, revision)) in &p.planning {
            if self.doc.generation_owner(&project, code).ok() != Some(*id) || project.requirement_revision(*id).as_ref() != Ok(revision) {
                return Err(format!("{code} · Planungsgrundlage geändert. Erneut prüfen."));
            }
            if let Some(guard) = self.drawing_guards.get(&p.session_id) {
                guard.check_plant(&project, *id, code)?;
            }
        }
        Ok(())
    }

    fn engineering_findings(&mut self, p: &Proposal) -> Vec<String> {
        use kxmodel::edit::Store;
        use kxsdk::api::plant::regenerate::{look, Now};
        if p.planning.is_empty() && p.required_parts.is_empty() && p.expectations.is_empty() && !self.ai.sessions.iter().any(|s| s.id == p.session_id && s.intent.is_some()) {
            return Vec::new();
        }
        let mut out = Vec::new();
        let channels = self.doc.point_channels();
        let keep = self.generated_numbers();
        let Some(k) = self.doc.kloxy.as_ref() else { return vec!["Schema nicht prüfbar.".into()] };
        if let Err(reason) = self.verify_drawing_basis(p) {
            out.push(reason);
        }
        for (code, parts) in &p.required_parts {
            if parts.is_empty() {
                out.push(format!("{code} · keine zeichnungsfähigen Teile."));
            }
            let current = self.doc.engineering_script_with(code, &keep);
            if !current.is_ok_and(|s| {
                s.gaps.is_empty()
                    && s.steps
                        .iter()
                        .filter_map(|step| match step {
                            kxsdk::api::plant::generate::Step::Part { origin, .. } => Some((origin.clone(), step.fingerprint())),
                            _ => None,
                        })
                        .eq(parts.iter().cloned())
            }) {
                out.push(format!("{code} · Modell oder Bausteine haben sich geändert. Neu abgleichen."));
            }
            for (origin, expected) in parts {
                let part = k.generated().and_then(|g| {
                    g.parts.iter().find(|r| r.aggregate == origin.aggregate.code() && r.typical == origin.typical && r.part == origin.part && r.version == origin.version && r.script == *expected)
                });
                let matches = part.is_some_and(|r| {
                    let ids: Vec<_> = r.elements.iter().copied().map(kxmodel::ElementId::from_u32).collect();
                    k.sheet(kxmodel::SheetId::from_u32(r.sheet)).is_some_and(|s| look(&s, &ids) == Now::There(r.drawn.clone()))
                });
                if !matches {
                    out.push(format!("{code} · {} {} fehlt oder wurde geändert. Bitte prüfen.", origin.aggregate.code(), origin.part));
                }
            }
        }
        for d in self.doc.project_demands() {
            if d.dp.split_once('.').is_some_and(|(code, _)| p.required_parts.contains_key(code)) && !channels.contains_key(&d.dp) {
                out.push(format!("{} · Kanal fehlt oder ist nicht eindeutig.", d.dp));
            }
        }
        // Check just the requested aggregates and the segments carrying their traffic.
        if let Some(project) = self.doc.objects_project() {
            let aggregates: std::collections::BTreeSet<_> = p.required_parts.keys().flat_map(|code| project.aggregates_of_plant(code)).collect();
            use kxproject::derive::MissingKind;
            let catalog = kxcatalog::store::company(&crate::plant::principle::catalog_dir());
            for (id, plant) in project.objects().plants.iter().filter(|(_, plant)| p.required_parts.contains_key(&plant.code)) {
                for missing in project.missing(&catalog, id).into_iter().filter(|m| matches!(m.kind, MissingKind::Bus | MissingKind::Address)) {
                    out.push(format!("{} · {} · {}", plant.code, missing.object.code(), missing.text));
                }
            }
            let mut scope = std::collections::BTreeSet::new();
            for (id, device) in project.objects().bus_devices.iter() {
                if device.aggregate.is_some_and(|a| aggregates.contains(&kxproject::ObjectId::from(a))) {
                    scope.insert(kxproject::ObjectId::from(id));
                    scope.extend(device.segment.map(kxproject::ObjectId::from));
                }
            }
            if !scope.is_empty() {
                match self.doc.engineering_bus_check() {
                    Ok(found) => out.extend(found.into_iter().filter(|f| scope.contains(&f.object)).map(|f| format!("{} · {}", f.object.code(), f.text))),
                    Err(e) => out.push(format!("Bus nicht prüfbar · {e}")),
                }
            }
        }
        if let Some(intent) = self.ai.sessions.iter().find(|s| s.id == p.session_id).and_then(|s| s.intent.clone()) {
            out.extend(self.verify_requirements(&intent.clauses));
        }
        out.extend(self.verify_devices(&p.expectations, &channels));
        out.sort();
        out.dedup();
        out
    }

    pub(super) fn verify_devices(&mut self, expected: &[kxsdk::api::tools::ExpectedDevice], channels: &std::collections::BTreeMap<String, String>) -> Vec<String> {
        self.inspect_devices(expected, channels, None)
    }

    pub(super) fn inspect_devices(
        &mut self,
        expected: &[kxsdk::api::tools::ExpectedDevice],
        channels: &std::collections::BTreeMap<String, String>,
        mut observation: Option<&mut serde_json::Value>,
    ) -> Vec<String> {
        let mut out = Vec::new();
        if expected.is_empty() {
            return out;
        }
        let pots = match self.doc.potentials() {
            Ok(v) => v,
            Err(e) => {
                out.push(format!("Verbindungen nicht prüfbar · {e}"));
                return out;
            }
        };
        let mut networks = std::collections::BTreeMap::<_, Vec<_>>::new();
        for (location, id) in &pots.of_net {
            networks.entry(*id).or_default().push(*location);
        }
        for locations in networks.values_mut() {
            locations.sort_unstable();
        }
        let mut tags = std::collections::BTreeMap::new();
        for e in expected {
            let Some(sheet) = self.doc.model(e.page) else {
                out.push(format!("Blatt {} fehlt.", e.page));
                continue;
            };
            let devices: Vec<_> = sheet.devices.iter().chain(&sheet.locked_devices).filter(|d| d.tag() == e.tag).collect();
            let [device] = devices.as_slice() else {
                out.push(format!("{} · {} fehlt oder ist nicht eindeutig.", e.source, e.tag));
                continue;
            };
            let mut links = std::collections::BTreeMap::new();
            let mut measurable = true;
            if let (Some(graph), Some(sym)) = (pots.graphs.get(&e.page), device.placement) {
                let mut checked = std::collections::BTreeSet::new();
                for pin in &device.pins {
                    let key = pin_key(&pin.name, pin.id);
                    if !e.links.contains_key(&key) && !e.forbidden.contains_key(&key) {
                        continue;
                    }
                    if !checked.insert(key.clone()) {
                        links.remove(&key);
                        out.push(format!("{} · Blatt {} {} · Anschluss {} nicht eindeutig.", e.source, e.page, e.tag, key));
                        continue;
                    }
                    let Some(&net) = graph.net_of_obj.get(&pin.id) else { continue };
                    let Some(potential) = pots.of_net.get(&(e.page, net)) else { continue };
                    let mut peers = Vec::new();
                    let physical = e.links.get(&key).is_some_and(|ends| !ends.is_empty());
                    if physical && (pin.name.trim().is_empty() || graph.nets.get(net).is_none_or(|n| n.wires.is_empty())) {
                        out.push(format!("{} · Blatt {} {} · Anschluss {} ohne benannten Leiteranschluss.", e.source, e.page, e.tag, key));
                    }
                    for (page, index) in &networks[potential] {
                        let Some(other) = pots.graphs.get(page).and_then(|g| g.nets.get(*index)) else {
                            measurable = false;
                            out.push(format!("{} · Blatt {page} · Verbindungsziel nicht prüfbar.", e.source));
                            continue;
                        };
                        for dest in &other.pins {
                            if *page == e.page && dest.sym == sym && dest.obj == pin.id {
                                continue;
                            }
                            if let Some(fact) = pots.fact(dest.sym).filter(|f| f.is_break() && kxmodel::breaks::direction(&f.family, f.role).is_some()) {
                                let paired = fact.master.and_then(|id| pots.sym_pins.get(&id)).and_then(|pins| pins.first()).and_then(|(p, n, _)| pots.continuation((*page, *index), (*p, *n)));
                                if paired.is_some_and(|(local, _)| local == dest.sym) {
                                    continue;
                                }
                                out.push(format!("{} · Blatt {page} · Blattverweis nicht eindeutig verbunden.", e.source));
                            }
                            if physical && (dest.name.trim().is_empty() || other.wires.is_empty()) {
                                out.push(format!("{} · Blatt {page} · Ziel an {key} ohne Leiter oder Anschlussnamen.", e.source))
                            }
                            let tag = tags.entry((*page, dest.sym)).or_insert_with(|| self.doc.tag_of(dest.sym, *page)).clone();
                            if tag.trim().is_empty() || tag == format!("Sym {}", dest.sym.as_i64()) {
                                out.push(format!("{} · Blatt {page} · Ziel ohne Kennzeichen an {}.", e.source, key));
                            }
                            peers.push(kxsdk::api::tools::Endpoint { page: *page, tag, pin: pin_key(&dest.name, dest.obj) });
                        }
                    }
                    peers.sort();
                    if peers.windows(2).any(|p| p[0] == p[1]) {
                        out.push(format!("{} · Blatt {} {} · Ziel an {} nicht eindeutig.", e.source, e.page, e.tag, key));
                    }
                    links.insert(key, peers);
                }
            }
            if let Some(label) = &e.label {
                let Some(items) = self.doc.kloxy.as_ref().and_then(|store| store.draw(sheet.id)) else {
                    out.push(format!("{} · Blatt {} · Beschriftung nicht prüfbar.", e.source, e.page));
                    continue;
                };
                let mut matches = device.texts.iter().filter(|t| t.text == *label).peekable();
                if matches.peek().is_none() {
                    out.push(format!("{} · Blatt {} · Beschriftung nicht sichtbar.", e.source, e.page));
                }
                for text in matches {
                    measurable &= crate::check::readability::rendered(&items, text.id);
                    out.extend(crate::check::readability::check(&sheet, e.page, &items, text.id).into_iter().map(|finding| format!("{} · {finding}", e.source)));
                }
            }
            let labels: Vec<_> = device.texts.iter().map(|t| t.text.as_str()).collect();
            if let Some(actual) = observation.as_deref_mut().filter(|_| measurable) {
                let assigned = e.assignments.keys().map(|key| (key, channels.get(key))).collect::<std::collections::BTreeMap<_, _>>();
                *actual = serde_json::json!({"element":device.id.as_u32(),"symbol":device.symbol_name,"article":device.article,"labels":labels,"at":device.at,"links":links,"assignments":assigned});
            }
            out.extend(e.differences(&device.symbol_name, &device.article, &labels, device.at, &links, channels));
        }
        out
    }
}
