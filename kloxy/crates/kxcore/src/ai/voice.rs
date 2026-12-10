//! Workspace side of voice: settings and the jobs for recognition and speech taken along by the caller.

use crate::workspace::Workspace;
use kxagents::voice::*;
use kxai::voice::{DEFAULT_TTS_INSTRUCTIONS, TTS_MODELS, TTS_VOICES};

impl Workspace {
    /// Setting and readiness of voice.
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
            realtime_models: kxai::voice::REALTIME_MODELS.to_vec(),
        }
    }

    /// Negotiates the realtime conversation: access from the setting, session of the dispatcher (instruction, tools). The
    /// connection itself (`RealtimeJob::connect`) runs outside the core thread.
    pub fn voice_realtime_job(&mut self) -> Result<RealtimeJob, String> {
        let v = self.ai.config.voice.clone();
        if !v.realtime {
            return Err("Das Echtzeit-Gespräch ist ausgeschaltet (Einstellungen › KI › Sprache).".into());
        }
        let ep = v.resolve_realtime(&self.ai.config, &key_of)?;
        // the conversation stands in the task of the dispatcher
        self.ai_dispatch_session().ok_or("Die Zentrale „kloxy“ fehlt in der Agentenliste.")?;
        Ok(RealtimeJob { ep, session: self.ai_realtime_session() })
    }

    /// Checks, takes over and saves the voice setting.
    pub fn voice_set(&mut self, mut cfg: VoiceConfig) -> Result<(), String> {
        cfg.language = cfg.language.trim().to_string();
        cfg.stt_model = cfg.stt_model.trim().to_string();
        cfg.stt_provider = cfg.stt_provider.trim().to_string();
        if cfg.language.chars().count() > 8 {
            return Err("Sprache als Kürzel angeben, z. B. „de“.".into());
        }
        if cfg.enabled {
            // check completely, with the same error texts as when speaking (without demanding a key)
            if cfg.stt_provider.is_empty() {
                return Err("Anbieter für die Spracherkennung wählen.".into());
            }
            match self.ai.config.provider(&cfg.stt_provider) {
                None => return Err("Der gewählte Anbieter für die Spracherkennung gibt es nicht.".into()),
                Some(p) if p.kind == kxai::ProviderKind::Anthropic => return Err(format!("„{}“ kann keine Sprache erkennen. OpenAI oder einen kompatiblen Anbieter wählen.", p.name)),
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

    /// Job for a recognition; errors like "kein Schlüssel" are ready-made sentences.
    pub fn voice_stt_job(&self) -> Result<SttJob, String> {
        let v = &self.ai.config.voice;
        if !v.enabled {
            return Err("Sprache ist ausgeschaltet. Im Chat unter „Sprache“ einschalten.".into());
        }
        let stt = v.resolve(&self.ai.config, &key_of)?;
        Ok(SttJob { stt, language: v.language.clone(), hint: v.hint() })
    }

    /// Job for the AI voice; `None` if the system voice should speak.
    pub fn voice_tts_job(&self) -> Result<Option<TtsJob>, String> {
        self.voice_tts_job_with(&self.ai.config.voice)
    }

    /// Like `voice_tts_job`, but from a draft of the setting (trial listening before saving).
    pub fn voice_tts_job_with(&self, v: &VoiceConfig) -> Result<Option<TtsJob>, String> {
        if !v.ai_voice {
            return Ok(None);
        }
        Ok(Some(TtsJob { tts: v.resolve_tts(&self.ai.config, &key_of)? }))
    }
}

/// Connection of the realtime conversation (runs without the core, needs network).
pub struct RealtimeJob {
    ep: kxai::voice::EndpointRealtime,
    session: serde_json::Value,
}

impl RealtimeJob {
    /// Offer of the UI (SDP) → answer (SDP).
    pub fn connect(&self, offer_sdp: &str) -> Result<String, String> {
        self.ep.call(offer_sdp, &self.session).map_err(|e| e.to_string())
    }
}
