//! KI-Zugang: welche Anbieter es gibt, woher ihr Schlüssel kommt, Anbieter hinzufügen, ändern und entfernen, Schlüssel
//! setzen und entfernen, Verbindung prüfen. Schlüssel liegen nur im Schlüsselbund des Betriebssystems, nie in Dateien.
//!
//! Die Anbieter stehen in `%APPDATA%\SchemaGPT\anbieter.json`. Gibt es die Datei noch nicht, gelten die Anbieter aus der
//! alten `app.ron` (nur gelesen, E9); die erste Änderung schreibt die eigene Datei.

use crate::workspace::Workspace;
use msai::secrets::{self, KeySource};
pub use msai::ProviderKind;
use msai::{AiConfig, ProviderConfig, WebConfig};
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
    backend: Box<dyn msai::Backend>,
    name: String,
}

impl TestJob {
    /// Fragt die Modellliste ab; das ist die billigste Anfrage, die Adresse und Schlüssel prüft (kostet nichts).
    pub fn run(self) -> (ProviderTest, Vec<String>) {
        match self.backend.list_models() {
            Ok(models) => (ProviderTest { ok: true, message: format!("Verbunden mit {}{}.", self.name, if models.is_empty() { String::new() } else { format!(", {} Modelle", models.len()) }) }, models),
            Err(e) => {
                let why = match e.kind {
                    msai::ErrorKind::Auth => "Der Schlüssel wird nicht angenommen. Neu einfügen (ohne Leerzeichen) oder beim Anbieter prüfen.".to_string(),
                    msai::ErrorKind::Network => "Keine Verbindung zur Adresse. Internet, Proxy oder Adresse prüfen.".to_string(),
                    msai::ErrorKind::NotFound => "Die Adresse antwortet, kennt aber diese Schnittstelle nicht. Adresse prüfen (endet meist auf /v1).".to_string(),
                    _ => e.to_string(),
                };
                (ProviderTest { ok: false, message: why }, Vec::new())
            }
        }
    }
}

impl Workspace {
    pub fn ai_providers(&self) -> Vec<ProviderInfo> {
        let cfg = &self.ai.config;
        cfg.providers
            .iter()
            .map(|p| {
                let (key, env) = match secrets::source(p) {
                    KeySource::Keyring => ("schluesselbund", String::new()),
                    KeySource::Env(v) => ("umgebung", v.to_string()),
                    KeySource::None if !p.kind.key_required() => ("nicht noetig", String::new()),
                    KeySource::None => ("fehlt", String::new()),
                };
                ProviderInfo {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    kind: p.kind.label(),
                    kind_id: p.kind,
                    url: p.base_url(),
                    base_url: p.base_url.clone(),
                    key,
                    env,
                    needs_key: p.kind.key_required(),
                    is_default: p.id == cfg.default_provider,
                    enabled: p.enabled,
                    voice: p.kind != ProviderKind::Anthropic,
                    strong_model: p.models.strong.clone(),
                }
            })
            .collect()
    }

    /// Anbieter nach einer Änderung speichern und die Oberfläche benachrichtigen.
    fn providers_changed(&mut self) -> Result<(), String> {
        if let Some(path) = &self.ai.providers_path {
            save_providers_file(path, &self.ai.config)?;
        }
        self.ai.bump();
        Ok(())
    }

    /// Neuer Anbieter; ist er der einzige, wird er Standard. Liefert die id.
    pub fn ai_provider_add(&mut self, kind: ProviderKind) -> Result<String, String> {
        let id = self.ai.config.add(kind);
        if self.ai.config.default_provider().is_none() || self.ai.config.providers.len() == 1 {
            self.ai.config.default_provider = id.clone();
        }
        self.providers_changed()?;
        Ok(id)
    }

