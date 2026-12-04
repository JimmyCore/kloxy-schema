//! Sprachassistent (Phase 2, fest eingeplant).
//!
//! Ablauf mit Push-to-Talk:
//!
//! ```text
//!  Mikrofon (msedit, cpal) ─► Audio ─► SpeechToText ─► Text ─► bestehende Agentenschleife
//!                                                                (jeder Anbieter, auch Claude)
//!                                                    Antwort ─► TextToSpeech (optional)
//! ```
//!
//! Erkennung und Ausgabe sind Schnittstellen, damit Kunden wählen können:
//! - `EndpointStt`: jeder `/audio/transcriptions`-Endpunkt – OpenAI, Groq oder
//!   ein **lokaler** Whisper-Server (Speaches, faster-whisper-server, LocalAI).
//!   Damit läuft die Erkennung auf Wunsch im eigenen Netz, ohne C++-Build im Editor.
//! - später optional eingebettetes Whisper (whisper.cpp) als weitere Implementierung.
//! - Ausgabe: Stimme des Betriebssystems oder Cloud-TTS (eigene Implementierungen
//!   von `TextToSpeech` im Editor, weil plattformabhängig).
//!
//! Echtzeit-Sprache (OpenAI Realtime, WebSocket) ist bewusst nicht Teil davon:
//! nur ein Anbieter, nur mit API-Schlüssel, schwächer bei langen Zeichenaufgaben.
//! Falls gewünscht, kommt sie als eigener Modus dazu, der Zeichenaufträge an
//! die Agentenschleife weitergibt.

use crate::config::{AiConfig, ProviderConfig, ProviderKind};
use crate::provider::{ErrorKind, LlmError};
use serde::{Deserialize, Serialize};

/// Mono-Aufnahme, Werte −1.0 … 1.0.
#[derive(Clone, Debug, Default)]
pub struct Audio {
    pub sample_rate: u32,
    pub samples: Vec<f32>,
}

impl Audio {
    pub fn seconds(&self) -> f32 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.samples.len() as f32 / self.sample_rate as f32
        }
    }

    /// Höchster Ausschlag (0 … 1). Nahe 0 = das Mikrofon liefert keinen Ton (stumm, falsches Gerät).
    pub fn peak(&self) -> f32 {
        self.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    }

    /// Wie viele Sekunden der Aufnahme deutlich lauter sind als das Grundrauschen, also
    /// wahrscheinlich Sprache enthalten. Fenster von 20 ms; Schwelle = 4x Grundrauschen
    /// (20-%-Quantil der Fenster), mindestens -42 dBFS.
    pub fn voiced_seconds(&self) -> f32 {
        if self.sample_rate == 0 {
            return 0.0;
        }
        let n = (self.sample_rate as usize / 50).max(1);
        let mut frames: Vec<f32> = self.samples.chunks(n).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
        if frames.is_empty() {
            return 0.0;
        }
        let above = {
            let mut sorted = frames.clone();
            sorted.sort_by(|a, b| a.total_cmp(b));
            (sorted[sorted.len() / 5] * 4.0).max(0.008)
        };
        frames.retain(|r| *r > above);
        frames.len() as f32 * n as f32 / self.sample_rate as f32
    }

    /// Schneidet Stille vorn und hinten ab (mit etwas Rand), damit die Erkennung nur Sprache
    /// bekommt. Ohne erkennbare Sprache bleibt die Aufnahme, wie sie ist.
    pub fn trimmed(&self) -> Audio {
        if self.sample_rate == 0 || self.samples.is_empty() {
            return self.clone();
        }
        let n = (self.sample_rate as usize / 50).max(1);
        let frames: Vec<f32> = self.samples.chunks(n).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
        let mut sorted = frames.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let above = (sorted[sorted.len() / 5] * 4.0).max(0.008);
        let (Some(first), Some(last)) = (frames.iter().position(|r| *r > above), frames.iter().rposition(|r| *r > above)) else {
            return self.clone();
        };
        let pad_before = self.sample_rate as usize * 3 / 10;
        let pad_after = self.sample_rate as usize / 2;
        let a = (first * n).saturating_sub(pad_before);
        let b = ((last + 1) * n + pad_after).min(self.samples.len());
        Audio { sample_rate: self.sample_rate, samples: self.samples[a..b].to_vec() }
    }

    /// 16-Bit-PCM-WAV, das alle Erkennungsdienste annehmen.
    pub fn to_wav(&self) -> Vec<u8> {
        let data_len = (self.samples.len() * 2) as u32;
        let mut b = Vec::with_capacity(44 + data_len as usize);
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data_len).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes()); // PCM
        b.extend_from_slice(&1u16.to_le_bytes()); // mono
        b.extend_from_slice(&self.sample_rate.to_le_bytes());
        b.extend_from_slice(&(self.sample_rate * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&data_len.to_le_bytes());
        for s in &self.samples {
            b.extend_from_slice(&((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes());
        }
        b
    }
}

pub trait SpeechToText: Send + Sync {
    /// `language` z. B. "de"; `hint` = Fachwörter, die die Erkennung bevorzugen soll.
    fn transcribe(&self, audio: &Audio, language: &str, hint: &str) -> Result<String, LlmError>;
}

pub trait TextToSpeech {
    fn speak(&self, text: &str) -> Result<(), String>;
    fn stop(&self);
}

/// Fachwörter für den Erkennungshinweis (Whisper `prompt`): verbessert
/// Schreibweise und Erkennung von Elektro-Begriffen deutlich.
pub const DOMAIN_VOCABULARY: &[&str] = &[
    "Schütz", "Hilfsschütz", "Motorschutzschalter", "Leitungsschutzschalter", "FI-Schutzschalter", "Klemmleiste", "Klemme", "Kennzeichen",
    "Querverweis", "Stromlaufplan", "Schaltschrank", "Klemmenplan", "Betriebsmittel", "Spule", "Schliesser", "Öffner", "Wechsler", "PE", "N", "L1", "L2",
    "L3", "-K1", "-Q1", "-F1", "-X1", "-M1", "SPS", "Frequenzumrichter", "Zeitrelais", "Blatt",
];

/// Wörter eines Textes für den Vergleich: klein, ohne Satzzeichen (führendes `-` bei
/// Kennzeichen wie `-K1` bleibt).
fn words(s: &str) -> Vec<String> {
    s.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '.' | ':' | '!' | '?' | '"' | '„' | '“' | '(' | ')'))
        .map(|w| w.trim_end_matches('-').to_lowercase())
        .filter(|w| !w.is_empty() && w != "-")
        .collect()
}

