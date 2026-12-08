//! Chat of the AI column: attachments, the choice for a session (model, effort, internet) and the sources of an answer.
//!
//! - **Attachments** stay in the session and go with the next message. `kxai::Attachment` checks kind and size; at most
//!   10 files and 30 MB per message. Excel goes as CSV text.
//! - **Choice for the session** (`ChatChoice`) overrides the agent without changing it. Internet is fixed for the whole
//!   conversation (the tool list must not change in it) and can only be switched off before the first message.
//! - **Sources**: the pages the provider relied on in a web search.

use crate::agents::{Agent, Source};
use kxai::{Attachment, Message, Part};
use serde::{Deserialize, Serialize};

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

pub fn kind_name(a: &Attachment) -> &'static str {
    match a.kind() {
        kxai::AttachKind::Image => "bild",
        kxai::AttachKind::Pdf => "pdf",
        kxai::AttachKind::Text => "text",
    }
}
