//! Konfiguration der KI-Anbieter (ohne Schlüssel – die liegen in `secrets`).
//!
//! Agenten wählen meist nur eine **Modellklasse** (`Tier`: schnell, ausgewogen,
//! stark). Jeder Anbieter ordnet den Klassen seine Modelle zu. So wechselt ein
//! Kunde den Anbieter an einer Stelle, und alle Agenten folgen.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ProviderKind {
    /// Anthropic Messages API (auch über Gateways, Bedrock-/Vertex-Proxys mit gleicher Schnittstelle)
    #[default]
    Anthropic,
    /// OpenAI Responses API
    OpenAi,
    /// Chat-Completions-Schnittstelle: Mistral, OpenRouter, Groq, Azure, Ollama, LM Studio, vLLM …
    OpenAiCompatible,
}

impl ProviderKind {
    pub const ALL: [ProviderKind; 3] = [ProviderKind::Anthropic, ProviderKind::OpenAi, ProviderKind::OpenAiCompatible];

    pub fn label(self) -> &'static str {
        match self {
            ProviderKind::Anthropic => "Anthropic (Claude)",
            ProviderKind::OpenAi => "OpenAI (GPT)",
            ProviderKind::OpenAiCompatible => "OpenAI-kompatibel (Mistral, OpenRouter, lokal …)",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            ProviderKind::Anthropic => "https://api.anthropic.com/v1",
            ProviderKind::OpenAi => "https://api.openai.com/v1",
            ProviderKind::OpenAiCompatible => "http://localhost:11434/v1",
        }
    }

    /// Umgebungsvariable, die als Schlüssel dient, wenn im Schlüsselbund keiner liegt.
    pub fn env_var(self) -> Option<&'static str> {
        match self {
            ProviderKind::Anthropic => Some("ANTHROPIC_API_KEY"),
            ProviderKind::OpenAi => Some("OPENAI_API_KEY"),
            ProviderKind::OpenAiCompatible => None,
        }
    }

    /// Der Anbieter sucht und liest im Web selbst (Server-Werkzeuge).
    pub fn has_web(self) -> bool {
        !matches!(self, ProviderKind::OpenAiCompatible)
    }

    /// Der Anbieter liest PDFs selbst (Text und Seitenbilder).
    pub fn reads_pdf(self) -> bool {
        !matches!(self, ProviderKind::OpenAiCompatible)
    }

    /// Lokale Server (Ollama, LM Studio) brauchen keinen Schlüssel.
    pub fn key_required(self) -> bool {
        !matches!(self, ProviderKind::OpenAiCompatible)
    }

    fn slug(self) -> &'static str {
        match self {
            ProviderKind::Anthropic => "anthropic",
            ProviderKind::OpenAi => "openai",
            ProviderKind::OpenAiCompatible => "kompatibel",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Tier {
    Fast,
    Balanced,
    #[default]
    Strong,
}

impl Tier {
    pub const ALL: [Tier; 3] = [Tier::Fast, Tier::Balanced, Tier::Strong];

    pub fn label(self) -> &'static str {
        match self {
            Tier::Fast => "Schnell",
            Tier::Balanced => "Ausgewogen",
            Tier::Strong => "Stark",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TierModels {
    pub fast: String,
    pub balanced: String,
    pub strong: String,
}

impl TierModels {
    pub fn get(&self, t: Tier) -> &str {
        match t {
            Tier::Fast => &self.fast,
            Tier::Balanced => &self.balanced,
            Tier::Strong => &self.strong,
        }
    }

    pub fn get_mut(&mut self, t: Tier) -> &mut String {
        match t {
            Tier::Fast => &mut self.fast,
            Tier::Balanced => &mut self.balanced,
            Tier::Strong => &mut self.strong,
        }
    }
}

/// Explicit per-model limits for a configured endpoint. Older profiles use the adapter defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelCapabilities {
    pub structured_calls: bool,
    pub images: bool,
    pub streaming: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderConfig {
    /// stabiler Schlüssel (Agenten und Schlüsselbund verweisen darauf)
    pub id: String,
    pub kind: ProviderKind,
    /// Anzeigename, z. B. „Ollama Büro“
    pub name: String,
    /// API-Basis bis und mit `/v1`; leer = Standard des Typs.
    /// Gateways (z. B. Cloudflare AI Gateway) werden hier eingetragen.
    pub base_url: String,
    pub models: TierModels,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub capabilities: BTreeMap<String, ModelCapabilities>,
    /// bekannte bzw. abgerufene Modelle für die genaue Auswahl
    pub known_models: Vec<String>,
    /// eigene Preise in USD pro 1 Mio. Tokens [Eingabe, Ausgabe]; sonst Listenpreis falls bekannt
    pub prices: BTreeMap<String, [f64; 2]>,
    pub enabled: bool,
    /// Antworten während der Erzeugung anzeigen (Streaming); aus = eine ganze Antwort am Schluss
    pub stream: bool,
}

impl Default for ProviderConfig {
    fn default() -> Self {
        ProviderConfig::new(ProviderKind::Anthropic, "anthropic")
    }
}

impl ProviderConfig {
    pub fn new(kind: ProviderKind, id: &str) -> Self {
        let (models, known) = match kind {
            ProviderKind::Anthropic => (
                TierModels { fast: "claude-haiku-5-5".into(), balanced: "claude-sonnet-5-5".into(), strong: "claude-opus-5-5".into() },
                vec!["claude-opus-5-5".into(), "claude-sonnet-5-5".into(), "claude-haiku-5-5".into(), "claude-fable-5-2".into()],
            ),
            // Modelle werden beim Kunden abgerufen („Modelle laden“), nichts wird geraten.
            ProviderKind::OpenAi | ProviderKind::OpenAiCompatible => (TierModels::default(), Vec::new()),
        };
        ProviderConfig {
            id: id.into(),
            kind,
            name: match kind {
                ProviderKind::Anthropic => "Anthropic".into(),
                ProviderKind::OpenAi => "OpenAI".into(),
                ProviderKind::OpenAiCompatible => "Lokal / kompatibel".into(),
            },
            base_url: String::new(),
            models,
            known_models: known,
            prices: BTreeMap::new(),
            enabled: true,
            stream: true,
            capabilities: BTreeMap::new(),
        }
    }

    pub fn base_url(&self) -> String {
        let b = self.base_url.trim().trim_end_matches('/');
        if b.is_empty() {
            self.kind.default_base_url().to_string()
        } else {
            b.to_string()
        }
    }

    /// Alle Modelle für Auswahllisten: Klassen-Modelle zuerst, ohne Doppel.
    pub fn model_choices(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for m in Tier::ALL.iter().map(|t| self.models.get(*t)).chain(self.known_models.iter().map(|s| s.as_str())) {
            if !m.is_empty() && !v.iter().any(|x| x == m) {
                v.push(m.to_string());
            }
        }
        v
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiConfig {
    pub providers: Vec<ProviderConfig>,
    /// Anbieter für Agenten ohne eigenen Anbieter
    pub default_provider: String,
    /// Sprachassistent (Erkennung über einen der Anbieter oben, Ausgabe über die Stimme des Systems)
    pub voice: crate::voice::VoiceConfig,
    /// Internetzugang der Agenten
    pub web: WebConfig,
    /// Dateien (PDF, Bilder, Text, Excel) an Aufträge anhängen
    pub attachments: bool,
}

impl Default for AiConfig {
    fn default() -> Self {
        AiConfig {
            providers: vec![ProviderConfig::new(ProviderKind::Anthropic, "anthropic")],
            default_provider: "anthropic".into(),
            voice: Default::default(),
            web: WebConfig::default(),
            attachments: true,
        }
    }
}

/// Internetzugang (Einstellungen › KI › Internet). Gilt für alle Agenten, die
/// ihn haben dürfen; ausgeführt vom Anbieter (Anthropic, OpenAI).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebConfig {
    /// im Web suchen
    pub search: bool,
    /// Seiten und PDFs von Adressen lesen
    pub fetch: bool,
    /// höchstens so viele Suchen bzw. Abrufe je Anfrage
    pub max_uses: u32,
    /// nur diese Domains, z. B. „belimo.com, siemens.com“ (leer = alle)
    pub allowed_domains: Vec<String>,
    /// nie diese Domains
    pub blocked_domains: Vec<String>,
}

impl Default for WebConfig {
    fn default() -> Self {
        WebConfig { search: true, fetch: true, max_uses: 8, allowed_domains: Vec::new(), blocked_domains: Vec::new() }
    }
}

impl WebConfig {
    /// Was eine Anfrage bekommt (`allowed` = der Agent darf ins Internet).
    pub fn tools(&self, allowed: bool) -> crate::chat::WebTools {
        if !allowed {
            return Default::default();
        }
        crate::chat::WebTools { search: self.search, fetch: self.fetch, max_uses: self.max_uses, allowed_domains: self.allowed_domains.clone(), blocked_domains: self.blocked_domains.clone() }
    }
}

/// Aufgelöster Modellzugang für eine Anfrage.
#[derive(Clone, Debug)]
pub struct Resolved {
    pub provider: ProviderConfig,
    pub model: String,
}

impl AiConfig {
    pub fn provider(&self, id: &str) -> Option<&ProviderConfig> {
        self.providers.iter().find(|p| p.id == id)
    }

    pub fn default_provider(&self) -> Option<&ProviderConfig> {
        self.provider(&self.default_provider).or_else(|| self.providers.iter().find(|p| p.enabled))
    }

    /// Legt einen Anbieter an und gibt seine neue, eindeutige id zurück.
    pub fn add(&mut self, kind: ProviderKind) -> String {
        let base = kind.slug();
        let mut id = base.to_string();
        let mut n = 2;
        while self.provider(&id).is_some() {
            id = format!("{base}-{n}");
            n += 1;
        }
        self.providers.push(ProviderConfig::new(kind, &id));
        id
    }

    /// Welcher Anbieter und welches Modell eine Anfrage bekommt.
    /// `provider`/`model` leer = Standard; `tier` ohne Wert = stark.
    pub fn resolve(&self, provider: &str, tier: Option<Tier>, model: &str) -> Result<Resolved, String> {
        let p = if provider.is_empty() { self.default_provider() } else { self.provider(provider) };
        let p = p.ok_or_else(|| if provider.is_empty() { "Kein KI-Anbieter eingerichtet.".to_string() } else { format!("KI-Anbieter „{provider}“ gibt es nicht mehr.") })?;
        if !p.enabled {
            return Err(format!("KI-Anbieter „{}“ ist ausgeschaltet.", p.name));
        }
        let tier = tier.unwrap_or_default();
        let m = if model.is_empty() { p.models.get(tier).to_string() } else { model.to_string() };
        if m.trim().is_empty() {
            return Err(format!("Für „{}“ ist kein Modell der Klasse „{}“ eingetragen.", p.name, tier.label()));
        }
        Ok(Resolved { provider: p.clone(), model: m })
    }

    /// Übernimmt die Einstellungen der Version ohne Anbieterwahl (nur Anthropic).
    /// `model` war der Standard, `gateway` die volle Messages-Adresse.
    pub fn from_legacy(model: &str, gateway: &str) -> Self {
        let mut c = AiConfig::default();
        let p = &mut c.providers[0];
        if !model.trim().is_empty() {
            p.models.strong = model.trim().to_string();
        }
        let g = gateway.trim().trim_end_matches('/');
        if !g.is_empty() {
            p.base_url = g.strip_suffix("/messages").unwrap_or(g).to_string();
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_is_on_by_default_and_old_settings_keep_working() {
        assert!(ProviderConfig::new(ProviderKind::OpenAi, "openai").stream);
        // gespeicherter Stand ohne das Feld `stream` (vor dem Streaming)
        let p: ProviderConfig = serde_json::from_str(r#"{"id": "alt", "kind": "OpenAiCompatible", "name": "Alt"}"#).unwrap();
        assert!(p.stream && p.enabled);
        let p: ProviderConfig = serde_json::from_str(r#"{"id": "alt", "stream": false}"#).unwrap();
        assert!(!p.stream);
    }

    #[test]
    fn resolve_tiers_and_overrides() {
        let mut c = AiConfig::default();
        let r = c.resolve("", Some(Tier::Fast), "").unwrap();
        assert_eq!(r.model, "claude-haiku-5-5");
        assert_eq!(c.resolve("", None, "").unwrap().model, "claude-opus-5-5");
        let id = c.add(ProviderKind::OpenAi);
        assert_eq!(id, "openai");
        assert!(c.resolve(&id, None, "").unwrap_err().contains("kein Modell"));
        assert_eq!(c.resolve(&id, None, "x-model").unwrap().model, "x-model");
        assert!(c.resolve("weg", None, "").is_err());
        assert_eq!(c.add(ProviderKind::OpenAi), "openai-2");
    }

    #[test]
    fn legacy_gateway_becomes_base() {
        let c = AiConfig::from_legacy("claude-sonnet-5-5", "https://gateway.ai.cloudflare.com/v1/a/b/anthropic/v1/messages");
        assert_eq!(c.providers[0].base_url(), "https://gateway.ai.cloudflare.com/v1/a/b/anthropic/v1");
        assert_eq!(c.providers[0].models.strong, "claude-sonnet-5-5");
    }
}
