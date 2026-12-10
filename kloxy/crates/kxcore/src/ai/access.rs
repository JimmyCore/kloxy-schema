//! Workspace side of AI access: provider list, keys and connection tests on the open workspace.

use crate::workspace::Workspace;
use kxagents::access::*;
use kxai::secrets::{self, KeySource};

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

    /// Saves the providers after a change and notifies the UI.
    fn providers_changed(&mut self) -> Result<(), String> {
        if let Some(path) = &self.ai.providers_path {
            save_providers_file(path, &self.ai.config)?;
        }
        self.ai.bump();
        Ok(())
    }

    /// New provider; if it is the only one, it becomes the default. Returns the id.
    pub fn ai_provider_add(&mut self, kind: ProviderKind) -> Result<String, String> {
        let id = self.ai.config.add(kind);
        if self.ai.config.default_provider().is_none() || self.ai.config.providers.len() == 1 {
            self.ai.config.default_provider = id.clone();
        }
        self.providers_changed()?;
        Ok(id)
    }

    /// Removes a provider (with its key). The default goes to the next enabled one.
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
            if !u.is_empty() && !u.starts_with("http://") && !u.starts_with("https://") {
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

    /// Connection test to take along; errors (provider missing, key missing) are ready-made sentences.
    pub fn ai_provider_test_job(&self, id: &str) -> Result<TestJob, String> {
        let p = self.ai.config.provider(id).ok_or_else(|| format!("Anbieter „{id}“ gibt es nicht."))?;
        let key = secrets::key_for(p);
        if key.is_none() && p.kind.key_required() {
            return Err("Zuerst den API-Schlüssel einfügen und speichern.".into());
        }
        Ok(TestJob { backend: kxai::connect(p, key), name: p.name.clone() })
    }

    /// After a successful test: remembers the fetched models for the choice. If the model of the class
    /// "Stark" is missing (OpenAI is not guessed), it stays empty until it is entered.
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
    use kxai::AiConfig;
    use std::path::PathBuf;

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
        // Anthropic stays the default, OpenAI can do voice
        let list = w.ai_providers();
        assert!(list.iter().find(|p| p.id == "anthropic").unwrap().is_default);
        let o = list.iter().find(|p| p.id == "openai").unwrap();
        assert!(o.voice && o.needs_key && !o.is_default);
        w.ai_provider_update(&id, ProviderPatch { name: Some(" OpenAI Büro ".into()), base_url: Some("https://gw.example.com/v1/".into()), ..Default::default() }).unwrap();
        assert!(w.ai_provider_update(&id, ProviderPatch { base_url: Some("gw.example.com".into()), ..Default::default() }).unwrap_err().contains("https://"));
        assert!(w.ai_provider_update(&id, ProviderPatch { name: Some("  ".into()), ..Default::default() }).is_err());
        w.ai_provider_default(&id).unwrap();
        // saved without the key; read again the same
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("OpenAI Büro") && text.contains("https://gw.example.com/v1\"") && !text.to_lowercase().contains("sk-"));
        let mut back = AiConfig::default();
        assert!(load_providers_file(&path, &mut back));
        assert_eq!(back.providers.len(), 2);
        assert_eq!(back.default_provider, "openai");
        // remove: the default goes to the next one, voice loses the provider. Own id, so that removing does not
        // delete a key "openai" of the user in the real keychain.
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
        // a local server needs no key: the test goes to the address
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