/// Ergebnis, das nicht aus der Aufnahme stammt: Whisper gibt bei Stille oder Rauschen gern den
/// Hinweistext (`prompt`) zurück oder typische Untertitel-Floskeln. Solche Ergebnisse gelten als
/// „nichts verstanden“.
pub fn is_hallucination(text: &str, hint: &str) -> bool {
    let low = text.trim().to_lowercase();
    if low.is_empty() {
        return false;
    }
    const PHRASES: &[&str] = &["untertitel", "amara.org", "vielen dank fürs zuschauen", "vielen dank für's zuschauen", "danke fürs zuschauen", "bis zum nächsten mal"];
    // Floskel nur, wenn sie fast den ganzen Text ausmacht (sonst ist es ein echter Satz, der sie enthält)
    if PHRASES.iter().any(|f| low.contains(f) && low.chars().count() <= f.chars().count() + 30) {
        return true;
    }
    // Hinweistext wiedergegeben: mindestens 4 Wörter der Fachwortliste in derselben Reihenfolge
    // hintereinander (ein echter Auftrag zählt Fachwörter nie in Listenreihenfolge auf)
    let (t, h) = (words(text), words(hint));
    let mut best = 0;
    for i in 0..t.len() {
        for j in 0..h.len() {
            let mut k = 0;
            while i + k < t.len() && j + k < h.len() && t[i + k] == h[j + k] {
                k += 1;
            }
            best = best.max(k);
        }
    }
    // wiedergegeben = lange Folge aus der Liste, die fast den ganzen Text ausmacht
    // ("PE, N, L1, L2 an die Klemmleiste -X1" ist ein echter Auftrag)
    best >= 4 && best * 10 >= t.len() * 8
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceConfig {
    pub enabled: bool,
    /// Anbieter-id (Adresse/Schlüssel aus der KI-Konfiguration) für die Erkennung
    pub stt_provider: String,
    pub stt_model: String,
    pub language: String,
    /// Antworten vorlesen
    pub speak_replies: bool,
    /// erkannten Text sofort senden statt ins Eingabefeld zu schreiben (gilt im Diktat, also ohne `conversation`)
    pub auto_send: bool,
    /// Gespräch: der Sprachmodus bleibt offen, Gesagtes wird gesendet, die Antwort gesprochen, danach hört er von selbst
    /// wieder zu (Ende des Satzes an der Sprechpause). Aus = Diktat: der Text geht ins Eingabefeld, zurück zum Verlauf.
    pub conversation: bool,
    /// eigene Fachwörter zusätzlich zu `DOMAIN_VOCABULARY`
    pub vocabulary: Vec<String>,
    /// Antworten mit einer KI-Stimme des Erkennungs-Anbieters sprechen (sonst Systemstimme)
    pub ai_voice: bool,
    /// Sprachausgabe-Modell, z. B. `gpt-4o-mini-tts`
    pub tts_model: String,
    /// Stimme, z. B. `coral`
    pub tts_voice: String,
    /// Sprechweise (nur Modelle, die Anweisungen verstehen, z. B. `gpt-4o-mini-tts`)
    pub tts_instructions: String,
    /// Klang der Ausgabe in der Oberfläche: `futur` (leichter Chorus, Glanz, kurzer Hall) oder leer = unverändert
    pub tts_fx: String,
    /// Gespräch in Echtzeit (OpenAI Realtime, Sprache zu Sprache wie ChatGPT Voice): hört, versteht und spricht in einem
    /// Modell, ohne die Kette Erkennung → Text → Stimme. Nur mit einem OpenAI-Anbieter; sonst gilt die Kette.
    pub realtime: bool,
    /// Modell des Echtzeit-Gesprächs, z. B. `gpt-realtime`
    pub realtime_model: String,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        VoiceConfig {
            enabled: false,
            stt_provider: String::new(),
            stt_model: "whisper-1".into(),
            language: "de".into(),
            speak_replies: false,
            auto_send: false,
            conversation: true,
            vocabulary: Vec::new(),
            ai_voice: true,
            tts_model: "gpt-4o-mini-tts".into(),
            tts_voice: DEFAULT_TTS_VOICE.into(),
            tts_instructions: DEFAULT_TTS_INSTRUCTIONS.into(),
            tts_fx: DEFAULT_TTS_FX.into(),
            realtime: true,
            realtime_model: DEFAULT_REALTIME_MODEL.into(),
        }
    }
}

