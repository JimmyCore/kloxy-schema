//! OpenAI-kompatible Chat-Completions-Schnittstelle.
//!
//! Deckt alles ab, was `/v1/chat/completions` spricht: Mistral, OpenRouter,
//! Groq, Together, vLLM, Ollama, LM Studio u. a. Bewusst nur der gemeinsame
//! Kern (keine Denkstufe, kein Token-Limit), damit möglichst viele Server
//! funktionieren. Ob ein lokales Modell gut genug zeichnet, testet der Kunde.

use super::http;
use super::sse::Event;
use super::{run_stream, Accumulate, Backend, Delta, ErrorKind, LlmError};
use crate::chat::{AttachKind, ChatReply, ChatRequest, Message, Part, Role, Stop, Usage};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(crate) struct Compat {
    pub base: String,
    /// leer = ohne Anmeldung (lokale Server)
    pub key: String,
}

impl Compat {
    fn post_stream(&self, req: &ChatRequest, usage: bool, on_delta: &mut dyn FnMut(Delta)) -> Result<ChatReply, LlmError> {
        let h = self.headers();
        let h: Vec<(&str, &str)> = h.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let mut b = body(req);
        b["stream"] = json!(true);
        if usage {
            b["stream_options"] = json!({"include_usage": true});
        }
        run_stream(&format!("{}/chat/completions", self.base), &h, &b, Stream::default(), parse, on_delta)
    }

    fn headers(&self) -> Vec<(&'static str, String)> {
        if self.key.is_empty() {
            Vec::new()
        } else {
            vec![("Authorization", format!("Bearer {}", self.key))]
        }
    }
}

impl Backend for Compat {
    fn complete(&self, req: &ChatRequest) -> Result<ChatReply, LlmError> {
        let h = self.headers();
        let h: Vec<(&str, &str)> = h.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let r = http::post(&format!("{}/chat/completions", self.base), &h, &body(req))?;
        if r.status != 200 {
            return Err(http::error_of(&r));
        }
        Ok(parse(&r.json))
    }

    fn stream(&self, req: &ChatRequest, on_delta: &mut dyn FnMut(Delta)) -> Result<ChatReply, LlmError> {
        // `stream_options` (Nutzungszahlen im Strom) kennen nicht alle Server: bei Ablehnung ohne wiederholen
        match self.post_stream(req, true, &mut *on_delta) {
            Err(e) if e.kind == ErrorKind::BadRequest => self.post_stream(req, false, on_delta),
            r => r,
        }
    }

    fn list_models(&self) -> Result<Vec<String>, LlmError> {
        let h = self.headers();
        let h: Vec<(&str, &str)> = h.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let r = http::get(&format!("{}/models", self.base), &h)?;
        if r.status != 200 {
            return Err(http::error_of(&r));
        }
        Ok(http::model_ids(&r.json))
    }
}

fn messages(req: &ChatRequest) -> Vec<Value> {
    let mut out = vec![json!({"role": "system", "content": req.system})];
    for m in &req.messages {
        match m.role {
            Role::User => {
                // Werkzeugergebnisse als eigene `tool`-Nachrichten direkt nach dem Aufruf
                for p in &m.parts {
                    if let Part::ToolResult { id, content, is_error } = p {
                        let c = if *is_error { format!("FEHLER: {content}") } else { content.clone() };
                        out.push(json!({"role": "tool", "tool_call_id": id, "content": c}));
                    }
                }
                // Textdateien als Text, Bilder als `image_url` (Vision-Modelle); PDFs
                // lesen diese Server nicht selbst: ein Hinweis, damit das Modell es sagt
                let mut text = String::new();
                let mut images = Vec::new();
                for a in m.attachments() {
                    match a.kind() {
                        AttachKind::Text => text.push_str(&format!("[Datei {}]\n{}\n\n", a.name, a.text().unwrap_or_default())),
                        AttachKind::Image => images.push(json!({"type": "image_url", "image_url": {"url": a.data_url()}})),
                        AttachKind::Pdf => {
                            text.push_str(&format!("[Angehängtes PDF „{}“: dieser Anbieter kann PDFs nicht lesen. Bitte den Nutzer, die Angaben als Text oder Bild zu geben.]\n\n", a.name))
                        }
                    }
                }
                text.push_str(&m.text());
                if !images.is_empty() {
                    let mut c = vec![json!({"type": "text", "text": text})];
                    c.extend(images);
                    out.push(json!({"role": "user", "content": c}));
                } else if !text.is_empty() {
                    out.push(json!({"role": "user", "content": text}));
                }
            }
            Role::Assistant => {
                let text = m.text();
                let calls: Vec<Value> = m.tool_calls().into_iter().map(|(id, name, input)| json!({"id": id, "type": "function", "function": {"name": name, "arguments": input.to_string()}})).collect();
                let mut a = json!({"role": "assistant", "content": if text.is_empty() { Value::Null } else { json!(text) }});
                if !calls.is_empty() {
                    a["tool_calls"] = Value::Array(calls);
                }
                out.push(a);
            }
        }
    }
    out
}

