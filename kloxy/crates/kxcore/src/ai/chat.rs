//! Chat der KI-Spalte im Kern: Anhänge, Wahl für die Sitzung (Modell, Denkstufe, Internet) und Quellen der Antwort.
//! Alles ohne Oberfläche und ohne Netz; die Befehle der Tauri-Hülle (`cmds_chat.rs`) sind dünne Aufrufe darauf.
//!
//! - **Anhänge** liegen in der Sitzung (`ChatSession::files`) und gehen mit der nächsten Nachricht (`ai_send`).
//!   Grenzen: Art und Grösse prüft `kxai::Attachment` (Bilder, PDF, Text, CSV; Bilder bis 5 MB, sonst 20 MB),
//!   dazu höchstens 10 Dateien und 30 MB je Nachricht. Excel wird als CSV-Text angehängt.
//! - **Wahl für die Sitzung** (`ChatChoice`) übersteuert den Agenten, ohne ihn zu ändern. Das Internet ist das einzige,
//!   was für das ganze Gespräch feststeht (die Werkzeugliste darf sich darin nicht ändern); es lässt sich nur vor der
//!   ersten Nachricht abschalten, und nur, wenn der Agent das Recht dazu hat.
//! - **Quellen**: die Seiten, auf die sich der Anbieter bei der Websuche stützt (Zitate der Antwort).

use super::agents::{Agent, ChatSession, Source, Status, EFFORTS};
use crate::workspace::Workspace;
use kxai::{Attachment, Message, Part, Tier};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Höchstens so viele Dateien an einer Nachricht.
pub const MAX_FILES: usize = 10;
/// Höchstgrösse aller Anhänge einer Nachricht zusammen.
pub const MAX_TOTAL_BYTES: usize = 30 * 1024 * 1024;

/// Was der Nutzer für diese Sitzung anders gewählt hat als der Agent. Leer = der Agent bestimmt.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatChoice {
    /// Anbieter des gewählten Modells (zusammen mit `model`)
    pub provider: String,
    /// gewähltes Modell; leer = das des Agenten
    pub model: String,
    /// Denkstufe (`EFFORTS`); leer = die des Agenten
    pub effort: String,
    /// `Some(false)` = Internet aus, obwohl der Agent es dürfte; `None` = wie der Agent
    pub web: Option<bool>,
}