/// Modell des Echtzeit-Gesprächs.
pub const DEFAULT_REALTIME_MODEL: &str = "gpt-realtime";
/// Echtzeit-Modelle zur Auswahl.
pub const REALTIME_MODELS: &[&str] = &["gpt-realtime", "gpt-realtime-mini"];
/// Stimmen, die das Echtzeit-Modell kennt (andere fallen auf `marin` zurück).
pub const REALTIME_VOICES: &[&str] = &["marin", "cedar", "shimmer", "coral", "sage", "alloy", "ash", "ballad", "echo", "verse"];

/// Stimmen der OpenAI-Sprachausgabe (für die Auswahl; ein kompatibler Server kann andere haben). Weibliche zuerst.
pub const TTS_VOICES: &[&str] = &["marin", "nova", "shimmer", "coral", "sage", "alloy", "cedar", "ash", "ballad", "echo", "fable", "onyx", "verse"];
/// Stimme des Profils „kloxy“: weiblich, klar, das natürlichste Modell der Reihe.
pub const DEFAULT_TTS_VOICE: &str = "marin";
/// Klang des Profils „kloxy“: leicht futuristisch (heller Schimmer, kurzer Raum; ohne starkes Schwanken).
pub const DEFAULT_TTS_FX: &str = "futur";
/// Sprachausgabe-Modelle zur Auswahl.
pub const TTS_MODELS: &[&str] = &["gpt-4o-mini-tts", "tts-1", "tts-1-hd"];
/// Abtastrate des PCM-Stroms von `/audio/speech` (`response_format: pcm`): 24 kHz, 16 Bit, mono.
pub const TTS_SAMPLE_RATE: u32 = 24_000;
/// Standard-Sprechweise (Profil „kloxy“): lebendig und warm wie ein Gespräch unter Kolleginnen, mit Gefühl.
pub const DEFAULT_TTS_INSTRUCTIONS: &str = "Du bist kloxy, eine KI-Assistentin aus der nahen Zukunft. \
Deine Stimme klingt klar, hell und präzise, leicht schwebend wie die KI an Bord eines Raumschiffs in einem Science-Fiction-Film, \
dabei lebendig, warm und mit echtem Gefühl: Betonung und Melodie wie im Gespräch, ein Lächeln bei guten Nachrichten, ruhig und zugewandt bei Problemen, nie monoton. \
Flüssiges, eher zügiges Tempo ohne abgehackte Pausen. Hochdeutsch mit leichter, angenehmer Schweizer Färbung. \
Betriebsmittelkennzeichen wie -K1 sprichst du als „K eins“, Klemmen wie X1:3 als „X eins, Klemme drei“.";
/// Sprechweisen früherer Fassungen (Profil „kloxy“ futuristisch, „Hologramm“, „lebendig“): werden zur aktuellen Vorgabe.
const OLD_PROFILE_INSTRUCTIONS: [&str; 3] = [
    "Du bist kloxy, eine junge, sympathische KI-Assistentin. Sprich lebendig, warm und natürlich wie im echten Gespräch mit einer Kollegin: mit Betonung, Melodie und Gefühl, hörbar freundlich, bei guten Nachrichten mit einem Lächeln in der Stimme, bei Problemen ruhig und mitfühlend. Flüssiges, eher zügiges Tempo ohne abgehackte Pausen. Hochdeutsch mit leichter, angenehmer Schweizer Färbung. Betriebsmittelkennzeichen wie -K1 sprichst du als „K eins“, Klemmen wie X1:3 als „X eins, Klemme drei“.",
    "Du bist kloxy, eine weibliche KI-Assistentin aus der nahen Zukunft. Stimme: klar, ruhig und präzise, mit einem leicht kühlen, schwebenden Klang wie der Bordcomputer eines Raumschiffs, dabei freundlich und menschlich. Tempo zügig und gleichmässig, deutliche Artikulation, Hochdeutsch ohne Dialekt, keine übertriebene Betonung, kleine Pausen zwischen Gedanken. Betriebsmittelkennzeichen wie -K1 sprichst du als „K eins“, Klemmen wie X1:3 als „X eins, Klemme drei“.",
    "Du bist kloxy, ein holografischer KI-Assistent in Frauenstimme. Stimme: kühl, glasklar, schwebend und deutlich synthetisch, sehr gleichmässige Tonhöhe fast ohne Melodie, ruhiges, exaktes Tempo, jede Silbe sauber artikuliert, leicht gehaucht, wie ein Bordcomputer aus einem Science-Fiction-Film, aber freundlich. Hochdeutsch. Betriebsmittelkennzeichen wie -K1 sprichst du als „K eins“, Klemmen wie X1:3 als „X eins, Klemme drei“.",
];
/// Sprechweise früherer Fassungen; steht sie unverändert in der Einstellung, gilt das neue Profil.
const LEGACY_TTS_INSTRUCTIONS: &str = "Sprich natürlich, freundlich und zügig wie ein erfahrener Elektroplaner im Gespräch mit einem Kollegen. Betriebsmittelkennzeichen wie -K1 sprichst du als „K eins“.";

impl VoiceConfig {
    /// Gespeicherte Einstellung einer früheren Fassung nachführen: hat der Nutzer Stimme und Sprechweise nie geändert
    /// (alte Vorgaben „coral“ und Elektroplaner-Text), gilt das Profil „kloxy“. Eigene Werte bleiben.
    pub fn migrate(&mut self) {
        if self.tts_instructions.trim() == LEGACY_TTS_INSTRUCTIONS {
            self.tts_instructions = DEFAULT_TTS_INSTRUCTIONS.into();
            if self.tts_voice == "coral" {
                self.tts_voice = DEFAULT_TTS_VOICE.into();
            }
        }
        // die futuristischen Profile klangen monoton und stockend: unverändert gewählt → lebendiges Profil, natürlicher Klang
        if OLD_PROFILE_INSTRUCTIONS.contains(&self.tts_instructions.trim()) {
            self.tts_instructions = DEFAULT_TTS_INSTRUCTIONS.into();
            self.tts_voice = DEFAULT_TTS_VOICE.into();
            self.tts_fx = DEFAULT_TTS_FX.into();
        }
        if self.realtime_model.trim().is_empty() {
            self.realtime_model = DEFAULT_REALTIME_MODEL.into();
        }
    }

