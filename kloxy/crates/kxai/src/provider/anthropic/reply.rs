//! Anthropic JSON → neutral reply.

use super::KIND;
use crate::chat::{ChatReply, Message, Part, Role, Stop, Usage};
use serde_json::Value;

/// A text block without further fields. Everything else (also empty citations)
/// goes back unchanged so the block stays byte for byte the same.
fn is_plain_text(b: &Value) -> bool {
    b.as_object().map(|o| o.keys().all(|k| matches!(k.as_str(), "type" | "text"))).unwrap_or(true)
}

pub(crate) fn parse(v: &Value) -> ChatReply {
    let parts = v["content"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|b| match b["type"].as_str() {
                    // Text with citations (web search) goes back byte for byte: a
                    // changed block invalidates the earlier thinking (error 400)
                    Some("text") if !is_plain_text(b) => Part::Opaque { provider: KIND, data: b.clone() },
                    Some("text") => Part::Text(b["text"].as_str().unwrap_or("").to_string()),
                    Some("tool_use") => Part::ToolCall { id: b["id"].as_str().unwrap_or("").into(), name: b["name"].as_str().unwrap_or("").into(), input: b["input"].clone() },
                    // thinking, redacted_thinking, server tools …: return unchanged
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

/// What a server tool is doing right now, for display («Websuche: …», «Liest: …»).
pub(crate) fn server_activity(b: &Value) -> Option<String> {
    if b["type"] != "server_tool_use" {
        return None;
    }
    let i = &b["input"];
    match b["name"].as_str()? {
        "web_search" => Some(format!("Websuche: {}", i["query"].as_str().unwrap_or(""))),
        "web_fetch" => Some(format!("Liest: {}", i["url"].as_str().unwrap_or(""))),
        // dynamic filtering: the search evaluates its hits with code
        n if n.contains("code_execution") => Some("Wertet die Treffer aus".into()),
        n => Some(n.to_string()),
    }
}
