//! Anthropic Messages API (rohes HTTP; es gibt kein offizielles Rust-SDK).

use super::http::{self, Resp};
use super::sse::Event;
use super::{run_stream, Accumulate, Backend, Delta, LlmError};
use crate::chat::{AttachKind, Attachment, ChatReply, ChatRequest, Message, Part, Role, Stop, Usage, WebTools};
use crate::config::ProviderKind;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

const API_VERSION: &str = "2026-10-21";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
/// Seitenabruf in der Grundversion (Modelle ohne dynamisches Filtern)
const WEB_FETCH_BETA: &str = "web-fetch-2025-09-10";
const KIND: ProviderKind = ProviderKind::Anthropic;

pub(crate) struct Anthropic {
    pub base: String,
    pub key: String,
}

/// Varianten einer Anfrage, die ein Konto oder Modell ablehnen kann; bei einer
/// Ablehnung wird ohne bzw. mit der einfacheren Fassung wiederholt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Variant {
    /// serverseitiger Ersatz bei Ablehnung
    pub fallbacks: bool,
    /// Websuche/-abruf in der Grundversion (ohne dynamisches Filtern)
    pub basic_web: bool,
}

impl Variant {
    fn first(req: &ChatRequest) -> Self {
        // Serverseitiger Ersatz bei Ablehnung ist Standard; Haiku hat keinen, und
        // das dynamische Filtern der Websuche bieten nur die grossen Modelle.
        let haiku = req.model.contains("haiku");
        Variant { fallbacks: !haiku, basic_web: haiku }
    }

    /// Nächster Versuch nach einem Fehler, oder None.
    fn retry(self, req: &ChatRequest, e: &LlmError) -> Option<Self> {
        if e.status != 400 {
            return None;
        }
        let m = e.message.to_lowercase();
        if self.fallbacks && m.contains("fallback") {
            return Some(Variant { fallbacks: false, ..self });
        }
        if req.web.any() && !self.basic_web && (m.contains("web_search") || m.contains("web_fetch") || m.contains("tools.")) {
            return Some(Variant { basic_web: true, ..self });
        }
        None
    }
}

impl Backend for Anthropic {
    fn complete(&self, req: &ChatRequest) -> Result<ChatReply, LlmError> {
        let mut v = Variant::first(req);
        loop {
            match self.post(req, v) {
                Err(e) => match v.retry(req, &e) {
                    Some(n) => v = n,
                    None => return Err(e),
                },
                r => return r,
            }
        }
    }

    fn stream(&self, req: &ChatRequest, on_delta: &mut dyn FnMut(Delta)) -> Result<ChatReply, LlmError> {
        let mut v = Variant::first(req);
        // HTTP-Fehler kommen vor dem Strom, die Wiederholung sendet also noch nichts an `on_delta`
        loop {
            match self.post_stream(req, v, &mut *on_delta) {
                Err(e) => match v.retry(req, &e) {
                    Some(n) => v = n,
                    None => return Err(e),
                },
                r => return r,
            }
        }
    }

    fn list_models(&self) -> Result<Vec<String>, LlmError> {
        let r = http::get(&format!("{}/models?limit=100", self.base), &[("x-api-key", &self.key), ("anthropic-version", API_VERSION)])?;
        if r.status != 200 {
            return Err(http::error_of(&r));
        }
        Ok(http::model_ids(&r.json))
    }
}

impl Anthropic {
    fn headers(&self, req: &ChatRequest, v: Variant) -> Vec<(String, String)> {
        let mut headers = vec![("x-api-key".to_string(), self.key.clone()), ("anthropic-version".to_string(), API_VERSION.to_string())];
        let mut betas = Vec::new();
        if v.fallbacks {
            betas.push(FALLBACK_BETA);
        }
        if v.basic_web && req.web.fetch {
            betas.push(WEB_FETCH_BETA);
        }
        if !betas.is_empty() {
            headers.push(("anthropic-beta".into(), betas.join(",")));
        }
        headers
    }

