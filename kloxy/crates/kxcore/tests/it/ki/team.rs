//! Subtasks (`run_agents`), areas, a shared proposal, waiting for
//! write right. Requests go to a mini server on 127.0.0.1 that gives fixed answers one after the other.

use super::both::on_sample;
use kxagents::agents::{Status, Store};
use kxagents::flow::{Answer, Card};
use kxai::{AiConfig, ProviderConfig, ProviderKind};
use kxcore::Workspace;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::time::{Duration, Instant};

fn text(t: &str) -> Value {
    json!({"choices": [{"message": {"content": t}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 20, "completion_tokens": 4}})
}

fn call(id: &str, name: &str, args: Value) -> Value {
    json!({"choices": [{"message": {"content": "", "tool_calls": [{"id": id, "type": "function", "function": {"name": name, "arguments": args.to_string()}}]}, "finish_reason": "tool_calls"}], "usage": {"prompt_tokens": 20, "completion_tokens": 4}})
}

/// Answers the connections in order; returns the requests.
fn serve(replies: Vec<Value>) -> (String, std::thread::JoinHandle<Vec<Value>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let h = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for body in replies {
            let (mut c, _) = l.accept().unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            let head_end = loop {
                let n = c.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
                if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    break i + 4;
                }
            };
            let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
            let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap())).unwrap_or(0);
            while buf.len() < head_end + len {
                let n = c.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
            }
            let body = body.to_string().into_bytes();
            let reply = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            c.write_all(reply.as_bytes()).unwrap();
            c.write_all(&body).unwrap();
            seen.push(serde_json::from_slice(&buf[head_end..]).unwrap());
        }
        seen
    });
    (base, h)
}

fn kern(tag: &str, base: &str) -> (Workspace, kxtest::Projekt) {
    let proj = kxtest::Projekt::mehrzweckhalle(&format!("team-{tag}"));
    let mut w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    local_provider(&mut w, base);
    (w, proj)
}

/// The core talks to the local test server at `base`.
fn local_provider(w: &mut Workspace, base: &str) {
    w.ai.legacy_key = String::new();
    let mut p = ProviderConfig::new(ProviderKind::OpenAiCompatible, "lokal");
    p.base_url = base.into();
    for m in [&mut p.models.strong, &mut p.models.balanced, &mut p.models.fast] {
        *m = "test-modell".into();
    }
    p.stream = false;
    w.ai.config = AiConfig { providers: vec![p], default_provider: "lokal".into(), ..AiConfig::default() };
}