/// Eine angehängte Datei für die Anzeige als Chip.
#[derive(Clone, Debug, Serialize)]
pub struct FileInfo {
    pub name: String,
    /// "bild", "pdf" oder "text"
    pub kind: &'static str,
    /// z. B. „1,2 MB“
    pub size: String,
    pub bytes: usize,
    /// Hinweis, wenn das gewählte Modell die Datei nicht (ganz) lesen kann; sonst leer
    pub note: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ModelChoice {
    pub provider: String,
    pub provider_name: String,
    pub model: String,
    /// „Schnell“, „Ausgewogen“, „Stark“, wenn es das Modell dieser Klasse ist; sonst leer
    pub tier: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct WebOption {
    /// der Schalter lässt sich bedienen
    pub available: bool,
    /// das Internet ist (für das Gespräch) an
    pub on: bool,
    /// Grund, wenn es nicht geht oder nicht mehr ändern lässt; sonst leer
    pub note: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChatOptions {
    pub choice: ChatChoice,
    /// „Anbieter / Modell“ des Agenten (ohne die Wahl)
    pub agent_model: String,
    pub agent_effort: String,
    /// „Anbieter / Modell“, mit dem die nächste Anfrage geht
    pub effective: String,
    pub models: Vec<ModelChoice>,
    pub efforts: Vec<&'static str>,
    pub web: WebOption,
    /// Anhänge sind eingeschaltet
    pub attachments: bool,
    /// der Agent arbeitet ohne KI (Prüfer): nichts wählbar
    pub builtin: bool,
    /// der Agent arbeitet gerade: die Wahl gilt erst danach
    pub working: bool,
}

/// Der Agent mit der Wahl der Sitzung. Der Prüfer (ohne KI) bleibt, wie er ist.
pub fn apply_choice(a: &mut Agent, c: &ChatChoice) {
    if a.builtin.is_some() {
        return;
    }
    if !c.model.trim().is_empty() {
        if !c.provider.trim().is_empty() {
            a.provider = c.provider.clone();
        }
        a.model = c.model.trim().to_string();
        a.tier = None;
    }
    if !c.effort.trim().is_empty() {
        a.effort = c.effort.trim().to_string();
    }
    if c.web == Some(false) {
        a.perms.web = false;
    }
}

fn is_web_url(u: &str) -> bool {
    let l = u.trim().to_ascii_lowercase();
    (l.starts_with("https://") || l.starts_with("http://")) && !l.contains(char::is_whitespace)
}

/// Rechnername einer Adresse („www.belimo.com“), für Quellen ohne Titel.
fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    rest.split(['/', '?', '#']).next().unwrap_or(rest).to_string()
}

/// Die Quellen einer Antwort: Zitate aus den Textblöcken des Anbieters (Anthropic-Websuche), ohne Doppel, nur Webadressen.
pub fn sources_of(m: &Message) -> Vec<Source> {
    let mut out: Vec<Source> = Vec::new();
    for p in &m.parts {
        let Part::Opaque { data, .. } = p else { continue };
        if data["type"] != "text" {
            continue;
        }
        let Some(cites) = data["citations"].as_array() else { continue };
        for c in cites {
            let Some(url) = c["url"].as_str().map(str::trim).filter(|u| is_web_url(u)) else { continue };
            if out.iter().any(|s| s.url == url) {
                continue;
            }
            let title = c["title"].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).unwrap_or_else(|| host_of(url));
            out.push(Source { title, url: url.to_string() });
        }
    }
    out
}

/// Datei als Anhang. Excel wird zu CSV-Text; sonst prüft `kxai::Attachment` Art und Grösse.
pub fn make_attachment(name: &str, bytes: &[u8]) -> Result<Attachment, String> {
    if bytes.is_empty() {
        return Err(format!("„{name}“ ist leer."));
    }
    if name.to_ascii_lowercase().ends_with(".xlsx") {
        if bytes.len() > kxai::chat::MAX_ATTACHMENT_BYTES {
            return Err(format!("„{name}“ ist zu gross ({:.1} MB, höchstens {} MB).", bytes.len() as f64 / 1048576.0, kxai::chat::MAX_ATTACHMENT_BYTES / 1048576));
        }
        let sheets = kxcatalog::xlsx::read(bytes).map_err(|e| format!("„{name}“ lässt sich nicht als Excel-Datei lesen: {e}"))?;
        let mut t = String::new();
        for sh in sheets {
            t.push_str(&format!("## Tabelle {}\n", sh.name));
            for row in sh.rows {
                t.push_str(&row.join(";"));
                t.push('\n');
            }
        }
        if t.lines().all(|l| l.starts_with("## ") || l.trim_matches(';').trim().is_empty()) {
            return Err(format!("„{name}“ enthält keine Daten."));
        }
        if t.len() > kxai::chat::MAX_ATTACHMENT_BYTES {
            return Err(format!("„{name}“ ist als Text zu gross ({:.1} MB). Bitte nur die nötigen Tabellen anhängen.", t.len() as f64 / 1048576.0));
        }
        return Ok(Attachment::from_text(name, "text/csv", &t));
    }
    Attachment::from_bytes(name, bytes)
}

fn kind_name(a: &Attachment) -> &'static str {
    match a.kind() {
        kxai::AttachKind::Image => "bild",
        kxai::AttachKind::Pdf => "pdf",
        kxai::AttachKind::Text => "text",
    }
}

impl Workspace {
    /// Der Agent der Sitzung `i` mit der Wahl des Nutzers (Modell, Denkstufe, Internet).
    pub fn effective_agent(&self, i: usize) -> Option<Agent> {
        let s = self.ai.sessions.get(i)?;
        let mut a = self.ai.agents.get(s.agent)?.clone();
        apply_choice(&mut a, &s.choice);
        Some(a)
    }

    fn agent_label(&self, a: &Agent) -> String {
        match self.ai.config.resolve(&a.provider, a.tier, &a.model) {
            Ok(r) => format!("{} / {}", r.provider.name, r.model),
            Err(_) => "nicht eingerichtet".into(),
        }
    }

    /// „Anbieter / Modell“ der nächsten Anfrage dieser Sitzung.
    pub fn ai_effective_label(&self, s: &ChatSession) -> String {
        let Some(mut a) = self.ai.agents.get(s.agent).cloned() else { return String::new() };
        apply_choice(&mut a, &s.choice);
        self.agent_label(&a)
    }

