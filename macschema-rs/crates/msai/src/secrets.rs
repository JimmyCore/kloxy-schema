//! API-Schlüssel im Schlüsselbund des Betriebssystems
//! (Windows-Anmeldeinformationsverwaltung, macOS-Schlüsselbund, Linux keyutils).
//!
//! Reihenfolge beim Lesen: Schlüsselbund, dann Umgebungsvariable des Typs
//! (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`). Schlüssel stehen nie in Einstellungsdateien.

use crate::config::ProviderConfig;

const SERVICE: &str = "SchemaGPT";

fn entry(provider_id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, &format!("ki-anbieter:{provider_id}")).map_err(|e| format!("Schlüsselbund nicht verfügbar: {e}"))
}

/// Schlüssel aus dem Schlüsselbund.
pub fn load(provider_id: &str) -> Option<String> {
    entry(provider_id).ok()?.get_password().ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn store(provider_id: &str, key: &str) -> Result<(), String> {
    entry(provider_id)?.set_password(key.trim()).map_err(|e| format!("Schlüssel konnte nicht gespeichert werden: {e}"))
}

pub fn remove(provider_id: &str) -> Result<(), String> {
    match entry(provider_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Schlüssel konnte nicht gelöscht werden: {e}")),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySource {
    Keyring,
    Env(&'static str),
    None,
}

fn env(var: &str) -> Option<String> {
    std::env::var(var).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Woher der Schlüssel eines Anbieters käme.
pub fn source(p: &ProviderConfig) -> KeySource {
    if load(&p.id).is_some() {
        return KeySource::Keyring;
    }
    match p.kind.env_var() {
        Some(v) if env(v).is_some() => KeySource::Env(v),
        _ => KeySource::None,
    }
}

/// Schlüssel für eine Anfrage.
pub fn key_for(p: &ProviderConfig) -> Option<String> {
    load(&p.id).or_else(|| p.kind.env_var().and_then(env))
}
