//! Reject a broken call batch before exposing any part of it to the tool dispatcher.
use super::{Backend, ChatRequest, Delta, ErrorKind, LlmError, Outcome};
use crate::chat::{Part, Stop};
use std::collections::BTreeSet;

pub(super) struct Checked(pub Box<dyn Backend>);

fn validate(req: &ChatRequest, outcome: Outcome) -> Outcome {
    let reply = outcome?;
    let mut seen = BTreeSet::new();
    let invalid = || LlmError::new(ErrorKind::Parse, 0, "Unvollständiger oder ungültiger Werkzeugaufruf.");
    for part in &reply.message.parts {
        if let Part::ToolCall { id, name, input } = part {
            if reply.stop != Stop::ToolUse || id.trim().is_empty() || !seen.insert(id) || !input.is_object() || name.trim().is_empty() || !req.tools.iter().any(|tool| tool.name == *name) {
                return Err(invalid());
            }
        }
    }
    if seen.is_empty() && reply.stop == Stop::ToolUse {
        return Err(invalid());
    }
    Ok(reply)
}

impl Backend for Checked {
    fn complete(&self, req: &ChatRequest) -> Outcome {
        validate(req, self.0.complete(req))
    }
    fn stream(&self, req: &ChatRequest, on_delta: &mut dyn FnMut(Delta)) -> Outcome {
        validate(req, self.0.stream(req, on_delta))
    }
    fn list_models(&self) -> Result<Vec<String>, LlmError> {
        self.0.list_models()
    }
}