    fn post_stream(&self, req: &ChatRequest, v: Variant, on_delta: &mut dyn FnMut(Delta)) -> Result<ChatReply, LlmError> {
        let mut b = body(req, v);
        b["stream"] = json!(true);
        let h = self.headers(req, v);
        let h: Vec<(&str, &str)> = h.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        run_stream(&format!("{}/messages", self.base), &h, &b, Stream::default(), parse, on_delta)
    }

    fn post(&self, req: &ChatRequest, v: Variant) -> Result<ChatReply, LlmError> {
        let h = self.headers(req, v);
        let headers: Vec<(&str, &str)> = h.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let r: Resp = http::post(&format!("{}/messages", self.base), &headers, &body(req, v))?;
        if r.status != 200 {
            return Err(http::error_of(&r));
        }
        Ok(parse(&r.json))
    }
}

/// Anhang als Inhaltsblock: Bild, PDF-Dokument oder Text-Dokument.
fn attachment_block(a: &Attachment) -> Value {
    match a.kind() {
        AttachKind::Image => json!({"type": "image", "source": {"type": "base64", "media_type": a.media_type, "data": a.data}}),
        AttachKind::Pdf => json!({"type": "document", "source": {"type": "base64", "media_type": "application/pdf", "data": a.data}, "title": a.name}),
        AttachKind::Text => json!({"type": "document", "source": {"type": "text", "media_type": "text/plain", "data": a.text().unwrap_or_default()}, "title": a.name}),
    }
}

fn content_of(m: &Message) -> Vec<Value> {
    let mut out = Vec::new();
    // Werkzeugergebnisse müssen am Anfang einer Nutzer-Nachricht stehen, Dateien vor dem Text
    let results = m.parts.iter().filter(|p| matches!(p, Part::ToolResult { .. }));
    let files = m.parts.iter().filter(|p| matches!(p, Part::Attachment(_)));
    let rest = m.parts.iter().filter(|p| !matches!(p, Part::ToolResult { .. } | Part::Attachment(_)));
    for p in results.chain(files).chain(rest) {
        match p {
            Part::Attachment(a) => out.push(attachment_block(a)),
            Part::Text(t) if !t.is_empty() => out.push(json!({"type": "text", "text": t})),
            Part::Text(_) => {}
            Part::ToolCall { id, name, input } => out.push(json!({"type": "tool_use", "id": id, "name": name, "input": input})),
            Part::ToolResult { id, content, is_error } => {
                let mut b = json!({"type": "tool_result", "tool_use_id": id, "content": content});
                if *is_error {
                    b["is_error"] = json!(true);
                }
                out.push(b)
            }
            Part::Opaque { provider, data } if *provider == KIND => out.push(data.clone()),
            Part::Opaque { .. } => {}
        }
    }
    out
}

/// Server-Werkzeuge für Websuche und Seitenabruf.
fn web_tools(w: &WebTools, basic: bool) -> Vec<Value> {
    let mut v = Vec::new();
    let opts = |mut t: Value| {
        if w.max_uses > 0 {
            t["max_uses"] = json!(w.max_uses);
        }
        // nur eine der beiden Listen ist erlaubt
        if !w.allowed_domains.is_empty() {
            t["allowed_domains"] = json!(w.allowed_domains);
        } else if !w.blocked_domains.is_empty() {
            t["blocked_domains"] = json!(w.blocked_domains);
        }
        t
    };
    if w.search {
        v.push(opts(json!({"type": if basic { "web_search_20250305" } else { "web_search_20260209" }, "name": "web_search"})));
    }
    if w.fetch {
        v.push(opts(json!({"type": if basic { "web_fetch_20250910" } else { "web_fetch_20260209" }, "name": "web_fetch"})));
    }
    v
}

