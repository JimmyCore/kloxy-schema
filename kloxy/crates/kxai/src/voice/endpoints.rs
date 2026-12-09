//! The HTTP endpoints: realtime negotiation, recognition and speech output.

use super::*;

/// Realtime conversation over WebRTC (OpenAI Realtime). The UI builds the connection (microphone, speaker,
/// data channel) and sends its offer (SDP); here it goes with the key to `/realtime/calls`, the answer (SDP)
/// goes back. So the key never leaves the core.
pub struct EndpointRealtime {
    pub base: String,
    pub key: String,
    pub model: String,
}

impl std::fmt::Debug for EndpointRealtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // without the key
        f.debug_struct("EndpointRealtime").field("base", &self.base).field("model", &self.model).finish()
    }
}

pub(super) const RT_BOUNDARY: &str = "----kloxy-realtime-5b21e0";

impl EndpointRealtime {
    /// Negotiates the connection: offer (SDP) and session (instruction, voice, tools) → answer (SDP).
    pub fn call(&self, offer_sdp: &str, session: &serde_json::Value) -> Result<String, LlmError> {
        let mut session = session.clone();
        session["type"] = "realtime".into();
        session["model"] = self.model.clone().into();
        let mut b = Vec::new();
        for (name, value, ctype) in [("sdp", offer_sdp.to_string(), "application/sdp"), ("session", session.to_string(), "application/json")] {
            b.extend_from_slice(format!("--{RT_BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\nContent-Type: {ctype}\r\n\r\n{value}\r\n").as_bytes());
        }
        b.extend_from_slice(format!("--{RT_BOUNDARY}--\r\n").as_bytes());
        let url = format!("{}/realtime/calls", self.base.trim_end_matches('/'));
        let ct = format!("multipart/form-data; boundary={RT_BOUNDARY}");
        let auth = format!("Bearer {}", self.key);
        let (status, text) = crate::provider::post_text(&url, &[("Content-Type", ct.as_str()), ("Authorization", auth.as_str())], &b)?;
        if status == 200 || status == 201 {
            if text.trim_start().starts_with("v=") {
                return Ok(text);
            }
            return Err(LlmError::new(ErrorKind::Parse, status, "Die Echtzeit-Verbindung lieferte keine gültige Antwort."));
        }
        let msg = serde_json::from_str::<serde_json::Value>(&text).ok().and_then(|v| v["error"]["message"].as_str().map(String::from)).unwrap_or_else(|| text.chars().take(300).collect());
        Err(LlmError::from_status(status, msg))
    }
}

/// Recognition through an `/audio/transcriptions` endpoint (OpenAI format).
pub struct EndpointStt {
    /// API base up to and including `/v1`
    pub base: String,
    /// empty = without login (local server)
    pub key: String,
    pub model: String,
}

/// Debug never shows the key.
impl std::fmt::Debug for EndpointStt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EndpointStt").field("base", &self.base).field("key", &if self.key.is_empty() { "(keiner)" } else { "(gesetzt)" }).field("model", &self.model).finish()
    }
}

/// Speech output through an `/audio/speech` endpoint (OpenAI format) as a PCM stream.
pub struct EndpointTts {
    pub base: String,
    pub key: String,
    pub model: String,
    pub voice: String,
    pub instructions: String,
}

impl std::fmt::Debug for EndpointTts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EndpointTts")
            .field("base", &self.base)
            .field("key", &if self.key.is_empty() { "(keiner)" } else { "(gesetzt)" })
            .field("model", &self.model)
            .field("voice", &self.voice)
            .finish()
    }
}

impl EndpointTts {
    /// Request for one text piece. Instructions only for models that understand them.
    pub fn body(&self, text: &str) -> serde_json::Value {
        let mut b = serde_json::json!({"model": self.model, "voice": self.voice, "input": text, "response_format": "pcm"});
        if !self.instructions.is_empty() && self.model.starts_with("gpt-") {
            b["instructions"] = self.instructions.clone().into();
        }
        b
    }

