//! Tests of the chat without window and without real network: attachments, choice for the session, sources and voice.
//! Requests go to a mini server on 127.0.0.1 that gives a fixed answer and reports the request back.
//! The settings live in throwaway files, never in the user's real settings.

use kxagents::agents::{Agent, Perms, Status, Store};
use kxagents::chat;
use kxagents::chat::{ChatChoice, MAX_FILES};
use kxagents::voice as kv;
use kxai::voice::{Audio, VoiceConfig};
use kxai::{AiConfig, Message, Part, ProviderConfig, ProviderKind};
use kxcore::Workspace;
use serde_json::json;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kxcore-chat-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Mini server: accepts a connection, reads the request completely, answers with a fixed answer. Returns the address (up to `/v1`) and the request.
fn serve_once(status: u16, content_type: &'static str, body: Vec<u8>) -> (String, std::thread::JoinHandle<(String, Vec<u8>)>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let h = std::thread::spawn(move || {
        let (mut c, _) = l.accept().unwrap();
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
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
        let reply = format!("HTTP/1.1 {status} OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
        c.write_all(reply.as_bytes()).unwrap();
        c.write_all(&body).unwrap();
        (head, buf[head_end..].to_vec())
    });
    (base, h)
}

/// Core without document, a local provider without key, an agent "Fragen" (without drawing).
fn fresh(tag: &str, base: &str) -> (Workspace, u64, u64) {
    let mut w = Workspace::default();
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    w.ai.voice_path = Some(temp_dir(tag).join("sprache.json"));
    w.ai.legacy_key = String::new();
    let mut p = ProviderConfig::new(ProviderKind::OpenAiCompatible, "lokal");
    p.base_url = base.into();
    p.models.strong = "test-modell".into();
    p.models.fast = "test-schnell".into();
    p.stream = false;
    let cfg = AiConfig { providers: vec![p], default_provider: "lokal".into(), ..AiConfig::default() };
    w.ai.config = cfg;
    let id = w.agent_create(Agent { name: "Fragen".into(), prompt: "Beantworte Fragen.".into(), perms: Perms { draw: false, ..Perms::default() }, ..Agent::default() }).unwrap();
    let sid = w.ai_session_for(id).unwrap();
    (w, id, sid)
}

fn png(n: usize) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G'];
    v.resize(n.max(8), 7);
    v
}

fn wait_done(w: &mut Workspace) {
    let t = Instant::now();
    while w.ai_busy() {
        w.poll_ai();
        assert!(t.elapsed() < super::ANSWER_TIMEOUT, "die Antwort kam nicht");
        std::thread::sleep(Duration::from_millis(10));
    }
    w.poll_ai();
}

