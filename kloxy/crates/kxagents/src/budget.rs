//! Model-facing payload estimates. Provider usage and cached tokens remain in the cost ledger.
use kxai::{ChatRequest, Message, Part};
use std::collections::HashMap;

#[derive(Default, Debug, Clone, Copy, serde::Serialize)]
pub struct Budget {
    pub system_bytes: usize,
    pub tools_bytes: usize,
    pub history_bytes: usize,
    pub attachment_bytes: usize,
    pub evidence_bytes: usize,
    pub saved_bytes: usize,
    pub repeated_reads: usize,
}

impl Budget {
    pub fn estimated_tokens(self) -> usize {
        (self.system_bytes + self.tools_bytes + self.history_bytes + self.attachment_bytes + self.evidence_bytes).div_ceil(4)
    }
}

fn json_bytes(v: &impl serde::Serialize) -> usize {
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0 += b.len();
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    serde_json::to_writer(&mut count, v).expect("JSON values serialize");
    count.0
}

/// Replace only byte-identical successful reads with a reference to their newest full result.
/// Keep every call pair, error, question, citation, attachment and provider-specific part in order.
pub fn prepare(req: &mut ChatRequest, history: &[Message]) -> Budget {
    let mut b = Budget {
        system_bytes: req.system.len(),
        tools_bytes: json_bytes(&(req.web.search, req.web.fetch, req.web.max_uses, &req.web.allowed_domains, &req.web.blocked_domains)),
        ..Default::default()
    };
    for t in &req.tools {
        b.tools_bytes += t.name.len() + t.description.len() + json_bytes(&t.parameters);
    }
    let mut reads = HashMap::new();
    for m in history {
        for p in &m.parts {
            if let Part::ToolCall { id, name, .. } = p {
                if matches!(name.as_str(), "get_page" | "read_list" | "find_point" | "trace_connection" | "engineering_table" | "engineering_comparable" | "find_plant") {
                    reads.insert(id.as_str(), name.as_str());
                }
            }
        }
    }
    let mut latest = HashMap::new();
    let mut messages = Vec::with_capacity(history.len());
    for m in history.iter().rev() {
        let mut parts = Vec::with_capacity(m.parts.len());
        for p in &m.parts {
            match p {
                Part::ToolResult { id, content, is_error } => {
                    b.history_bytes += id.len();
                    if !is_error && content.len() >= 1024 {
                        if let Some(name) = reads.get(id.as_str()) {
                            let key = (*name, content.as_str());
                            if let Some(newer) = latest.get(&key) {
                                let note = format!("Identisches Ergebnis wie bei Aufruf {newer}.");
                                if note.len() < content.len() {
                                    b.repeated_reads += 1;
                                    b.saved_bytes += content.len() - note.len();
                                    b.evidence_bytes += note.len();
                                    parts.push(Part::ToolResult { id: id.clone(), content: note, is_error: false });
                                    continue;
                                }
                            } else {
                                latest.insert(key, id.as_str());
                            }
                        }
                    }
                    b.evidence_bytes += content.len();
                }
                Part::Attachment(a) => b.attachment_bytes += a.data.len() + a.name.len() + a.media_type.len(),
                Part::Text(t) => b.history_bytes += t.len(),
                _ => b.history_bytes += json_bytes(p),
            }
            parts.push(p.clone());
        }
        messages.push(Message { role: m.role, parts });
    }
    messages.reverse();
    req.messages = messages;
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resumed_reads_keep_the_new_revision_and_the_local_record() {
        let mut history = vec![Message::user_text("Quelle S1, Rückfrage offen?")];
        for n in 0..12 {
            let id = n.to_string();
            history.push(Message { role: kxai::Role::Assistant, parts: vec![Part::ToolCall { id: id.clone(), name: "find_point".into(), input: serde_json::json!({"tag":"M1"}) }] });
            history.push(Message::tool_results(vec![Part::ToolResult { id, content: format!("{} revision {}", "S1".repeat(2048), if n == 11 { 2 } else { 1 }), is_error: n == 0 }]));
        }
        let mut req = ChatRequest { model: "offline".into(), effort: String::new(), system: "Nur lesen".into(), tools: vec![], messages: vec![], max_tokens: 100, web: Default::default() };
        let b = prepare(&mut req, &history);
        assert_eq!(b.repeated_reads, 9);
        assert!(b.saved_bytes > b.estimated_tokens() * 4);
        assert_eq!(req.messages.len(), history.len());
        assert_eq!(req.messages[..3], history[..3]);
        assert_eq!(req.messages[21..], history[21..]);
        assert_eq!(req.system, "Nur lesen");
        for (a, b) in req.messages.iter().zip(&history) {
            assert_eq!(a.tool_calls(), b.tool_calls());
            if let (Part::ToolResult { id, .. }, Part::ToolResult { id: old, content, .. }) = (&a.parts[0], &b.parts[0]) {
                assert_eq!(id, old);
                assert!(content.len() > 4096);
            }
        }
        eprintln!("Estimated input bytes before / after: {} / {}", b.saved_bytes + b.estimated_tokens() * 4, b.estimated_tokens() * 4);
    }
}