    /// Stimme für das Echtzeit-Gespräch: die gewählte, wenn das Modell sie kennt, sonst `marin`.
    pub fn realtime_voice(&self) -> &str {
        let v = self.tts_voice.trim();
        if REALTIME_VOICES.contains(&v) {
            v
        } else {
            "marin"
        }
    }

    /// Echtzeit-Zugang: nur ein eingeschalteter OpenAI-Anbieter mit Schlüssel (kompatible Server können das nicht).
    pub fn resolve_realtime(&self, ai: &AiConfig, key_of: &dyn Fn(&ProviderConfig) -> Option<String>) -> Result<EndpointRealtime, String> {
        let (base, key) = self.endpoint(ai, key_of)?;
        let p = ai.provider(&self.stt_provider).expect("endpoint prüft den Anbieter");
        if p.kind != ProviderKind::OpenAi {
            return Err(format!("Das Echtzeit-Gespräch gibt es nur mit OpenAI („{}“ ist kein OpenAI-Zugang).", p.name));
        }
        if key.is_empty() {
            return Err(format!("Kein API-Schlüssel für „{}“.", p.name));
        }
        let model = if self.realtime_model.trim().is_empty() { DEFAULT_REALTIME_MODEL } else { self.realtime_model.trim() };
        Ok(EndpointRealtime { base, key, model: model.into() })
    }

    pub fn hint(&self) -> String {
        DOMAIN_VOCABULARY.iter().copied().chain(self.vocabulary.iter().map(|s| s.as_str())).collect::<Vec<_>>().join(", ")
    }

    /// Anbieter, die Sprache erkennen können: OpenAI und OpenAI-kompatible (Groq, lokaler Whisper-Server …).
    /// Anthropic bietet keine Spracherkennung.
    pub fn stt_providers(ai: &AiConfig) -> Vec<&ProviderConfig> {
        ai.providers.iter().filter(|p| p.kind != ProviderKind::Anthropic).collect()
    }

    /// Erkennungs-Client aus der Konfiguration: Adresse und Schlüssel des gewählten Anbieters.
    /// `key_of` liefert den Schlüssel (im Editor: `secrets::key_for`); ein lokaler Server braucht keinen.
    /// Fehlertexte sind für die Anzeige gedacht.
    pub fn resolve(&self, ai: &AiConfig, key_of: &dyn Fn(&ProviderConfig) -> Option<String>) -> Result<EndpointStt, String> {
        let (base, key) = self.endpoint(ai, key_of)?;
        let model = self.stt_model.trim();
        if model.is_empty() {
            return Err("Kein Erkennungsmodell eingetragen (z. B. whisper-1). Einstellungen › KI › Sprache.".into());
        }
        Ok(EndpointStt { base, key, model: model.to_string() })
    }

    /// Sprachausgabe über denselben Anbieter wie die Erkennung.
    pub fn resolve_tts(&self, ai: &AiConfig, key_of: &dyn Fn(&ProviderConfig) -> Option<String>) -> Result<EndpointTts, String> {
        let (base, key) = self.endpoint(ai, key_of)?;
        let model = self.tts_model.trim();
        let voice = self.tts_voice.trim();
        if model.is_empty() || voice.is_empty() {
            return Err("Für die KI-Stimme fehlt Modell oder Stimme. Einstellungen › KI › Sprache.".into());
        }
        Ok(EndpointTts { base, key, model: model.into(), voice: voice.into(), instructions: self.tts_instructions.trim().into() })
    }

    /// Adresse und Schlüssel des Sprach-Anbieters, mit Fehlertexten für die Anzeige.
    fn endpoint(&self, ai: &AiConfig, key_of: &dyn Fn(&ProviderConfig) -> Option<String>) -> Result<(String, String), String> {
        if self.stt_provider.trim().is_empty() {
            return Err("Kein Anbieter für die Spracherkennung gewählt. Einstellungen › KI › Sprache.".into());
        }
        let Some(p) = ai.provider(&self.stt_provider) else {
            return Err("Der Anbieter für die Spracherkennung wurde gelöscht. Einstellungen › KI › Sprache.".into());
        };
        if p.kind == ProviderKind::Anthropic {
            return Err(format!("„{}“ kann keine Sprache erkennen. Für die Erkennung einen OpenAI- oder kompatiblen Anbieter wählen.", p.name));
        }
        if !p.enabled {
            return Err(format!("Der Anbieter „{}“ ist ausgeschaltet.", p.name));
        }
        let key = key_of(p).unwrap_or_default();
        if key.is_empty() && p.kind.key_required() {
            return Err(format!("Kein API-Schlüssel für „{}“. Einstellungen › KI › Zugang.", p.name));
        }
        Ok((p.base_url(), key))
    }
}

/// Echtzeit-Gespräch über WebRTC (OpenAI Realtime). Die Oberfläche baut die Verbindung (Mikrofon, Lautsprecher,
/// Datenkanal) und schickt ihr Angebot (SDP); hier geht es mit dem Schlüssel an `/realtime/calls`, die Antwort (SDP)
/// geht zurück. So verlässt der Schlüssel den Kern nie.
pub struct EndpointRealtime {
    pub base: String,
    pub key: String,
    pub model: String,
}