    /// Die Chips der Sitzung, mit Hinweis, wo das Modell eine Datei nicht lesen kann.
    pub fn ai_file_infos(&self, s: &ChatSession) -> Vec<FileInfo> {
        let kind = self.ai.agents.get(s.agent).and_then(|a| {
            let mut a = a.clone();
            apply_choice(&mut a, &s.choice);
            self.ai.config.resolve(&a.provider, a.tier, &a.model).ok().map(|r| r.provider.kind)
        });
        s.files
            .iter()
            .map(|f| {
                let note = match (f.kind(), kind) {
                    (kxai::AttachKind::Pdf, Some(k)) if !k.reads_pdf() => "Dieser Anbieter liest keine PDFs.".to_string(),
                    _ => String::new(),
                };
                FileInfo { name: f.name.clone(), kind: kind_name(f), size: f.size_label(), bytes: f.bytes, note }
            })
            .collect()
    }

    // ------------------------------------------------------------ Anhänge

    /// Sitzung, an die angehängt werden darf; Fehlertexte für die Anzeige.
    fn attach_target(&self, session_id: u64) -> Result<usize, String> {
        let i = self.session_index(session_id).ok_or("Sitzung gibt es nicht mehr.")?;
        let agent = self.ai.agents.get(self.ai.sessions[i].agent).ok_or("Agent gibt es nicht mehr.")?;
        if agent.builtin.is_some() {
            return Err("Dieser Agent arbeitet ohne KI und liest keine Anhänge.".into());
        }
        if !self.ai.config.attachments {
            return Err("Anhänge sind ausgeschaltet (Einstellungen › KI).".into());
        }
        Ok(i)
    }

    fn push_attachment(&mut self, i: usize, a: Attachment) -> Result<FileInfo, String> {
        let s = &mut self.ai.sessions[i];
        if s.files.len() >= MAX_FILES {
            return Err(format!("Höchstens {MAX_FILES} Anhänge pro Nachricht."));
        }
        if s.files.iter().any(|f| f.name == a.name && f.bytes == a.bytes) {
            return Err(format!("„{}“ ist schon angehängt.", a.name));
        }
        let total: usize = s.files.iter().map(|f| f.bytes).sum();
        if total + a.bytes > MAX_TOTAL_BYTES {
            return Err(format!("„{}“ passt nicht mehr dazu: zusammen höchstens {} MB pro Nachricht.", a.name, MAX_TOTAL_BYTES / 1048576));
        }
        s.files.push(a);
        self.ai.bump();
        let s = &self.ai.sessions[i];
        Ok(self.ai_file_infos(s).pop().expect("eben angehängt"))
    }

