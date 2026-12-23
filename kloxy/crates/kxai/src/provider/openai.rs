//! OpenAI Responses API.
//!
//! `store: false`: OpenAI speichert die Gespräche nicht; das verschlüsselte
//! Reasoning kommt deshalb mit (`include`) und geht als `Part::Opaque` zurück.
//! Später kann hier „Sign in with ChatGPT“ als zweite Anmeldeart dazukommen
//! (gleiche Schnittstelle, OAuth-Token statt Schlüssel, `stream: true` Pflicht).

use super::http;
use super::sse::Event;
use super::{run_stream, Accumulate, Backend, Delta, ErrorKind, LlmError};
use crate::chat::{AttachKind, ChatReply, ChatRequest, Message, Part, Role, Stop, Usage};
use crate::config::ProviderKind;
use serde_json::{json, Value};

const KIND: ProviderKind = ProviderKind::OpenAi;

pub(crate) struct OpenAi {
    pub base: String,
    pub key: String,
}

impl Backend for OpenAi {
    fn complete(&self, req: &ChatRequest) -> Result<ChatReply, LlmError> {
        // Modelle ohne Reasoning lehnen `reasoning`/`include` ab: dann ohne wiederholen.
        match self.post(req, true) {
            Err(e) if e.status == 400 && (e.message.contains("reasoning") || e.message.contains("include")) => self.post(req, false),
            r => r,
        }
    }

    fn stream(&self, req: &ChatRequest, on_delta: &mut dyn FnMut(Delta)) -> Result<ChatReply, LlmError> {
        match self.post_stream(req, true, &mut *on_delta) {
            Err(e) if e.status == 400 && (e.message.contains("reasoning") || e.message.contains("include")) => self.post_stream(req, false, on_delta),
            r => r,
        }
    }

    fn list_models(&self) -> Result<Vec<String>, LlmError> {
        let auth = format!("Bearer {}", self.key);
        let r = http::get(&format!("{}/models", self.base), &[("Authorization", &auth)])?;
        if r.status != 200 {
            return Err(http::error_of(&r));
        }
        Ok(http::model_ids(&r.json))
    }
}

impl OpenAi {
    fn post_stream(&self, req: &ChatRequest, reasoning: bool, on_delta: &mut dyn FnMut(Delta)) -> Result<ChatReply, LlmError> {
        let auth = format!("Bearer {}", self.key);
        let mut b = body(req, reasoning);
        b["stream"] = json!(true);
        run_stream(&format!("{}/responses", self.base), &[("Authorization", &auth)], &b, Stream::default(), parse, on_delta)
    }

    fn post(&self, req: &ChatRequest, reasoning: bool) -> Result<ChatReply, LlmError> {
        let auth = format!("Bearer {}", self.key);
        let r = http::post(&format!("{}/responses", self.base), &[("Authorization", &auth)], &body(req, reasoning))?;
        if r.status != 200 {
            return Err(http::error_of(&r));
        }
        Ok(parse(&r.json))
    }
}

/// Unsere Denkstufen auf die von OpenAI.
fn effort(e: &str) -> &'static str {
    match e {
        "low" => "low",
        "medium" => "medium",
        "" | "high" | "xhigh" | "max" => "high",
        _ => "medium",
    }
}

