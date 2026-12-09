//! Voice settings, their choices and the clients they give.

use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceConfig {
    pub enabled: bool,
    /// provider id (address/key from the AI configuration) for recognition
    pub stt_provider: String,
    pub stt_model: String,
    pub language: String,
    /// read answers aloud
    pub speak_replies: bool,
    /// send recognised text at once instead of writing it into the input field (applies to dictation, so without `conversation`)
    pub auto_send: bool,
    /// conversation: voice mode stays open, what is said is sent, the answer spoken, then it listens again by itself
    /// (end of sentence at the speech pause). Off = dictation: the text goes into the input field, back to the history.
    pub conversation: bool,
    /// own terms in addition to `DOMAIN_VOCABULARY`
    pub vocabulary: Vec<String>,
    /// speak answers with an AI voice of the recognition provider (otherwise the system voice)
    pub ai_voice: bool,
    /// speech output model, e.g. `gpt-4o-mini-tts`
    pub tts_model: String,
    /// voice, e.g. `coral`
    pub tts_voice: String,
    /// speaking style (only models that understand instructions, e.g. `gpt-4o-mini-tts`)
    pub tts_instructions: String,
    /// sound of the output in the UI: `futur` (light chorus, shine, short reverb) or empty = unchanged
    pub tts_fx: String,
    /// realtime conversation (OpenAI Realtime, speech to speech like ChatGPT Voice): listens, understands and speaks in one
    /// model, without the chain recognition → text → voice. Only with an OpenAI provider; otherwise the chain applies.
    pub realtime: bool,
    /// model of the realtime conversation, e.g. `gpt-realtime`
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

/// Model of the realtime conversation.
pub const DEFAULT_REALTIME_MODEL: &str = "gpt-realtime";
/// Realtime models to choose from.
pub const REALTIME_MODELS: &[&str] = &["gpt-realtime", "gpt-realtime-mini"];
/// Voices the realtime model knows (others fall back to `marin`).
pub const REALTIME_VOICES: &[&str] = &["marin", "cedar", "shimmer", "coral", "sage", "alloy", "ash", "ballad", "echo", "verse"];

/// Voices of OpenAI speech output (for the choice; a compatible server may have others). Female ones first.
pub const TTS_VOICES: &[&str] = &["marin", "nova", "shimmer", "coral", "sage", "alloy", "cedar", "ash", "ballad", "echo", "fable", "onyx", "verse"];
/// Voice of the "kloxy" profile: female, clear, the most natural of the set.
pub const DEFAULT_TTS_VOICE: &str = "marin";
/// Sound of the "kloxy" profile: slightly futuristic (bright shimmer, short room; without strong wobble).
pub const DEFAULT_TTS_FX: &str = "futur";
/// Speech output models to choose from.
pub const TTS_MODELS: &[&str] = &["gpt-4o-mini-tts", "tts-1", "tts-1-hd"];
/// Sample rate of the PCM stream from `/audio/speech` (`response_format: pcm`): 24 kHz, 16 bit, mono.
pub const TTS_SAMPLE_RATE: u32 = 24_000;
/// Default speaking style ("kloxy" profile): lively and warm like a talk among colleagues, with feeling.
pub const DEFAULT_TTS_INSTRUCTIONS: &str = "Du bist kloxy, eine KI-Assistentin aus der nahen Zukunft. \
Deine Stimme klingt klar, hell und präzise, leicht schwebend wie die KI an Bord eines Raumschiffs in einem Science-Fiction-Film, \
dabei lebendig, warm und mit echtem Gefühl: Betonung und Melodie wie im Gespräch, ein Lächeln bei guten Nachrichten, ruhig und zugewandt bei Problemen, nie monoton. \
Flüssiges, eher zügiges Tempo ohne abgehackte Pausen. Hochdeutsch mit leichter, angenehmer Schweizer Färbung. \
Betriebsmittelkennzeichen wie -K1 sprichst du als „K eins“, Klemmen wie X1:3 als „X eins, Klemme drei“.";
/// Speaking styles of earlier versions (profiles "kloxy" futuristic, "Hologramm", "lebendig"): become the current default.
pub(super) const OLD_PROFILE_INSTRUCTIONS: [&str; 3] = [
    "Du bist kloxy, eine junge, sympathische KI-Assistentin. Sprich lebendig, warm und natürlich wie im echten Gespräch mit einer Kollegin: mit Betonung, Melodie und Gefühl, hörbar freundlich, bei guten Nachrichten mit einem Lächeln in der Stimme, bei Problemen ruhig und mitfühlend. Flüssiges, eher zügiges Tempo ohne abgehackte Pausen. Hochdeutsch mit leichter, angenehmer Schweizer Färbung. Betriebsmittelkennzeichen wie -K1 sprichst du als „K eins“, Klemmen wie X1:3 als „X eins, Klemme drei“.",
    "Du bist kloxy, eine weibliche KI-Assistentin aus der nahen Zukunft. Stimme: klar, ruhig und präzise, mit einem leicht kühlen, schwebenden Klang wie der Bordcomputer eines Raumschiffs, dabei freundlich und menschlich. Tempo zügig und gleichmässig, deutliche Artikulation, Hochdeutsch ohne Dialekt, keine übertriebene Betonung, kleine Pausen zwischen Gedanken. Betriebsmittelkennzeichen wie -K1 sprichst du als „K eins“, Klemmen wie X1:3 als „X eins, Klemme drei“.",
    "Du bist kloxy, ein holografischer KI-Assistent in Frauenstimme. Stimme: kühl, glasklar, schwebend und deutlich synthetisch, sehr gleichmässige Tonhöhe fast ohne Melodie, ruhiges, exaktes Tempo, jede Silbe sauber artikuliert, leicht gehaucht, wie ein Bordcomputer aus einem Science-Fiction-Film, aber freundlich. Hochdeutsch. Betriebsmittelkennzeichen wie -K1 sprichst du als „K eins“, Klemmen wie X1:3 als „X eins, Klemme drei“.",
];
/// Speaking style of earlier versions; if it is unchanged in the settings, the new profile applies.
pub(super) const LEGACY_TTS_INSTRUCTIONS: &str =
    "Sprich natürlich, freundlich und zügig wie ein erfahrener Elektroplaner im Gespräch mit einem Kollegen. Betriebsmittelkennzeichen wie -K1 sprichst du als „K eins“.";

impl VoiceConfig {
    /// Updates a saved setting of an earlier version: if the user never changed voice and speaking style
    /// (old defaults "coral" and the electrical planner text), the "kloxy" profile applies. Own values stay.
    pub fn migrate(&mut self) {
        if self.tts_instructions.trim() == LEGACY_TTS_INSTRUCTIONS {
            self.tts_instructions = DEFAULT_TTS_INSTRUCTIONS.into();
            if self.tts_voice == "coral" {
                self.tts_voice = DEFAULT_TTS_VOICE.into();
            }
        }
        // the futuristic profiles sounded monotone and halting: chosen unchanged → lively profile, natural sound
        if OLD_PROFILE_INSTRUCTIONS.contains(&self.tts_instructions.trim()) {
            self.tts_instructions = DEFAULT_TTS_INSTRUCTIONS.into();
            self.tts_voice = DEFAULT_TTS_VOICE.into();
            self.tts_fx = DEFAULT_TTS_FX.into();
        }
        if self.realtime_model.trim().is_empty() {
            self.realtime_model = DEFAULT_REALTIME_MODEL.into();
        }
    }

    /// Voice for the realtime conversation: the chosen one if the model knows it, otherwise `marin`.
    pub fn realtime_voice(&self) -> &str {
        let v = self.tts_voice.trim();
        if REALTIME_VOICES.contains(&v) {
            v
        } else {
            "marin"
        }
    }

    /// Realtime access: only an enabled OpenAI provider with a key (compatible servers cannot do this).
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

    /// Providers that can recognise speech: OpenAI and OpenAI compatible (Groq, local Whisper server …).
    /// Anthropic offers no speech recognition.
    pub fn stt_providers(ai: &AiConfig) -> Vec<&ProviderConfig> {
        ai.providers.iter().filter(|p| p.kind != ProviderKind::Anthropic).collect()
    }

    /// Recognition client from the configuration: address and key of the chosen provider.
    /// `key_of` gives the key (in the editor: `secrets::key_for`); a local server needs none.
    /// Error texts are meant for display.
    pub fn resolve(&self, ai: &AiConfig, key_of: &dyn Fn(&ProviderConfig) -> Option<String>) -> Result<EndpointStt, String> {
        let (base, key) = self.endpoint(ai, key_of)?;
        let model = self.stt_model.trim();
        if model.is_empty() {
            return Err("Kein Erkennungsmodell eingetragen (z. B. whisper-1). Einstellungen › KI › Sprache.".into());
        }
        Ok(EndpointStt { base, key, model: model.to_string() })
    }

    /// Speech output through the same provider as recognition.
    pub fn resolve_tts(&self, ai: &AiConfig, key_of: &dyn Fn(&ProviderConfig) -> Option<String>) -> Result<EndpointTts, String> {
        let (base, key) = self.endpoint(ai, key_of)?;
        let model = self.tts_model.trim();
        let voice = self.tts_voice.trim();
        if model.is_empty() || voice.is_empty() {
            return Err("Für die KI-Stimme fehlt Modell oder Stimme. Einstellungen › KI › Sprache.".into());
        }
        Ok(EndpointTts { base, key, model: model.into(), voice: voice.into(), instructions: self.tts_instructions.trim().into() })
    }

    /// Address and key of the voice provider, with error texts for display.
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
