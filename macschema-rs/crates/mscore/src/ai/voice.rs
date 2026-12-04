//! Sprache im Kern: die Rechnung hinter Mikrofon und Sprachausgabe, Einstellung und Aufträge für Erkennung und Stimme.
//! Das Gerät selbst (Mikrofon über `cpal`) liegt in der Tauri-Hülle; hier steht, was ohne Gerät testbar ist.
//!
//! - Aufnahme: Mono-Mischung, Umrechnung auf 16 kHz, Pegel (aus `msedit/voice/capture.rs`).
//! - Erkennung: `SttJob` prüft die Aufnahme (zu kurz, stumm, keine Sprache) und schickt sie erst dann an den Anbieter.
//!   Er blockiert, läuft also nie auf dem Kern-Thread (`Workspace::voice_stt_job` liefert ihn zum Mitnehmen).
//! - Ausgabe: `speakable`/`speech_chunks` machen aus der Antwort kurze Sprechabschnitte (aus `msedit/voice/speech.rs`);
//!   `TtsJob` holt einen Abschnitt als WAV von der KI-Stimme. Die Systemstimme spricht die Oberfläche selbst.
//! - Einstellung: `%APPDATA%\SchemaGPT\sprache.json` (die alte `app.ron` bleibt unberührt, E9).

use crate::workspace::Workspace;
pub use msai::voice::{Audio, VoiceConfig};
use msai::voice::{EndpointStt, EndpointTts, SpeechToText, DEFAULT_TTS_INSTRUCTIONS, TTS_MODELS, TTS_SAMPLE_RATE, TTS_VOICES};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Abtastrate für die Erkennung (Whisper arbeitet intern mit 16 kHz).
pub const TARGET_RATE: u32 = 16_000;
/// Längste Aufnahme in Sekunden; danach endet sie von selbst.
pub const MAX_SECONDS: f32 = 60.0;
/// Aufnahmen unter dieser Dauer gelten als versehentlicher Tastendruck.
pub const MIN_SECONDS: f32 = 0.35;
/// So viel hörbare Sprache muss in der Aufnahme sein, sonst geht sie nicht zur Erkennung.
pub const MIN_VOICED_SECONDS: f32 = 0.25;
/// Längster vorgelesener Text (Zeichen); lange Antworten liest man lieber im Chat.
pub const MAX_SPEECH_CHARS: usize = 900;

// ------------------------------------------------------------------ Aufnahme (reine Rechnung)

/// Mischt interleaved Frames zu Mono (Mittelwert der Kanäle) und hängt sie an `out` an.
pub fn downmix_into(data: &[f32], channels: usize, out: &mut Vec<f32>) {
    let ch = channels.max(1);
    if ch == 1 {
        out.extend_from_slice(data);
        return;
    }
    out.extend(data.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32));
}

/// Rechnet von `from` Hz auf `to` Hz um. Beim Verkleinern wird über das jeweilige Quellfenster gemittelt
/// (Kastenfilter gegen Aliasing, für Sprache ausreichend), beim Vergrössern linear interpoliert.
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == 0 || to == 0 || input.is_empty() {
        return Vec::new();
    }
    if from == to {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let n_out = ((input.len() as f64) / ratio).round() as usize;
    let mut out = Vec::with_capacity(n_out);
    if ratio > 1.0 {
        for i in 0..n_out {
            let a = i as f64 * ratio;
            let b = (a + ratio).min(input.len() as f64);
            let (ia, ib) = (a.floor() as usize, (b.ceil() as usize).min(input.len()));
            let mut sum = 0.0f64;
            let mut wsum = 0.0f64;
            for (k, v) in input.iter().enumerate().take(ib).skip(ia) {
                let w = ((k as f64 + 1.0).min(b) - (k as f64).max(a)).max(0.0);
                sum += *v as f64 * w;
                wsum += w;
            }
            out.push(if wsum > 0.0 { (sum / wsum) as f32 } else { 0.0 });
        }
    } else {
        for i in 0..n_out {
            let p = i as f64 * ratio;
            let k = p.floor() as usize;
            let f = (p - k as f64) as f32;
            let a = input[k.min(input.len() - 1)];
            let b = input[(k + 1).min(input.len() - 1)];
            out.push(a + (b - a) * f);
        }
    }
    out
}

/// Effektivwert eines Blocks (0 … 1).
pub fn rms(block: &[f32]) -> f32 {
    if block.is_empty() {
        return 0.0;
    }
    (block.iter().map(|v| v * v).sum::<f32>() / block.len() as f32).sqrt()
}

