//! API-Schlüssel im Schlüsselbund des Betriebssystems
//! (Windows-Anmeldeinformationsverwaltung, macOS-Schlüsselbund, Linux keyutils).
//!
//! Reihenfolge beim Lesen: Schlüsselbund, dann Umgebungsvariable des Typs
//! (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`). Schlüssel stehen nie in Einstellungsdateien.

use crate::config::ProviderConfig;

const SERVICE: &str = "kloxy";
/// Service of the former product name: a key found there moves to [`SERVICE`] when it is first read.
const FORMER_SERVICE: &str = "SchemaGPT";

fn entry_in(service: &str, provider_id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(service, &format!("ki-anbieter:{provider_id}")).map_err(|e| format!("Schlüsselbund nicht verfügbar: {e}"))
}

fn entry(provider_id: &str) -> Result<keyring::Entry, String> {
    entry_in(SERVICE, provider_id)
}

fn read(service: &str, provider_id: &str) -> Option<String> {
    entry_in(service, provider_id).ok()?.get_password().ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Key from the keychain; one stored under the former name is moved over.
pub fn load(provider_id: &str) -> Option<String> {
    if let Some(k) = read(SERVICE, provider_id) {
        return Some(k);
    }
    let k = read(FORMER_SERVICE, provider_id)?;
    if store(provider_id, &k).is_ok() {
        if let Ok(e) = entry_in(FORMER_SERVICE, provider_id) {
            let _ = e.delete_credential();
        }
    }
    Some(k)
}

pub fn store(provider_id: &str, key: &str) -> Result<(), String> {
    entry(provider_id)?.set_password(key.trim()).map_err(|e| format!("Schlüssel konnte nicht gespeichert werden: {e}"))
}

pub fn remove(provider_id: &str) -> Result<(), String> {
    if let Ok(e) = entry_in(FORMER_SERVICE, provider_id) {
        let _ = e.delete_credential();
    }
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
