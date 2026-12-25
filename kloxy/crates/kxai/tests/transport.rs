//! Echte HTTP-Strecke gegen einen lokalen Mini-Server: Adresse, Header,
//! Antwort lesen, Fehler zuordnen. Ohne Netz und ohne Schlüssel.

use kxai::{connect, ChatRequest, ErrorKind, Message, ProviderConfig, ProviderKind, Stop, ToolSpec};
use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{channel, Receiver};

/// Beantwortet genau eine Anfrage mit `status`/`body`; liefert (Kopfzeilen, Rumpf) der Anfrage.
fn serve_once(status: u16, body: serde_json::Value) -> (String, Receiver<(String, String)>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let (s, _) = l.accept().unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let mut head = String::new();
        let mut len = 0usize;
        loop {
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            if line == "\r\n" || line.is_empty() {
                break;
            }
            if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap();
            }
            head.push_str(&line);
        }
        let mut b = vec![0; len];
        r.read_exact(&mut b).unwrap();
        let text = body.to_string();
        let mut s = s;
        write!(s, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).unwrap();
        tx.send((head, String::from_utf8_lossy(&b).to_string())).unwrap();
    });
    (base, rx)
}

fn provider(kind: ProviderKind, base: &str) -> ProviderConfig {
    let mut p = ProviderConfig::new(kind, "t");
    p.base_url = base.into();
    p
}

fn req() -> ChatRequest {
    ChatRequest {
        model: "m1".into(),
        effort: String::new(),
        system: "sys".into(),
        tools: vec![ToolSpec::new("get_page", "d", json!({}), &[])],
        messages: vec![Message::user_text("Hallo")],
        max_tokens: 100,
        web: Default::default(),
    }
}

#[test]
fn anthropic_over_http() {
    let (base, rx) = serve_once(200, json!({"content": [{"type": "text", "text": "Hi"}], "stop_reason": "end_turn", "usage": {"input_tokens": 3, "output_tokens": 1}}));
    let r = connect(&provider(ProviderKind::Anthropic, &base), Some("sk-test".into())).complete(&req()).unwrap();
    assert_eq!((r.stop, r.message.text()), (Stop::EndTurn, "Hi".to_string()));
    let (head, body) = rx.recv().unwrap();
    assert!(head.starts_with("POST /v1/messages "), "{head}");
    assert!(head.to_lowercase().contains("x-api-key: sk-test"));
    assert!(head.to_lowercase().contains("anthropic-version:"));
    assert_eq!(serde_json::from_str::<serde_json::Value>(&body).unwrap()["model"], "m1");
}

#[test]
fn openai_over_http_and_auth_error() {
    let (base, rx) = serve_once(401, json!({"error": {"message": "Incorrect API key"}}));
    let e = connect(&provider(ProviderKind::OpenAi, &base), Some("sk-x".into())).complete(&req()).unwrap_err();
    assert_eq!((e.kind, e.status), (ErrorKind::Auth, 401));
    assert!(e.to_string().contains("Incorrect API key") && e.to_string().contains("KI-Zugang"));
    let (head, body) = rx.recv().unwrap();
    assert!(head.starts_with("POST /v1/responses "), "{head}");
    assert!(head.to_lowercase().contains("authorization: bearer sk-x"));
    assert_eq!(serde_json::from_str::<serde_json::Value>(&body).unwrap()["store"], false);
}

#[test]
fn compat_without_key_and_models() {
    let (base, rx) = serve_once(200, json!({"choices": [{"finish_reason": "stop", "message": {"content": "ok"}}]}));
    let r = connect(&provider(ProviderKind::OpenAiCompatible, &base), None).complete(&req()).unwrap();
    assert_eq!(r.message.text(), "ok");
    let (head, _) = rx.recv().unwrap();
    assert!(head.starts_with("POST /v1/chat/completions "), "{head}");
    assert!(!head.to_lowercase().contains("authorization"));

    let (base, rx) = serve_once(200, json!({"data": [{"id": "qwen3"}, {"id": "llama4"}]}));
    let m = connect(&provider(ProviderKind::OpenAiCompatible, &base), None).list_models().unwrap();
    assert_eq!(m, vec!["llama4".to_string(), "qwen3".to_string()]);
    assert!(rx.recv().unwrap().0.starts_with("GET /v1/models "));
}