fn answer(text: &str) -> Vec<u8> {
    json!({"choices": [{"message": {"content": text}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 20, "completion_tokens": 4}}).to_string().into_bytes()
}

// ------------------------------------------------------------------ Attachments

#[test]
fn attachments_are_checked_listed_and_removed() {
    let (mut w, _, sid) = fresh("attach", "http://127.0.0.1:9/v1");
    let f = w.ai_attach_bytes(sid, "Foto.png", &png(2048)).unwrap();
    assert_eq!((f.name.as_str(), f.kind, f.size.as_str()), ("Foto.png", "bild", "2 KB"));
    w.ai_attach_bytes(sid, "Liste.csv", "Typ;Preis\nNV24A;120".as_bytes()).unwrap();
    let snap = w.ai_snapshot();
    assert_eq!(snap.sessions[0].files.len(), 2);
    // a path must not enter the name: only the file name counts
    assert_eq!(w.ai_attach_bytes(sid, "C:\\geheim\\Notiz.txt", b"Hallo").unwrap().name, "Notiz.txt");
    // unsupported, empty, too large, duplicate
    assert!(w.ai_attach_bytes(sid, "a.docx", b"PK\x03\x04").unwrap_err().contains("nicht unterstützt"));
    assert!(w.ai_attach_bytes(sid, "leer.txt", b"").unwrap_err().contains("leer"));
    assert!(w.ai_attach_bytes(sid, "gross.png", &png(6 * 1024 * 1024)).unwrap_err().contains("zu gross"));
    assert!(w.ai_attach_bytes(sid, "Foto.png", &png(2048)).unwrap_err().contains("schon angehängt"));
    // a broken Excel file is reported understandably
    assert!(w.ai_attach_bytes(sid, "Liste.xlsx", b"kein zip").unwrap_err().contains("Excel"));
    // remove
    w.ai_detach(sid, 0).unwrap();
    assert_eq!(w.ai_snapshot().sessions[0].files[0].name, "Liste.csv");
    assert!(w.ai_detach(sid, 9).is_err());
    assert!(w.ai_attach_bytes(999, "x.txt", b"a").unwrap_err().contains("Sitzung"));
}

#[test]
fn attachment_limits_per_message_are_enforced() {
    let (mut w, _, sid) = fresh("limits", "http://127.0.0.1:9/v1");
    for k in 0..MAX_FILES {
        w.ai_attach_bytes(sid, &format!("t{k}.txt"), format!("Inhalt {k}").as_bytes()).unwrap();
    }
    assert!(w.ai_attach_bytes(sid, "elf.txt", b"zu viel").unwrap_err().contains("Höchstens 10"));
    w.ai_reset(sid);
    assert!(w.ai_snapshot().sessions[0].files.is_empty(), "ein neues Gespräch beginnt ohne Anhänge");
    // together at most 30 MB: three text files of 11 MB each
    let big = |n: usize| "a".repeat(n * 1024 * 1024).into_bytes();
    w.ai_attach_bytes(sid, "a.txt", &big(11)).unwrap();
    w.ai_attach_bytes(sid, "b.txt", &{
        let mut b = big(11);
        b[0] = b'b';
        b
    })
    .unwrap();
    let e = w
        .ai_attach_bytes(sid, "c.txt", &{
            let mut b = big(11);
            b[0] = b'c';
            b
        })
        .unwrap_err();
    assert!(e.contains("höchstens 30 MB"), "{e}");
}

#[test]
fn attaching_from_disk_reads_names_and_explains_problems() {
    let (mut w, _, sid) = fresh("disk", "http://127.0.0.1:9/v1");
    let dir = temp_dir("disk-files");
    let ok = dir.join("Datenblatt.csv");
    std::fs::write(&ok, "Typ;Preis\nNV24A;120").unwrap();
    assert_eq!(w.ai_attach_path(sid, &ok).unwrap().name, "Datenblatt.csv");
    assert!(w.ai_attach_path(sid, &dir.join("gibt-es-nicht.txt")).unwrap_err().contains("lässt sich nicht lesen"));
    assert!(w.ai_attach_path(sid, &dir).unwrap_err().contains("keine Datei"));
}

#[test]
fn attachments_can_be_switched_off_and_the_checker_reads_none() {
    let (mut w, _, sid) = fresh("off", "http://127.0.0.1:9/v1");
    w.ai.config.attachments = false;
    assert!(w.ai_attach_bytes(sid, "a.txt", b"x").unwrap_err().contains("ausgeschaltet"));
    assert!(!w.ai_chat_options(sid).unwrap().attachments);
    w.ai.config.attachments = true;
    // the checker (without AI) reads nothing
    let check = w.ai.agents.agents.iter().find(|a| a.builtin.is_some()).unwrap().id;
    let cs = w.ai_session_for(check).unwrap();
    assert!(w.ai_attach_bytes(cs, "a.txt", b"x").unwrap_err().contains("ohne KI"));
    assert!(w.ai_chat_options(cs).unwrap().builtin);
}

#[test]
fn files_go_with_the_message_and_the_reply_comes_back() {
    let (base, server) = serve_once(200, "application/json", answer("Ein Foto vom Schaltschrank."));
    let (mut w, _, sid) = fresh("send", &base);
    w.ai_attach_bytes(sid, "Schrank.png", &png(500)).unwrap();
    w.ai_attach_bytes(sid, "Liste.csv", "Typ;Preis\nNV24A;120".as_bytes()).unwrap();
    // only attachments, no text: the task is "Siehe Anhang."
    w.ai_send(sid, "", 1).unwrap();
    wait_done(&mut w);
    let (_, body) = server.join().unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["model"], "test-modell");
    let user = body["messages"].as_array().unwrap().iter().rev().find(|m| m["role"] == "user").unwrap();
    let s = user.to_string();
    assert!(s.contains("image_url") && s.contains("data:image/png;base64,"), "Bild fehlt: {s}");
    assert!(s.contains("NV24A;120") && s.contains("Siehe Anhang."), "Text fehlt: {s}");
    let snap = w.ai_snapshot();
    let sess = &snap.sessions[0];
    assert!(sess.files.is_empty(), "die Chips sind nach dem Senden leer");
    let me = sess.msgs.iter().find(|m| m.who == "du").unwrap();
    assert_eq!(me.files.len(), 2);
    assert!(me.files[0].starts_with("Schrank.png"));
    let reply = sess.msgs.iter().find(|m| m.who == "agent").unwrap();
    assert!(reply.text.contains("Schaltschrank"));
    assert_eq!(sess.tokens, (20, 4));
    assert!(sess.cost_unknown, "ein lokales Modell hat keinen Preis");
    assert_eq!(sess.status, "fertig");
}