    /// Anbieter entfernen (mit seinem Schlüssel). Der Standard geht an den nächsten eingeschalteten.
    pub fn ai_provider_remove(&mut self, id: &str) -> Result<(), String> {
        let Some(i) = self.ai.config.providers.iter().position(|p| p.id == id) else {
            return Err(format!("Anbieter „{id}“ gibt es nicht."));
        };
        self.ai.config.providers.remove(i);
        let _ = secrets::remove(id);
        if self.ai.config.default_provider == id {
            self.ai.config.default_provider = self.ai.config.providers.iter().find(|p| p.enabled).map(|p| p.id.clone()).unwrap_or_default();
        }
        if self.ai.config.voice.stt_provider == id {
            self.ai.config.voice.stt_provider.clear();
        }
        self.providers_changed()
    }

    pub fn ai_provider_default(&mut self, id: &str) -> Result<(), String> {
        if self.ai.config.provider(id).is_none() {
            return Err(format!("Anbieter „{id}“ gibt es nicht."));
        }
        self.ai.config.default_provider = id.to_string();
        self.providers_changed()
    }

    pub fn ai_provider_update(&mut self, id: &str, patch: ProviderPatch) -> Result<(), String> {
        let Some(p) = self.ai.config.providers.iter_mut().find(|p| p.id == id) else {
            return Err(format!("Anbieter „{id}“ gibt es nicht."));
        };
        if let Some(n) = patch.name {
            let n = n.trim();
            if n.is_empty() {
                return Err("Der Name darf nicht leer sein.".into());
            }
            p.name = n.to_string();
        }
        if let Some(u) = patch.base_url {
            let u = u.trim();
            if !u.is_empty() && !(u.starts_with("http://") || u.starts_with("https://")) {
                return Err("Die Adresse beginnt mit https:// (oder http:// für einen Server im eigenen Netz).".into());
            }
            p.base_url = u.trim_end_matches('/').to_string();
        }
        if let Some(e) = patch.enabled {
            p.enabled = e;
        }
        if let Some(m) = patch.strong_model {
            p.models.strong = m.trim().to_string();
        }
        self.providers_changed()
    }

    pub fn ai_set_key(&mut self, provider: &str, key: &str) -> Result<(), String> {
        if self.ai.config.provider(provider).is_none() {
            return Err(format!("Anbieter „{provider}“ gibt es nicht."));
        }
        let key = key.trim();
        if key.is_empty() {
            return Err("Der Schlüssel ist leer.".into());
        }
        if key.chars().any(char::is_whitespace) {
            return Err("Der Schlüssel enthält Leerzeichen oder einen Zeilenumbruch. Nur den Schlüssel einfügen.".into());
        }
        secrets::store(provider, key)?;
        self.ai.rev += 1;
        Ok(())
    }

    pub fn ai_remove_key(&mut self, provider: &str) -> Result<(), String> {
        secrets::remove(provider)?;
        self.ai.rev += 1;
        Ok(())
    }

    /// Prüfung der Verbindung zum Mitnehmen; Fehler (Anbieter fehlt, Schlüssel fehlt) sind fertige Sätze.
    pub fn ai_provider_test_job(&self, id: &str) -> Result<TestJob, String> {
        let p = self.ai.config.provider(id).ok_or_else(|| format!("Anbieter „{id}“ gibt es nicht."))?;
        let key = secrets::key_for(p);
        if key.is_none() && p.kind.key_required() {
            return Err("Zuerst den API-Schlüssel einfügen und speichern.".into());
        }
        Ok(TestJob { backend: msai::connect(p, key), name: p.name.clone() })
    }