/// Pegel für die Anzeige: dB-Skala, −50 dB … 0 dB → 0 … 1 (leise Sprache bleibt sichtbar).
pub fn level_unit(rms: f32) -> f32 {
    if rms <= 1e-5 {
        return 0.0;
    }
    ((20.0 * rms.log10() + 50.0) / 50.0).clamp(0.0, 1.0)
}

/// Meldung, wenn eine Aufnahme nichts Brauchbares enthält (dann wird nichts verschickt).
pub fn recording_problem(audio: &Audio) -> Option<&'static str> {
    if audio.seconds() < MIN_SECONDS {
        Some("Zu kurz. Taste gedrückt halten, während du sprichst.")
    } else if audio.peak() < 0.001 {
        Some("Vom Mikrofon kommt kein Ton. Stumm geschaltet oder falsches Gerät? (Windows: Einstellungen > System > Ton > Eingabe)")
    } else if audio.voiced_seconds() < MIN_VOICED_SECONDS {
        Some("Keine Sprache gehört. Taste gedrückt halten und dabei sprechen.")
    } else {
        None
    }
}

// ------------------------------------------------------------------ Text für die Ausgabe

/// Abkürzungen, nach deren Punkt kein Satz endet.
const ABBREVIATIONS: &[&str] = &["z", "b", "d", "h", "u", "a", "s", "v", "nr", "ca", "bzw", "evtl", "inkl", "usw", "vgl", "max", "min", "zb", "dh", "ggf", "etc", "bl", "abb", "kap"];

/// Teilt gesäuberten Text in Abschnitte für die Sprachausgabe: der erste Satz allein (schneller Beginn),
/// danach Sätze zusammengefasst bis etwa `rest` Zeichen.
pub fn speech_chunks(text: &str, rest: usize) -> Vec<String> {
    let mut sentences: Vec<String> = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        cur.push(c);
        let end = matches!(c, '.' | '!' | '?' | ';' | ':');
        let next_space = chars.get(i + 1).is_none_or(|n| n.is_whitespace());
        if end && next_space {
            // Zahl mit Punkt ("Blatt 3.") ist ein Satzende, "z. B." nicht
            let word: String = cur.trim_end_matches(['.', '!', '?', ';', ':']).rsplit(|ch: char| !ch.is_alphanumeric()).next().unwrap_or("").to_lowercase();
            if c == '.' && ABBREVIATIONS.contains(&word.as_str()) {
                continue;
            }
            if !cur.trim().is_empty() {
                sentences.push(cur.trim().to_string());
            }
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        sentences.push(cur.trim().to_string());
    }
    let mut out: Vec<String> = Vec::new();
    for s in sentences {
        let n = out.len();
        let len = out.last().map(|l| l.chars().count()).unwrap_or(0) + s.chars().count();
        let join = match n {
            0 => false,
            1 => out[0].chars().count() < 40 && len < 120,
            _ => len < rest,
        };
        if join {
            let last = out.last_mut().expect("n > 0");
            last.push(' ');
            last.push_str(&s);
        } else {
            out.push(s);
        }
    }
    out
}

/// Text für die Ausgabe: Markdown- und Codezeichen weg, Leerraum geglättet, auf `MAX_SPEECH_CHARS` gekürzt.
pub fn speakable(text: &str) -> String {
    let mut s = String::with_capacity(text.len());
    let mut in_code = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || l.is_empty() {
            if !s.ends_with(' ') && !s.is_empty() {
                s.push(' ');
            }
            continue;
        }
        let l = l.trim_start_matches(['#', '>', '-', '*', ' ']);
        for c in l.chars() {
            if !matches!(c, '*' | '_' | '`' | '#') {
                s.push(c);
            }
        }
        s.push(' ');
    }
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    cut_at_sentence(&s, MAX_SPEECH_CHARS)
}

fn cut_at_sentence(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let head: String = s.chars().take(max).collect();
    match head.rfind(['.', '!', '?']) {
        Some(i) if i > max / 3 => head[..=i].to_string(),
        _ => head.trim_end().to_string(),
    }
}

/// Die Abschnitte, in denen eine Antwort gesprochen wird.
pub fn voice_chunks(text: &str) -> Vec<String> {
    speech_chunks(&speakable(text), 220)
}

// ------------------------------------------------------------------ Aufträge für Erkennung und Stimme

/// Eine Erkennung zum Mitnehmen in einen Hintergrund-Thread (blockiert im Netz).
pub struct SttJob {
    pub stt: EndpointStt,
    pub language: String,
    pub hint: String,
}