pub(crate) fn body(req: &ChatRequest, v: Variant) -> Value {
    let fallbacks = v.fallbacks;
    let messages: Vec<Value> =
        req.messages.iter().map(|m| (m, content_of(m))).filter(|(_, c)| !c.is_empty()).map(|(m, c)| json!({"role": if m.role == Role::User { "user" } else { "assistant" }, "content": c})).collect();
    let mut b = json!({
        "model": req.model,
        "max_tokens": req.max_tokens,
        "thinking": { "type": "adaptive" },
        "output_config": { "effort": if req.effort.is_empty() { "high" } else { req.effort.as_str() } },
        "system": req.system,
        "messages": messages,
        "cache_control": { "type": "ephemeral" },
    });
    let mut tools: Vec<Value> = req.tools.iter().map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.parameters})).collect();
    tools.extend(web_tools(&req.web, v.basic_web));
    if !tools.is_empty() {
        b["tools"] = Value::Array(tools);
    }
    if fallbacks {
        b["fallbacks"] = json!("default");
    }
    b
}

/// Ein Textblock ohne weitere Felder. Alles andere (auch leere Quellenangaben)
/// geht unverändert zurück, damit der Block Byte für Byte gleich bleibt.
fn is_plain_text(b: &Value) -> bool {
    b.as_object().map(|o| o.keys().all(|k| matches!(k.as_str(), "type" | "text"))).unwrap_or(true)
}

pub(crate) fn parse(v: &Value) -> ChatReply {
    let parts = v["content"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|b| match b["type"].as_str() {
                    // Text mit Quellenangaben (Websuche) geht Byte für Byte zurück: ein
                    // veränderter Block macht das frühere Denken ungültig (Fehler 400)
                    Some("text") if !is_plain_text(b) => Part::Opaque { provider: KIND, data: b.clone() },
                    Some("text") => Part::Text(b["text"].as_str().unwrap_or("").to_string()),
                    Some("tool_use") => Part::ToolCall { id: b["id"].as_str().unwrap_or("").into(), name: b["name"].as_str().unwrap_or("").into(), input: b["input"].clone() },
                    // thinking, redacted_thinking, Server-Werkzeuge …: unverändert zurückgeben
                    _ => Part::Opaque { provider: KIND, data: b.clone() },
                })
                .collect()
        })
        .unwrap_or_default();
    let stop = match v["stop_reason"].as_str().unwrap_or("") {
        "end_turn" | "stop_sequence" => Stop::EndTurn,
        "tool_use" => Stop::ToolUse,
        "max_tokens" => Stop::MaxTokens,
        "refusal" => Stop::Refusal,
        "pause_turn" => Stop::Pause,
        o => Stop::Other(o.into()),
    };
    let u = &v["usage"];
    let n = |k: &str| u[k].as_u64().unwrap_or(0);
    ChatReply {
        message: Message { role: Role::Assistant, parts },
        stop,
        usage: Usage { input: n("input_tokens"), output: n("output_tokens"), cache_read: n("cache_read_input_tokens"), cache_write: n("cache_creation_input_tokens") },
    }
}

/// Was ein Server-Werkzeug gerade tut, für die Anzeige („Websuche: …“, „Liest: …“).
pub(crate) fn server_activity(b: &Value) -> Option<String> {
    if b["type"] != "server_tool_use" {
        return None;
    }
    let i = &b["input"];
    match b["name"].as_str()? {
        "web_search" => Some(format!("Websuche: {}", i["query"].as_str().unwrap_or(""))),
        "web_fetch" => Some(format!("Liest: {}", i["url"].as_str().unwrap_or(""))),
        // dynamisches Filtern: die Suche wertet ihre Treffer mit Code aus
        n if n.contains("code_execution") => Some("Wertet die Treffer aus".into()),
        n => Some(n.to_string()),
    }
}

