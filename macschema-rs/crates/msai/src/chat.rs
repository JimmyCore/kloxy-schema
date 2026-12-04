//! Anbieterneutrales Gesprächsmodell.
//!
//! Ein Gespräch ist eine Folge von `Message`s mit Rolle Nutzer oder Assistent.
//! Werkzeugaufrufe und -ergebnisse sind Teile (`Part`) davon. Was ein Anbieter
//! zusätzlich unverändert zurückbekommen muss (Anthropic-Thinking, verschlüsseltes
//! OpenAI-Reasoning), steckt in `Part::Opaque` und wird von anderen Anbietern
//! übersprungen.

use crate::config::ProviderKind;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Part {
    Text(String),
    /// Werkzeugaufruf des Modells; `input` ist immer ein JSON-Objekt
    ToolCall {
        id: String,
        name: String,
        input: Value,
    },
    /// Ergebnis eines Werkzeugs, Antwort auf `ToolCall` mit derselben `id`
    ToolResult {
        id: String,
        content: String,
        is_error: bool,
    },
    /// anbieterspezifischer Block, der nur an denselben Anbieter zurückgeht
    Opaque {
        provider: ProviderKind,
        data: Value,
    },
    /// Datei des Nutzers (Bild, PDF, Text); nur in Nutzer-Nachrichten
    Attachment(Attachment),
}

/// Welche Art Datei ein Anhang ist (bestimmt, wie ein Anbieter ihn bekommt).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachKind {
    Image,
    Pdf,
    /// Klartext (txt, csv, md, json, xml …), auch eine in Text gewandelte Tabelle
    Text,
}

/// Höchstgrösse eines Anhangs (die Anbieter nehmen pro Anfrage etwa 32 MB).
pub const MAX_ATTACHMENT_BYTES: usize = 20 * 1024 * 1024;
/// Bilder nehmen die Anbieter nur bis 5 MB.
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;

/// Eine angehängte Datei. `data` ist Base64 (so geht sie in jede Anfrage).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub media_type: String,
    pub data: String,
    /// Grösse der Datei in Bytes
    pub bytes: usize,
}

const TEXT_EXT: [&str; 18] = ["txt", "csv", "tsv", "md", "json", "xml", "html", "htm", "log", "ini", "toml", "yaml", "yml", "rtf", "sql", "rs", "py", "js"];

impl Attachment {
    /// Datei als Anhang. Art nach Inhalt (Bild, PDF) bzw. Endung (Text);
    /// Fehler mit Begründung für Nicht-Unterstütztes oder zu Grosses.
    pub fn from_bytes(name: &str, bytes: &[u8]) -> Result<Self, String> {
        use base64::Engine;
        let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        let media = if bytes.starts_with(b"%PDF") {
            "application/pdf"
        } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
            "image/png"
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            "image/jpeg"
        } else if bytes.starts_with(b"GIF8") {
            "image/gif"
        } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            "image/webp"
        } else if TEXT_EXT.contains(&ext.as_str()) && std::str::from_utf8(bytes).is_ok() {
            match ext.as_str() {
                "csv" => "text/csv",
                "md" => "text/markdown",
                "json" => "application/json",
                "xml" => "application/xml",
                "html" | "htm" => "text/html",
                _ => "text/plain",
            }
        } else {
            return Err(format!("„{name}“: Dieses Format wird nicht unterstützt (Bilder, PDF, Text, CSV und Excel gehen)."));
        };
        if bytes.len() > MAX_ATTACHMENT_BYTES {
            return Err(format!("„{name}“ ist zu gross ({:.1} MB, höchstens {} MB).", bytes.len() as f64 / 1048576.0, MAX_ATTACHMENT_BYTES / 1048576));
        }
        if media.starts_with("image/") && bytes.len() > MAX_IMAGE_BYTES {
            return Err(format!("Bild „{name}“ ist zu gross ({:.1} MB, höchstens 5 MB). Bitte verkleinern.", bytes.len() as f64 / 1048576.0));
        }
        Ok(Attachment { name: name.to_string(), media_type: media.to_string(), data: base64::engine::general_purpose::STANDARD.encode(bytes), bytes: bytes.len() })
    }

    /// Text als Anhang (z. B. eine eingelesene Excel-Tabelle als CSV).
    pub fn from_text(name: &str, media_type: &str, text: &str) -> Self {
        use base64::Engine;
        Attachment { name: name.to_string(), media_type: media_type.to_string(), data: base64::engine::general_purpose::STANDARD.encode(text.as_bytes()), bytes: text.len() }
    }

    pub fn kind(&self) -> AttachKind {
        if self.media_type.starts_with("image/") {
            AttachKind::Image
        } else if self.media_type == "application/pdf" {
            AttachKind::Pdf
        } else {
            AttachKind::Text
        }
    }

    /// Inhalt eines Text-Anhangs.
    pub fn text(&self) -> Option<String> {
        use base64::Engine;
        if self.kind() != AttachKind::Text {
            return None;
        }
        let b = base64::engine::general_purpose::STANDARD.decode(&self.data).ok()?;
        String::from_utf8(b).ok()
    }

    /// `data:`-Adresse (Bilder und Dateien bei OpenAI und kompatiblen Servern).
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.media_type, self.data)
    }

    /// Grösse für die Anzeige, z. B. „1,2 MB“.
    pub fn size_label(&self) -> String {
        if self.bytes >= 1048576 {
            format!("{:.1} MB", self.bytes as f64 / 1048576.0).replace('.', ",")
        } else {
            format!("{} KB", self.bytes.div_ceil(1024).max(1))
        }
    }
}

