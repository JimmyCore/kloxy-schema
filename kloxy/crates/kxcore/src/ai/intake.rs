//! Host-side routing for whole-plant conversations. The model cannot grant itself a scope.
use super::register;
use crate::Workspace;
use kxagents::agents::{ChatSession, Who};
use serde_json::{json, Value};

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty())
}

// Recognise open drawing requests. Never use a word match as approval.
fn whole_plant(text: &str) -> bool {
    let lower = text.to_lowercase();
    let draw = words(&lower).any(|word| {
        matches!(word, "zeichn" | "zeichne" | "zeichnen" | "zeichnest" | "plan" | "plane" | "planen" | "planst")
            || matches!(word, "erstell" | "erstelle" | "erstellen" | "erstellt" | "erstellst" | "erzeuge" | "entwirf")
            || matches!(word, "mach" | "mache" | "bau" | "baue" | "bauen" | "konzipiere" | "generiere" | "generieren")
    });
    let plant = words(&lower).any(|word| {
        matches!(word, "anlage" | "anlagen" | "schema" | "anlagenschema" | "anlagengruppe" | "schaltplan")
            || matches!(word, "heizung" | "heizgruppe" | "heizkreis" | "heizungsanlage" | "heizungsschema" | "wärmeerzeugung" | "verteilung")
            || matches!(word, "kälte" | "kühlung" | "kälteanlage" | "kühlanlage" | "lüftung" | "lüftungsanlage" | "lüftungsschema")
            || matches!(word, "raumautomation" | "prinzipschema" | "elektroschema")
    });
    plant && draw
}

fn requests(session: &ChatSession) -> impl DoubleEndedIterator<Item = &str> {
    session.msgs.iter().filter(|msg| matches!(msg.who, Who::User)).map(|msg| msg.text.as_str())
}

fn named(session: &ChatSession, code: &str) -> bool {
    for turn in requests(session).rev() {
        if words(turn).any(|word| word.eq_ignore_ascii_case(code)) {
            return !words(turn).any(|word| word.eq_ignore_ascii_case("oder") || word.eq_ignore_ascii_case("statt"));
        }
        if whole_plant(turn) {
            break;
        }
    }
    false
}

#[derive(Clone, Copy)]
pub(super) enum Route {
    Ordinary,
    Label(u64),
    Planner,
    Reader,
}

impl Route {
    pub(super) fn offers(self, name: &str) -> bool {
        match self {
            Self::Ordinary => true,
            Self::Label(_) => register::reads(name) || name == "move_objects",
            Self::Planner => {
                register::reads(name)
                    || matches!(
                        name,
                        "engineering_planning"
                            | "engineering_capture"
                            | "engineering_generate"
                            | "engineering_repair"
                            | "run_agents"
                            | "list_tasks"
                            | "task_detail"
                            | "show_page"
                            | "typicals"
                            | "project_pages"
                            | "plants"
                            | "page_devices"
                            | "search_articles"
                    )
            }
            Self::Reader => register::reads(name),
        }
    }
}

impl Workspace {
    pub(super) fn conversation_route(&self, si: usize) -> Route {
        let Some(owner) = self.session_index(self.owner_of(si)) else { return Route::Reader };
        if !self.plant_conversation(owner) {
            Route::Ordinary
        } else if owner == si {
            self.requested_label(si).map_or(Route::Planner, Route::Label)
        } else {
            Route::Reader
        }
    }

    // A precise follow-up can move the selected free label without unlocking other writes.
    fn requested_label(&self, si: usize) -> Option<u64> {
        let s = &self.ai.sessions[si];
        let turn = requests(s).next_back()?.to_lowercase();
        if s.ctx_page != self.view.sel_page()
            || whole_plant(&turn)
            || !words(&turn).any(|w| matches!(w, "verschiebe" | "verschieb" | "verschieben"))
            || !words(&turn).any(|w| matches!(w, "beschriftung" | "text"))
        {
            return None;
        }
        let [id] = self.view.selection() else { return None };
        let sheet = self.doc.model(s.ctx_page)?;
        sheet.texts.iter().find(|t| t.id == *id && t.placement.is_none())?;
        Some(kxmodel::handle(*id))
    }

    pub(super) fn ensure_task_project(&self, si: usize) -> Result<(), String> {
        let task = &self.ai.sessions[si];
        if task.project.is_some() && task.project != self.doc.task_key() {
            return Err("Dieser Auftrag gehört zu einem anderen Schema. Bitte das zugehörige Projekt öffnen.".into());
        }
        Ok(())
    }

