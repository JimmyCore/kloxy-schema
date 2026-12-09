use super::reply::{parse, server_activity};
use super::request::body;
use super::stream::Stream;
use super::{Anthropic, Variant, FALLBACK_BETA, WEB_FETCH_BETA};
use crate::chat::{Attachment, ChatReply, ChatRequest, Message, Part, Role, Stop, ToolSpec, Usage, WebTools};
use crate::config::ProviderKind;
use crate::provider::{Delta, LlmError};
use serde_json::json;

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

/// Recording of a stream: thinking (with signature), text in two pieces, tool call
/// with fragmented arguments.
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
    // thinking block complete with signature, tool call assembled from the fragments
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
    // text blocks directly after each other are one paragraph (that is how the API splits cited text)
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
    // stream ends without message_stop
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
    // basic version (Haiku) with beta header for the fetch
    let b = body(&r, Variant { fallbacks: false, basic_web: true });
    assert_eq!(b["tools"][1]["type"], "web_search_20250305");
    assert_eq!(b["tools"][2]["type"], "web_fetch_20250910");
    let a = Anthropic { base: String::new(), key: "k".into() };
    let h = a.headers(&r, Variant { fallbacks: true, basic_web: true });
    assert!(h.iter().any(|(k, v)| k == "anthropic-beta" && v.contains(FALLBACK_BETA) && v.contains(WEB_FETCH_BETA)));
    // no server tools without internet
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
    // search blocks go back unchanged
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
    // the cited block keeps its sources, the plain one becomes text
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