    /// Datei aus dem Speicher anhängen (Einfügen aus der Zwischenablage, gezogene Datei).
    pub fn ai_attach_bytes(&mut self, session_id: u64, name: &str, bytes: &[u8]) -> Result<FileInfo, String> {
        let i = self.attach_target(session_id)?;
        let name = Path::new(name).file_name().map(|n| n.to_string_lossy().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Datei".into());
        let a = make_attachment(&name, bytes)?;
        self.push_attachment(i, a)
    }

    /// Datei von der Platte anhängen (Dateidialog, Ziehen ins Fenster). Zu grosse Dateien werden nicht erst gelesen.
    pub fn ai_attach_path(&mut self, session_id: u64, path: &Path) -> Result<FileInfo, String> {
        let i = self.attach_target(session_id)?;
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Datei".into());
        let meta = std::fs::metadata(path).map_err(|e| format!("„{name}“ lässt sich nicht lesen: {e}"))?;
        if !meta.is_file() {
            return Err(format!("„{name}“ ist keine Datei."));
        }
        if meta.len() as usize > kxai::chat::MAX_ATTACHMENT_BYTES {
            return Err(format!("„{name}“ ist zu gross ({:.1} MB, höchstens {} MB).", meta.len() as f64 / 1048576.0, kxai::chat::MAX_ATTACHMENT_BYTES / 1048576));
        }
        let bytes = std::fs::read(path).map_err(|e| format!("„{name}“ lässt sich nicht lesen: {e}"))?;
        let a = make_attachment(&name, &bytes)?;
        self.push_attachment(i, a)
    }

    /// Anhang Nummer `index` (ab 0) wieder entfernen.
    pub fn ai_detach(&mut self, session_id: u64, index: usize) -> Result<(), String> {
        let i = self.session_index(session_id).ok_or("Sitzung gibt es nicht mehr.")?;
        let s = &mut self.ai.sessions[i];
        if index >= s.files.len() {
            return Err("Diesen Anhang gibt es nicht mehr.".into());
        }
        s.files.remove(index);
        self.ai.bump();
        Ok(())
    }

    // ------------------------------------------------------------ Wahl für die Sitzung

    /// Was der Chat zur Wahl anbietet und was gerade gilt.
    pub fn ai_chat_options(&self, session_id: u64) -> Result<ChatOptions, String> {
        let i = self.session_index(session_id).ok_or("Sitzung gibt es nicht mehr.")?;
        let s = &self.ai.sessions[i];
        let base = self.ai.agents.get(s.agent).ok_or("Agent gibt es nicht mehr.")?;
        let builtin = base.builtin.is_some();
        let eff = self.effective_agent(i).ok_or("Agent gibt es nicht mehr.")?;
        let models = self
            .ai
            .config
            .providers
            .iter()
            .filter(|p| p.enabled)
            .flat_map(|p| {
                p.model_choices().into_iter().map(move |m| {
                    let tier = Tier::ALL.iter().find(|t| p.models.get(**t) == m).map(|t| t.label()).unwrap_or("");
                    ModelChoice { provider: p.id.clone(), provider_name: p.name.clone(), model: m, tier }
                })
            })
            .collect();
        // Internet: Recht des Agenten, Fähigkeit des Anbieters, Einstellung, und ob das Gespräch schon läuft
        let resolved = self.ai.config.resolve(&eff.provider, eff.tier, &eff.model);
        let started = !s.conversation.is_empty();
        let w = &self.ai.config.web;
        let (available, note) = if builtin {
            (false, "Dieser Agent arbeitet ohne KI.".to_string())
        } else if !base.perms.web {
            (false, "Der Agent hat kein Recht auf das Internet (Agentenverwaltung).".to_string())
        } else if !(w.search || w.fetch) {
            (false, "Websuche und Seitenabruf sind ausgeschaltet (Einstellungen › KI).".to_string())
        } else {
            match &resolved {
                Err(e) => (false, e.clone()),
                Ok(r) if !r.provider.kind.has_web() => (false, format!("„{}“ hat keine eigene Websuche.", r.provider.name)),
                Ok(_) if started => (false, "Gilt für das ganze Gespräch. Mit einem neuen Gespräch lässt es sich ändern.".to_string()),
                Ok(_) => (true, String::new()),
            }
        };
        let on = if started { s.web.as_ref().is_some_and(|w| w.any()) } else { eff.perms.web && resolved.as_ref().is_ok_and(|r| r.provider.kind.has_web()) && (w.search || w.fetch) };
        Ok(ChatOptions {
            choice: s.choice.clone(),
            agent_model: self.agent_label(base),
            agent_effort: base.effort.clone(),
            effective: self.agent_label(&eff),
            models,
            efforts: EFFORTS.to_vec(),
            web: WebOption { available, on, note },
            attachments: self.ai.config.attachments && !builtin,
            builtin,
            working: s.pending.is_some() || s.status == Status::Running,
        })
    }

    /// Wahl der Sitzung setzen; gilt ab der nächsten Anfrage. Ein leeres `ChatChoice` stellt den Agenten wieder her.
    pub fn ai_chat_set(&mut self, session_id: u64, mut choice: ChatChoice) -> Result<(), String> {
        let i = self.session_index(session_id).ok_or("Sitzung gibt es nicht mehr.")?;
        let s = &self.ai.sessions[i];
        let builtin = self.ai.agents.get(s.agent).is_some_and(|a| a.builtin.is_some());
        if builtin && choice != ChatChoice::default() {
            return Err("Dieser Agent arbeitet ohne KI.".into());
        }
        if s.pending.is_some() {
            return Err("Der Agent arbeitet. Die Wahl gilt erst danach.".into());
        }
        choice.model = choice.model.trim().to_string();
        choice.effort = choice.effort.trim().to_string();
        if choice.model.is_empty() {
            choice.provider.clear();
        } else {
            match self.ai.config.provider(&choice.provider) {
                None => return Err(format!("KI-Anbieter „{}“ gibt es nicht.", choice.provider)),
                Some(p) if !p.enabled => return Err(format!("KI-Anbieter „{}“ ist ausgeschaltet.", p.name)),
                Some(_) => {}
            }
        }
        if !choice.effort.is_empty() && !EFFORTS.contains(&choice.effort.as_str()) {
            return Err(format!("Denkstufe „{}“ gibt es nicht ({}).", choice.effort, EFFORTS.join(", ")));
        }
        // Internet an ist der Normalfall (Recht des Agenten), nur „aus“ ist eine Wahl
        if choice.web == Some(true) {
            choice.web = None;
        }
        if choice.web != s.choice.web && !s.conversation.is_empty() {
            return Err("Das Internet gilt für das ganze Gespräch. Mit einem neuen Gespräch lässt es sich ändern.".into());
        }
        self.ai.sessions[i].choice = choice;
        self.ai.bump();
        Ok(())
    }
}
