//! API keys in the keychain of the operating system (Windows Credential Manager, macOS keychain, Linux keyutils).
//!
//! Order when reading: keychain, then the environment variable of the kind (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`).
//! Keys never stand in settings files. With `KLOXY_KEYRING=off` (set by the check for every test binary) the keychain
//! is a map in memory, so tests never read or change the user's real keys.

use crate::config::ProviderConfig;
use std::collections::HashMap;
use std::sync::Mutex;

const SERVICE: &str = "kloxy";
/// Service of the former product name: a key found there is copied to [`SERVICE`] when it is first read. The former
/// entry stays, so an older version of the app still finds it.
const FORMER_SERVICE: &str = "SchemaGPT";

/// Keys of the in-memory keychain: (service, provider) -> key.
static MEMORY: Mutex<Option<HashMap<(String, String), String>>> = Mutex::new(None);

/// The keychain of the operating system is used (not switched off for tests).
fn os_keychain() -> bool {
    std::env::var("KLOXY_KEYRING").map(|v| v != "off").unwrap_or(true)
}

fn memory<R>(f: impl FnOnce(&mut HashMap<(String, String), String>) -> R) -> R {
    let mut m = MEMORY.lock().unwrap_or_else(|e| e.into_inner());
    f(m.get_or_insert_with(HashMap::new))
}

fn entry_in(service: &str, provider_id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(service, &format!("ki-anbieter:{provider_id}")).map_err(|e| format!("Schlüsselbund nicht verfügbar: {e}"))
}

fn read(service: &str, provider_id: &str) -> Option<String> {
    let key = if os_keychain() { entry_in(service, provider_id).ok()?.get_password().ok() } else { memory(|m| m.get(&(service.to_string(), provider_id.to_string())).cloned()) };
    key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn write(service: &str, provider_id: &str, key: &str) -> Result<(), String> {
    if !os_keychain() {
        memory(|m| m.insert((service.to_string(), provider_id.to_string()), key.to_string()));
        return Ok(());
    }
    entry_in(service, provider_id)?.set_password(key).map_err(|e| format!("Schlüssel konnte nicht gespeichert werden: {e}"))
}

fn delete(service: &str, provider_id: &str) -> Result<(), String> {
    if !os_keychain() {
        memory(|m| m.remove(&(service.to_string(), provider_id.to_string())));
        return Ok(());
    }
    match entry_in(service, provider_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Schlüssel konnte nicht gelöscht werden: {e}")),
    }
}

/// Key from the keychain; one stored only under the former name is copied over.
pub fn load(provider_id: &str) -> Option<String> {
    if let Some(k) = read(SERVICE, provider_id) {
        return Some(k);
    }
    let k = read(FORMER_SERVICE, provider_id)?;
    let _ = store(provider_id, &k);
    Some(k)
}

pub fn store(provider_id: &str, key: &str) -> Result<(), String> {
    write(SERVICE, provider_id, key.trim())
}

/// Removes the key under the current and the former name.
pub fn remove(provider_id: &str) -> Result<(), String> {
    let _ = delete(FORMER_SERVICE, provider_id);
    delete(SERVICE, provider_id)
}

/// Stores a key under the former name, for tests of the takeover (only with the keychain in memory).
#[doc(hidden)]
pub fn store_former_for_test(provider_id: &str, key: &str) -> Result<(), String> {
    if os_keychain() {
        return Err("only with KLOXY_KEYRING=off".into());
    }
    write(FORMER_SERVICE, provider_id, key)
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