impl SttJob {
    /// Aufnahme prüfen, Stille abschneiden, erkennen. Fehler und „nichts verstanden“ sind fertige deutsche Sätze.
    pub fn run(&self, audio: Audio) -> Result<String, String> {
        if let Some(m) = recording_problem(&audio) {
            return Err(m.into());
        }
        let text = self.stt.transcribe(&audio.trimmed(), &self.language, &self.hint).map_err(|e| format!("Spracherkennung: {e}"))?;
        let text = text.trim().to_string();
        if text.is_empty() {
            return Err("Nichts verstanden. Taste gedrückt halten, deutlich sprechen, erst danach loslassen.".into());
        }
        Ok(text)
    }
}

/// Eine Sprachausgabe zum Mitnehmen in einen Hintergrund-Thread.
pub struct TtsJob {
    pub tts: EndpointTts,
}

/// Längste Ausgabe eines Abschnitts in Sekunden (Schutz vor einem Endlosstrom).
const MAX_TTS_SECONDS: f32 = 90.0;

impl TtsJob {
    /// Ein Abschnitt als WAV (16 Bit, mono, 24 kHz).
    pub fn wav(&self, text: &str) -> Result<Vec<u8>, String> {
        let mut samples: Vec<f32> = Vec::new();
        let max = (MAX_TTS_SECONDS * TTS_SAMPLE_RATE as f32) as usize;
        self.tts
            .stream_pcm(text, &mut |s| {
                samples.extend_from_slice(s);
                samples.len() < max
            })
            .map_err(|e| format!("KI-Stimme: {e}"))?;
        if samples.is_empty() {
            return Err("KI-Stimme: keine Sprachdaten erhalten.".into());
        }
        Ok(Audio { sample_rate: TTS_SAMPLE_RATE, samples }.to_wav())
    }
}

// ------------------------------------------------------------------ Einstellung

/// Datei der Spracheinstellung.
pub fn voice_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("SchemaGPT").join("sprache.json"))
}

#[derive(Serialize, Deserialize)]
struct VoiceFile {
    format: u32,
    voice: VoiceConfig,
}

/// Gespeicherte Spracheinstellung; `None`, wenn es die Datei nicht gibt oder sie defekt ist.
pub fn load_voice_file(path: &Path) -> Option<VoiceConfig> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<VoiceFile>(&text).ok().map(|f| {
        let mut v = f.voice;
        v.migrate();
        v
    })
}

/// Spracheinstellung speichern. Nie ein Schlüssel: `VoiceConfig` kennt nur die Anbieter-id.
pub fn save_voice_file(path: &Path, voice: &VoiceConfig) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(&VoiceFile { format: 1, voice: voice.clone() }).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{} nicht beschreibbar: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{} nicht ersetzbar: {e}", path.display()))
}

#[derive(Clone, Debug, Serialize)]
pub struct VoiceProvider {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct VoiceInfo {
    pub config: VoiceConfig,
    /// Anbieter, die Sprache erkennen können (nicht Anthropic)
    pub providers: Vec<VoiceProvider>,
    /// Erkennung ist eingeschaltet und einsatzbereit
    pub ready: bool,
    /// warum nicht, sonst leer
    pub problem: String,
    pub voices: Vec<&'static str>,
    pub tts_models: Vec<&'static str>,
    pub default_instructions: &'static str,
    /// Echtzeit-Gespräch möglich (OpenAI-Zugang mit Schlüssel); sonst gilt die Kette Erkennung → Text → Stimme
    pub realtime_ready: bool,
    /// warum kein Echtzeit-Gespräch, sonst leer
    pub realtime_problem: String,
    pub realtime_models: Vec<&'static str>,
}

fn key_of(p: &msai::ProviderConfig) -> Option<String> {
    msai::secrets::key_for(p)
}

impl Workspace {
    /// Einstellung und Bereitschaft der Sprache.
    pub fn voice_info(&self) -> VoiceInfo {
        let v = &self.ai.config.voice;
        let rt_problem = if !v.realtime { "ausgeschaltet".to_string() } else { v.resolve_realtime(&self.ai.config, &key_of).err().unwrap_or_default() };
        let problem = if !v.enabled { "Sprache ist ausgeschaltet.".to_string() } else { v.resolve(&self.ai.config, &key_of).err().unwrap_or_default() };
        VoiceInfo {
            config: v.clone(),
            providers: VoiceConfig::stt_providers(&self.ai.config).into_iter().map(|p| VoiceProvider { id: p.id.clone(), name: p.name.clone() }).collect(),
            ready: v.enabled && problem.is_empty(),
            problem,
            voices: TTS_VOICES.to_vec(),
            tts_models: TTS_MODELS.to_vec(),
            default_instructions: DEFAULT_TTS_INSTRUCTIONS,
            realtime_ready: v.realtime && rt_problem.is_empty(),
            realtime_problem: rt_problem,
            realtime_models: msai::voice::REALTIME_MODELS.to_vec(),
        }
    }