/// Baut aus den Strom-Ereignissen dieselbe JSON-Antwort wie die nicht-streamende
/// API (Blöcke nach `index`, Argumente aus `input_json_delta`, Signatur des Denkens,
/// Nutzung aus `message_start` und `message_delta`) und übergibt sie an `parse`.
#[derive(Default)]
struct Stream {
    /// Blöcke nach Index; dazu die bisher gesammelten Teile von `input_json_delta`
    blocks: BTreeMap<u64, (Value, String)>,
    usage: Map<String, Value>,
    stop_reason: Value,
    done: bool,
    /// schon Text ausgegeben (für den Absatz zwischen zwei Textblöcken)
    texted: bool,
    /// der letzte Block war Text (dann gehört ein neuer Textblock zum selben Absatz)
    prev_text: bool,
}

fn append(block: &mut Value, key: &str, more: &str) {
    let cur = block[key].as_str().unwrap_or("").to_string();
    block[key] = Value::String(cur + more);
}

impl Stream {
    fn merge_usage(&mut self, u: &Value) {
        for (k, v) in u.as_object().into_iter().flatten() {
            if !v.is_null() {
                self.usage.insert(k.clone(), v.clone());
            }
        }
    }
}

impl Accumulate for Stream {
    fn feed(&mut self, ev: &Event, on_delta: &mut dyn FnMut(Delta)) -> Result<bool, LlmError> {
        let v: Value =
            serde_json::from_str(&ev.data).map_err(|_| LlmError::new(super::ErrorKind::Parse, 0, format!("Unlesbares Ereignis im Antwortstrom: {}", ev.data.chars().take(200).collect::<String>())))?;
        let kind = v["type"].as_str().unwrap_or(&ev.name);
        let index = v["index"].as_u64().unwrap_or(0);
        match kind {
            "message_start" => self.merge_usage(&v["message"]["usage"]),
            "content_block_start" => {
                let mut b = v["content_block"].clone();
                let is_text = b["type"] == "text";
                if is_text {
                    if self.texted && !self.prev_text {
                        on_delta(Delta::Text("\n\n".into()));
                    }
                    self.texted = true;
                    if let Some(t) = b["text"].as_str().filter(|t| !t.is_empty()) {
                        on_delta(Delta::Text(t.into()));
                    }
                }
                if b["type"] == "thinking" {
                    // Felder immer anlegen, damit der zurückgegebene Block vollständig ist
                    b["thinking"] = json!(b["thinking"].as_str().unwrap_or(""));
                    b["signature"] = json!(b["signature"].as_str().unwrap_or(""));
                }
                self.prev_text = is_text;
                self.blocks.insert(index, (b, String::new()));
            }
            "content_block_delta" => {
                let d = &v["delta"];
                if let Some((b, json_buf)) = self.blocks.get_mut(&index) {
                    match d["type"].as_str() {
                        Some("text_delta") => {
                            let t = d["text"].as_str().unwrap_or("");
                            append(b, "text", t);
                            on_delta(Delta::Text(t.into()));
                        }
                        Some("thinking_delta") => {
                            let t = d["thinking"].as_str().unwrap_or("");
                            append(b, "thinking", t);
                            on_delta(Delta::Thinking(t.into()));
                        }
                        Some("signature_delta") => append(b, "signature", d["signature"].as_str().unwrap_or("")),
                        Some("input_json_delta") => json_buf.push_str(d["partial_json"].as_str().unwrap_or("")),
                        // Quellenangaben gehören zum Block (er muss unverändert zurück)
                        Some("citations_delta") => {
                            if !b["citations"].is_array() {
                                b["citations"] = json!([]);
                            }
                            if let Some(a) = b["citations"].as_array_mut() {
                                a.push(d["citation"].clone());
                            }
                        }
                        _ => {}
                    }
                }
            }
            "content_block_stop" => {
                if let Some((b, json_buf)) = self.blocks.get_mut(&index) {
                    if !json_buf.trim().is_empty() {
                        b["input"] = serde_json::from_str(json_buf).map_err(|e| LlmError::new(super::ErrorKind::Parse, 0, format!("Werkzeug-Eingabe im Antwortstrom unlesbar: {e}")))?;
                    }
                    json_buf.clear();
                    if let Some(a) = server_activity(b) {
                        on_delta(Delta::Activity(a));
                    }
                }
            }
            "message_delta" => {
                if !v["delta"]["stop_reason"].is_null() {
                    self.stop_reason = v["delta"]["stop_reason"].clone();
                }
                self.merge_usage(&v["usage"]);
            }
            "message_stop" => {
                self.done = true;
                return Ok(false);
            }
            "error" => {
                let e = &v["error"];
                return Err(LlmError::from_stream(e["type"].as_str().unwrap_or(""), e["message"].as_str().unwrap_or("Fehler im Antwortstrom")));
            }
            // ping und unbekannte Ereignisse
            _ => {}
        }
        Ok(true)
    }