impl std::fmt::Debug for EndpointRealtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // ohne Schlüssel
        f.debug_struct("EndpointRealtime").field("base", &self.base).field("model", &self.model).finish()
    }
}

const RT_BOUNDARY: &str = "----kloxy-realtime-5b21e0";

impl EndpointRealtime {
    /// Verbindung aushandeln: Angebot (SDP) und Sitzung (Anweisung, Stimme, Werkzeuge) → Antwort (SDP).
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

/// Erkennung über einen `/audio/transcriptions`-Endpunkt (OpenAI-Format).
pub struct EndpointStt {
    /// API-Basis bis und mit `/v1`
    pub base: String,
    /// leer = ohne Anmeldung (lokaler Server)
    pub key: String,
    pub model: String,
}

/// Debug zeigt den Schlüssel nie.
impl std::fmt::Debug for EndpointStt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EndpointStt").field("base", &self.base).field("key", &if self.key.is_empty() { "(keiner)" } else { "(gesetzt)" }).field("model", &self.model).finish()
    }
}

/// Sprachausgabe über einen `/audio/speech`-Endpunkt (OpenAI-Format) als PCM-Strom.
pub struct EndpointTts {
    pub base: String,
    pub key: String,
    pub model: String,
    pub voice: String,
    pub instructions: String,
}

impl std::fmt::Debug for EndpointTts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EndpointTts").field("base", &self.base).field("key", &if self.key.is_empty() { "(keiner)" } else { "(gesetzt)" }).field("model", &self.model).field("voice", &self.voice).finish()
    }
}

impl EndpointTts {
    /// Anfrage für einen Textabschnitt. Anweisungen nur für Modelle, die sie verstehen.
    pub fn body(&self, text: &str) -> serde_json::Value {
        let mut b = serde_json::json!({"model": self.model, "voice": self.voice, "input": text, "response_format": "pcm"});
        if !self.instructions.is_empty() && self.model.starts_with("gpt-") {
            b["instructions"] = self.instructions.clone().into();
        }
        b
    }

    /// Spricht `text`: `on_samples` bekommt die Samples (mono, `TTS_SAMPLE_RATE`, -1 … 1), sobald
    /// sie ankommen. `false` aus `on_samples` bricht ab (unterbrochen).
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

/// 16-Bit-PCM (little endian) aus Byte-Stücken beliebiger Länge.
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

const BOUNDARY: &str = "----schemagpt-audio-7f3a9c";

/// multipart/form-data für die Transkription.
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

#[cfg(test)]
mod tests {

    #[test]
    fn trimming_keeps_speech_with_a_margin() {
        let rate = 16_000usize;
        let mut s = vec![0.0f32; rate * 3];
        for (i, x) in s.iter_mut().enumerate().skip(rate).take(rate / 2) {
            *x = (i as f32 / rate as f32 * 220.0 * std::f32::consts::TAU).sin() * 0.2;
        }
        let a = Audio { sample_rate: rate as u32, samples: s };
        let t = a.trimmed();
        // 0,5 s Ton + 0,3 s davor + 0,5 s danach (auf 20-ms-Fenster gerundet)
        assert!((1.25..=1.36).contains(&t.seconds()), "{}", t.seconds());
        let silent = Audio { sample_rate: 16_000, samples: vec![0.0; 16_000] };
        assert_eq!(silent.trimmed().samples.len(), 16_000);
    }

    #[test]
    fn pcm_is_decoded_across_odd_chunk_borders() {
        let samples: [i16; 4] = [0, 16384, -16384, i16::MAX];
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut d = PcmDecoder::default();
        let mut out = Vec::new();
        for chunk in [&bytes[..1], &bytes[1..4], &bytes[4..5], &bytes[5..]] {
            d.push(chunk, &mut out);
        }
        assert_eq!(out.len(), 4);
        assert!((out[1] - 0.5).abs() < 1e-6 && (out[2] + 0.5).abs() < 1e-6 && out[3] > 0.999);
    }