#[test]
fn a_pdf_for_a_provider_without_pdf_reading_carries_a_note() {
    let (mut w, _, sid) = fresh("pdfnote", "http://127.0.0.1:9/v1");
    w.ai_attach_bytes(sid, "Datenblatt.pdf", b"%PDF-1.7 Inhalt").unwrap();
    let f = &w.ai_snapshot().sessions[0].files[0];
    assert_eq!(f.kind, "pdf");
    assert!(f.note.contains("keine PDFs"), "{}", f.note);
}

// ------------------------------------------------------------------ Choice for the session

#[test]
fn the_session_choice_overrides_model_and_effort_and_can_be_reset() {
    let (base, server) = serve_once(200, "application/json", answer("ok"));
    let (mut w, _, sid) = fresh("choice", &base);
    let o = w.ai_chat_options(sid).unwrap();
    assert_eq!(o.agent_model, "Lokal / kompatibel / test-modell");
    assert_eq!(o.effective, o.agent_model);
    assert!(o.models.iter().any(|m| m.model == "test-schnell" && m.tier == "Schnell"));
    assert!(o.models.iter().any(|m| m.model == "test-modell" && m.tier == "Stark"));
    // The local adapter does not send a thinking level. Switching providers in this session changes the choices.
    assert!(o.efforts.is_empty());
    let mut other = ProviderConfig::new(ProviderKind::OpenAi, "other");
    other.enabled = true;
    w.ai.config.providers.push(other);
    w.ai_chat_set(sid, ChatChoice { provider: "other".into(), model: "test-reasoning".into(), effort: "low".into(), web: None }).unwrap();
    let o = w.ai_chat_options(sid).unwrap();
    assert!(o.efforts.contains(&"high"));
    assert_eq!(o.efforts, ["low", "medium", "high"]);
    assert_eq!(o.choice.effort, "low");
    w.ai_chat_set(sid, ChatChoice::default()).unwrap();
    let reset = w.ai_chat_options(sid).unwrap();
    assert!(reset.efforts.is_empty());
    assert!(reset.choice.effort.is_empty());
    // error: unknown provider, unknown thinking level
    assert!(w.ai_chat_set(sid, ChatChoice { provider: "weg".into(), model: "x".into(), ..Default::default() }).unwrap_err().contains("gibt es nicht"));
    assert!(w.ai_chat_set(sid, ChatChoice { effort: "wild".into(), ..Default::default() }).unwrap_err().contains("Denkstufe"));
    w.ai_chat_set(sid, ChatChoice { provider: "lokal".into(), model: " test-schnell ".into(), effort: "low".into(), web: None }).unwrap();
    let o = w.ai_chat_options(sid).unwrap();
    assert!(o.effective.ends_with("test-schnell"), "{}", o.effective);
    assert!(o.agent_model.ends_with("test-modell"), "der Agent selbst bleibt unverändert");
    let snap = w.ai_snapshot();
    assert!(snap.sessions[0].changed && snap.sessions[0].effective.ends_with("test-schnell"));
    assert!(snap.agents.iter().any(|a| a.model.ends_with("test-modell")));
    // the request goes with the chosen model
    w.ai_send(sid, "Hallo", 1).unwrap();
    // while working nothing can be changed
    assert!(w.ai_chat_set(sid, ChatChoice::default()).unwrap_err().contains("arbeitet"));
    wait_done(&mut w);
    let (_, body) = server.join().unwrap();
    let request = serde_json::from_slice::<serde_json::Value>(&body).unwrap();
    assert_eq!(request["model"], "test-schnell");
    assert!(request.get("reasoning").is_none() && request.get("reasoning_effort").is_none());
    // back to the agent
    w.ai_chat_set(sid, ChatChoice::default()).unwrap();
    assert!(w.ai_chat_options(sid).unwrap().effective.ends_with("test-modell"));
    assert!(!w.ai_snapshot().sessions[0].changed);
}

