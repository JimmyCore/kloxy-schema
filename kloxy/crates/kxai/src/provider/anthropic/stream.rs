//! Assembling the streamed events into the same reply as the plain API.

use super::reply::{parse, server_activity};
use crate::chat::ChatReply;
use crate::provider::sse::Event;
use crate::provider::{Accumulate, Delta, ErrorKind, LlmError};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Builds from the stream events the same JSON reply as the non-streaming
/// API (blocks by `index`, arguments from `input_json_delta`, signature of the thinking,
/// usage from `message_start` and `message_delta`) and hands it to `parse`.
#[derive(Default)]
pub(super) struct Stream {
    /// blocks by index, with the parts of `input_json_delta` collected so far
    blocks: BTreeMap<u64, (Value, String)>,
    usage: Map<String, Value>,
    stop_reason: Value,
    done: bool,
    /// text already emitted (for the paragraph break between two text blocks)
    texted: bool,
    /// the last block was text (then a new text block belongs to the same paragraph)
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
            serde_json::from_str(&ev.data).map_err(|_| LlmError::new(ErrorKind::Parse, 0, format!("Unlesbares Ereignis im Antwortstrom: {}", ev.data.chars().take(200).collect::<String>())))?;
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
                    // always create the fields so the returned block is complete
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
                        // citations belong to the block (it must go back unchanged)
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
                        b["input"] = serde_json::from_str(json_buf).map_err(|e| LlmError::new(ErrorKind::Parse, 0, format!("Werkzeug-Eingabe im Antwortstrom unlesbar: {e}")))?;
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
            // ping and unknown events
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