#[test]
fn unreachable_is_network_error() {
    // Reserve a TCP port without listening. Dropping a listener here lets a concurrent
    // mock server claim the same port before the request reaches it.
    let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, Some(socket2::Protocol::TCP)).unwrap();
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], 0));
    socket.bind(&addr.into()).unwrap();
    let base = format!("http://{}/v1", socket.local_addr().unwrap().as_socket().unwrap());
    let e = connect(&provider(ProviderKind::OpenAiCompatible, &base), None).complete(&req()).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Network);
}

/// Schreibt und löscht einen Testeintrag im echten Schlüsselbund. Nur von Hand:
/// `cargo test -p kxai -- --ignored keyring`
#[test]
#[ignore]
fn keyring_round_trip() {
    let id = "selbsttest-loeschen";
    kxai::secrets::store(id, "sk-123").unwrap();
    assert_eq!(kxai::secrets::load(id).as_deref(), Some("sk-123"));
    kxai::secrets::remove(id).unwrap();
    assert_eq!(kxai::secrets::load(id), None);
}

/// A key stored only under the former product name is copied to the current one and stays where it was, so an older
/// version of the app keeps working. Runs on the keychain in memory, never on the user's real keys.
#[test]
fn a_key_of_the_former_name_is_copied_and_stays() {
    std::env::set_var("KLOXY_KEYRING", "off");
    let id = "takeover-test";
    kxai::secrets::store_former_for_test(id, "sk-alt").unwrap();
    assert_eq!(kxai::secrets::load(id).as_deref(), Some("sk-alt"));
    // the copy is found under the current name even after the former entry is gone
    kxai::secrets::store_former_for_test(id, "").unwrap();
    assert_eq!(kxai::secrets::load(id).as_deref(), Some("sk-alt"));
    kxai::secrets::remove(id).unwrap();
    assert_eq!(kxai::secrets::load(id), None);
}

// ---------------------------------------------------------------- Streaming

use kxai::{Delta, Streaming};
use std::time::Duration;

enum Step {
    /// Stück des Rumpfs schreiben und senden
    Send(String),
    /// warten, bis der Client ein Fragment erhalten hat (beweist: kommt vor Stromende an)
    WaitDelta,
}

struct Reply {
    status: u16,
    ctype: &'static str,
    steps: Vec<Step>,
}

fn sse(status: u16, steps: Vec<Step>) -> Reply {
    Reply { status, ctype: "text/event-stream", steps }
}

fn ev(data: serde_json::Value) -> Step {
    Step::Send(format!("data: {data}\n\n"))
}

/// Beantwortet nacheinander eine Anfrage je `Reply`, ohne Content-Length (Ende = Verbindung zu),
/// und liefert je Anfrage (Kopfzeilen, Rumpf). `signal` meldet empfangene Fragmente.
fn serve_stream(replies: Vec<Reply>, signal: Receiver<()>) -> (String, Receiver<(String, String)>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for reply in replies {
            let (s, _) = l.accept().unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut head = String::new();
            let mut len = 0usize;
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                head.push_str(&line);
            }
            let mut b = vec![0; len];
            r.read_exact(&mut b).unwrap();
            tx.send((head, String::from_utf8_lossy(&b).to_string())).unwrap();
            let mut s = s;
            write!(s, "HTTP/1.1 {} X\r\nContent-Type: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n", reply.status, reply.ctype).unwrap();
            s.flush().unwrap();
            for step in reply.steps {
                match step {
                    Step::Send(t) => {
                        s.write_all(t.as_bytes()).unwrap();
                        s.flush().unwrap();
                    }
                    Step::WaitDelta => signal.recv_timeout(Duration::from_secs(5)).expect("Fragment kam nicht vor dem Ende des Stroms beim Client an"),
                }
            }
        }
    });
    (base, rx)
}

