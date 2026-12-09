//! Voice: speech recognition, spoken answers and the realtime conversation.
//!
//! ```text
//!  microphone (UI) ─► Audio ─► SpeechToText ─► text ─► agent loop (any provider)
//!                                         answer ─► TextToSpeech (optional)
//! ```
//!
//! Recognition and output are interfaces, so customers can choose:
//! - `EndpointStt`: any `/audio/transcriptions` endpoint: OpenAI, Groq or a **local** Whisper server
//!   (Speaches, faster-whisper-server, LocalAI), so recognition can stay in the own network.
//! - `EndpointTts`: `/audio/speech` as a PCM stream; otherwise the system voice in the UI.
//! - `EndpointRealtime`: speech to speech (OpenAI Realtime over WebRTC); the UI holds the connection, the key
//!   stays in the core.

use crate::config::{AiConfig, ProviderConfig, ProviderKind};
use crate::provider::{ErrorKind, LlmError};
use serde::{Deserialize, Serialize};

mod audio;
mod endpoints;
mod hint;
mod settings;

pub use audio::*;
pub use endpoints::*;
pub use hint::*;
pub use settings::*;

pub trait SpeechToText: Send + Sync {
    /// `language` e.g. "de"; `hint` = terms recognition should prefer.
    fn transcribe(&self, audio: &Audio, language: &str, hint: &str) -> Result<String, LlmError>;
}

pub trait TextToSpeech {
    fn speak(&self, text: &str) -> Result<(), String>;
    fn stop(&self);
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
        // 0.5 s tone + 0.3 s before + 0.5 s after (rounded to 20 ms windows)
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
        // old settings without the new fields: AI voice is on
        let o: VoiceConfig = serde_json::from_str(r#"{"enabled": true}"#).unwrap();
        assert!(o.ai_voice && o.tts_voice == "marin" && o.tts_fx == "futur");
        // conversation and realtime are on for old settings too
        assert!(o.conversation && o.realtime && o.realtime_model == DEFAULT_REALTIME_MODEL);
    }

    #[test]
    fn untouched_old_voice_settings_get_the_kloxy_profile() {
        // saved by an earlier version: old defaults, without `tts_fx`
        let mut old: VoiceConfig = serde_json::from_str(&format!(r#"{{"enabled": true, "tts_voice": "coral", "tts_instructions": "{LEGACY_TTS_INSTRUCTIONS}"}}"#)).unwrap();
        old.migrate();
        assert_eq!((old.tts_voice.as_str(), old.tts_fx.as_str()), ("marin", "futur"));
        assert_eq!(old.tts_instructions, DEFAULT_TTS_INSTRUCTIONS);
        // the futuristic profiles (monotone) become lively, with natural sound
        for (i, fx) in OLD_PROFILE_INSTRUCTIONS.iter().zip(["", "futur", "holo"]) {
            let mut f = VoiceConfig { tts_voice: "shimmer".into(), tts_instructions: (*i).into(), tts_fx: fx.into(), ..VoiceConfig::default() };
            f.migrate();
            assert_eq!((f.tts_voice.as_str(), f.tts_fx.as_str(), f.tts_instructions.as_str()), ("marin", "futur", DEFAULT_TTS_INSTRUCTIONS));
        }
        // own voice stays, only the old speaking style is replaced
        let mut own_voice = VoiceConfig { tts_voice: "nova".into(), tts_instructions: LEGACY_TTS_INSTRUCTIONS.into(), ..VoiceConfig::default() };
        own_voice.migrate();
        assert_eq!(own_voice.tts_voice, "nova");
        assert_eq!(own_voice.tts_instructions, DEFAULT_TTS_INSTRUCTIONS);
        // own speaking style stays entirely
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
        // exactly what came back on silence
        assert!(is_hallucination("Schütz, Hilfsschütz, Motorschutzschalter, Leitungsschutzschalter, FI-Schutzschalter, Klemmleiste, Klemme, Kennzeichen, Querverweis", &hint));
        assert!(is_hallucination(&hint, &hint));
        assert!(is_hallucination("Klemmleiste, Klemme, Kennzeichen, Querverweis.", &hint));
        assert!(is_hallucination("Untertitel im Auftrag des ZDF, 2020", &hint));
        assert!(is_hallucination("Vielen Dank fürs Zuschauen!", &hint));
        // real tasks with many terms stay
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
        // quiet noise (about -50 dBFS) without speech
        let noise: Vec<f32> = (0..rate * 2).map(|i| (((i * 7919) % 2000) as f32 / 1000.0 - 1.0) * 0.005).collect();
        let a = Audio { sample_rate: rate, samples: noise.clone() };
        assert!(a.voiced_seconds() < 0.05, "{}", a.voiced_seconds());
        // the same noise with 1 s of tone (-20 dBFS) in the middle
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
        // the kind's default address when none is set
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
        // local server: fine without a key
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
        // a state without voice fields and without `auto_send`
        let old: AiConfig = serde_json::from_str(r#"{"providers": [], "default_provider": ""}"#).unwrap();
        assert_eq!(old.voice, VoiceConfig::default());
        let v: VoiceConfig = serde_json::from_str(r#"{"enabled": true, "stt_provider": "openai"}"#).unwrap();
        assert!(v.enabled && !v.auto_send && v.language == "de" && v.stt_model == "whisper-1");
    }

    /// Small HTTP server: takes one request, returns head and body and answers with `status`/`json`.
    #[test]
    fn realtime_needs_openai_and_posts_offer_and_session() {
        use std::io::{Read, Write};
        let (mut ai, id) = ai_with(ProviderKind::OpenAiCompatible, "http://127.0.0.1:9/v1");
        let v = VoiceConfig { enabled: true, stt_provider: id.clone(), tts_voice: "nova".into(), ..VoiceConfig::default() };
        assert!(v.resolve_realtime(&ai, &|_| Some("sk".into())).unwrap_err().contains("nur mit OpenAI"));
        assert_eq!(v.realtime_voice(), "marin");
        // OpenAI: offer and session as multipart, the answer is the SDP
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
        // empty language and empty hint are not sent at all
        let b = String::from_utf8_lossy(&body);
        assert!(!b.contains("name=\"language\"") && !b.contains("name=\"prompt\""));
    }

    #[test]
    fn endpoint_stt_skips_short_audio_and_names_unreachable_server() {
        // under 0.3 s: no network traffic, empty text
        let stt = EndpointStt { base: "http://127.0.0.1:9/v1".into(), key: String::new(), model: "m".into() };
        assert_eq!(stt.transcribe(&Audio { sample_rate: 16000, samples: vec![0.0; 1000] }, "de", "").unwrap(), "");
        // port without a server
        let e = stt.transcribe(&one_second(), "de", "").unwrap_err();
        assert_eq!(e.kind, ErrorKind::Network);
        // answer without text
        let (base, srv) = mock_server(200, r#"{"foo": 1}"#);
        let e = EndpointStt { base, key: String::new(), model: "m".into() }.transcribe(&one_second(), "de", "").unwrap_err();
        assert_eq!(e.kind, ErrorKind::Parse);
        srv.join().unwrap();
    }
}