fn input_items(messages: &[Message]) -> Vec<Value> {
    let mut items = Vec::new();
    for m in messages {
        match m.role {
            Role::User => {
                let mut text = Vec::new();
                for p in &m.parts {
                    match p {
                        Part::ToolResult { id, content, is_error } => {
                            let output = if *is_error { format!("FEHLER: {content}") } else { content.clone() };
                            items.push(json!({"type": "function_call_output", "call_id": id, "output": output}));
                        }
                        Part::Text(t) if !t.is_empty() => text.push(json!({"type": "input_text", "text": t})),
                        Part::Attachment(a) => text.push(match a.kind() {
                            AttachKind::Image => json!({"type": "input_image", "image_url": a.data_url()}),
                            AttachKind::Pdf => json!({"type": "input_file", "filename": a.name, "file_data": a.data_url()}),
                            AttachKind::Text => json!({"type": "input_text", "text": format!("[Datei {}]\n{}", a.name, a.text().unwrap_or_default())}),
                        }),
                        _ => {}
                    }
                }
                if !text.is_empty() {
                    items.push(json!({"role": "user", "content": text}));
                }
            }
            Role::Assistant => {
                for p in &m.parts {
                    match p {
                        Part::Opaque { provider, data } if *provider == KIND => items.push(data.clone()),
                        Part::Text(t) if !t.is_empty() => items.push(json!({"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": t}]})),
                        Part::ToolCall { id, name, input } => items.push(json!({"type": "function_call", "call_id": id, "name": name, "arguments": input.to_string()})),
                        _ => {}
                    }
                }
            }
        }
    }
    items
}

pub(crate) fn body(req: &ChatRequest, reasoning: bool) -> Value {
    let mut b = json!({
        "model": req.model,
        "instructions": req.system,
        "input": input_items(&req.messages),
        "store": false,
        "max_output_tokens": req.max_tokens,
    });
    let mut tools: Vec<Value> = req.tools.iter().map(|t| json!({"type": "function", "name": t.name, "description": t.description, "parameters": t.parameters, "strict": false})).collect();
    // eine Websuche, die auch Seiten öffnet (Suche und Abruf in einem Werkzeug)
    if req.web.any() {
        let mut w = json!({"type": "web_search"});
        if !req.web.allowed_domains.is_empty() {
            w["filters"] = json!({"allowed_domains": req.web.allowed_domains});
        }
        tools.push(w);
    }
    if !tools.is_empty() {
        b["tools"] = Value::Array(tools);
    }
    if reasoning {
        b["reasoning"] = json!({"effort": effort(&req.effort)});
        b["include"] = json!(["reasoning.encrypted_content"]);
    }
    b
}

pub(crate) fn parse(v: &Value) -> ChatReply {
    let mut parts = Vec::new();
    let mut refused = false;
    for item in v["output"].as_array().into_iter().flatten() {
        match item["type"].as_str() {
            Some("message") => {
                for c in item["content"].as_array().into_iter().flatten() {
                    match c["type"].as_str() {
                        Some("output_text") => parts.push(Part::Text(c["text"].as_str().unwrap_or("").to_string())),
                        Some("refusal") => {
                            refused = true;
                            parts.push(Part::Text(c["refusal"].as_str().unwrap_or("").to_string()));
                        }
                        _ => {}
                    }
                }
            }
            Some("function_call") => {
                let input = item["arguments"].as_str().and_then(|a| serde_json::from_str(a).ok()).unwrap_or(Value::Null);
                parts.push(Part::ToolCall { id: item["call_id"].as_str().unwrap_or("").into(), name: item["name"].as_str().unwrap_or("").into(), input });
            }
            // Reasoning und Websuche gehen unverändert zurück (store: false)
            Some("reasoning") | Some("web_search_call") => parts.push(Part::Opaque { provider: KIND, data: item.clone() }),
            _ => {}
        }
    }
    let has_calls = parts.iter().any(|p| matches!(p, Part::ToolCall { .. }));
    let incomplete = v["incomplete_details"]["reason"].as_str().unwrap_or("");
    let stop = if refused || incomplete == "content_filter" {
        Stop::Refusal
    } else if has_calls && incomplete.is_empty() && v["status"] == "completed" {
        Stop::ToolUse
    } else if incomplete == "max_output_tokens" {
        Stop::MaxTokens
    } else if v["status"].as_str().unwrap_or("completed") == "completed" {
        Stop::EndTurn
    } else {
        Stop::Other(v["status"].as_str().unwrap_or("").into())
    };
    let u = &v["usage"];
    let total_in = u["input_tokens"].as_u64().unwrap_or(0);
    let cached = u["input_tokens_details"]["cached_tokens"].as_u64().unwrap_or(0);
    ChatReply {
        message: Message { role: Role::Assistant, parts },
        stop,
        usage: Usage { input: total_in.saturating_sub(cached), output: u["output_tokens"].as_u64().unwrap_or(0), cache_read: cached, cache_write: 0 },
    }
}