#[cfg(test)]
#[test]
fn images_as_parts_pdf_as_note() {
    use crate::chat::Attachment;
    let png = Attachment::from_bytes("a.png", &[0x89, b'P', b'N', b'G']).unwrap();
    let pdf = Attachment::from_bytes("d.pdf", b"%PDF").unwrap();
    let req = ChatRequest { model: "m".into(), messages: vec![Message::user_with("Was ist das?", vec![png, pdf])], ..Default::default() };
    let m = &messages(&req)[1];
    let c = m["content"].as_array().unwrap();
    assert!(c[0]["text"].as_str().unwrap().contains("kann PDFs nicht lesen"));
    assert!(c[0]["text"].as_str().unwrap().ends_with("Was ist das?"));
    assert_eq!(c[1]["type"], "image_url");
    // ohne Bilder bleibt der Inhalt eine Zeichenkette (alle Server verstehen das)
    let req = ChatRequest { model: "m".into(), messages: vec![Message::user_text("Hallo")], ..Default::default() };
    assert_eq!(messages(&req)[1]["content"], "Hallo");
}

pub(crate) fn body(req: &ChatRequest) -> Value {
    let mut b = json!({"model": req.model, "messages": messages(req)});
    if !req.tools.is_empty() {
        b["tools"] = Value::Array(req.tools.iter().map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.parameters}})).collect());
    }
    b
}

pub(crate) fn parse(v: &Value) -> ChatReply {
    let choice = &v["choices"][0];
    let msg = &choice["message"];
    let mut parts = Vec::new();
    if let Some(t) = msg["content"].as_str().filter(|t| !t.trim().is_empty()) {
        parts.push(Part::Text(t.to_string()));
    }
    for (n, c) in msg["tool_calls"].as_array().into_iter().flatten().enumerate() {
        let f = &c["function"];
        // manche Server liefern die Argumente als Objekt statt als Zeichenkette
        let input = match &f["arguments"] {
            Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
            Value::Object(_) => f["arguments"].clone(),
            _ => Value::Null,
        };
        let id = c["id"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| format!("call_{n}"));
        parts.push(Part::ToolCall { id, name: f["name"].as_str().unwrap_or("").into(), input });
    }
    let has_calls = parts.iter().any(|p| matches!(p, Part::ToolCall { .. }));
    let stop = match choice["finish_reason"].as_str().unwrap_or("stop") {
        "stop" | "tool_calls" if has_calls => Stop::ToolUse,
        "stop" | "tool_calls" => Stop::EndTurn,
        "length" => Stop::MaxTokens,
        "content_filter" => Stop::Refusal,
        o => Stop::Other(o.into()),
    };
    let u = &v["usage"];
    let total_in = u["prompt_tokens"].as_u64().unwrap_or(0);
    let cached = u["prompt_tokens_details"]["cached_tokens"].as_u64().unwrap_or(0);
    ChatReply {
        message: Message { role: Role::Assistant, parts },
        stop,
        usage: Usage { input: total_in.saturating_sub(cached), output: u["completion_tokens"].as_u64().unwrap_or(0), cache_read: cached, cache_write: 0 },
    }
}

/// Strom von Chat Completions (`chat.completion.chunk`): Text und Werkzeugaufrufe
/// (Fragmente nach `index`) werden zu derselben Antwort zusammengesetzt wie die
/// nicht-streamende, dann durch `parse`.
#[derive(Default)]
struct Stream {
    content: String,
    /// index -> (id, Name, Argumente als Text)
    calls: BTreeMap<u64, (String, String, String)>,
    finish: Option<String>,
    usage: Value,
    done: bool,
}

