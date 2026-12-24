//! Adapter je Anbieter hinter einer gemeinsamen Schnittstelle.
//!
//! Neuer Anbieter = neue Datei mit `body()` (neutral → Anbieter-JSON) und
//! `parse()` (Anbieter-JSON → neutral), dazu ein `Backend`-Typ, der beides mit
//! `http` verbindet, und ein Eintrag in `connect`.

mod anthropic;
mod checked;
mod compat;
mod http;
mod openai;
mod sse;

use crate::chat::{ChatReply, ChatRequest};
use crate::config::{ProviderConfig, ProviderKind};
use serde_json::Value;
use std::fmt;
use std::sync::mpsc::{channel, Receiver};

/// Zwischenstand einer streamenden Antwort, nur für die Anzeige. Das Endergebnis
/// (`ChatReply`) kommt vollständig am Schluss und ist identisch mit der
/// nicht-streamenden Antwort.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Delta {
    /// Text-Fragment der Antwort
    Text(String),
    /// Das Modell denkt nach (Fragment des Gedankengangs oder der Zusammenfassung; kann leer sein)
    Thinking(String),
    /// Der Anbieter arbeitet mit einem eigenen Werkzeug, z. B. „Websuche: Belimo NV24A“
    Activity(String),
}

pub trait Backend: Send + Sync {
    /// Eine Anfrage, blockierend (läuft in einem Arbeits-Thread, siehe `spawn`).
    fn complete(&self, req: &ChatRequest) -> Result<ChatReply, LlmError>;
    /// Wie `complete`, aber `on_delta` bekommt den Text schon während der Antwort.
    /// Ergebnis ist dasselbe `ChatReply`. Ohne eigene Umsetzung des Adapters: eine
    /// Anfrage, der ganze Text als ein Fragment am Schluss.
    fn stream(&self, req: &ChatRequest, on_delta: &mut dyn FnMut(Delta)) -> Result<ChatReply, LlmError> {
        let r = self.complete(req)?;
        let t = r.message.text();
        if !t.is_empty() {
            on_delta(Delta::Text(t));
        }
        Ok(r)
    }
    /// Modelle, die der Zugang anbietet (für die Auswahl in den Einstellungen).
    fn list_models(&self) -> Result<Vec<String>, LlmError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Network,
    Auth,
    RateLimit,
    Overloaded,
    BadRequest,
    NotFound,
    Server,
    /// Antwort nicht lesbar
    Parse,
}

#[derive(Clone, Debug)]
pub struct LlmError {
    pub kind: ErrorKind,
    /// HTTP-Status, 0 ohne Antwort
    pub status: u16,
    pub message: String,
}

impl LlmError {
    pub(crate) fn new(kind: ErrorKind, status: u16, message: impl Into<String>) -> Self {
        LlmError { kind, status, message: message.into() }
    }

    /// Fehler, den der Anbieter mitten im Strom meldet (`type`/`code` als Text).
    pub(crate) fn from_stream(kind: &str, message: impl Into<String>) -> Self {
        let k = kind.to_ascii_lowercase();
        let kind = if k.contains("overload") {
            ErrorKind::Overloaded
        } else if k.contains("rate_limit") {
            ErrorKind::RateLimit
        } else if k.contains("authentication") || k.contains("permission") || k.contains("api_key") {
            ErrorKind::Auth
        } else if k.contains("invalid_request") || k.contains("bad_request") {
            ErrorKind::BadRequest
        } else if k.contains("not_found") {
            ErrorKind::NotFound
        } else {
            ErrorKind::Server
        };
        LlmError { kind, status: 0, message: message.into() }
    }

    /// Strom ohne Schlussereignis: Verbindung abgerissen.
    pub(crate) fn cut_off() -> Self {
        LlmError::new(ErrorKind::Network, 0, "Die Antwort brach mitten im Strom ab (Verbindung unterbrochen).")
    }