    #[test]
    fn tts_request_and_resolution() {
        let mut ai = AiConfig::default();
        let id = ai.add(ProviderKind::OpenAi);
        let v = VoiceConfig { enabled: true, stt_provider: id, ..VoiceConfig::default() };
        let t = v.resolve_tts(&ai, &|_| Some("sk-test".into())).unwrap();
        assert_eq!((t.model.as_str(), t.voice.as_str()), ("gpt-4o-mini-tts", "marin"));
        assert!(!format!("{t:?}").contains("sk-test"));
        let b = t.body("Hallo");
        assert_eq!(b["response_format"], "pcm");
        assert_eq!(b["input"], "Hallo");
        assert!(b["instructions"].as_str().unwrap().contains("K eins"));
        let old = EndpointTts { model: "tts-1".into(), ..t };
        assert!(old.body("x").get("instructions").is_none());
        assert!(v.resolve_tts(&ai, &|_| None).unwrap_err().contains("Schlüssel"));
        // alte Einstellungen ohne die neuen Felder: KI-Stimme ist an
        let o: VoiceConfig = serde_json::from_str(r#"{"enabled": true}"#).unwrap();
        assert!(o.ai_voice && o.tts_voice == "marin" && o.tts_fx == "futur");
        // Gespräch und Echtzeit sind auch für alte Einstellungen an
        assert!(o.conversation && o.realtime && o.realtime_model == DEFAULT_REALTIME_MODEL);
    }

    #[test]
    fn untouched_old_voice_settings_get_the_kloxy_profile() {
        // gespeichert von einer früheren Fassung: alte Vorgaben, ohne `tts_fx`
        let mut old: VoiceConfig = serde_json::from_str(&format!(r#"{{"enabled": true, "tts_voice": "coral", "tts_instructions": "{LEGACY_TTS_INSTRUCTIONS}"}}"#)).unwrap();
        old.migrate();
        assert_eq!((old.tts_voice.as_str(), old.tts_fx.as_str()), ("marin", "futur"));
        assert_eq!(old.tts_instructions, DEFAULT_TTS_INSTRUCTIONS);
        // die futuristischen Profile (monoton) werden lebendig, mit natürlichem Klang
        for (i, fx) in OLD_PROFILE_INSTRUCTIONS.iter().zip(["", "futur", "holo"]) {
            let mut f = VoiceConfig { tts_voice: "shimmer".into(), tts_instructions: (*i).into(), tts_fx: fx.into(), ..VoiceConfig::default() };
            f.migrate();
            assert_eq!((f.tts_voice.as_str(), f.tts_fx.as_str(), f.tts_instructions.as_str()), ("marin", "futur", DEFAULT_TTS_INSTRUCTIONS));
        }
        // eigene Stimme bleibt, nur die alte Sprechweise wird ersetzt
        let mut own_voice = VoiceConfig { tts_voice: "nova".into(), tts_instructions: LEGACY_TTS_INSTRUCTIONS.into(), ..VoiceConfig::default() };
        own_voice.migrate();
        assert_eq!(own_voice.tts_voice, "nova");
        assert_eq!(own_voice.tts_instructions, DEFAULT_TTS_INSTRUCTIONS);
        // eigene Sprechweise bleibt ganz
        let mut own = VoiceConfig { tts_voice: "coral".into(), tts_instructions: "Sprich langsam.".into(), tts_fx: String::new(), ..VoiceConfig::default() };
        own.migrate();
        assert_eq!((own.tts_voice.as_str(), own.tts_instructions.as_str(), own.tts_fx.as_str()), ("coral", "Sprich langsam.", ""));
    }

    #[test]
    fn tts_streams_samples_from_the_endpoint() {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/v1", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            let head_end = loop {
                let n = c.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
                if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    break i + 4;
                }
            };
            let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
            let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap())).unwrap_or(0);
            while buf.len() < head_end + len {
                let n = c.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
            }
            let pcm: Vec<u8> = (0..2400i16).flat_map(|i| (i * 10).to_le_bytes()).collect();
            let reply = format!("HTTP/1.1 200 OK\r\nContent-Type: audio/pcm\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", pcm.len());
            c.write_all(reply.as_bytes()).unwrap();
            c.write_all(&pcm).unwrap();
            head
        });
        let t = EndpointTts { base, key: "k".into(), model: "gpt-4o-mini-tts".into(), voice: "coral".into(), instructions: String::new() };
        let mut got = 0usize;
        t.stream_pcm("Hallo", &mut |s| {
            got += s.len();
            true
        })
        .unwrap();
        assert_eq!(got, 2400);
        let head = h.join().unwrap();
        assert!(head.starts_with("POST /v1/audio/speech") && head.contains("Bearer k"), "{head}");
    }

    #[test]
    fn echoed_vocabulary_and_subtitle_phrases_are_hallucinations() {
        let hint = VoiceConfig::default().hint();
        // genau das, was bei Stille zurückkam
        assert!(is_hallucination("Schütz, Hilfsschütz, Motorschutzschalter, Leitungsschutzschalter, FI-Schutzschalter, Klemmleiste, Klemme, Kennzeichen, Querverweis", &hint));
        assert!(is_hallucination(&hint, &hint));
        assert!(is_hallucination("Klemmleiste, Klemme, Kennzeichen, Querverweis.", &hint));
        assert!(is_hallucination("Untertitel im Auftrag des ZDF, 2020", &hint));
        assert!(is_hallucination("Vielen Dank fürs Zuschauen!", &hint));
        // echte Aufträge mit vielen Fachwörtern bleiben
        assert!(!is_hallucination("Zeichne einen Motorabgang mit Schütz -K1 und Motorschutzschalter -Q1 an Klemme -X1.", &hint));
        assert!(!is_hallucination("Schütz -K1 Spule an PE und N", &hint));
        assert!(!is_hallucination("L1 L2 L3 auf die Klemmleiste", &hint));
        assert!(!is_hallucination("PE, N, L1, L2 an die Klemmleiste -X1 und dann das Schütz -K1", &hint));
        assert!(!is_hallucination("Setze den Untertitel im Schriftfeld auf Steuerung Förderband Halle zwei", &hint));
        assert!(is_hallucination("-K1, -Q1, -F1, -X1, -M1", &hint));
        assert!(!is_hallucination("", &hint));
    }

    #[test]
    fn silence_and_noise_have_no_voiced_seconds_speech_has() {
        let rate = 16_000u32;
        let silence = Audio { sample_rate: rate, samples: vec![0.0; rate as usize * 2] };
        assert_eq!(silence.voiced_seconds(), 0.0);
        assert_eq!(silence.peak(), 0.0);
        // leises Rauschen (etwa -50 dBFS) ohne Sprache
        let noise: Vec<f32> = (0..rate * 2).map(|i| (((i * 7919) % 2000) as f32 / 1000.0 - 1.0) * 0.005).collect();
        let a = Audio { sample_rate: rate, samples: noise.clone() };
        assert!(a.voiced_seconds() < 0.05, "{}", a.voiced_seconds());
        // dasselbe Rauschen mit 1 s Ton (-20 dBFS) in der Mitte
        let mut s = noise;
        for (i, x) in s.iter_mut().enumerate().skip(rate as usize / 2).take(rate as usize) {
            *x += (i as f32 / rate as f32 * 220.0 * std::f32::consts::TAU).sin() * 0.14;
        }
        let v = Audio { sample_rate: rate, samples: s }.voiced_seconds();
        assert!((0.9..=1.1).contains(&v), "{v}");
    }
    use super::*;

    #[test]
    fn wav_header_and_multipart() {
        let a = Audio { sample_rate: 16000, samples: vec![0.0, 0.5, -1.0, 1.0] };
        let w = a.to_wav();
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(w.len(), 44 + 8);
        assert_eq!(i16::from_le_bytes([w[46], w[47]]), (0.5 * i16::MAX as f32) as i16);
        let m = String::from_utf8_lossy(&multipart(&w, "whisper-1", "de", "Schütz")).to_string();
        assert!(m.contains("name=\"model\"\r\n\r\nwhisper-1"));
        assert!(m.contains("name=\"prompt\"\r\n\r\nSchütz"));
        assert!(m.ends_with(&format!("--{BOUNDARY}--\r\n")));
        assert!(VoiceConfig::default().hint().starts_with("Schütz"));
    }

    fn ai_with(kind: ProviderKind, url: &str) -> (AiConfig, String) {
        let mut c = AiConfig::default();
        let id = c.add(kind);
        c.providers.iter_mut().find(|p| p.id == id).unwrap().base_url = url.into();
        (c, id)
    }

    #[test]
    fn resolve_picks_address_key_and_model_of_the_chosen_provider() {
        let (ai, id) = ai_with(ProviderKind::OpenAi, "https://api.openai.com/v1/");
        let v = VoiceConfig { enabled: true, stt_provider: id.clone(), stt_model: " whisper-1 ".into(), ..Default::default() };
        let stt = v.resolve(&ai, &|p| (p.id == id).then(|| "sk-test".to_string())).unwrap();
        assert_eq!((stt.base.as_str(), stt.key.as_str(), stt.model.as_str()), ("https://api.openai.com/v1", "sk-test", "whisper-1"));
        // Standardadresse des Typs, wenn keine eingetragen ist
        let (ai2, id2) = ai_with(ProviderKind::OpenAi, "");
        let v2 = VoiceConfig { stt_provider: id2, ..Default::default() };
        assert_eq!(v2.resolve(&ai2, &|_| Some("k".into())).unwrap().base, "https://api.openai.com/v1");
    }

    #[test]
    fn resolve_explains_what_is_missing() {
        let (ai, id) = ai_with(ProviderKind::OpenAi, "");
        let none = |_: &ProviderConfig| None;
        let base = VoiceConfig { stt_provider: id.clone(), ..Default::default() };
        assert!(VoiceConfig::default().resolve(&ai, &none).unwrap_err().contains("Kein Anbieter"));
        assert!(VoiceConfig { stt_provider: "weg".into(), ..base.clone() }.resolve(&ai, &none).unwrap_err().contains("gelöscht"));
        assert!(VoiceConfig { stt_provider: "anthropic".into(), ..base.clone() }.resolve(&ai, &none).unwrap_err().contains("kann keine Sprache"));
        assert!(VoiceConfig { stt_model: "  ".into(), ..base.clone() }.resolve(&ai, &|_| Some("k".into())).unwrap_err().contains("Erkennungsmodell"));
        assert!(base.resolve(&ai, &none).unwrap_err().contains("API-Schlüssel"));
        let mut off = ai.clone();
        off.providers.iter_mut().find(|p| p.id == id).unwrap().enabled = false;
        assert!(base.resolve(&off, &|_| Some("k".into())).unwrap_err().contains("ausgeschaltet"));
        // lokaler Server: ohne Schlüssel in Ordnung
        let (loc, lid) = ai_with(ProviderKind::OpenAiCompatible, "http://localhost:8000/v1");
        let v = VoiceConfig { stt_provider: lid, ..Default::default() };
        let stt = v.resolve(&loc, &none).unwrap();
        assert_eq!((stt.base.as_str(), stt.key.as_str()), ("http://localhost:8000/v1", ""));
    }

    #[test]
    fn only_openai_style_providers_can_listen_and_old_settings_load() {
        let mut ai = AiConfig::default();
        assert!(VoiceConfig::stt_providers(&ai).is_empty());
        ai.add(ProviderKind::OpenAi);
        ai.add(ProviderKind::OpenAiCompatible);
        assert_eq!(VoiceConfig::stt_providers(&ai).len(), 2);
        // Stand ohne Sprachfelder (vor Phase 2) und ohne `auto_send`
        let old: AiConfig = serde_json::from_str(r#"{"providers": [], "default_provider": ""}"#).unwrap();
        assert_eq!(old.voice, VoiceConfig::default());
        let v: VoiceConfig = serde_json::from_str(r#"{"enabled": true, "stt_provider": "openai"}"#).unwrap();
        assert!(v.enabled && !v.auto_send && v.language == "de" && v.stt_model == "whisper-1");
    }

    /// Kleiner HTTP-Server: nimmt eine Anfrage an, gibt Kopf und Körper zurück und antwortet mit `status`/`json`.
    #[test]
    fn realtime_needs_openai_and_posts_offer_and_session() {
        use std::io::{Read, Write};
        let (mut ai, id) = ai_with(ProviderKind::OpenAiCompatible, "http://127.0.0.1:9/v1");
        let v = VoiceConfig { enabled: true, stt_provider: id.clone(), tts_voice: "nova".into(), ..VoiceConfig::default() };
        assert!(v.resolve_realtime(&ai, &|_| Some("sk".into())).unwrap_err().contains("nur mit OpenAI"));
        assert_eq!(v.realtime_voice(), "marin");
        // OpenAI: Angebot und Sitzung als multipart, Antwort ist die SDP
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/v1", l.local_addr().unwrap());
        ai.providers.iter_mut().find(|p| p.id == id).unwrap().kind = ProviderKind::OpenAi;
        ai.providers.iter_mut().find(|p| p.id == id).unwrap().base_url = base;
        let ep = v.resolve_realtime(&ai, &|_| Some("sk-rt".into())).unwrap();
        assert!(!format!("{ep:?}").contains("sk-rt"));
        let h = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = vec![0u8; 65536];
            let mut got = Vec::new();
            s.set_read_timeout(Some(std::time::Duration::from_millis(500))).unwrap();
            while let Ok(n) = s.read(&mut buf) {
                if n == 0 {
                    break;
                }
                got.extend_from_slice(&buf[..n]);
                if String::from_utf8_lossy(&got).contains("realtime-5b21e0--") {
                    break;
                }
            }
            let body = "v=0\r\no=- 1 1 IN IP4 0.0.0.0\r\n";
            write!(s, "HTTP/1.1 201 Created\r\nContent-Type: application/sdp\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            String::from_utf8_lossy(&got).to_string()
        });
        let answer = ep.call("v=0 offer", &serde_json::json!({ "instructions": "Hallo" })).unwrap();
        assert!(answer.starts_with("v=0"));
        let req = h.join().unwrap();
        assert!(req.starts_with("POST /v1/realtime/calls"));
        assert!(req.contains("Bearer sk-rt"));
        assert!(req.contains("name=\"sdp\"") && req.contains("v=0 offer"));
        assert!(req.contains("\"model\":\"gpt-realtime\"") && req.contains("\"type\":\"realtime\""));
    }

    fn mock_server(status: u16, json: &'static str) -> (String, std::thread::JoinHandle<(String, Vec<u8>)>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/v1", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            let head_end = loop {
                let n = c.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
                if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    break i + 4;
                }
            };
            let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
            let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap())).unwrap_or(0);
            while buf.len() < head_end + len {
                let n = c.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
            }
            let reply = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}", json.len());
            c.write_all(reply.as_bytes()).unwrap();
            (head, buf[head_end..].to_vec())
        });
        (base, h)
    }

    fn one_second() -> Audio {
        Audio { sample_rate: 16000, samples: (0..16000).map(|i| ((i as f32) * 0.05).sin() * 0.3).collect() }
    }

    #[test]
    fn endpoint_stt_posts_multipart_with_key_and_reads_text() {
        let (base, srv) = mock_server(200, r#"{"text": "  Setze ein Schütz auf Blatt drei.  "}"#);
        let stt = EndpointStt { base, key: "sk-geheim".into(), model: "whisper-1".into() };
        let text = stt.transcribe(&one_second(), "de", "Schütz, Klemmleiste").unwrap();
        assert_eq!(text, "Setze ein Schütz auf Blatt drei.");
        let (head, body) = srv.join().unwrap();
        assert!(head.starts_with("POST /v1/audio/transcriptions "), "{head}");
        assert!(head.to_ascii_lowercase().contains("authorization: bearer sk-geheim"));
        assert!(head.to_ascii_lowercase().contains("multipart/form-data; boundary="));
        let b = String::from_utf8_lossy(&body).to_string();
        assert!(b.contains("name=\"model\"\r\n\r\nwhisper-1") && b.contains("name=\"language\"\r\n\r\nde") && b.contains("name=\"prompt\"\r\n\r\nSchütz, Klemmleiste"));
        assert!(b.contains("filename=\"aufnahme.wav\"") && b.contains("RIFF"));
    }

    #[test]
    fn endpoint_stt_without_key_sends_no_authorization_and_reports_http_errors() {
        let (base, srv) = mock_server(401, r#"{"error": {"message": "Incorrect API key provided"}}"#);
        let stt = EndpointStt { base, key: String::new(), model: "whisper-1".into() };
        let e = stt.transcribe(&one_second(), "", "").unwrap_err();
        assert_eq!((e.kind, e.status), (ErrorKind::Auth, 401));
        assert!(e.to_string().contains("Incorrect API key"));
        let (head, body) = srv.join().unwrap();
        assert!(!head.to_ascii_lowercase().contains("authorization"));
        // leere Sprache und leerer Hinweis werden gar nicht erst gesendet
        let b = String::from_utf8_lossy(&body);
        assert!(!b.contains("name=\"language\"") && !b.contains("name=\"prompt\""));
    }

    #[test]
    fn endpoint_stt_skips_short_audio_and_names_unreachable_server() {
        // unter 0,3 s: kein Netzverkehr, leerer Text
        let stt = EndpointStt { base: "http://127.0.0.1:9/v1".into(), key: String::new(), model: "m".into() };
        assert_eq!(stt.transcribe(&Audio { sample_rate: 16000, samples: vec![0.0; 1000] }, "de", "").unwrap(), "");
        // Port ohne Server
        let e = stt.transcribe(&one_second(), "de", "").unwrap_err();
        assert_eq!(e.kind, ErrorKind::Network);
        // Antwort ohne Text
        let (base, srv) = mock_server(200, r#"{"foo": 1}"#);
        let e = EndpointStt { base, key: String::new(), model: "m".into() }.transcribe(&one_second(), "de", "").unwrap_err();
        assert_eq!(e.kind, ErrorKind::Parse);
        srv.join().unwrap();
    }
}