    fn finish(self) -> Result<ChatReply, LlmError> {
        if !self.done {
            return Err(LlmError::cut_off());
        }
        let content: Vec<Value> = self.blocks.into_values().map(|(b, _)| b).collect();
        Ok(parse(&json!({"content": content, "stop_reason": self.stop_reason, "usage": self.usage})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ToolSpec;

    fn req(messages: Vec<Message>) -> ChatRequest {
        ChatRequest {
            model: "claude-opus-5-5".into(),
            effort: String::new(),
            system: "sys".into(),
            tools: vec![ToolSpec::new("get_page", "d", json!({}), &[])],
            messages,
            max_tokens: 1000,
            web: Default::default(),
        }
    }

    #[test]
    fn roundtrip_keeps_thinking_and_orders_results_first() {
        let reply = parse(&json!({
            "content": [
                {"type": "thinking", "thinking": "…", "signature": "sig"},
                {"type": "text", "text": "Ich lese das Blatt."},
                {"type": "tool_use", "id": "toolu_1", "name": "get_page", "input": {}}
            ],
            "stop_reason": "tool_use",
            "usage": {"input_tokens": 10, "output_tokens": 5, "cache_read_input_tokens": 3}
        }));
        assert_eq!(reply.stop, Stop::ToolUse);
        assert_eq!(reply.usage.input_total(), 13);
        assert_eq!(reply.message.tool_calls().len(), 1);
        let user = Message { role: Role::User, parts: vec![Part::Text("[System] ok".into()), Part::ToolResult { id: "toolu_1".into(), content: "{}".into(), is_error: true }] };
        let b = body(&req(vec![Message::user_text("Zeichne"), reply.message, user]), Variant { fallbacks: true, basic_web: false });
        let msgs = b["messages"].as_array().unwrap();
        assert_eq!(msgs[1]["content"][0]["type"], "thinking");
        assert_eq!(msgs[1]["content"][0]["signature"], "sig");
        assert_eq!(msgs[2]["content"][0]["type"], "tool_result");
        assert_eq!(msgs[2]["content"][0]["is_error"], true);
        assert_eq!(b["tools"][0]["input_schema"]["type"], "object");
        assert_eq!(b["fallbacks"], "default");
        assert_eq!(b["output_config"]["effort"], "high");
    }

    /// Aufzeichnung eines Stroms: Denken (mit Signatur), Text in zwei Stücken, Werkzeugaufruf
    /// mit zerstückelten Argumenten.
    const STREAM: &str = r#"event: message_start
data: {"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","content":[],"model":"claude-opus-5-5","stop_reason":null,"usage":{"input_tokens":10,"cache_read_input_tokens":3,"cache_creation_input_tokens":0,"output_tokens":1}}}

event: content_block_start
data: {"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}

event: ping
data: {"type":"ping"}

event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Ich "}}

event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"überlege."}}

event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig-abc"}}

event: content_block_stop
data: {"type":"content_block_stop","index":0}

event: content_block_start
data: {"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}

event: content_block_delta
data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Ich lese "}}

event: content_block_delta
data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"das Blatt."}}

event: content_block_stop
data: {"type":"content_block_stop","index":1}

event: content_block_start
data: {"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"toolu_1","name":"get_page","input":{}}}

event: content_block_delta
data: {"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":""}}

event: content_block_delta
data: {"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{\"page\": 3,"}}