    pub(crate) fn from_status(status: u16, message: String) -> Self {
        let kind = match status {
            401 | 403 => ErrorKind::Auth,
            404 => ErrorKind::NotFound,
            408 | 429 => ErrorKind::RateLimit,
            503 | 529 => ErrorKind::Overloaded,
            400..=499 => ErrorKind::BadRequest,
            _ => ErrorKind::Server,
        };
        LlmError { kind, status, message }
    }
}

impl fmt::Display for LlmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hint = match self.kind {
            ErrorKind::Network => " (Netzwerk, Proxy oder Adresse prüfen)",
            ErrorKind::Auth => " (API-Schlüssel prüfen: KI › KI-Zugang)",
            ErrorKind::RateLimit => " (Rate-Limit, später erneut versuchen)",
            ErrorKind::Overloaded => " (Anbieter überlastet, später erneut versuchen)",
            ErrorKind::NotFound => " (Adresse oder Modellname prüfen)",
            _ => "",
        };
        if self.status > 0 {
            write!(f, "API-Fehler {}: {}{hint}", self.status, self.message)
        } else {
            write!(f, "{}{hint}", self.message)
        }
    }
}

pub type Outcome = Result<ChatReply, LlmError>;

/// Rohes POST (z. B. Audio-Upload), Ergebnis (Status, JSON).
pub(crate) fn post_bytes(url: &str, headers: &[(&str, &str)], body: &[u8]) -> Result<(u16, serde_json::Value), LlmError> {
    http::post_bytes(url, headers, body).map(|r| (r.status, r.json))
}

/// Rohes POST, Antwort als Text (Status, Text).
pub(crate) fn post_text(url: &str, headers: &[(&str, &str)], body: &[u8]) -> Result<(u16, String), LlmError> {
    http::post_text(url, headers, body)
}

/// POST mit JSON, Antwort als Byte-Strom (Sprachausgabe).
pub(crate) fn post_stream(url: &str, headers: &[(&str, &str)], body: &Value, on_bytes: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), LlmError> {
    http::post_stream(url, headers, body, on_bytes)
}

/// Baut den Adapter für einen Anbieter. `key` = None für Zugänge ohne Schlüssel (lokal).
pub fn connect(cfg: &ProviderConfig, key: Option<String>) -> Box<dyn Backend> {
    let base = cfg.base_url();
    let key = key.unwrap_or_default();
    let backend: Box<dyn Backend> = match cfg.kind {
        ProviderKind::Anthropic => Box::new(anthropic::Anthropic { base, key }),
        ProviderKind::OpenAi => Box::new(openai::OpenAi { base, key }),
        ProviderKind::OpenAiCompatible => Box::new(compat::Compat { base, key }),
    };
    Box::new(checked::Checked(backend, cfg.capabilities.clone()))
}

/// Startet eine Anfrage in einem Arbeits-Thread. `notify` wird nach dem Ergebnis
/// aufgerufen (z. B. um die Oberfläche neu zu zeichnen).
pub fn spawn(backend: Box<dyn Backend>, req: ChatRequest, notify: impl FnOnce() + Send + 'static) -> Receiver<Outcome> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(backend.complete(&req));
        notify();
    });
    rx
}

/// Lädt die Modellliste im Hintergrund.
pub fn spawn_list_models(backend: Box<dyn Backend>, notify: impl FnOnce() + Send + 'static) -> Receiver<Result<Vec<String>, LlmError>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(backend.list_models());
        notify();
    });
    rx
}

/// Sammelt die Ereignisse eines Stroms zu einer Antwort.
pub(crate) trait Accumulate {
    /// Ein Ereignis verarbeiten; `Ok(false)` = Strom ist zu Ende.
    fn feed(&mut self, ev: &sse::Event, on_delta: &mut dyn FnMut(Delta)) -> Result<bool, LlmError>;
    /// Strom ist zu Ende: fertige Antwort, oder Fehler wenn er unvollständig abbrach.
    fn finish(self) -> Result<ChatReply, LlmError>;
}

