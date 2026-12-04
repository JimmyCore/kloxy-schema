//! K3 (docs/ki-agenten-konzept.md 5): Unteraufträge (`run_agents`), Bereiche, ein gemeinsamer Vorschlag, Warten auf
//! Schreibrecht. Anfragen gehen an einen Mini-Server auf 127.0.0.1, der nacheinander feste Antworten gibt.

use msai::{AiConfig, ProviderConfig, ProviderKind};
use mscore::ai::agents::{Status, Store};
use mscore::ai::flow::{Answer, Card};
use mscore::Workspace;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

fn text(t: &str) -> Value {
    json!({"choices": [{"message": {"content": t}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 20, "completion_tokens": 4}})
}

fn call(id: &str, name: &str, args: Value) -> Value {
    json!({"choices": [{"message": {"content": "", "tool_calls": [{"id": id, "type": "function", "function": {"name": name, "arguments": args.to_string()}}]}, "finish_reason": "tool_calls"}], "usage": {"prompt_tokens": 20, "completion_tokens": 4}})
}

/// Beantwortet die Verbindungen der Reihe nach; liefert die Anfragen.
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

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn kern(tag: &str, base: &str) -> Workspace {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let dir = std::env::temp_dir().join(format!("mscore-team-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    let mut w = Workspace::open(&dst);
    assert!(w.is_open(), "{:?}", w.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    w.ai.legacy_key = String::new();
    let mut p = ProviderConfig::new(ProviderKind::OpenAiCompatible, "lokal");
    p.base_url = base.into();
    for m in [&mut p.models.strong, &mut p.models.balanced, &mut p.models.fast] {
        *m = "test-modell".into();
    }
    p.stream = false;
    w.ai.config = AiConfig { providers: vec![p], default_provider: "lokal".into(), ..AiConfig::default() };
    w
}

fn wait_idle(w: &mut Workspace) {
    let t = Instant::now();
    loop {
        w.poll_ai();
        if !w.ai_busy() {
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(20), "die Antwort kam nicht");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn sess(w: &Workspace, id: u64) -> &mscore::ai::agents::ChatSession {
    w.ai.sessions.iter().find(|s| s.id == id).unwrap()
}

fn tool_results(req: &Value) -> Vec<String> {
    req["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool").map(|m| m["content"].as_str().unwrap_or("").to_string()).collect()
}

#[test]
fn the_lead_waits_for_its_sub_tasks_and_gets_their_reports() {
    let (base, h) = serve(vec![
        call("r1", "run_agents", json!({"tasks": [{"agent": "Standard", "task": "Prüfe Blatt 12 gegen den Standard"}, {"agent": "Prüfer", "task": "Projekt prüfen"}]})),
        text("Blatt 12 entspricht dem Standard."),
        text("Alles erledigt."),
    ]);
    let mut w = kern("lead", &base);
    let lead = w.ai_new_task(7).unwrap();
    w.ai_send(lead, "Prüfe alles", 12).unwrap();
    // die erste Antwort des Leiters startet die Unteraufträge
    let t = Instant::now();
    while !matches!(sess(&w, lead).card, Some(Card::Children { .. })) {
        w.poll_ai();
        assert!(t.elapsed() < Duration::from_secs(20));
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
    // die zweite Anfrage ist die des Standard-Agenten: mit Rahmen des Unterauftrags
    assert!(reqs[1].to_string().contains("[Unterauftrag von Leiter]"));
    let r = tool_results(&reqs[2]);
    assert_eq!(r.len(), 1);
    assert!(r[0].contains("Blatt 12 entspricht dem Standard") && r[0].contains("Blätter geprüft"), "{}", r[0]);
    // der Leiter hat die Agentenliste mit „Wann einsetzen“ im Systemprompt
    assert!(reqs[0].to_string().contains("Agenten, die du einsetzen kannst") && reqs[0].to_string().contains("Firmenstandard prüfen"));
    // ein Agent ohne das Recht bekommt das Werkzeug nicht
    assert!(!reqs[1].to_string().contains("\"run_agents\""));
}

#[test]
fn sub_tasks_are_checked_before_they_start() {
    let mut w = kern("parse", "http://127.0.0.1:9/v1");
    let lead = w.ai_new_task(7).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == lead).unwrap().ctx_page = 12;
    let i = w.ai.sessions.iter().position(|s| s.id == lead).unwrap();
    let parse = |w: &mut Workspace, v: Value| mscore_parse(w, i, &v);
    assert!(parse(&mut w, json!({"tasks": []})).unwrap_err().contains("1 bis 4"));
    assert!(parse(&mut w, json!({"tasks": [{"agent": "Niemand", "task": "x"}]})).unwrap_err().contains("gibt es nicht"));
    assert!(parse(&mut w, json!({"tasks": [{"agent": "Leiter", "task": "x"}]})).unwrap_err().contains("selbst"));
    assert!(parse(&mut w, json!({"tasks": [{"agent": "Zeichner", "task": "a"}, {"agent": "Standard", "task": "b"}]})).unwrap_err().contains("eigene Pfade"));
    assert!(parse(&mut w, json!({"tasks": [{"agent": "Zeichner", "task": "a", "area": [100, 100, 400, 400]}, {"agent": "Standard", "task": "b", "area": [300, 300, 600, 600]}]})).unwrap_err().contains("überschneiden"));
    assert!(parse(&mut w, json!({"tasks": [{"agent": "Zeichner", "task": "a", "area": [100, 100, 400, 400]}, {"agent": "Zeichner", "task": "b", "area": [400, 100, 700, 400]}]})).is_ok());
    assert!(parse(&mut w, json!({"tasks": [{"agent": "zeichner", "task": "a"}, {"agent": "Prüfer", "task": "b"}]})).is_ok(), "ein Schreibender ohne Bereich geht");
}

fn mscore_parse(w: &mut Workspace, i: usize, v: &Value) -> Result<usize, String> {
    w.ai_parse_subs_for_test(i, v)
}

#[test]
fn a_sub_task_with_an_area_only_adds_inside_it_and_writes_into_the_leads_proposal() {
    let mut w = kern("area", "http://127.0.0.1:9/v1");
    let lead = w.ai_new_task(7).unwrap();
    let child = w.ai_new_task(1).unwrap();
    {
        let c = w.ai.sessions.iter_mut().find(|s| s.id == child).unwrap();
        c.parent = Some(lead);
        c.area = Some([100.0, 100.0, 400.0, 600.0]);
        c.ctx_page = 12;
    }
    w.ai.sessions.iter_mut().find(|s| s.id == lead).unwrap().ctx_page = 12;
    assert!(w.ai_tool(child, "add_text", &json!({"x": 500, "y": 300, "text": "x"})).unwrap_err().contains("ausserhalb"));
    assert!(w.ai_tool(child, "delete_objects", &json!({"handles": [1]})).unwrap_err().contains("hinzufügen"));
    w.ai_tool(child, "add_text", &json!({"x": 200, "y": 300, "text": "Hinweis"})).unwrap();
    assert_eq!(w.ai.proposal.as_ref().unwrap().session_id, lead, "der Unterauftrag schreibt in den Vorschlag seines Auftraggebers");
    // der Auftraggeber zeichnet in denselben Vorschlag weiter
    w.ai_tool(lead, "add_text", &json!({"x": 600, "y": 300, "text": "Leiter"})).unwrap();
}

#[test]
fn a_task_waits_for_write_access_and_continues_afterwards() {
    let (base, h) = serve(vec![call("w1", "add_text", json!({"x": 300, "y": 300, "text": "B"})), text("Gesetzt.")]);
    let mut w = kern("lock", &base);
    // A hat einen offenen Vorschlag
    let a = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == a).unwrap().ctx_page = 12;
    w.ai_tool(a, "add_text", &json!({"x": 200, "y": 200, "text": "A"})).unwrap();
    // B will zeichnen: wartet statt Fehler
    let b = w.ai_new_task(7).unwrap();
    w.ai_send(b, "Setze B", 12).unwrap();
    wait_idle(&mut w);
    assert!(matches!(&sess(&w, b).card, Some(Card::Lock { calls, .. }) if calls.len() == 1));
    assert_eq!(w.ai_tasks().iter().find(|t| t.id == b).unwrap().need, "wartet auf Schreibrecht");
    // A verwirft: B läuft weiter, führt den Aufruf aus und schreibt in seinen eigenen Vorschlag
    w.discard_proposal().unwrap();
    wait_idle(&mut w);
    let s = sess(&w, b);
    assert!(s.card.is_none(), "{:?}", s.card);
    assert_eq!(w.ai.proposal.as_ref().unwrap().session_id, b);
    assert_eq!(s.status, Status::Waiting, "sein Vorschlag wartet auf Freigabe");
    let reqs = h.join().unwrap();
    assert!(!tool_results(&reqs[1])[0].contains("error"), "{:?}", tool_results(&reqs[1]));

    // Abbrechen eines Wartenden: die Aufrufe bekommen ein Ergebnis, nichts geschieht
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
    let (base, h) = serve(vec![call("r9", "run_agents", json!({"tasks": [{"agent": "Standard", "task": "Prüfe Blatt 12"}]}))]);
    let mut w = kern("restart", &base);
    let dir = std::env::temp_dir().join(format!("mscore-team-restart-tasks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    w.ai.tasks_dir = Some(dir.clone());
    let lead = w.ai_new_task(7).unwrap();
    w.ai_send(lead, "Prüfe", 12).unwrap();
    let t = Instant::now();
    while !matches!(sess(&w, lead).card, Some(Card::Children { .. })) {
        w.poll_ai();
        assert!(t.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(10));
    }
    w.ai_persist();
    let path = w.path.clone().unwrap();
    h.join().unwrap();
    drop(w);
    let mut w = Workspace::open(&path);
    w.ai.agents = Store::default();
    w.ai.tasks_dir = Some(dir);
    w.ai_open_task(lead).unwrap();
    let s = sess(&w, lead);
    assert_eq!((s.status, s.card.is_none()), (Status::Interrupted, true));
    // jeder Werkzeugaufruf hat ein Ergebnis: das Gespräch bleibt gültig
    assert!(matches!(s.conversation.last().unwrap().parts.last(), Some(msai::Part::ToolResult { .. })));
}