impl Accumulate for Stream {
    fn feed(&mut self, ev: &Event, on_delta: &mut dyn FnMut(Delta)) -> Result<bool, LlmError> {
        if ev.data.trim() == "[DONE]" {
            self.done = true;
            return Ok(false);
        }
        let v: Value =
            serde_json::from_str(&ev.data).map_err(|_| LlmError::new(ErrorKind::Parse, 0, format!("Unlesbares Ereignis im Antwortstrom: {}", ev.data.chars().take(200).collect::<String>())))?;
        if v["error"].is_object() || v["error"].is_string() {
            let e = &v["error"];
            let msg = e["message"].as_str().or_else(|| e.as_str()).unwrap_or("Fehler im Antwortstrom");
            return Err(LlmError::from_stream(e["type"].as_str().or_else(|| e["code"].as_str()).unwrap_or(""), msg));
        }
        if !v["usage"].is_null() {
            self.usage = v["usage"].clone();
        }
        let choice = &v["choices"][0];
        let d = &choice["delta"];
        if let Some(t) = d["content"].as_str().filter(|t| !t.is_empty()) {
            self.content.push_str(t);
            on_delta(Delta::Text(t.into()));
        }
        // manche Server (DeepSeek, vLLM, Ollama) schicken den Gedankengang separat
        if let Some(t) = d["reasoning_content"].as_str().or_else(|| d["reasoning"].as_str()).filter(|t| !t.is_empty()) {
            on_delta(Delta::Thinking(t.into()));
        }
        for (n, c) in d["tool_calls"].as_array().into_iter().flatten().enumerate() {
            let e = self.calls.entry(c["index"].as_u64().unwrap_or(n as u64)).or_default();
            if let Some(id) = c["id"].as_str().filter(|s| !s.is_empty()) {
                if e.0.is_empty() {
                    e.0 = id.into();
                }
            }
            let f = &c["function"];
            if let Some(name) = f["name"].as_str().filter(|s| !s.is_empty()) {
                if e.1.is_empty() {
                    e.1 = name.into();
                }
            }
            match &f["arguments"] {
                Value::String(a) => e.2.push_str(a),
                // Server, die die Argumente als fertiges Objekt schicken
                o @ Value::Object(_) => e.2 = o.to_string(),
                _ => {}
            }
        }
        if let Some(f) = choice["finish_reason"].as_str() {
            self.finish = Some(f.into());
        }
        Ok(true)
    }

    fn finish(self) -> Result<ChatReply, LlmError> {
        if (!self.done || !self.calls.is_empty()) && self.finish.is_none() {
            return Err(LlmError::cut_off());
        }
        let calls: Vec<Value> = self.calls.into_values().map(|(id, name, args)| json!({"id": id, "type": "function", "function": {"name": name, "arguments": args}})).collect();
        let mut message = json!({"content": self.content});
        if !calls.is_empty() {
            message["tool_calls"] = Value::Array(calls);
        }
        Ok(parse(&json!({"choices": [{"finish_reason": self.finish.unwrap_or_else(|| "stop".into()), "message": message}], "usage": self.usage})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ToolSpec;

    #[test]
    fn tool_round_trip() {
        let reply = parse(&json!({
            "choices": [{"finish_reason": "tool_calls", "message": {"role": "assistant", "content": null,
                "tool_calls": [{"id": "", "type": "function", "function": {"name": "place_symbol", "arguments": {"symbol_id": "ETM005", "x": 100, "y": 200}}}]}}],
            "usage": {"prompt_tokens": 50, "completion_tokens": 9}
        }));
        assert_eq!(reply.stop, Stop::ToolUse);
        let calls = reply.message.tool_calls();
        assert_eq!(calls[0].0, "call_0");
        assert_eq!(calls[0].2["x"], 100);
        let results = Message { role: Role::User, parts: vec![Part::ToolResult { id: "call_0".into(), content: "{\"ok\":true}".into(), is_error: false }, Part::Text("[System] weiter".into())] };
        let req = ChatRequest {
            model: "qwen".into(),
            effort: "low".into(),
            system: "sys".into(),
            tools: vec![ToolSpec::new("place_symbol", "d", json!({}), &[])],
            messages: vec![Message::user_text("Motor"), reply.message, results],
            max_tokens: 100,
            web: Default::default(),
        };
        let b = body(&req);
        let m = b["messages"].as_array().unwrap();
        assert_eq!(m[0]["role"], "system");
        assert_eq!(m[2]["content"], Value::Null);
        assert_eq!(m[2]["tool_calls"][0]["function"]["arguments"], "{\"symbol_id\":\"ETM005\",\"x\":100,\"y\":200}");
        assert_eq!((m[3]["role"].as_str(), m[4]["role"].as_str()), (Some("tool"), Some("user")));
        assert_eq!(b["tools"][0]["function"]["name"], "place_symbol");
        assert!(b.get("max_tokens").is_none());
    }

    #[test]
    fn stream_equals_plain_reply_with_tool_fragments() {
        let s = r#"data: {"choices":[{"index":0,"delta":{"role":"assistant","content":"Ich "},"finish_reason":null}]}

data: {"choices":[{"index":0,"delta":{"content":"setze den Motor."},"finish_reason":null}]}

data: {"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"id":"call_a","type":"function","function":{"name":"place_symbol","arguments":""}}]},"finish_reason":null}]}

data: {"choices":[{"index":0,"delta":{"tool_calls":[{"index":1,"id":"call_b","type":"function","function":{"name":"get_page","arguments":"{\"pa"}}]},"finish_reason":null}]}

data: {"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"function":{"arguments":"{\"symbol_id\":\"ETM005\","}}]},"finish_reason":null}]}

data: {"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"x\":100,\"y\":200}"}},{"index":1,"function":{"arguments":"ge\":3}"}}]},"finish_reason":null}]}