    pub(super) fn plant_conversation(&self, i: usize) -> bool {
        let s = &self.ai.sessions[i];
        self.drawing_guards.contains_key(&s.id) || requests(s).any(whole_plant)
    }

    pub(super) fn planner_decision_required(&self) -> bool {
        let Some(proposal) = &self.doc.proposal.current else { return false };
        proposal.authorities.iter().any(|a| matches!(a.tool.as_str(), "engineering_generate" | "engineering_capture" | "engineering_planning"))
            || self.session_index(proposal.session_id).is_some_and(|i| self.plant_conversation(i) || self.ai.sessions[i].intent.is_some())
    }

    fn selected_group(&self, session: &ChatSession) -> Option<String> {
        let page = self.view.sel_page();
        if page != session.ctx_page || self.view.selection().is_empty() {
            return None;
        }
        let turn = requests(session).next_back()?.to_lowercase();
        if !words(&turn).any(|word| word.starts_with("ausgewählt") || word.starts_with("markiert")) || words(&turn).any(|word| word == "oder") {
            return None;
        }
        let plant = self.doc.plant_and_place(page).0;
        let code = plant.trim_start_matches('=');
        let rows = self.doc.engineering_plant_states();
        if rows.iter().any(|r| !r.code.eq_ignore_ascii_case(code) && named(session, &r.code)) {
            return None;
        }
        let mut matching = rows.into_iter().filter(|r| r.code.eq_ignore_ascii_case(code));
        let first = matching.next()?;
        matching.next().is_none().then_some(first.code)
    }

    pub(super) fn planning_card(&self, i: usize) -> Option<Value> {
        let session = &self.ai.sessions[i];
        if session.parent.is_some() || self.ensure_task_project(i).is_err() || !matches!(self.conversation_route(i), Route::Planner) {
            return None;
        }
        if self.may_call(i, "engineering_planning", &json!({})).is_err() || !crate::users::may(crate::users::Role::Draw) {
            return Some(json!({"state":"unavailable"}));
        }
        let Some((gen, revision, card)) = self.drawing_guards.get(&session.id).and_then(|g| g.last.as_ref()) else {
            return Some(json!({"state":"intake"}));
        };
        if *gen != self.doc.gen || *revision != self.doc.project_revision() {
            return Some(json!({"state":"stale"}));
        }
        Some(card.clone())
    }

    pub(super) fn intake_guidance(&self, i: usize) -> String {
        if let Route::Label(handle) = self.conversation_route(i) {
            return format!("\nNur die ausgewählte Beschriftung mit Handle {handle} verschieben.");
        }
        if !self.plant_conversation(i) {
            return String::new();
        }
        if self.may_call(i, "engineering_planning", &json!({})).is_err() || !crate::users::may(crate::users::Role::Draw) {
            return "\nPlanungszugriff fehlt. Keine Bestandsaussage oder Zeichnung. Nur ein vorläufiges Konzept aus den Angaben anbieten.".into();
        }
        let availability = if self.may_call(i, "engineering_generate", &json!({"preview":true})).is_err() {
            "Zeichnen nicht verfügbar. Nur belegte Planung und offene Punkte zeigen."
        } else {
            "Aufnahme oder Generierung zuerst mit preview=true prüfen."
        };
        let plants = self.doc.engineering_plant_states();
        let selected = self.selected_group(&self.ai.sessions[i]);
        let mut candidates = plants.iter().filter(|r| selected.as_ref() == Some(&r.code) || named(&self.ai.sessions[i], &r.code)).take(8).collect::<Vec<_>>();
        if candidates.is_empty() {
            candidates.extend(plants.iter().take(8));
        }
        let groups = candidates.iter().take(8).map(|r| format!("{} {}", r.code, r.name.chars().take(80).collect::<String>())).collect::<Vec<_>>().join(", ");
        let next = if groups.is_empty() {
            "Zweck und Umfang klären. Bei Heizung zwischen Wärmeerzeugung, Heizkreisen und Raumregelung unterscheiden.".to_string()
        } else {
            format!("Anlagen im Projekt (Daten): {groups}. Auswahl und vorhandene Geräte prüfen. Bei unklarer Zuordnung nach der Gruppe fragen.")
        };
        format!("\nAnlagenauftrag: {next} Bekannte Werte und delegierte Entscheidungen beibehalten. Nur fehlende Belege und Konflikte für das gewünschte Ziel gemeinsam erfragen. Planung und Quellen neu lesen. Vor der Rückfrage die Entscheidung über engineering_planning mit study kind advice an den Editor geben. Nach einer Änderung zuerst die Unterschiede nennen. {availability} Vor dem Zeichnen explizite Anlagenkennung oder geprüften Auftrag abwarten. Prinzip, Elektro, Änderungen und Prüfbefunde vorlegen. Nur der Planer übernimmt.")
    }