/// Gemeinsamer Ablauf aller Adapter: POST, Ereignisse sammeln, Endergebnis.
/// `plain` liest die Antwort, falls der Server trotz `stream: true` gewöhnliches JSON schickt.
pub(crate) fn run_stream<A: Accumulate>(url: &str, headers: &[(&str, &str)], body: &Value, mut acc: A, plain: fn(&Value) -> ChatReply, on_delta: &mut dyn FnMut(Delta)) -> Result<ChatReply, LlmError> {
    match http::post_sse(url, headers, body, &mut |ev| acc.feed(&ev, on_delta))? {
        Some(resp) => {
            let r = plain(&resp.json);
            let t = r.message.text();
            if !t.is_empty() {
                on_delta(Delta::Text(t));
            }
            Ok(r)
        }
        None => acc.finish(),
    }
}

/// Anfrage mit Zwischenständen: `deltas` liefert Fragmente, `done` einmal das Endergebnis.
/// Alle Fragmente liegen im Kanal, bevor das Ergebnis kommt (erst `done` prüfen, dann
/// `deltas` leeren).
pub struct Streaming {
    pub deltas: Receiver<Delta>,
    pub done: Receiver<Outcome>,
}

/// Wie `spawn`, aber streamend. `notify` wird nach jedem Fragment und nach dem Ergebnis aufgerufen.
pub fn spawn_stream(backend: Box<dyn Backend>, req: ChatRequest, notify: impl Fn() + Send + 'static) -> Streaming {
    let (dtx, deltas) = channel();
    let (tx, done) = channel();
    std::thread::spawn(move || {
        let r = backend.stream(&req, &mut |d| {
            let _ = dtx.send(d);
            notify();
        });
        let _ = tx.send(r);
        notify();
    });
    Streaming { deltas, done }
}

/// Test: Ereignistext durch einen Sammler schicken (wie `run_stream`, ohne Netz).
#[cfg(test)]
pub(crate) fn replay<A: Accumulate>(mut acc: A, text: &str) -> (Result<ChatReply, LlmError>, Vec<Delta>) {
    let mut deltas = Vec::new();
    for ev in sse::events_of(text) {
        match acc.feed(&ev, &mut |d| deltas.push(d)) {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => return (Err(e), deltas),
        }
    }
    (acc.finish(), deltas)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Message, Role, Stop, Usage};

    struct Plain;
    impl Backend for Plain {
        fn complete(&self, _: &ChatRequest) -> Result<ChatReply, LlmError> {
            Ok(ChatReply { message: Message { role: Role::Assistant, parts: vec![crate::chat::Part::Text("Antwort".into())] }, stop: Stop::EndTurn, usage: Usage::default() })
        }
        fn list_models(&self) -> Result<Vec<String>, LlmError> {
            Ok(vec![])
        }
    }

    #[test]
    fn default_stream_falls_back_to_complete() {
        let req = ChatRequest { model: "m".into(), effort: String::new(), system: String::new(), tools: vec![], messages: vec![], max_tokens: 1, web: Default::default() };
        let mut got = Vec::new();
        let r = Plain.stream(&req, &mut |d| got.push(d)).unwrap();
        assert_eq!(r.message.text(), "Antwort");
        assert_eq!(got, vec![Delta::Text("Antwort".into())]);
    }

    #[test]
    fn stream_errors_map_to_kinds() {
        assert_eq!(LlmError::from_stream("overloaded_error", "x").kind, ErrorKind::Overloaded);
        assert_eq!(LlmError::from_stream("rate_limit_exceeded", "x").kind, ErrorKind::RateLimit);
        assert_eq!(LlmError::from_stream("authentication_error", "x").kind, ErrorKind::Auth);
        assert_eq!(LlmError::from_stream("", "x").kind, ErrorKind::Server);
    }
}