fn wait_idle(w: &mut Workspace) {
    let t = Instant::now();
    loop {
        w.poll_ai();
        if !w.ai_busy() {
            break;
        }
        assert!(t.elapsed() < super::ANSWER_TIMEOUT, "die Antwort kam nicht");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn sess(w: &Workspace, id: u64) -> &kxagents::agents::ChatSession {
    w.ai.sessions.iter().find(|s| s.id == id).unwrap()
}

fn tool_results(req: &Value) -> Vec<String> {
    req["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool").map(|m| m["content"].as_str().unwrap_or("").to_string()).collect()
}

#[test]
fn the_lead_waits_for_its_sub_tasks_and_gets_their_reports() {
    let (base, h) = serve(vec![
        call("r1", "run_agents", json!({"tasks": [{"agent": "Standard", "task": "Prüfe Blatt 102 gegen den Standard"}, {"agent": "Prüfer", "task": "Schema prüfen"}]})),
        text("Blatt 102 entspricht dem Standard."),
        text("Alles erledigt."),
    ]);
    let (mut w, _p) = kern("lead", &base);
    let lead = w.ai_new_task(7).unwrap();
    w.ai_send(lead, "Prüfe alles", 102).unwrap();
    // the lead's first answer starts the subtasks
    let t = Instant::now();
    while !matches!(sess(&w, lead).card, Some(Card::Children { .. })) {
        w.poll_ai();
        assert!(t.elapsed() < super::ANSWER_TIMEOUT);
        std::thread::sleep(Duration::from_millis(10));
    }
    let Some(Card::Children { children, .. }) = sess(&w, lead).card.clone() else { unreachable!() };
    assert_eq!(children.len(), 2);
    for c in &children {
        assert_eq!(sess(&w, *c).parent, Some(lead));
    }
    assert!(w.ai_tasks().iter().any(|t| t.parent == Some(lead)), "Unteraufträge stehen in der Liste (eingerückt)");
    assert_eq!(w.ai_tasks().iter().find(|t| t.id == lead).unwrap().need, "wartet auf Unteraufträge");
    wait_idle(&mut w);
    let s = sess(&w, lead);
    assert_eq!((s.status, s.card.is_none()), (Status::Done, true), "{:?}", s.msgs.iter().map(|m| &m.text).collect::<Vec<_>>());
    let reqs = h.join().unwrap();
    // the second request is the standard agent's: with the frame of the subtask
    assert!(reqs[1].to_string().contains("[Unterauftrag von Leiter]"));
    let r = tool_results(&reqs[2]);
    assert_eq!(r.len(), 1);
    assert!(r[0].contains("Blatt 102 entspricht dem Standard") && r[0].contains("Blätter geprüft"), "{}", r[0]);
    // the lead has the agent list with "Wann einsetzen" in the system prompt
    assert!(reqs[0].to_string().contains("Agenten, die du einsetzen kannst") && reqs[0].to_string().contains("Firmenstandard prüfen"));
    // an agent without the right does not get the tool
    assert!(!reqs[1].to_string().contains("\"run_agents\""));
}

#[test]
fn sub_tasks_are_checked_before_they_start() {
    on_sample("parse", |mut w| {
        local_provider(&mut w, "http://127.0.0.1:9/v1");
        let lead = w.ai_new_task(7).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == lead).unwrap().ctx_page = 102;
        let i = w.ai.sessions.iter().position(|s| s.id == lead).unwrap();
        let parse = |w: &mut Workspace, v: Value| mscore_parse(w, i, &v);
        assert!(parse(&mut w, json!({"tasks": []})).unwrap_err().contains("1 bis 4"));
        assert!(parse(&mut w, json!({"tasks": [{"agent": "Niemand", "task": "x"}]})).unwrap_err().contains("gibt es nicht"));
        assert!(parse(&mut w, json!({"tasks": [{"agent": "Leiter", "task": "x"}]})).unwrap_err().contains("selbst"));
        assert!(parse(&mut w, json!({"tasks": [{"agent": "Zeichner", "task": "a"}, {"agent": "Standard", "task": "b"}]})).unwrap_err().contains("eigene Pfade"));
        assert!(parse(&mut w, json!({"tasks": [{"agent": "Zeichner", "task": "a", "area": [100, 100, 400, 400]}, {"agent": "Standard", "task": "b", "area": [300, 300, 600, 600]}]}))
            .unwrap_err()
            .contains("überschneiden"));
        assert!(parse(&mut w, json!({"tasks": [{"agent": "Zeichner", "task": "a", "area": [100, 100, 400, 400]}, {"agent": "Zeichner", "task": "b", "area": [400, 100, 700, 400]}]})).is_ok());
        assert!(parse(&mut w, json!({"tasks": [{"agent": "zeichner", "task": "a"}, {"agent": "Prüfer", "task": "b"}]})).is_ok(), "ein Schreibender ohne Bereich geht");
        // areas by paths and by coordinates are read from the head of the sheet and held to its drawing frame
        assert!(parse(&mut w, json!({"tasks": [{"agent": "Zeichner", "task": "a", "paths": [1, 2]}, {"agent": "Zeichner", "task": "b", "paths": [3, 4]}]})).is_ok());
        assert!(parse(&mut w, json!({"tasks": [{"agent": "Zeichner", "task": "a", "paths": [1, 999]}]})).unwrap_err().contains("hat die Pfade"));
        assert!(parse(&mut w, json!({"tasks": [{"agent": "Zeichner", "task": "a", "area": [0, 0, 9000, 400]}]})).unwrap_err().contains("ausserhalb des Zeichenrahmens"));
        assert!(parse(&mut w, json!({"tasks": [{"agent": "Zeichner", "task": "a", "page": 999, "paths": [1, 2]}]})).unwrap_err().contains("Blatt 999 gibt es nicht"));
    });
}

fn mscore_parse(w: &mut Workspace, i: usize, v: &Value) -> Result<usize, String> {
    w.ai_parse_subs_for_test(i, v)
}

#[test]
fn a_sub_task_with_an_area_only_adds_inside_it_and_writes_into_the_leads_proposal() {
    on_sample("area", |mut w| {
        local_provider(&mut w, "http://127.0.0.1:9/v1");
        let lead = w.ai_new_task(7).unwrap();
        let child = w.ai_new_task(1).unwrap();
        {
            let c = w.ai.sessions.iter_mut().find(|s| s.id == child).unwrap();
            c.parent = Some(lead);
            c.area = Some([100.0, 100.0, 400.0, 600.0]);
            c.ctx_page = 102;
        }
        w.ai.sessions.iter_mut().find(|s| s.id == lead).unwrap().ctx_page = 102;
        assert!(w.ai_tool(child, "add_text", &json!({"x": 500, "y": 300, "text": "x"})).unwrap_err().contains("ausserhalb"));
        assert!(w.ai_tool(child, "delete_objects", &json!({"handles": [1]})).unwrap_err().contains("hinzufügen"));
        w.ai_tool(child, "add_text", &json!({"x": 200, "y": 300, "text": "Hinweis"})).unwrap();
        assert_eq!(w.doc.proposal.current.as_ref().unwrap().session_id, lead, "der Unterauftrag schreibt in den Vorschlag seines Auftraggebers");
        // the client keeps drawing in the same proposal
        w.ai_tool(lead, "add_text", &json!({"x": 600, "y": 300, "text": "Leiter"})).unwrap();
    });
}

#[test]
fn a_task_waits_for_write_access_and_continues_afterwards() {
    let (base, h) = serve(vec![call("w1", "add_text", json!({"x": 300, "y": 300, "text": "B"})), text("Gesetzt.")]);
    let (mut w, _p) = kern("lock", &base);
    // A has an open proposal
    let a = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == a).unwrap().ctx_page = 102;
    w.ai_tool(a, "add_text", &json!({"x": 200, "y": 200, "text": "A"})).unwrap();
    // B wants to draw: waits instead of an error
    let b = w.ai_new_task(7).unwrap();
    w.ai_send(b, "Setze B", 12).unwrap();
    wait_idle(&mut w);
    assert!(matches!(&sess(&w, b).card, Some(Card::Lock { calls, .. }) if calls.len() == 1));
    assert_eq!(w.ai_tasks().iter().find(|t| t.id == b).unwrap().need, "wartet auf Schreibrecht");
    // A discards: B goes on, runs the call and writes into its own proposal
    w.discard_proposal().unwrap();
    wait_idle(&mut w);
    let s = sess(&w, b);
    assert!(s.card.is_none(), "{:?}", s.card);
    assert_eq!(w.doc.proposal.current.as_ref().unwrap().session_id, b);
    assert_eq!(s.status, Status::Waiting, "sein Vorschlag wartet auf Freigabe");
    let reqs = h.join().unwrap();
    assert!(!tool_results(&reqs[1])[0].contains("error"), "{:?}", tool_results(&reqs[1]));

    // cancelling a waiting one: the calls get a result, nothing happens
    let (base, h) = serve(vec![call("w2", "add_text", json!({"x": 400, "y": 300, "text": "C"}))]);
    w.ai.config.providers[0].base_url = base;
    let c = w.ai_new_task(6).unwrap();
    w.ai_send(c, "Setze C", 12).unwrap();
    wait_idle(&mut w);
    assert!(matches!(sess(&w, c).card, Some(Card::Lock { .. })));
    w.ai_answer(c, Answer::Stop, 12).unwrap();
    assert!(sess(&w, c).card.is_none() && sess(&w, c).status == Status::Done);
    h.join().unwrap();
}