fn collect(cfg: &ProviderConfig, key: Option<&str>, signal: std::sync::mpsc::Sender<()>) -> (Result<kxai::ChatReply, kxai::LlmError>, Vec<Delta>) {
    let mut deltas = Vec::new();
    let r = connect(cfg, key.map(String::from)).stream(&req(), &mut |d| {
        deltas.push(d);
        let _ = signal.send(());
    });
    (r, deltas)
}

#[test]
fn anthropic_stream_arrives_incrementally_and_matches_plain_reply() {
    let (sig_tx, sig_rx) = channel();
    let (base, rx) = serve_stream(
        vec![sse(
            200,
            vec![
                ev(json!({"type": "message_start", "message": {"usage": {"input_tokens": 4}}})),
                ev(json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}})),
                ev(json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Hallo "}})),
                Step::WaitDelta,
                ev(json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Welt"}})),
                ev(json!({"type": "content_block_stop", "index": 0})),
                ev(json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"output_tokens": 2}})),
                ev(json!({"type": "message_stop"})),
            ],
        )],
        sig_rx,
    );
    let (r, deltas) = collect(&provider(ProviderKind::Anthropic, &base), Some("sk-test"), sig_tx);
    let r = r.unwrap();
    assert_eq!((r.stop, r.message.text()), (Stop::EndTurn, "Hallo Welt".to_string()));
    assert_eq!((r.usage.input, r.usage.output), (4, 2));
    assert_eq!(deltas, vec![Delta::Text("Hallo ".into()), Delta::Text("Welt".into())]);
    let (head, body) = rx.recv().unwrap();
    assert!(head.starts_with("POST /v1/messages "), "{head}");
    assert!(head.to_lowercase().contains("accept: text/event-stream"));
    assert!(head.to_lowercase().contains("x-api-key: sk-test"));
    assert_eq!(serde_json::from_str::<serde_json::Value>(&body).unwrap()["stream"], true);
}

#[test]
fn openai_stream_with_tool_call() {
    let (sig_tx, sig_rx) = channel();
    let (base, rx) = serve_stream(
        vec![sse(
            200,
            vec![
                ev(json!({"type": "response.output_text.delta", "delta": "Ich lese."})),
                Step::WaitDelta,
                ev(json!({"type": "response.completed", "response": {"status": "completed", "output": [
                    {"type": "message", "content": [{"type": "output_text", "text": "Ich lese."}]},
                    {"type": "function_call", "call_id": "c1", "name": "get_page", "arguments": "{\"page\":2}"}],
                    "usage": {"input_tokens": 9, "output_tokens": 3}}})),
            ],
        )],
        sig_rx,
    );
    let (r, deltas) = collect(&provider(ProviderKind::OpenAi, &base), Some("sk-x"), sig_tx);
    let r = r.unwrap();
    assert_eq!(r.stop, Stop::ToolUse);
    assert_eq!(r.message.tool_calls()[0].2["page"], 2);
    assert_eq!(deltas, vec![Delta::Text("Ich lese.".into())]);
    let (head, body) = rx.recv().unwrap();
    assert!(head.starts_with("POST /v1/responses "), "{head}");
    assert_eq!(serde_json::from_str::<serde_json::Value>(&body).unwrap()["stream"], true);
}

#[test]
fn compat_stream_retries_without_stream_options() {
    let (sig_tx, sig_rx) = channel();
    let (base, rx) = serve_stream(
        vec![
            Reply { status: 400, ctype: "application/json", steps: vec![Step::Send(json!({"error": {"message": "Unrecognized request argument: stream_options"}}).to_string())] },
            sse(
                200,
                vec![
                    ev(json!({"choices": [{"delta": {"content": "Gut"}}]})),
                    Step::WaitDelta,
                    ev(json!({"choices": [{"delta": {"content": "en Tag"}, "finish_reason": "stop"}]})),
                    Step::Send("data: [DONE]\n\n".into()),
                ],
            ),
        ],
        sig_rx,
    );
    let (r, deltas) = collect(&provider(ProviderKind::OpenAiCompatible, &base), None, sig_tx);
    assert_eq!(r.unwrap().message.text(), "Guten Tag");
    assert_eq!(deltas.len(), 2);
    let first: serde_json::Value = serde_json::from_str(&rx.recv().unwrap().1).unwrap();
    let second: serde_json::Value = serde_json::from_str(&rx.recv().unwrap().1).unwrap();
    assert_eq!((first["stream"].clone(), first["stream_options"]["include_usage"].clone()), (json!(true), json!(true)));
    assert_eq!(second["stream"], true);
    assert!(second.get("stream_options").is_none());
}