#[test]
fn internet_follows_the_agents_right_the_provider_and_the_conversation() {
    let (mut w, id, sid) = fresh("web", "http://127.0.0.1:9/v1");
    // a local provider has no web search
    let o = w.ai_chat_options(sid).unwrap();
    assert!(!o.web.available && !o.web.on && o.web.note.contains("keine eigene Websuche"), "{:?}", o.web);
    // Anthropic with the right: switchable, on by default
    w.ai.config = AiConfig::default();
    let o = w.ai_chat_options(sid).unwrap();
    assert!(o.web.available && o.web.on, "{:?}", o.web);
    w.ai_chat_set(sid, ChatChoice { web: Some(false), ..Default::default() }).unwrap();
    let o = w.ai_chat_options(sid).unwrap();
    assert!(o.web.available && !o.web.on);
    // "on" is the normal case and does not stand there as a choice
    w.ai_chat_set(sid, ChatChoice { web: Some(true), ..Default::default() }).unwrap();
    assert_eq!(w.ai.sessions[0].choice.web, None);
    assert!(w.ai_chat_options(sid).unwrap().web.on);
    // the agent does not have the right (agent management)
    let mut a = w.ai.agents.get(id).unwrap().clone();
    a.perms.web = false;
    w.agent_update(a).unwrap();
    let o = w.ai_chat_options(sid).unwrap();
    assert!(!o.web.available && !o.web.on && o.web.note.contains("Recht"), "{:?}", o.web);
    // web search off in the settings
    let mut a = w.ai.agents.get(id).unwrap().clone();
    a.perms.web = true;
    w.agent_update(a).unwrap();
    w.ai.config.web.search = false;
    w.ai.config.web.fetch = false;
    assert!(w.ai_chat_options(sid).unwrap().web.note.contains("ausgeschaltet"));
    w.ai.config.web.search = true;
    // after the first message it holds for the whole conversation
    w.ai.sessions[0].conversation.push(Message::user_text("Hallo"));
    w.ai.sessions[0].web = Some(Default::default());
    let o = w.ai_chat_options(sid).unwrap();
    assert!(!o.web.available && !o.web.on && o.web.note.contains("ganze Gespräch"), "{:?}", o.web);
    assert!(w.ai_chat_set(sid, ChatChoice { web: Some(false), ..Default::default() }).unwrap_err().contains("ganze Gespräch"));
    // a new conversation frees it again
    w.ai_reset(sid);
    w.ai_chat_set(sid, ChatChoice { web: Some(false), ..Default::default() }).unwrap();
}

#[test]
fn the_choice_survives_a_new_conversation_and_the_checker_has_none() {
    let (mut w, _, sid) = fresh("keep", "http://127.0.0.1:9/v1");
    w.ai_chat_set(sid, ChatChoice { provider: "lokal".into(), model: "test-schnell".into(), ..Default::default() }).unwrap();
    w.ai_reset(sid);
    assert_eq!(w.ai.sessions[0].choice.model, "test-schnell");
    let check = w.ai.agents.agents.iter().find(|a| a.builtin.is_some()).unwrap().id;
    let cs = w.ai_session_for(check).unwrap();
    assert!(w.ai_chat_set(cs, ChatChoice { effort: "high".into(), ..Default::default() }).unwrap_err().contains("ohne KI"));
    assert!(w.ai_chat_set(cs, ChatChoice::default()).is_ok());
    // apply_choice leaves the checker alone
    let mut a = w.ai.agents.get(check).unwrap().clone();
    chat::apply_choice(&mut a, &ChatChoice { model: "x".into(), provider: "y".into(), effort: "max".into(), web: Some(false) });
    assert!(a.model.is_empty() && a.effort.is_empty());
}

// ------------------------------------------------------------------ Sources