/// Internetzugang einer Anfrage. Anbieter mit eigener Websuche (Anthropic,
/// OpenAI) führen Suche und Abruf auf ihren Servern aus; andere ignorieren es.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WebTools {
    /// im Web suchen
    pub search: bool,
    /// Seiten und PDFs von Adressen lesen (aus dem Auftrag oder den Suchtreffern)
    pub fetch: bool,
    /// höchstens so viele Suchen/Abrufe je Anfrage (0 = Standard des Anbieters)
    pub max_uses: u32,
    /// nur diese Domains (leer = alle)
    pub allowed_domains: Vec<String>,
    /// nie diese Domains
    pub blocked_domains: Vec<String>,
}

impl WebTools {
    pub fn any(&self) -> bool {
        self.search || self.fetch
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub parts: Vec<Part>,
}

impl Message {
    pub fn user_text(text: impl Into<String>) -> Self {
        Message { role: Role::User, parts: vec![Part::Text(text.into())] }
    }

    pub fn tool_results(results: Vec<Part>) -> Self {
        Message { role: Role::User, parts: results }
    }

    /// Nutzer-Nachricht mit Anhängen (die Dateien stehen vor dem Text).
    pub fn user_with(text: impl Into<String>, files: Vec<Attachment>) -> Self {
        let mut parts: Vec<Part> = files.into_iter().map(Part::Attachment).collect();
        parts.push(Part::Text(text.into()));
        Message { role: Role::User, parts }
    }

    pub fn attachments(&self) -> impl Iterator<Item = &Attachment> {
        self.parts.iter().filter_map(|p| if let Part::Attachment(a) = p { Some(a) } else { None })
    }

    /// Aller Text der Nachricht. Unmittelbar aufeinander folgende Textteile sind
    /// Stücke eines Absatzes (Anthropic teilt Text mit Quellenangaben so auf) und
    /// werden direkt verbunden; liegt etwas anderes dazwischen (Denken, Werkzeug),
    /// kommt eine Leerzeile. Text mit Quellenangaben steckt in `Opaque` (Typ "text"),
    /// damit er unverändert zurückgeht, zählt hier aber mit.
    pub fn text(&self) -> String {
        let mut out = String::new();
        let mut prev_text = false;
        for p in &self.parts {
            let t = match p {
                Part::Text(t) => Some(t.as_str()),
                Part::Opaque { data, .. } if data["type"] == "text" => data["text"].as_str(),
                _ => None,
            };
            match t {
                Some(t) if !t.trim().is_empty() => {
                    if !prev_text && !out.is_empty() {
                        out.push_str("\n\n");
                    }
                    out.push_str(t);
                    prev_text = true;
                }
                Some(_) => {}
                None => prev_text = false,
            }
        }
        out
    }

    /// Werkzeugaufrufe als (id, name, input).
    pub fn tool_calls(&self) -> Vec<(String, String, Value)> {
        self.parts
            .iter()
            .filter_map(|p| match p {
                Part::ToolCall { id, name, input } => Some((id.clone(), name.clone(), input.clone())),
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachment_kinds_by_content_and_limits() {
        assert_eq!(Attachment::from_bytes("x.bin", b"%PDF-1.7").unwrap().kind(), AttachKind::Pdf);
        assert_eq!(Attachment::from_bytes("bild", &[0x89, b'P', b'N', b'G']).unwrap().media_type, "image/png");
        let t = Attachment::from_bytes("Notiz.TXT", "Grüezi".as_bytes()).unwrap();
        assert_eq!((t.kind(), t.text().as_deref()), (AttachKind::Text, Some("Grüezi")));
        assert!(Attachment::from_bytes("a.docx", b"PK\x03\x04").unwrap_err().contains("nicht unterstützt"));
        let big = vec![0u8; MAX_IMAGE_BYTES + 10];
        let mut png = vec![0x89, b'P', b'N', b'G'];
        png.extend(big);
        assert!(Attachment::from_bytes("gross.png", &png).unwrap_err().contains("zu gross"));
        assert_eq!(Attachment::from_text("t.csv", "text/csv", "a;b").size_label(), "1 KB");
        let m = Message::user_with("Text", vec![t]);
        assert_eq!(m.attachments().count(), 1);
        assert_eq!(m.text(), "Text");
    }
}

/// Werkzeugbeschreibung; `parameters` ist ein JSON-Schema (Objekt).
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

impl ToolSpec {
    pub fn new(name: &str, description: &str, properties: Value, required: &[&str]) -> Self {
        ToolSpec {
            name: name.into(),
            description: description.into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": properties,
                "required": required,
                "additionalProperties": false,
            }),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ChatRequest {
    pub model: String,
    /// Denkstufe low/medium/high/xhigh/max; leer = Standard des Anbieters
    pub effort: String,
    pub system: String,
    pub tools: Vec<ToolSpec>,
    pub messages: Vec<Message>,
    pub max_tokens: u32,
    /// Websuche und Seitenabruf (vom Anbieter ausgeführt)
    pub web: WebTools,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Antwort fertig
    EndTurn,
    /// Modell wartet auf Werkzeugergebnisse
    ToolUse,
    /// Längenbegrenzung erreicht
    MaxTokens,
    /// vom Anbieter abgelehnt
    Refusal,
    /// Der Anbieter hat eine lange Websuche unterbrochen: dieselbe Anfrage mit der
    /// Antwort erneut senden (ohne neue Nutzer-Nachricht), dann macht er weiter.
    Pause,
    Other(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Eingabe-Tokens ohne Cache-Anteile
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

impl Usage {
    pub fn input_total(&self) -> u64 {
        self.input + self.cache_read + self.cache_write
    }
}

#[derive(Clone, Debug)]
pub struct ChatReply {
    /// Antwort des Modells (Rolle Assistent), wird so ans Gespräch angehängt
    pub message: Message,
    pub stop: Stop,
    pub usage: Usage,
}