    // The ticket is transient. Reopening the project or resuming a saved session requires another preview.
    pub(super) fn drawing_request(&self, si: usize, name: &str, input: &Value) -> Result<Option<String>, String> {
        let owner = self.session_index(self.owner_of(si)).ok_or("Auftrag fehlt.")?;
        self.ensure_task_project(si)?;
        if owner != si {
            self.ensure_task_project(owner)?;
        }
        let session = &self.ai.sessions[owner];
        if !self.plant_conversation(owner) && session.intent.as_ref().is_some_and(|i| !i.plants.is_empty()) && matches!(name, "build_typicals" | "copy_pages" | "engineering_plant_copy" | "run_script")
        {
            return Err("Anlagenauftrag nur über geprüfte Generierung ausführen.".into());
        }
        if !self.plant_conversation(owner) || (register::reads(name) && !matches!(name, "engineering_planning" | "engineering_generate" | "engineering_capture")) {
            return Ok(None);
        }
        if let Route::Label(handle) = self.conversation_route(si) {
            return if name == "move_objects" && input["handles"] == json!([handle]) { Ok(None) } else { Err("Nur die ausgewählte Beschriftung verschieben.".into()) };
        }
        if super::dispatch::is_tool(name) {
            // Voice and text use the same dispatcher policy.
            return Ok(None);
        }
        if name == "engineering_planning" && input.get("token").is_none_or(Value::is_null) && input["rows"].as_array().is_none_or(Vec::is_empty) {
            return Ok(None);
        }
        if owner != si {
            return Err("Anlagenauftrag im Hauptgespräch prüfen. Unteraufträge dürfen nur lesen.".into());
        }
        if name == "engineering_repair" && session.intent.is_some() && self.doc.proposal.current.as_ref().is_some_and(|p| p.session_id == session.id) {
            return Ok(None);
        }
        let codes: Vec<_> = match name {
            "engineering_planning" => {
                input["rows"].as_array().into_iter().flatten().flat_map(|row| ["id", "parent"].into_iter().filter_map(move |field| row[field].as_str())).filter_map(|id| id.split('.').next()).collect()
            }
            "engineering_generate" => input["codes"].as_array().into_iter().flatten().filter_map(Value::as_str).collect(),
            "engineering_capture" => input["plants"].as_array().into_iter().flatten().filter_map(|p| p["code"].as_str()).collect(),
            _ => return Err("Anlagenumfang zuerst mit engineering_planning klären. Zeichnen nur über die geprüfte Generierung.".into()),
        };
        let selected = self.selected_group(session);
        if codes.is_empty() || codes.iter().any(|code| selected.as_deref() != Some(*code) && !named(session, code) && !session.intent.as_ref().is_some_and(|intent| intent.plants.contains(*code))) {
            return Err("Welche Anlage soll bearbeitet werden? Kennung oder geprüften Auftrag angeben.".into());
        }
        let mut args = input.clone();
        if let Some(obj) = args.as_object_mut() {
            obj.remove("preview");
            if name == "engineering_planning" {
                obj.remove("token");
            }
            if name == "engineering_generate" {
                // The generator checks these against its planning revision and selected example.
                obj.remove("planning");
                if let Some(example) = obj.get_mut("example").and_then(Value::as_object_mut) {
                    example.remove("token");
                }
            }
        }
        let state = json!([name, args, selected, session.intent, self.doc.gen, self.doc.project_revision(), self.doc.settings_revision(), self.doc.rules_revision(), self.doc.catalog_revision()]);
        let key = state.to_string();
        if key.len() > 128 * 1024 {
            return Err("Auftrag für eine Vorschau zu gross. Anlagen einzeln prüfen.".into());
        }
        Ok(Some(key))
    }
}