#[test]
fn sources_come_from_the_citations_without_duplicates() {
    let cited = |url: &str, title: Option<&str>| {
        let mut c = json!({"type": "web_search_result_location", "url": url, "cited_text": "…"});
        if let Some(t) = title {
            c["title"] = json!(t);
        }
        c
    };
    let m = Message {
        role: kxai::Role::Assistant,
        parts: vec![
            Part::Opaque { provider: ProviderKind::Anthropic, data: json!({"type": "server_tool_use", "name": "web_search", "input": {"query": "x"}}) },
            Part::Opaque {
                provider: ProviderKind::Anthropic,
                data: json!({"type": "text", "text": "Laut Datenblatt", "citations": [cited("https://www.belimo.com/nv24a", Some("NV24A-MP Datenblatt")), cited("https://www.belimo.com/nv24a", None)]}),
            },
            Part::Opaque {
                provider: ProviderKind::Anthropic,
                data: json!({"type": "text", "text": " und weiter", "citations": [cited("https://siemens.com/x?a=1", None), cited("javascript:alert(1)", Some("böse")), cited("file:///C:/geheim.txt", None)]}),
            },
            Part::Text("ohne Quelle".into()),
        ],
    };
    let s = chat::sources_of(&m);
    assert_eq!(s.len(), 2, "{s:?}");
    assert_eq!((s[0].title.as_str(), s[0].url.as_str()), ("NV24A-MP Datenblatt", "https://www.belimo.com/nv24a"));
    assert_eq!(s[1].title, "siemens.com", "ohne Titel zeigt der Rechnername");
    assert!(chat::sources_of(&Message::user_text("x")).is_empty());
}

// ------------------------------------------------------------------ Voice: calculation

fn sine(rate: u32, hz: f32, secs: f32) -> Vec<f32> {
    (0..(rate as f32 * secs) as usize).map(|i| (i as f32 / rate as f32 * hz * std::f32::consts::TAU).sin() * 0.5).collect()
}

#[test]
fn recording_math_mixes_resamples_and_scales_the_level() {
    let mut out = Vec::new();
    kv::downmix_into(&[1.0, 0.0, 0.5, 0.5, -1.0, 1.0], 2, &mut out);
    assert_eq!(out, vec![0.5, 0.5, 0.0]);
    let mut q = Vec::new();
    kv::downmix_into(&[1.0, 1.0, 1.0, 1.0, 0.3, 0.3], 4, &mut q);
    assert_eq!(q, vec![1.0], "ein unvollständiger letzter Frame fällt weg");
    for (from, secs) in [(48_000u32, 1.0f32), (44_100, 1.0), (96_000, 0.5), (8_000, 1.0)] {
        let r = kv::resample(&sine(from, 440.0, secs), from, kv::TARGET_RATE);
        let want = (secs * kv::TARGET_RATE as f32).round() as usize;
        assert!((r.len() as i64 - want as i64).abs() <= 1, "{from}: {} statt {want}", r.len());
    }
    assert!(kv::resample(&[], 48_000, 16_000).is_empty() && kv::resample(&[0.1], 0, 16_000).is_empty());
    let keep = kv::resample(&sine(48_000, 440.0, 0.5), 48_000, kv::TARGET_RATE);
    assert!(kv::rms(&keep) > 0.33, "ein Sprachton bleibt");
    assert!(kv::rms(&kv::resample(&sine(48_000, 20_000.0, 0.5), 48_000, kv::TARGET_RATE)) < 0.15, "was 16 kHz nicht trägt, wird gedämpft");
    assert_eq!((kv::level_unit(0.0), kv::level_unit(1.0)), (0.0, 1.0));
    assert!(kv::level_unit(0.001) < kv::level_unit(0.01) && kv::level_unit(0.01) > 0.15);
}

#[test]
fn recordings_without_speech_are_not_sent() {
    assert!(kv::recording_problem(&Audio { sample_rate: 16_000, samples: vec![0.1; 1000] }).unwrap().contains("Zu kurz"));
    assert!(kv::recording_problem(&Audio { sample_rate: 16_000, samples: vec![0.0; 32_000] }).unwrap().contains("kein Ton"));
    // only noise just above the threshold, but without louder places: no speech
    assert!(kv::recording_problem(&Audio { sample_rate: 16_000, samples: vec![0.0005; 32_000] }).is_some());
    assert_eq!(
        kv::recording_problem(&{
            let mut s = vec![0.0f32; 16_000];
            s.extend(sine(16_000, 220.0, 1.0));
            Audio { sample_rate: 16_000, samples: s }
        }),
        None
    );
}