data: {"choices":[{"index":0,"delta":{},"finish_reason":"tool_calls"}]}

data: {"choices":[],"usage":{"prompt_tokens":50,"completion_tokens":9,"prompt_tokens_details":{"cached_tokens":10}}}

data: [DONE]

"#;
        let want = parse(&json!({
            "choices": [{"finish_reason": "tool_calls", "message": {"role": "assistant", "content": "Ich setze den Motor.",
                "tool_calls": [
                    {"id": "call_a", "type": "function", "function": {"name": "place_symbol", "arguments": "{\"symbol_id\":\"ETM005\",\"x\":100,\"y\":200}"}},
                    {"id": "call_b", "type": "function", "function": {"name": "get_page", "arguments": "{\"page\":3}"}}]}}],
            "usage": {"prompt_tokens": 50, "completion_tokens": 9, "prompt_tokens_details": {"cached_tokens": 10}}
        }));
        let (r, deltas) = crate::provider::replay(Stream::default(), s);
        let r = r.unwrap();
        assert_eq!(r.message, want.message);
        assert_eq!((r.stop.clone(), r.usage), (want.stop, want.usage));
        assert_eq!(r.stop, Stop::ToolUse);
        assert_eq!(r.message.tool_calls()[1].2["page"], 3);
        assert_eq!(deltas, vec![Delta::Text("Ich ".into()), Delta::Text("setze den Motor.".into())]);
    }

    #[test]
    fn stream_plain_text_error_and_cut_off() {
        let (r, _) = crate::provider::replay(Stream::default(), "data: {\"choices\":[{\"delta\":{\"content\":\"Hallo\"}}]}\n\ndata: {\"choices\":[{\"delta\":{},\"finish_reason\":\"length\"}]}\n\n");
        let r = r.unwrap();
        assert_eq!((r.stop, r.message.text()), (Stop::MaxTokens, "Hallo".to_string()));
        let (r, _) = crate::provider::replay(Stream::default(), "data: {\"error\":{\"message\":\"Modell weg\",\"type\":\"server_error\"}}\n\n");
        assert_eq!(r.unwrap_err().kind, ErrorKind::Server);
        let (r, _) = crate::provider::replay(Stream::default(), "data: {\"choices\":[{\"delta\":{\"content\":\"ha\"}}]}\n\n");
        assert_eq!(r.unwrap_err().kind, ErrorKind::Network);
    }

    #[test]
    fn plain_answer() {
        let r = parse(&json!({"choices": [{"finish_reason": "stop", "message": {"content": "Hallo"}}]}));
        assert_eq!((r.stop, r.message.text()), (Stop::EndTurn, "Hallo".to_string()));
        assert_eq!(parse(&json!({"choices": [{"finish_reason": "length", "message": {"content": "…"}}]})).stop, Stop::MaxTokens);
    }
}
