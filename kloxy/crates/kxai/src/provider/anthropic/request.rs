//! Neutral request → Anthropic JSON.

use super::{Variant, KIND};
use crate::chat::{AttachKind, Attachment, ChatRequest, Message, Part, Role, WebTools};
use serde_json::{json, Value};

/// Attachment as a content block: image, PDF document or text document.
fn attachment_block(a: &Attachment) -> Value {
    match a.kind() {
        AttachKind::Image => json!({"type": "image", "source": {"type": "base64", "media_type": a.media_type, "data": a.data}}),
        AttachKind::Pdf => json!({"type": "document", "source": {"type": "base64", "media_type": "application/pdf", "data": a.data}, "title": a.name}),
        AttachKind::Text => json!({"type": "document", "source": {"type": "text", "media_type": "text/plain", "data": a.text().unwrap_or_default()}, "title": a.name}),
    }
}

fn content_of(m: &Message) -> Vec<Value> {
    let mut out = Vec::new();
    // tool results must come first in a user message, files before the text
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

/// Server tools for web search and page fetch.
fn web_tools(w: &WebTools, basic: bool) -> Vec<Value> {
    let mut v = Vec::new();
    let opts = |mut t: Value| {
        if w.max_uses > 0 {
            t["max_uses"] = json!(w.max_uses);
        }
        // only one of the two lists is allowed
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