#[test]
fn stream_errors_before_and_during_the_stream() {
    // HTTP-Fehler vor dem Strom
    let (tx, sig_rx) = channel();
    let (base, _rx) = serve_stream(vec![Reply { status: 401, ctype: "application/json", steps: vec![Step::Send(json!({"error": {"message": "Incorrect API key"}}).to_string())] }], sig_rx);
    let (r, deltas) = collect(&provider(ProviderKind::OpenAi, &base), Some("sk-x"), tx);
    let e = r.unwrap_err();
    assert_eq!((e.kind, e.status), (ErrorKind::Auth, 401));
    assert!(deltas.is_empty());

    // Fehlerereignis mitten im Strom: Text kam schon an, dann sauberer Fehler
    let (tx, sig_rx) = channel();
    let (base, _rx) = serve_stream(
        vec![sse(
            200,
            vec![
                ev(json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}})),
                ev(json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Halb"}})),
                Step::Send("event: error\ndata: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n\n".into()),
            ],
        )],
        sig_rx,
    );
    let (r, deltas) = collect(&provider(ProviderKind::Anthropic, &base), Some("k"), tx);
    assert_eq!(r.unwrap_err().kind, ErrorKind::Overloaded);
    assert_eq!(deltas, vec![Delta::Text("Halb".into())]);

    // Verbindung bricht ohne Schlussereignis ab
    let (tx, sig_rx) = channel();
    let (base, _rx) = serve_stream(vec![sse(200, vec![ev(json!({"choices": [{"delta": {"content": "x"}}]}))])], sig_rx);
    let (r, _) = collect(&provider(ProviderKind::OpenAiCompatible, &base), None, tx);
    assert_eq!(r.unwrap_err().kind, ErrorKind::Network);
}

#[test]
fn server_without_streaming_answers_plain_json() {
    let (tx, sig_rx) = channel();
    let (base, _rx) = serve_stream(
        vec![Reply { status: 200, ctype: "application/json", steps: vec![Step::Send(json!({"choices": [{"finish_reason": "stop", "message": {"content": "ganz"}}]}).to_string())] }],
        sig_rx,
    );
    let (r, deltas) = collect(&provider(ProviderKind::OpenAiCompatible, &base), None, tx);
    assert_eq!(r.unwrap().message.text(), "ganz");
    assert_eq!(deltas, vec![Delta::Text("ganz".into())]);
}

#[test]
fn spawn_stream_delivers_deltas_before_the_result() {
    let (_sig_tx, sig_rx) = channel();
    let (base, _rx) = serve_stream(
        vec![sse(
            200,
            vec![ev(json!({"choices": [{"delta": {"content": "A"}}]})), ev(json!({"choices": [{"delta": {"content": "B"}, "finish_reason": "stop"}]})), Step::Send("data: [DONE]\n\n".into())],
        )],
        sig_rx,
    );
    let (note_tx, note_rx) = channel();
    let Streaming { deltas, done } = kxai::spawn_stream(connect(&provider(ProviderKind::OpenAiCompatible, &base), None), req(), move || {
        let _ = note_tx.send(());
    });
    let outcome = done.recv_timeout(Duration::from_secs(10)).unwrap().unwrap();
    // Both fragments must already be queued when the result arrives.
    let got: Vec<Delta> = deltas.try_iter().collect();
    assert_eq!(got, vec![Delta::Text("A".into()), Delta::Text("B".into())]);
    assert_eq!(outcome.message.text(), "AB");
    // The worker sends the result before issuing its final notification.
    for _ in 0..=got.len() {
        note_rx.recv_timeout(Duration::from_secs(10)).expect("missing fragment or result notification");
    }
}