#[test]
fn spoken_text_drops_markdown_and_starts_short() {
    let t = "## Ergebnis\n\n**Fertig:** Das Schütz `-K1` steht auf Blatt 3.\n\n```json\n{\"a\": 1}\n```\n- erster Punkt\n- zweiter Punkt";
    assert_eq!(kv::speakable(t), "Ergebnis Fertig: Das Schütz -K1 steht auf Blatt 3. erster Punkt zweiter Punkt");
    assert_eq!(kv::speakable("  \n \n"), "");
    let t = "Fertig. Ich habe das Schütz -K1 auf Blatt 3 gesetzt, z. B. mit Spule an N. Danach folgen die Klemmen -X1:1 bis -X1:4. Prüfe bitte den Querverweis. Alles andere bleibt.";
    let c = kv::speech_chunks(t, 200);
    assert_eq!(c[0], "Fertig. Ich habe das Schütz -K1 auf Blatt 3 gesetzt, z. B. mit Spule an N.");
    assert_eq!(c.concat().replace(' ', ""), t.replace(' ', ""));
    assert!(kv::voice_chunks("").is_empty());
    let long = kv::speakable(&"Dies ist ein Satz mit etwas Inhalt. ".repeat(60));
    assert!(long.chars().count() <= kv::MAX_SPEECH_CHARS && long.ends_with('.'));
}

// ------------------------------------------------------------------ Voice: setting and tasks

#[test]
fn the_voice_setting_is_checked_saved_and_reloaded() {
    let (mut w, _, _) = fresh("voice", "http://127.0.0.1:9/v1");
    let i = w.voice_info();
    assert!(!i.ready && i.problem.contains("ausgeschaltet"));
    assert_eq!(i.providers.len(), 1, "nur Anbieter, die Sprache erkennen");
    assert!(i.voices.contains(&"coral") && i.tts_models.contains(&"tts-1"));
    // on, but without provider / with Anthropic / without model
    let on = VoiceConfig { enabled: true, ..VoiceConfig::default() };
    assert!(w.voice_set(on.clone()).unwrap_err().contains("Anbieter"));
    let mut cfg = AiConfig::default();
    cfg.providers.push(ProviderConfig::new(ProviderKind::OpenAiCompatible, "lokal"));
    let saved = w.ai.config.clone();
    w.ai.config = cfg;
    assert!(w.voice_set(VoiceConfig { stt_provider: "anthropic".into(), ..on.clone() }).unwrap_err().contains("kann keine Sprache erkennen"));
    w.ai.config = saved;
    assert!(w.voice_set(VoiceConfig { stt_provider: "lokal".into(), stt_model: " ".into(), ..on.clone() }).unwrap_err().contains("Erkennungsmodell"));
    assert!(w.voice_set(VoiceConfig { stt_provider: "lokal".into(), language: "viel zu lang hier".into(), ..on.clone() }).unwrap_err().contains("Kürzel"));
    // valid: taken over and saved
    let good = VoiceConfig { stt_provider: "lokal".into(), language: " de ".into(), speak_replies: true, ..on };
    w.voice_set(good).unwrap();
    assert!(w.voice_info().ready, "{}", w.voice_info().problem);
    assert_eq!(w.ai.config.voice.language, "de");
    let path = w.ai.voice_path.clone().unwrap();
    let back = kv::load_voice_file(&path).unwrap();
    assert!(back.enabled && back.speak_replies && back.stt_provider == "lokal");
    assert!(!std::fs::read_to_string(&path).unwrap().to_lowercase().contains("key"), "die Datei kennt keine Schlüssel");
    // a broken file is ignored
    std::fs::write(&path, "{kaputt").unwrap();
    assert!(kv::load_voice_file(&path).is_none());
    assert!(kv::load_voice_file(&path.with_file_name("nicht-da.json")).is_none());
}

