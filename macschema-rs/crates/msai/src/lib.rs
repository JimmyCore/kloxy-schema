//! KI-Schicht von kloxy.ai: anbieterneutraler Zugang zu Sprachmodellen.
//!
//! ```text
//!   msedit (UI)  ──►  msai::Backend  ──►  Anthropic | OpenAI (Responses) | OpenAI-kompatibel
//!                       ▲                  (Mistral, OpenRouter, Groq, Azure, Ollama, LM Studio …)
//!                 chat::{Message, Part, ToolSpec, ChatRequest, ChatReply}
//! ```
//!
//! Regeln dieser Schicht:
//! - kein egui, kein msformat: Was ein Werkzeug *tut*, entscheidet der Editor;
//!   hier wird nur transportiert und übersetzt.
//! - Jeder Anbieter ist ein Adapter in `provider/`, der die neutralen Typen in
//!   sein Format übersetzt (`body`) und die Antwort zurück (`parse`). Beide
//!   Richtungen sind reine Funktionen und offline getestet.
//! - Schlüssel liegen im Schlüsselbund des Betriebssystems (`secrets`), nie in
//!   Einstellungsdateien.
//! - Sprache (`voice`) hängt nur über Schnittstellen an; Erkennung und Ausgabe
//!   sind austauschbar (lokal oder Cloud).

pub mod chat;
pub mod config;
pub mod pricing;
pub mod provider;
pub mod secrets;
pub mod voice;

pub use chat::{AttachKind, Attachment, ChatReply, ChatRequest, Message, Part, Role, Stop, ToolSpec, Usage, WebTools};
pub use config::{AiConfig, ProviderConfig, ProviderKind, Tier, TierModels, WebConfig};
pub use provider::{connect, spawn, spawn_stream, Backend, Delta, ErrorKind, LlmError, Outcome, Streaming};