    /// Speaks `text`: `on_samples` gets the samples (mono, `TTS_SAMPLE_RATE`, -1 … 1) as soon as
    /// they arrive. `false` from `on_samples` stops (interrupted).
    pub fn stream_pcm(&self, text: &str, on_samples: &mut dyn FnMut(&[f32]) -> bool) -> Result<(), LlmError> {
        let url = format!("{}/audio/speech", self.base.trim_end_matches('/'));
        let auth = format!("Bearer {}", self.key);
        let mut h: Vec<(&str, &str)> = vec![("Content-Type", "application/json")];
        if !self.key.is_empty() {
            h.push(("Authorization", &auth));
        }
        let mut dec = PcmDecoder::default();
        let mut out = Vec::new();
        crate::provider::post_stream(&url, &h, &self.body(text), &mut |bytes| {
            out.clear();
            dec.push(bytes, &mut out);
            out.is_empty() || on_samples(&out)
        })
    }
}

/// 16-bit PCM (little endian) from byte chunks of any length.
#[derive(Default)]
pub(crate) struct PcmDecoder {
    odd: Option<u8>,
}

impl PcmDecoder {
    pub(crate) fn push(&mut self, bytes: &[u8], out: &mut Vec<f32>) {
        let mut it = bytes.iter().copied();
        if let Some(lo) = self.odd.take() {
            match it.next() {
                Some(hi) => out.push(i16::from_le_bytes([lo, hi]) as f32 / 32768.0),
                None => {
                    self.odd = Some(lo);
                    return;
                }
            }
        }
        loop {
            match (it.next(), it.next()) {
                (Some(lo), Some(hi)) => out.push(i16::from_le_bytes([lo, hi]) as f32 / 32768.0),
                (Some(lo), None) => {
                    self.odd = Some(lo);
                    return;
                }
                _ => return,
            }
        }
    }
}

pub(super) const BOUNDARY: &str = "----schemagpt-audio-7f3a9c";

/// multipart/form-data for the transcription.
pub(crate) fn multipart(wav: &[u8], model: &str, language: &str, hint: &str) -> Vec<u8> {
    let mut b = Vec::with_capacity(wav.len() + 1024);
    let mut field = |name: &str, value: &str| {
        b.extend_from_slice(format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
    };
    field("model", model);
    if !language.is_empty() {
        field("language", language);
    }
    if !hint.is_empty() {
        field("prompt", hint);
    }
    field("response_format", "json");
    b.extend_from_slice(format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"aufnahme.wav\"\r\nContent-Type: audio/wav\r\n\r\n").as_bytes());
    b.extend_from_slice(wav);
    b.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    b
}

impl SpeechToText for EndpointStt {
    fn transcribe(&self, audio: &Audio, language: &str, hint: &str) -> Result<String, LlmError> {
        if audio.seconds() < 0.3 {
            return Ok(String::new());
        }
        let body = multipart(&audio.to_wav(), &self.model, language, hint);
        let url = format!("{}/audio/transcriptions", self.base.trim_end_matches('/'));
        let mut headers = vec![("Content-Type".to_string(), format!("multipart/form-data; boundary={BOUNDARY}"))];
        if !self.key.is_empty() {
            headers.push(("Authorization".into(), format!("Bearer {}", self.key)));
        }
        let h: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let r = crate::provider::post_bytes(&url, &h, &body)?;
        if r.0 != 200 {
            return Err(LlmError::from_status(r.0, r.1["error"]["message"].as_str().unwrap_or("Erkennung fehlgeschlagen").to_string()));
        }
        let text = r.1["text"].as_str().map(|t| t.trim().to_string()).ok_or_else(|| LlmError::new(ErrorKind::Parse, 200, "Erkennung lieferte keinen Text"))?;
        Ok(if is_hallucination(&text, hint) { String::new() } else { text })
    }
}