#[test]
fn waiting_for_sub_tasks_does_not_survive_a_restart() {
    let (base, h) = serve(vec![call("r9", "run_agents", json!({"tasks": [{"agent": "Standard", "task": "Prüfe Blatt 102"}]}))]);
    let (mut w, _p) = kern("restart", &base);
    let dir = std::env::temp_dir().join(format!("kxcore-team-restart-tasks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    w.ai.tasks_dir = Some(dir.clone());
    let lead = w.ai_new_task(7).unwrap();
    w.ai_send(lead, "Prüfe", 12).unwrap();
    let t = Instant::now();
    while !matches!(sess(&w, lead).card, Some(Card::Children { .. })) {
        w.poll_ai();
        assert!(t.elapsed() < super::ANSWER_TIMEOUT);
        std::thread::sleep(Duration::from_millis(10));
    }
    w.ai_persist();
    let path = w.doc.path.clone().unwrap();
    h.join().unwrap();
    drop(w);
    let mut w = Workspace::open(&path);
    w.ai.agents = Store::default();
    w.ai.tasks_dir = Some(dir);
    w.ai_open_task(lead).unwrap();
    let s = sess(&w, lead);
    assert_eq!((s.status, s.card.is_none()), (Status::Interrupted, true));
    // every tool call has a result: the conversation stays valid
    assert!(matches!(s.conversation.last().unwrap().parts.last(), Some(kxai::Part::ToolResult { .. })));
}