/// Was eine Websuche gerade tut, für die Anzeige.
pub(crate) fn web_action(a: &Value) -> String {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    match a["type"].as_str() {
        Some("open_page") if !s("url").is_empty() => format!("Liest: {}", s("url")),
        Some("open_page") => "Liest eine Seite".into(),
        Some("find_in_page") | Some("find") => format!("Sucht „{}“ im Dokument", s("pattern")),
        _ if !s("query").is_empty() => format!("Websuche: {}", s("query")),
        _ => "Websuche".into(),
    }
}

/// Strom der Responses-API: Text-Fragmente für die Anzeige, am Schluss liefert
/// `response.completed` (oder `response.incomplete`) das vollständige Antwortobjekt,
/// das wie sonst durch `parse` geht.
#[derive(Default)]
struct Stream {
    response: Option<Value>,
    /// fertige Ausgabeelemente, falls das Schlussobjekt `output` leer lässt
    items: Vec<Value>,
}

impl Accumulate for Stream {
    fn feed(&mut self, ev: &Event, on_delta: &mut dyn FnMut(Delta)) -> Result<bool, LlmError> {
        if ev.data.trim() == "[DONE]" {
            return Ok(false);
        }
        let v: Value =
            serde_json::from_str(&ev.data).map_err(|_| LlmError::new(ErrorKind::Parse, 0, format!("Unlesbares Ereignis im Antwortstrom: {}", ev.data.chars().take(200).collect::<String>())))?;
        let kind = v["type"].as_str().unwrap_or(&ev.name);
        match kind {
            "response.output_text.delta" | "response.refusal.delta" => {
                if let Some(t) = v["delta"].as_str().filter(|t| !t.is_empty()) {
                    on_delta(Delta::Text(t.into()));
                }
            }
            "response.reasoning_summary_text.delta" | "response.reasoning_text.delta" => on_delta(Delta::Thinking(v["delta"].as_str().unwrap_or("").into())),
            "response.output_item.done" => {
                let it = &v["item"];
                if it["type"] == "web_search_call" {
                    on_delta(Delta::Activity(web_action(&it["action"])));
                }
                self.items.push(it.clone());
            }
            "response.completed" | "response.incomplete" => {
                self.response = Some(v["response"].clone());
                return Ok(false);
            }
            "response.failed" => {
                let e = &v["response"]["error"];
                return Err(LlmError::from_stream(e["code"].as_str().unwrap_or(""), e["message"].as_str().unwrap_or("Die Anfrage ist fehlgeschlagen")));
            }
            "error" => {
                let e = if v["error"].is_object() { &v["error"] } else { &v };
                return Err(LlmError::from_stream(e["code"].as_str().or_else(|| e["type"].as_str()).unwrap_or(""), e["message"].as_str().unwrap_or("Fehler im Antwortstrom")));
            }
            _ => {}
        }
        Ok(true)
    }

