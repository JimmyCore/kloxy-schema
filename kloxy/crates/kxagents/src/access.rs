//! AI access: which providers exist, where their key comes from, adding, changing and removing providers, setting
//! and removing keys, testing a connection. Keys live only in the operating system's keychain, never in files.
//!
//! Providers are stored in `%APPDATA%\SchemaGPTnbieter.json`; without that file the providers of the old `app.ron`
//! apply (read only), and the first change writes the own file.

pub use kxai::ProviderKind;
use kxai::{AiConfig, ProviderConfig, WebConfig};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug)]
pub struct ProviderInfo {
    pub id: String,
    pub name: String,
    /// Anzeige des Typs, z. B. „OpenAI (GPT)“
    pub kind: &'static str,
    /// Typ als Kennung: `Anthropic`, `OpenAi`, `OpenAiCompatible`
    pub kind_id: ProviderKind,
    /// gültige Adresse (Vorgabe des Typs, wenn keine eingetragen ist)
    pub url: String,
    /// eingetragene Adresse, leer = Vorgabe
    pub base_url: String,
    /// "schluesselbund", "umgebung", "fehlt" oder "nicht noetig"
    pub key: &'static str,
    /// Name der Umgebungsvariable, wenn der Schlüssel daher kommt
    pub env: String,
    pub needs_key: bool,
    pub is_default: bool,
    pub enabled: bool,
    /// kann Sprache erkennen und sprechen (OpenAI und kompatible)
    pub voice: bool,
    /// Modell der Klasse „Stark“ (leer = keines eingetragen; dann kann der Anbieter keine Aufträge bearbeiten)
    pub strong_model: String,
}

/// Datei der Anbieter.
pub fn providers_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("SchemaGPT").join("anbieter.json"))
}

#[derive(Serialize, Deserialize)]
struct ProvidersFile {
    format: u32,
    providers: Vec<ProviderConfig>,
    default_provider: String,
    #[serde(default)]
    web: WebConfig,
    #[serde(default = "yes")]
    attachments: bool,
}

fn yes() -> bool {
    true
}

/// Gespeicherte Anbieter in `cfg` übernehmen; `false`, wenn es die Datei nicht gibt oder sie defekt ist.
pub fn load_providers_file(path: &Path, cfg: &mut AiConfig) -> bool {
    let Some(f) = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<ProvidersFile>(&t).ok()) else {
        return false;
    };
    cfg.providers = f.providers;
    cfg.default_provider = f.default_provider;
    cfg.web = f.web;
    cfg.attachments = f.attachments;
    true
}

/// Anbieter speichern. Nie ein Schlüssel: `ProviderConfig` kennt keinen.
pub fn save_providers_file(path: &Path, cfg: &AiConfig) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
    }
    let f = ProvidersFile { format: 1, providers: cfg.providers.clone(), default_provider: cfg.default_provider.clone(), web: cfg.web.clone(), attachments: cfg.attachments };
    let text = serde_json::to_string_pretty(&f).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{} nicht beschreibbar: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{} nicht ersetzbar: {e}", path.display()))
}

/// Änderung an einem Anbieter (nur gesetzte Felder).
#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub struct ProviderPatch {
    pub name: Option<String>,
    pub base_url: Option<String>,
    pub enabled: Option<bool>,
    pub strong_model: Option<String>,
}

/// Ergebnis der Verbindungsprüfung, für die Anzeige.
#[derive(Serialize, Clone, Debug)]
pub struct ProviderTest {
    pub ok: bool,
    /// fertiger Satz: „Verbunden, 42 Modelle.“ oder der Grund
    pub message: String,
}

/// Eine Prüfung zum Mitnehmen in einen Hintergrund-Thread (blockiert im Netz).
pub struct TestJob {
    pub backend: Box<dyn kxai::Backend>,
    pub name: String,
}

impl TestJob {
    /// Fragt die Modellliste ab; das ist die billigste Anfrage, die Adresse und Schlüssel prüft (kostet nichts).
    pub fn run(self) -> (ProviderTest, Vec<String>) {
        match self.backend.list_models() {
            Ok(models) => {
                (ProviderTest { ok: true, message: format!("Verbunden mit {}{}.", self.name, if models.is_empty() { String::new() } else { format!(", {} Modelle", models.len()) }) }, models)
            }
            Err(e) => {
                let why = match e.kind {
                    kxai::ErrorKind::Auth => "Der Schlüssel wird nicht angenommen. Neu einfügen (ohne Leerzeichen) oder beim Anbieter prüfen.".to_string(),
                    kxai::ErrorKind::Network => "Keine Verbindung zur Adresse. Internet, Proxy oder Adresse prüfen.".to_string(),
                    kxai::ErrorKind::NotFound => "Die Adresse antwortet, kennt aber diese Schnittstelle nicht. Adresse prüfen (endet meist auf /v1).".to_string(),
                    _ => e.to_string(),
                };
                (ProviderTest { ok: false, message: why }, Vec::new())
            }
        }
    }
}
