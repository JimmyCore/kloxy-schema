//! Gemeinsamer HTTP-Transport (ureq, System-TLS und -Proxy).

use super::sse::{self, Event};
use super::{ErrorKind, LlmError};
use serde_json::Value;
use std::io::BufReader;
use std::time::Duration;

pub(crate) struct Resp {
    pub status: u16,
    pub json: Value,
}

fn agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let cfg = ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build())
        .timeout_global(Some(Duration::from_secs(600)))
        .http_status_as_error(false)
        .build();
    ureq::Agent::new_with_config(cfg)
}

fn net(e: ureq::Error) -> LlmError {
    LlmError::new(ErrorKind::Network, 0, format!("Keine Verbindung zur API: {e}"))
}

fn read(mut resp: ureq::http::Response<ureq::Body>) -> Result<Resp, LlmError> {
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().map_err(net)?;
    let json = serde_json::from_str(&text).map_err(|_| {
        let short: String = text.chars().take(300).collect();
        if status == 200 {
            LlmError::new(ErrorKind::Parse, status, format!("Unerwartete Antwort der API: {short}"))
        } else {
            LlmError::from_status(status, short)
        }
    })?;
    Ok(Resp { status, json })
}

pub(crate) fn post(url: &str, headers: &[(&str, &str)], body: &Value) -> Result<Resp, LlmError> {
    let mut r = agent().post(url);
    for (k, v) in headers {
        r = r.header(*k, *v);
    }
    read(r.send_json(body).map_err(net)?)
}

/// POST, dessen Antwort als Ereignisstrom (SSE) gelesen wird. `on_event` bekommt jedes
/// Ereignis; `Ok(false)` beendet das Lesen. HTTP-Fehler vor dem Strom kommen wie bei
/// `post` als Fehler. Antwortet der Server trotz Anfrage mit gewöhnlichem JSON
/// (Server ohne Streaming), kommt es als `Some(Resp)` zurück.
pub(crate) fn post_sse(url: &str, headers: &[(&str, &str)], body: &Value, on_event: &mut dyn FnMut(Event) -> Result<bool, LlmError>) -> Result<Option<Resp>, LlmError> {
    let mut r = agent().post(url).header("Accept", "text/event-stream");
    for (k, v) in headers {
        r = r.header(*k, *v);
    }
    let mut resp = r.send_json(body).map_err(net)?;
    let status = resp.status().as_u16();
    let ctype = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    if status != 200 || ctype.starts_with("application/json") {
        let r = read(resp)?;
        return if r.status != 200 { Err(error_of(&r)) } else { Ok(Some(r)) };
    }
    sse::read_events(BufReader::new(resp.body_mut().as_reader()), on_event)?;
    Ok(None)
}

/// POST mit JSON, Antwort als Byte-Strom (z. B. Audio). `on_bytes` bekommt die Stücke, sobald
/// sie ankommen; `false` bricht das Lesen ab. HTTP-Fehler kommen wie bei `post` als Fehler.
pub(crate) fn post_stream(url: &str, headers: &[(&str, &str)], body: &Value, on_bytes: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), LlmError> {
    use std::io::Read;
    let mut r = agent().post(url);
    for (k, v) in headers {
        r = r.header(*k, *v);
    }
    let mut resp = r.send_json(body).map_err(net)?;
    if resp.status().as_u16() != 200 {
        return Err(error_of(&read(resp)?));
    }
    // nur rohes Audio annehmen: JSON/Text (Fehler mit 200) oder WAV/MP3 würden als Rauschen abgespielt
    let ctype = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    let raw = ctype.is_empty() || ctype.starts_with("audio/pcm") || ctype.starts_with("audio/l16") || ctype.starts_with("audio/raw") || ctype.starts_with("application/octet-stream");
    if !raw {
        let text = resp.body_mut().read_to_string().unwrap_or_default();
        let detail = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["error"]["message"].as_str().or_else(|| v["error"].as_str()).or_else(|| v["detail"].as_str()).map(String::from)).unwrap_or_else(|| text.chars().take(200).collect());
        return Err(LlmError::new(ErrorKind::Parse, 200, format!("Der Dienst liefert kein rohes Audio ({ctype}). {detail}").trim().to_string()));
    }
    let mut rd = resp.body_mut().as_reader();
    let mut buf = [0u8; 8192];
    loop {
        let n = rd.read(&mut buf).map_err(|e| LlmError::new(ErrorKind::Network, 0, format!("Audio-Strom unterbrochen: {e}")))?;
        if n == 0 || !on_bytes(&buf[..n]) {
            return Ok(());
        }
    }
}

pub(crate) fn post_bytes(url: &str, headers: &[(&str, &str)], body: &[u8]) -> Result<Resp, LlmError> {
    let mut r = agent().post(url);
    for (k, v) in headers {
        r = r.header(*k, *v);
    }
    read(r.send(body).map_err(net)?)
}

/// POST mit rohem Körper, Antwort als Text (z. B. SDP der Echtzeit-Verbindung): (Status, Text).
pub(crate) fn post_text(url: &str, headers: &[(&str, &str)], body: &[u8]) -> Result<(u16, String), LlmError> {
    let mut r = agent().post(url);
    for (k, v) in headers {
        r = r.header(*k, *v);
    }
    let mut resp = r.send(body).map_err(net)?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().map_err(net)?;
    Ok((status, text))
}

pub(crate) fn get(url: &str, headers: &[(&str, &str)]) -> Result<Resp, LlmError> {
    let mut r = agent().get(url);
    for (k, v) in headers {
        r = r.header(*k, *v);
    }
    read(r.call().map_err(net)?)
}

/// Fehler aus einer Nicht-200-Antwort (Formate von Anthropic und OpenAI).
pub(crate) fn error_of(r: &Resp) -> LlmError {
    let v = &r.json;
    let msg = v["error"]["message"].as_str().or_else(|| v["error"].as_str()).or_else(|| v["message"].as_str()).or_else(|| v["detail"].as_str()).unwrap_or("unbekannter Fehler");
    LlmError::from_status(r.status, msg.to_string())
}

/// `data[].id` einer Modellliste (Anthropic und OpenAI gleich), sortiert.
pub(crate) fn model_ids(v: &Value) -> Vec<String> {
    let mut ids: Vec<String> = v["data"].as_array().map(|a| a.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect()).unwrap_or_default();
    ids.sort();
    ids.dedup();
    ids
}