    fn finish(self) -> Result<ChatReply, LlmError> {
        let mut r = self.response.ok_or_else(LlmError::cut_off)?;
        if r["output"].as_array().is_none_or(|a| a.is_empty()) && !self.items.is_empty() {
            r["output"] = Value::Array(self.items);
        }
        Ok(parse(&r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ToolSpec;

    #[test]
    fn attachments_and_web_search() {
        let pdf = crate::chat::Attachment::from_bytes("db.pdf", b"%PDF-1.4").unwrap();
        let jpg = crate::chat::Attachment::from_bytes("a.jpg", &[0xFF, 0xD8, 0xFF, 0]).unwrap();
        let req = ChatRequest {
            model: "gpt".into(),
            messages: vec![Message::user_with("Lies das", vec![pdf, jpg])],
            web: crate::chat::WebTools { search: true, fetch: true, max_uses: 0, allowed_domains: vec!["belimo.com".into()], blocked_domains: vec![] },
            ..Default::default()
        };
        let b = body(&req, false);
        let c = b["input"][0]["content"].as_array().unwrap();
        assert_eq!(c[0]["type"], "input_file");
        assert!(c[0]["file_data"].as_str().unwrap().starts_with("data:application/pdf;base64,"));
        assert_eq!(c[1]["type"], "input_image");
        assert_eq!(c[2]["text"], "Lies das");
        assert_eq!(b["tools"][0]["type"], "web_search");
        assert_eq!(b["tools"][0]["filters"]["allowed_domains"][0], "belimo.com");
        let reply = parse(&json!({"status": "completed", "output": [
            {"type": "web_search_call", "id": "ws_1", "status": "completed", "action": {"type": "search", "query": "NV24A"}},
            {"type": "message", "content": [{"type": "output_text", "text": "Gefunden."}]}
        ]}));
        assert!(matches!(&reply.message.parts[0], Part::Opaque { data, .. } if data["id"] == "ws_1"));
        let b = body(&ChatRequest { messages: vec![Message::user_text("x"), reply.message], ..Default::default() }, false);
        assert_eq!(b["input"][1]["type"], "web_search_call");
    }

    #[test]
    fn tool_round_trip() {
        let reply = parse(&json!({
            "status": "completed",
            "output": [
                {"type": "reasoning", "id": "rs_1", "encrypted_content": "enc", "summary": []},
                {"type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "get_page", "arguments": "{\"page\":3}"}
            ],
            "usage": {"input_tokens": 100, "input_tokens_details": {"cached_tokens": 40}, "output_tokens": 7}
        }));
        assert_eq!(reply.stop, Stop::ToolUse);
        assert_eq!(reply.usage, Usage { input: 60, output: 7, cache_read: 40, cache_write: 0 });
        assert_eq!(reply.message.tool_calls()[0].2["page"], 3);

        let results = Message::tool_results(vec![Part::ToolResult { id: "call_1".into(), content: "nein".into(), is_error: true }]);
        let req = ChatRequest {
            model: "m".into(),
            effort: "xhigh".into(),
            system: "sys".into(),
            tools: vec![ToolSpec::new("get_page", "d", json!({"page": {"type": "integer"}}), &[])],
            messages: vec![Message::user_text("Hallo"), reply.message, results],
            max_tokens: 500,
            web: Default::default(),
        };
        let b = body(&req, true);
        let input = b["input"].as_array().unwrap();
        assert_eq!(input[0]["content"][0]["type"], "input_text");
        assert_eq!(input[1]["encrypted_content"], "enc");
        assert_eq!(input[2]["type"], "function_call");
        assert_eq!(input[2]["arguments"], "{\"page\":3}");
        assert_eq!(input[3]["type"], "function_call_output");
        assert_eq!(input[3]["output"], "FEHLER: nein");
        assert_eq!(b["reasoning"]["effort"], "high");
        assert_eq!(b["store"], false);
        assert_eq!(b["tools"][0]["type"], "function");
        assert!(body(&req, false).get("reasoning").is_none());
    }

    const STREAM: &str = r#"event: response.created
data: {"type":"response.created","response":{"id":"resp_1","status":"in_progress","output":[]}}

event: response.output_item.done
data: {"type":"response.output_item.done","output_index":0,"item":{"type":"reasoning","id":"rs_1","encrypted_content":"enc","summary":[]}}

event: response.output_text.delta
data: {"type":"response.output_text.delta","item_id":"msg_1","output_index":1,"content_index":0,"delta":"Ich lese "}

event: response.output_text.delta
data: {"type":"response.output_text.delta","item_id":"msg_1","output_index":1,"content_index":0,"delta":"das Blatt."}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","item_id":"fc_1","output_index":2,"delta":"{\"page\""}

event: response.completed
data: {"type":"response.completed","response":{"id":"resp_1","status":"completed","output":[{"type":"reasoning","id":"rs_1","encrypted_content":"enc","summary":[]},{"type":"message","content":[{"type":"output_text","text":"Ich lese das Blatt."}]},{"type":"function_call","id":"fc_1","call_id":"call_1","name":"get_page","arguments":"{\"page\":3}"}],"usage":{"input_tokens":100,"input_tokens_details":{"cached_tokens":40},"output_tokens":7}}}

"#;

    #[test]
    fn stream_equals_plain_reply() {
        let want = parse(&json!({
            "status": "completed",
            "output": [
                {"type": "reasoning", "id": "rs_1", "encrypted_content": "enc", "summary": []},
                {"type": "message", "content": [{"type": "output_text", "text": "Ich lese das Blatt."}]},
                {"type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "get_page", "arguments": "{\"page\":3}"}
            ],
            "usage": {"input_tokens": 100, "input_tokens_details": {"cached_tokens": 40}, "output_tokens": 7}
        }));
        let (r, deltas) = crate::provider::replay(Stream::default(), STREAM);
        let r = r.unwrap();
        assert_eq!(r.message, want.message);
        assert_eq!((r.stop, r.usage), (want.stop, want.usage));
        assert_eq!(deltas, vec![Delta::Text("Ich lese ".into()), Delta::Text("das Blatt.".into())]);
    }

    #[test]
    fn stream_failed_incomplete_and_cut_off() {
        let (r, _) = crate::provider::replay(Stream::default(), "data: {\"type\":\"response.failed\",\"response\":{\"error\":{\"code\":\"rate_limit_exceeded\",\"message\":\"zu schnell\"}}}\n\n");
        assert_eq!(r.unwrap_err().kind, ErrorKind::RateLimit);
        let (r, _) = crate::provider::replay(
            Stream::default(),
            "data: {\"type\":\"response.incomplete\",\"response\":{\"status\":\"incomplete\",\"incomplete_details\":{\"reason\":\"max_output_tokens\"},\"output\":[]}}\n\n",
        );
        assert_eq!(r.unwrap().stop, Stop::MaxTokens);
        let (r, _) = crate::provider::replay(Stream::default(), "data: {\"type\":\"response.output_text.delta\",\"delta\":\"x\"}\n\n");
        assert_eq!(r.unwrap_err().kind, ErrorKind::Network);
        // leeres `output` im Schlussobjekt: fertige Elemente aus dem Strom nehmen
        let (r, _) = crate::provider::replay(
            Stream::default(),
            "data: {\"type\":\"response.output_item.done\",\"item\":{\"type\":\"message\",\"content\":[{\"type\":\"output_text\",\"text\":\"Hi\"}]}}\n\ndata: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\",\"output\":[]}}\n\n",
        );
        assert_eq!(r.unwrap().message.text(), "Hi");
    }

    #[test]
    fn text_refusal_and_length() {
        let r = parse(&json!({"status": "completed", "output": [{"type": "message", "content": [{"type": "output_text", "text": "Fertig."}]}]}));
        assert_eq!((r.stop, r.message.text()), (Stop::EndTurn, "Fertig.".to_string()));
        let r = parse(&json!({"status": "completed", "output": [{"type": "message", "content": [{"type": "refusal", "refusal": "Nein."}]}]}));
        assert_eq!(r.stop, Stop::Refusal);
        let r = parse(&json!({"status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"}, "output": []}));
        assert_eq!(r.stop, Stop::MaxTokens);
    }
}