#[test]
fn recognition_runs_against_the_provider_and_explains_failures() {
    let (base, server) = serve_once(200, "application/json", r#"{"text": " Zeichne ein Schütz -K1 "}"#.as_bytes().to_vec());
    let (mut w, _, _) = fresh("stt", &base);
    // switched off: a hint
    assert!(w.voice_stt_job().err().unwrap().contains("ausgeschaltet"));
    w.voice_set(VoiceConfig { enabled: true, stt_provider: "lokal".into(), ..VoiceConfig::default() }).unwrap();
    let job = w.voice_stt_job().unwrap();
    // silence does not go to the network
    assert!(job.run(Audio { sample_rate: 16_000, samples: vec![0.0; 32_000] }).unwrap_err().contains("kein Ton"));
    // speech: the text comes back cleaned, language and technical terms go along
    let mut s = vec![0.0f32; 16_000];
    s.extend(sine(16_000, 220.0, 1.0));
    let text = job.run(Audio { sample_rate: 16_000, samples: s }).unwrap();
    assert_eq!(text, "Zeichne ein Schütz -K1");
    let (head, body) = server.join().unwrap();
    assert!(head.starts_with("POST /v1/audio/transcriptions"), "{head}");
    let body = String::from_utf8_lossy(&body).to_string();
    assert!(body.contains("whisper-1") && body.contains("name=\"language\"\r\n\r\nde") && body.contains("Klemmleiste"), "{}", &body[..body.len().min(400)]);
}

#[test]
fn recognition_errors_are_german_sentences() {
    let (base, server) = serve_once(401, "application/json", br#"{"error": {"message": "Incorrect API key"}}"#.to_vec());
    let (mut w, _, _) = fresh("stt401", &base);
    w.voice_set(VoiceConfig { enabled: true, stt_provider: "lokal".into(), ..VoiceConfig::default() }).unwrap();
    let mut s = vec![0.0f32; 16_000];
    s.extend(sine(16_000, 220.0, 1.0));
    let e = w.voice_stt_job().unwrap().run(Audio { sample_rate: 16_000, samples: s }).unwrap_err();
    assert!(e.starts_with("Spracherkennung:"), "{e}");
    server.join().unwrap();
    // "nothing understood" when the service only returns filler phrases
    let (base, server) = serve_once(200, "application/json", br#"{"text": "Untertitel im Auftrag des ZDF"}"#.to_vec());
    let (mut w, _, _) = fresh("stt-empty", &base);
    w.voice_set(VoiceConfig { enabled: true, stt_provider: "lokal".into(), ..VoiceConfig::default() }).unwrap();
    let mut s = vec![0.0f32; 16_000];
    s.extend(sine(16_000, 220.0, 1.0));
    let e = w.voice_stt_job().unwrap().run(Audio { sample_rate: 16_000, samples: s }).unwrap_err();
    assert!(e.contains("Nichts verstanden"), "{e}");
    server.join().unwrap();
}

#[test]
fn the_ai_voice_returns_a_wav_and_falls_back_to_the_system_voice() {
    let pcm: Vec<u8> = (0..2400i16).flat_map(|i| (i * 10).to_le_bytes()).collect();
    let (base, server) = serve_once(200, "audio/pcm", pcm);
    let (mut w, _, _) = fresh("tts", &base);
    // system voice chosen: no job for the AI voice
    w.voice_set(VoiceConfig { ai_voice: false, ..VoiceConfig::default() }).unwrap();
    assert!(w.voice_tts_job().unwrap().is_none());
    // AI voice without provider: hint instead of a crash
    w.ai.config.voice.ai_voice = true;
    w.ai.config.voice.stt_provider.clear();
    assert!(w.voice_tts_job().err().unwrap().contains("Anbieter"));
    // trial listening with the draft before it is saved
    let draft = VoiceConfig { stt_provider: "lokal".into(), ai_voice: true, ..VoiceConfig::default() };
    let job = w.voice_tts_job_with(&draft).unwrap().unwrap();
    let wav = job.wav("Hallo, das ist ein Test.").unwrap();
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(wav.len(), 44 + 2400 * 2);
    let (head, body) = server.join().unwrap();
    assert!(head.starts_with("POST /v1/audio/speech"), "{head}");
    assert!(String::from_utf8_lossy(&body).contains("Hallo, das ist ein Test."));
}

#[test]
fn working_sessions_report_their_state_in_the_options() {
    let (base, server) = serve_once(200, "application/json", answer("fertig"));
    let (mut w, _, sid) = fresh("working", &base);
    w.ai_send(sid, "Hallo", 1).unwrap();
    assert!(w.ai_chat_options(sid).unwrap().working);
    assert_eq!(w.ai.sessions[0].status, Status::Running);
    wait_done(&mut w);
    assert!(!w.ai_chat_options(sid).unwrap().working);
    server.join().unwrap();
}