    /// Echtzeit-Gespräch aushandeln: Zugang aus der Einstellung, Sitzung der Zentrale (Anweisung, Werkzeuge). Die
    /// Verbindung selbst (`RealtimeJob::connect`) läuft ausserhalb des Kern-Threads.
    pub fn voice_realtime_job(&mut self) -> Result<RealtimeJob, String> {
        let v = self.ai.config.voice.clone();
        if !v.realtime {
            return Err("Das Echtzeit-Gespräch ist ausgeschaltet (Einstellungen › KI › Sprache).".into());
        }
        let ep = v.resolve_realtime(&self.ai.config, &key_of)?;
        // das Gespräch steht im Auftrag der Zentrale
        self.ai_dispatch_session().ok_or("Die Zentrale „kloxy“ fehlt in der Agentenliste.")?;
        Ok(RealtimeJob { ep, session: self.ai_realtime_session() })
    }

    /// Spracheinstellung prüfen, übernehmen und speichern.
    pub fn voice_set(&mut self, mut cfg: VoiceConfig) -> Result<(), String> {
        cfg.language = cfg.language.trim().to_string();
        cfg.stt_model = cfg.stt_model.trim().to_string();
        cfg.stt_provider = cfg.stt_provider.trim().to_string();
        if cfg.language.chars().count() > 8 {
            return Err("Sprache als Kürzel angeben, z. B. „de“.".into());
        }
        if cfg.enabled {
            // vollständig prüfen, mit denselben Fehlertexten wie beim Sprechen (ohne Schlüssel zu verlangen)
            if cfg.stt_provider.is_empty() {
                return Err("Anbieter für die Spracherkennung wählen.".into());
            }
            match self.ai.config.provider(&cfg.stt_provider) {
                None => return Err("Der gewählte Anbieter für die Spracherkennung gibt es nicht.".into()),
                Some(p) if p.kind == msai::ProviderKind::Anthropic => return Err(format!("„{}“ kann keine Sprache erkennen. OpenAI oder einen kompatiblen Anbieter wählen.", p.name)),
                Some(_) => {}
            }
            if cfg.stt_model.is_empty() {
                return Err("Erkennungsmodell eintragen (z. B. whisper-1).".into());
            }
        }
        if let Some(path) = &self.ai.voice_path {
            save_voice_file(path, &cfg)?;
        }
        self.ai.config.voice = cfg;
        self.ai.bump();
        Ok(())
    }

    /// Auftrag für eine Erkennung; Fehler wie „kein Schlüssel“ sind fertige Sätze.
    pub fn voice_stt_job(&self) -> Result<SttJob, String> {
        let v = &self.ai.config.voice;
        if !v.enabled {
            return Err("Sprache ist ausgeschaltet. Im Chat unter „Sprache“ einschalten.".into());
        }
        let stt = v.resolve(&self.ai.config, &key_of)?;
        Ok(SttJob { stt, language: v.language.clone(), hint: v.hint() })
    }

    /// Auftrag für die KI-Stimme; `None`, wenn die Systemstimme sprechen soll.
    pub fn voice_tts_job(&self) -> Result<Option<TtsJob>, String> {
        self.voice_tts_job_with(&self.ai.config.voice)
    }

    /// Wie `voice_tts_job`, aber nach einem Entwurf der Einstellung (Probehören vor dem Speichern).
    pub fn voice_tts_job_with(&self, v: &VoiceConfig) -> Result<Option<TtsJob>, String> {
        if !v.ai_voice {
            return Ok(None);
        }
        Ok(Some(TtsJob { tts: v.resolve_tts(&self.ai.config, &key_of)? }))
    }
}

/// Verbindung des Echtzeit-Gesprächs (ohne Kern ausführbar, braucht Netz).
pub struct RealtimeJob {
    ep: msai::voice::EndpointRealtime,
    session: serde_json::Value,
}

impl RealtimeJob {
    /// Angebot der Oberfläche (SDP) → Antwort (SDP).
    pub fn connect(&self, offer_sdp: &str) -> Result<String, String> {
        self.ep.call(offer_sdp, &self.session).map_err(|e| e.to_string())
    }
}