event: content_block_delta
data: {"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":" \"detail\": \"voll\"}"}}

event: content_block_stop
data: {"type":"content_block_stop","index":2}

event: message_delta
data: {"type":"message_delta","delta":{"stop_reason":"tool_use","stop_sequence":null},"usage":{"output_tokens":5}}

event: message_stop
data: {"type":"message_stop"}

"#;

    fn full_reply() -> ChatReply {
        parse(&json!({
            "content": [
                {"type": "thinking", "thinking": "Ich überlege.", "signature": "sig-abc"},
                {"type": "text", "text": "Ich lese das Blatt."},
                {"type": "tool_use", "id": "toolu_1", "name": "get_page", "input": {"page": 3, "detail": "voll"}}
            ],
            "stop_reason": "tool_use",
            "usage": {"input_tokens": 10, "output_tokens": 5, "cache_read_input_tokens": 3, "cache_creation_input_tokens": 0}
        }))
    }

    #[test]
    fn stream_equals_plain_reply() {
        let (r, deltas) = crate::provider::replay(Stream::default(), STREAM);
        let (r, want) = (r.unwrap(), full_reply());
        assert_eq!(r.message, want.message);
        assert_eq!((r.stop, r.usage), (want.stop, want.usage));
        assert_eq!(r.usage, Usage { input: 10, output: 5, cache_read: 3, cache_write: 0 });
        // Thinking-Block vollständig mit Signatur, Werkzeugaufruf aus den Teilstücken
        assert!(matches!(&r.message.parts[0], Part::Opaque { data, .. } if data["signature"] == "sig-abc" && data["thinking"] == "Ich überlege."));
        assert_eq!(r.message.tool_calls()[0].2["page"], 3);
        assert_eq!(deltas, vec![Delta::Thinking("Ich ".into()), Delta::Thinking("überlege.".into()), Delta::Text("Ich lese ".into()), Delta::Text("das Blatt.".into())]);
    }

    #[test]
    fn stream_without_args_keeps_empty_input_and_two_texts_get_a_gap() {
        let s = r#"data: {"type":"message_start","message":{"usage":{"input_tokens":1}}}

data: {"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}

data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Eins"}}

data: {"type":"content_block_stop","index":0}

data: {"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}

data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Zwei"}}

data: {"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"t","name":"x","input":{}}}

data: {"type":"content_block_stop","index":2}

data: {"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":2}}

data: {"type":"message_stop"}

"#;
        let (r, deltas) = crate::provider::replay(Stream::default(), s);
        let r = r.unwrap();
        // direkt aufeinander folgende Textblöcke sind ein Absatz (so teilt die API zitierten Text)
        assert_eq!(r.message.text(), "EinsZwei");
        assert_eq!(r.message.tool_calls()[0].2, json!({}));
        assert_eq!(deltas.iter().filter_map(|d| if let Delta::Text(t) = d { Some(t.as_str()) } else { None }).collect::<String>(), "EinsZwei");
    }

    #[test]
    fn stream_error_and_cut_off() {
        let (r, _) = crate::provider::replay(Stream::default(), "event: error\ndata: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n\n");
        let e = r.unwrap_err();
        assert_eq!(e.kind, super::super::ErrorKind::Overloaded);
        assert!(e.message.contains("Overloaded"));
        // Strom endet ohne message_stop
        let (r, _) = crate::provider::replay(Stream::default(), "data: {\"type\":\"message_start\",\"message\":{\"usage\":{}}}\n\n");
        assert_eq!(r.unwrap_err().kind, super::super::ErrorKind::Network);
        let (r, _) = crate::provider::replay(Stream::default(), "data: kein json\n\n");
        assert_eq!(r.unwrap_err().kind, super::super::ErrorKind::Parse);
    }

    #[test]
    fn attachments_go_first_and_web_tools_are_added() {
        let pdf = Attachment::from_bytes("NV24A.pdf", b"%PDF-1.7 Datenblatt").unwrap();
        let png = Attachment::from_bytes("foto.png", &[0x89, b'P', b'N', b'G', 1, 2, 3]).unwrap();
        let csv = Attachment::from_bytes("liste.csv", "Typ;Preis\nNV24A;120".as_bytes()).unwrap();
        let mut r = req(vec![Message::user_with("Zeichne die Antriebe", vec![pdf, png, csv])]);
        r.web = WebTools { search: true, fetch: true, max_uses: 3, allowed_domains: vec!["belimo.com".into()], blocked_domains: vec!["x.com".into()] };
        let b = body(&r, Variant { fallbacks: false, basic_web: false });
        let c = b["messages"][0]["content"].as_array().unwrap();
        assert_eq!(c[0]["type"], "document");
        assert_eq!(c[0]["source"]["media_type"], "application/pdf");
        assert_eq!(c[0]["title"], "NV24A.pdf");
        assert_eq!(c[1]["type"], "image");
        assert_eq!(c[1]["source"]["media_type"], "image/png");
        assert_eq!(c[2]["source"]["type"], "text");
        assert_eq!(c[2]["source"]["data"], "Typ;Preis\nNV24A;120");
        assert_eq!(c[3]["type"], "text");
        let tools = b["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 3);
        assert_eq!(tools[1]["type"], "web_search_20260209");
        assert_eq!(tools[1]["max_uses"], 3);
        assert_eq!(tools[1]["allowed_domains"][0], "belimo.com");
        assert!(tools[1].get("blocked_domains").is_none(), "nur eine Liste");
        assert_eq!(tools[2]["type"], "web_fetch_20260209");
        // Grundversion (Haiku) mit Beta-Kopf für den Abruf
        let b = body(&r, Variant { fallbacks: false, basic_web: true });
        assert_eq!(b["tools"][1]["type"], "web_search_20250305");
        assert_eq!(b["tools"][2]["type"], "web_fetch_20250910");
        let a = Anthropic { base: String::new(), key: "k".into() };
        let h = a.headers(&r, Variant { fallbacks: true, basic_web: true });
        assert!(h.iter().any(|(k, v)| k == "anthropic-beta" && v.contains(FALLBACK_BETA) && v.contains(WEB_FETCH_BETA)));
        // ohne Internet keine Server-Werkzeuge
        r.web = WebTools::default();
        assert_eq!(body(&r, Variant { fallbacks: false, basic_web: false })["tools"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn web_round_trip_and_pause() {
        let reply = parse(&json!({
            "content": [
                {"type": "server_tool_use", "id": "srvtoolu_1", "name": "web_search", "input": {"query": "Belimo NV24A-MP-TPC"}},
                {"type": "web_search_tool_result", "tool_use_id": "srvtoolu_1", "content": [{"type": "web_search_result", "url": "https://www.belimo.com/x", "title": "NV24A", "encrypted_content": "enc"}]},
                {"type": "text", "text": "Laut Datenblatt", "citations": [{"type": "web_search_result_location", "url": "https://www.belimo.com/x"}]}
            ],
            "stop_reason": "pause_turn",
            "usage": {"input_tokens": 5, "output_tokens": 2}
        }));
        assert_eq!(reply.stop, Stop::Pause);
        assert_eq!(server_activity(&json!({"type": "server_tool_use", "name": "web_search", "input": {"query": "Belimo"}})).unwrap(), "Websuche: Belimo");
        // Such-Blöcke gehen unverändert zurück
        let b = body(&req(vec![Message::user_text("a"), reply.message]), Variant { fallbacks: false, basic_web: false });
        let c = b["messages"][1]["content"].as_array().unwrap();
        assert_eq!(c[0]["type"], "server_tool_use");
        assert_eq!(c[1]["content"][0]["encrypted_content"], "enc");
        assert_eq!(c[2]["text"], "Laut Datenblatt");
    }

    #[test]
    fn cited_text_streams_back_byte_for_byte() {
        let s = r#"data: {"type":"message_start","message":{"usage":{"input_tokens":1}}}

data: {"type":"content_block_start","index":0,"content_block":{"type":"text","text":"Klemme 1: "}}

data: {"type":"content_block_stop","index":0}

data: {"type":"content_block_start","index":1,"content_block":{"type":"text","text":"","citations":[]}}

data: {"type":"content_block_delta","index":1,"delta":{"type":"citations_delta","citation":{"type":"web_search_result_location","url":"https://belimo.com/a","cited_text":"1 = Masse","encrypted_index":"e1"}}}

data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Masse"}}

data: {"type":"content_block_stop","index":1}

data: {"type":"content_block_start","index":2,"content_block":{"type":"thinking","thinking":"","signature":""}}

data: {"type":"content_block_stop","index":2}

data: {"type":"content_block_start","index":3,"content_block":{"type":"text","text":"Fertig."}}

data: {"type":"content_block_stop","index":3}

data: {"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":2}}

data: {"type":"message_stop"}

"#;
        let (r, deltas) = crate::provider::replay(Stream::default(), s);
        let r = r.unwrap();
        assert_eq!(r.message.text(), "Klemme 1: Masse\n\nFertig.");
        assert_eq!(deltas.iter().filter_map(|d| if let Delta::Text(t) = d { Some(t.as_str()) } else { None }).collect::<String>(), "Klemme 1: Masse\n\nFertig.");
        // der zitierte Block bleibt mit seinen Quellen erhalten, der einfache wird Text
        assert!(matches!(&r.message.parts[0], Part::Text(t) if t == "Klemme 1: "));
        let Part::Opaque { data, .. } = &r.message.parts[1] else { panic!("cited text must stay raw") };
        assert_eq!(data["citations"][0]["encrypted_index"], "e1");
        assert_eq!(data["text"], "Masse");
        let b = body(&req(vec![Message::user_text("a"), r.message]), Variant { fallbacks: false, basic_web: false });
        assert_eq!(b["messages"][1]["content"][1]["citations"][0]["url"], "https://belimo.com/a");
        assert_eq!(b["messages"][1]["content"][0], json!({"type": "text", "text": "Klemme 1: "}));
    }

    #[test]
    fn retry_variants() {
        let mut r = req(vec![]);
        r.web.search = true;
        let v = Variant::first(&r);
        assert_eq!(v, Variant { fallbacks: true, basic_web: false });
        let e = LlmError::new(super::super::ErrorKind::BadRequest, 400, "tools.1: web_search_20260209 is not supported");
        assert_eq!(v.retry(&r, &e), Some(Variant { fallbacks: true, basic_web: true }));
        let e = LlmError::new(super::super::ErrorKind::BadRequest, 400, "fallbacks: not allowed");
        assert_eq!(v.retry(&r, &e), Some(Variant { fallbacks: false, basic_web: false }));
        r.model = "claude-haiku-5-5".into();
        assert_eq!(Variant::first(&r), Variant { fallbacks: false, basic_web: true });
    }

    #[test]
    fn foreign_opaque_is_skipped() {
        let m = Message { role: Role::Assistant, parts: vec![Part::Opaque { provider: ProviderKind::OpenAi, data: json!({"type": "reasoning"}) }, Part::Text("x".into())] };
        let b = body(&req(vec![Message::user_text("a"), m]), Variant { fallbacks: false, basic_web: false });
        assert_eq!(b["messages"][1]["content"].as_array().unwrap().len(), 1);
        assert!(b.get("fallbacks").is_none());
    }
}