#[test]
fn malformed_or_partial_batches_never_become_empty_argument_edits() {
    for kind in ProviderKind::ALL {
        for case in ["valid", "partial", "invalid", "duplicate", "unavailable", "replayed"] {
            let bad = case == "invalid";
            let partial = case == "partial";
            let id = if case == "duplicate" { "a" } else { "b" };
            let name = if case == "unavailable" { "other" } else { "get_page" };
            let args = if bad { "{" } else { "{}" };
            let raw = match kind {
                ProviderKind::Anthropic => json!({"stop_reason":if partial{"max_tokens"}else{"tool_use"},"content":[
                    {"type":"tool_use","id":"a","name":"get_page","input":{}},
                    {"type":"tool_use","id":id,"name":name,"input":if bad{json!(null)}else{json!({})}}]}),
                ProviderKind::OpenAi => json!({"status":if partial{"incomplete"}else{"completed"},"output":[
                    {"type":"function_call","call_id":"a","name":"get_page","arguments":"{}"},
                    {"type":"function_call","call_id":id,"name":name,"arguments":args}]}),
                ProviderKind::OpenAiCompatible => json!({"choices":[{"finish_reason":if partial{"length"}else{"tool_calls"},"message":{"tool_calls":[
                    {"id":"a","type":"function","function":{"name":"get_page","arguments":"{}"}},
                    {"id":id,"type":"function","function":{"name":name,"arguments":args}}]}}]}),
            };
            let (base, rx) = serve_once(200, raw);
            let mut request = req();
            if case == "replayed" {
                request.messages.push(Message::tool_results(vec![kxai::Part::ToolResult { id: "a".into(), content: "already applied".into(), is_error: false }]));
            }
            let result = connect(&provider(kind, &base), Some("test".into())).complete(&request);
            rx.recv().unwrap();
            if case == "valid" {
                assert_eq!(result.unwrap().message.tool_calls().len(), 2);
            } else {
                assert_eq!(result.unwrap_err().kind, ErrorKind::Parse, "{kind:?} {case}");
            }
        }
    }
}

#[test]
fn unavailable_model_features_never_send_a_request_or_switch_provider() {
    use kxai::{
        chat::{Attachment, Part},
        config::ModelCapabilities,
    };
    for kind in [ProviderKind::Anthropic, ProviderKind::OpenAi, ProviderKind::OpenAiCompatible] {
        let mut cfg = provider(kind, "http://127.0.0.1:0");
        cfg.capabilities.insert("m1".into(), ModelCapabilities { structured_calls: false, images: false, streaming: false });
        let client = connect(&cfg, Some("test".into()));
        let mut request = req();
        assert_eq!(client.complete(&request).unwrap_err().kind, ErrorKind::BadRequest);
        request.tools.clear();
        assert_eq!(client.stream(&request, &mut |_| panic!("unexpected delta")).unwrap_err().kind, ErrorKind::BadRequest);
        request.messages[0].parts.push(Part::Attachment(Attachment { name: "sheet".into(), media_type: "image/png".into(), data: String::new(), bytes: 0 }));
        assert_eq!(client.complete(&request).unwrap_err().kind, ErrorKind::BadRequest);
    }
}

#[test]
fn a_timeout_cannot_commit_a_tool_or_retry_on_another_endpoint() {
    for kind in [ProviderKind::Anthropic, ProviderKind::OpenAi, ProviderKind::OpenAiCompatible] {
        let (base, received) = serve_once(408, json!({"error":{"message":"timeout"}}));
        let error = connect(&provider(kind, &base), Some("test".into())).complete(&req()).unwrap_err();
        assert_eq!(error.status, 408);
        assert!(received.recv().unwrap().1.contains("m1"));
    }
}
