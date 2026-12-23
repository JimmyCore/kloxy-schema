//! Reject a broken call batch before exposing any part of it to the tool dispatcher.
use super::{Backend, ChatRequest, Delta, ErrorKind, LlmError, Outcome};
use crate::chat::{AttachKind, Part, Stop};
use crate::config::ModelCapabilities;
use std::collections::BTreeSet;

pub(super) struct Checked(pub Box<dyn Backend>, pub std::collections::BTreeMap<String, ModelCapabilities>);

impl Checked {
    fn require(&self, req: &ChatRequest, stream: bool) -> Result<(), LlmError> {
        let Some(caps) = self.1.get(&req.model) else { return Ok(()) };
        let mut parts = req.messages.iter().flat_map(|m| &m.parts);
        let missing = if stream && !caps.streaming {
            "Streaming"
        } else if !caps.structured_calls && (!req.tools.is_empty() || parts.clone().any(|p| matches!(p, Part::ToolCall { .. } | Part::ToolResult { .. }))) {
            "Werkzeugaufrufe"
        } else if !caps.images && parts.any(|p| matches!(p,Part::Attachment(a) if a.kind()==AttachKind::Image)) {
            "Bilder"
        } else {
            return Ok(());
        };
        Err(LlmError::new(ErrorKind::BadRequest, 0, format!("Modell unterstützt {missing} nicht.")))
    }
}

fn validate(req: &ChatRequest, outcome: Outcome) -> Outcome {
    let reply = outcome?;
    let mut seen: BTreeSet<_> = req
        .messages
        .iter()
        .flat_map(|m| &m.parts)
        .filter_map(|part| match part {
            Part::ToolCall { id, .. } | Part::ToolResult { id, .. } => Some(id),
            _ => None,
        })
        .collect();
    let prior = seen.len();
    let invalid = || LlmError::new(ErrorKind::Parse, 0, "Unvollständiger oder ungültiger Werkzeugaufruf.");
    for part in &reply.message.parts {
        if let Part::ToolCall { id, name, input } = part {
            if reply.stop != Stop::ToolUse || id.trim().is_empty() || !seen.insert(id) || !input.is_object() || name.trim().is_empty() || !req.tools.iter().any(|tool| tool.name == *name) {
                return Err(invalid());
            }
        }
    }
    if seen.len() == prior && reply.stop == Stop::ToolUse {
        return Err(invalid());
    }
    Ok(reply)
}

impl Backend for Checked {
    fn complete(&self, req: &ChatRequest) -> Outcome {
        self.require(req, false)?;
        validate(req, self.0.complete(req))
    }
    fn stream(&self, req: &ChatRequest, on_delta: &mut dyn FnMut(Delta)) -> Outcome {
        self.require(req, true)?;
        validate(req, self.0.stream(req, on_delta))
    }
    fn list_models(&self) -> Result<Vec<String>, LlmError> {
        self.0.list_models()
    }
}