    /// Nach einer erfolgreichen Prüfung: die abgerufenen Modelle für die Auswahl merken. Fehlt das Modell der Klasse
    /// „Stark“ (OpenAI wird nicht geraten), bleibt es leer, bis es eingetragen ist.
    pub fn ai_provider_models(&mut self, id: &str, mut models: Vec<String>) -> Result<(), String> {
        if models.is_empty() {
            return Ok(());
        }
        models.sort();
        let Some(p) = self.ai.config.providers.iter_mut().find(|p| p.id == id) else { return Ok(()) };
        if p.known_models == models {
            return Ok(());
        }
        p.known_models = models;
        self.providers_changed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ws(tag: &str) -> (Workspace, PathBuf) {
        let dir = std::env::temp_dir().join(format!("kloxy-anbieter-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut w = Workspace::default();
        w.ai.config = AiConfig::default();
        w.ai.providers_path = Some(dir.join("anbieter.json"));
        w.ai.voice_path = None;
        (w, dir.join("anbieter.json"))
    }

    #[test]
    fn providers_are_added_changed_saved_and_reloaded() {
        let (mut w, path) = ws("add");
        let id = w.ai_provider_add(ProviderKind::OpenAi).unwrap();
        assert_eq!(id, "openai");
        // Anthropic bleibt Standard, OpenAI kann Sprache
        let list = w.ai_providers();
        assert!(list.iter().find(|p| p.id == "anthropic").unwrap().is_default);
        let o = list.iter().find(|p| p.id == "openai").unwrap();
        assert!(o.voice && o.needs_key && !o.is_default);
        w.ai_provider_update(&id, ProviderPatch { name: Some(" OpenAI Büro ".into()), base_url: Some("https://gw.example.com/v1/".into()), ..Default::default() }).unwrap();
        assert!(w.ai_provider_update(&id, ProviderPatch { base_url: Some("gw.example.com".into()), ..Default::default() }).unwrap_err().contains("https://"));
        assert!(w.ai_provider_update(&id, ProviderPatch { name: Some("  ".into()), ..Default::default() }).is_err());
        w.ai_provider_default(&id).unwrap();
        // gespeichert, ohne Schlüssel; neu gelesen gleich
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("OpenAI Büro") && text.contains("https://gw.example.com/v1\"") && !text.to_lowercase().contains("sk-"));
        let mut back = AiConfig::default();
        assert!(load_providers_file(&path, &mut back));
        assert_eq!(back.providers.len(), 2);
        assert_eq!(back.default_provider, "openai");
        // entfernen: Standard geht an den nächsten, Sprache verliert den Anbieter. Eigene Kennung, damit das Entfernen
        // im echten Schlüsselbund keinen Schlüssel „openai“ des Nutzers löscht.
        let tid = format!("kloxy-test-{}", std::process::id());
        w.ai.config.providers.iter_mut().find(|p| p.id == id).unwrap().id = tid.clone();
        w.ai.config.default_provider = tid.clone();
        w.ai.config.voice.stt_provider = tid.clone();
        w.ai_provider_remove(&tid).unwrap();
        assert_eq!(w.ai.config.default_provider, "anthropic");
        assert!(w.ai.config.voice.stt_provider.is_empty());
        assert!(w.ai_provider_remove("weg").is_err());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn keys_with_spaces_are_refused_and_tests_need_a_key() {
        let (mut w, _) = ws("key");
        assert!(w.ai_set_key("anthropic", "sk-ant abc").unwrap_err().contains("Leerzeichen"));
        assert!(w.ai_set_key("anthropic", "   ").unwrap_err().contains("leer"));
        assert!(w.ai_set_key("weg", "sk").unwrap_err().contains("gibt es nicht"));
        // ein lokaler Server braucht keinen Schlüssel: die Prüfung geht an die Adresse
        let id = w.ai_provider_add(ProviderKind::OpenAiCompatible).unwrap();
        w.ai_provider_update(&id, ProviderPatch { base_url: Some("http://127.0.0.1:9/v1".into()), ..Default::default() }).unwrap();
        let (t, models) = w.ai_provider_test_job(&id).unwrap().run();
        assert!(!t.ok && t.message.contains("Keine Verbindung") && models.is_empty(), "{}", t.message);
    }

    #[test]
    fn first_provider_becomes_default() {
        let (mut w, _) = ws("first");
        w.ai.config.providers.clear();
        w.ai.config.default_provider.clear();
        let id = w.ai_provider_add(ProviderKind::OpenAi).unwrap();
        assert_eq!(w.ai.config.default_provider, id);
    }
}
