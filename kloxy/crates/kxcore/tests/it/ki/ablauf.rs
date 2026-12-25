//! Modes, question and plan card, cost limit, queue, automatic.
//! Requests go to a mini server on 127.0.0.1 that gives fixed answers one after the other and reports the requests back.

use kxagents::agents::{Agent, Perms, Status, Store, Who};
use kxagents::flow::{Answer, Card, Mode};
use kxai::{AiConfig, ProviderConfig, ProviderKind};
use kxcore::Workspace;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Instant;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kxcore-flow-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Answer with text.
pub(super) fn text(t: &str) -> Value {
    json!({"choices": [{"message": {"content": t}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 20, "completion_tokens": 4}})
}

/// Answer with a tool call.
pub(super) fn call(id: &str, name: &str, args: Value) -> Value {
    json!({"choices": [{"message": {"content": "", "tool_calls": [{"id": id, "type": "function", "function": {"name": name, "arguments": args.to_string()}}]}, "finish_reason": "tool_calls"}], "usage": {"prompt_tokens": 20, "completion_tokens": 4}})
}

/// Mini server: answers the connections in order with `replies`.
pub(super) fn serve(replies: Vec<Value>) -> (String, std::thread::JoinHandle<Vec<Value>>) {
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

pub(super) fn setup(w: &mut Workspace, base: &str) {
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
}

/// Core with a copy of the sample schematic; the agent "Leiter" (id 7) may draw.
fn kern(base: &str) -> (Workspace, u64, kxtest::Projekt) {
    let (mut w, p) = open_copy(&format!("k{}", base.len() * 1000 + base.bytes().map(|b| b as usize).sum::<usize>()));
    setup(&mut w, base);
    let sid = w.ai_new_task(7).unwrap();
    (w, sid, p)
}

pub(super) fn wait_idle(w: &mut Workspace) {
    let t = Instant::now();
    while w.ai_busy() {
        w.poll_ai();
        assert!(t.elapsed() < super::ANSWER_TIMEOUT, "die Antwort kam nicht");
        std::thread::yield_now();
    }
    w.poll_ai();
}

fn sess(w: &Workspace, id: u64) -> &kxagents::agents::ChatSession {
    w.ai.sessions.iter().find(|s| s.id == id).unwrap()
}

/// Contents of all tool results of a request (OpenAI: role "tool").
fn tool_results(req: &Value) -> Vec<String> {
    req["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool").map(|m| m["content"].as_str().unwrap_or("").to_string()).collect()
}

#[test]
fn a_question_waits_for_the_answer_and_continues() {
    let (base, h) = serve(vec![call("q1", "ask_user", json!({"question": "Pumpe 1~ oder 3~?", "options": ["1~", "3~"]})), text("Gut, 3~.")]);
    let (mut w, sid, _p) = kern(&base);
    w.ai_send(sid, "Zeichne eine Pumpe", 0).unwrap();
    wait_idle(&mut w);
    let s = sess(&w, sid);
    assert_eq!(s.status, Status::Waiting);
    assert!(matches!(&s.card, Some(Card::Question { question, options, .. }) if question == "Pumpe 1~ oder 3~?" && options.len() == 2), "{:?}", s.card);
    assert!(!w.ai_busy(), "eine Rückfrage hält die Schleife an");
    assert_eq!(w.ai_tasks()[0].need, "Rückfrage");
    // answering through the input field (ai_send) is the same as the button
    w.ai_send(sid, "3~", 0).unwrap();
    wait_idle(&mut w);
    let s = sess(&w, sid);
    assert_eq!((s.status, s.card.is_none()), (Status::Done, true));
    assert!(s.msgs.iter().any(|m| m.who == Who::User && m.text == "3~"));
    let reqs = h.join().unwrap();
    assert_eq!(tool_results(&reqs[1]), [json!({"answer": "3~"}).to_string()]);
    assert!(reqs[0].to_string().contains("[Modus] Mit Freigabe"), "der Modus steht im Kontext");
}

#[test]
fn reading_modes_refuse_drawing_tools() {
    let (mut w, sid, _p) = kern("http://127.0.0.1:9/v1");
    w.ai_set_mode(sid, "fragen").unwrap();
    let e = w.ai_tool(sid, "place_symbol", &json!({"symbol_id": "X", "x": 0, "y": 0})).unwrap_err();
    assert!(e.contains("Modus „Fragen“"), "{e}");
    w.ai_set_mode(sid, "planen").unwrap();
    assert!(w.ai_tool(sid, "draw_wire", &json!({})).unwrap_err().contains("make_plan"));
    // writing a plan works
    w.ai_tool(sid, "make_plan", &json!({"steps": [{"text": "A", "page": 12}, "B"]})).unwrap();
    assert_eq!(sess(&w, sid).plan_pages, [Some(12), None]);
    assert!(w.ai_set_mode(sid, "gibts-nicht").is_err());
    // an agent without the right to draw knows only questions and planning
    let id = w.agent_create(Agent { name: "Leser".into(), prompt: "Lies.".into(), perms: Perms { draw: false, ..Perms::default() }, ..Agent::default() }).unwrap();
    let r = w.ai_new_task(id).unwrap();
    assert_eq!(sess(&w, r).mode, Mode::Ask);
    assert!(w.ai_set_mode(r, "freigabe").unwrap_err().contains("nichts ändern"));
}

#[test]
fn a_plan_in_plan_mode_is_approved_before_drawing() {
    let plan = json!({"steps": [{"text": "Abgang Pumpe", "page": 12}, {"text": "Prüfen", "page": 12}]});
    let (base, h) = serve(vec![call("p1", "make_plan", plan.clone()), text("Ich zeichne.")]);
    let (mut w, sid, _p) = kern(&base);
    w.ai_set_mode(sid, "planen").unwrap();
    w.ai_send(sid, "Pumpe", 0).unwrap();
    wait_idle(&mut w);
    let s = sess(&w, sid);
    assert!(matches!(s.card, Some(Card::Plan { .. })) && s.plan.len() == 2 && s.status == Status::Waiting);
    w.ai_answer(sid, Answer::Run, 0).unwrap();
    wait_idle(&mut w);
    let s = sess(&w, sid);
    assert_eq!((s.mode, s.status), (Mode::Approve, Status::Done), "nach „Ausführen“ darf er zeichnen");
    let reqs = h.join().unwrap();
    let r = tool_results(&reqs[1]);
    assert!(r[0].contains("\"approved\":true"), "{r:?}");

    // discard: no further call, the result still stands in the conversation
    let (base, h) = serve(vec![call("p2", "make_plan", plan)]);
    w.ai.config.providers[0].base_url = base;
    let sid = w.ai_new_task(7).unwrap();
    let sid = if sess(&w, sid).msgs.is_empty() { sid } else { unreachable!() };
    w.ai_set_mode(sid, "planen").unwrap();
    w.ai_send(sid, "Nochmals", 0).unwrap();
    wait_idle(&mut w);
    w.ai_answer(sid, Answer::Discard, 0).unwrap();
    assert!(!w.ai_busy());
    let s = sess(&w, sid);
    assert!(s.card.is_none() && s.plan.is_empty() && s.status == Status::Done);
    assert!(matches!(s.conversation.last().unwrap().parts[0], kxai::Part::ToolResult { .. }));
    h.join().unwrap();
    // an answer that does not fit
    assert!(w.ai_answer(sid, Answer::Run, 0).is_err());
}

#[test]
fn a_plan_over_several_pages_waits_also_when_drawing() {
    let two = json!({"steps": [{"text": "Blatt 12", "page": 12}, {"text": "Blatt 13", "page": 13}]});
    let one = json!({"steps": [{"text": "a", "page": 12}, {"text": "b", "page": 12}]});
    let (base, h) = serve(vec![call("a", "make_plan", one), text("fertig"), call("b", "make_plan", two)]);
    let (mut w, sid, _p) = kern(&base);
    assert_eq!(sess(&w, sid).mode, Mode::Approve);
    w.ai_send(sid, "ein Blatt", 0).unwrap();
    wait_idle(&mut w);
    assert!(sess(&w, sid).card.is_none(), "ein Blatt: läuft durch");
    w.ai_send(sid, "zwei Blätter", 0).unwrap();
    wait_idle(&mut w);
    assert!(matches!(sess(&w, sid).card, Some(Card::Plan { .. })), "zwei Blätter: erst freigeben");
    h.join().unwrap();
}

#[test]
fn the_cost_limit_stops_and_can_be_raised() {
    let (base, h) = serve(vec![call("c1", "list_pages", json!({})), text("weiter")]);
    let (mut w, sid, _p) = kern(&base);
    w.ai_set_limit(sid, 1.0).unwrap();
    w.ai_send(sid, "Lies", 0).unwrap();
    // the test sets the costs itself (the test server has no price)
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().cost = 1.5;
    wait_idle(&mut w);
    let s = sess(&w, sid);
    assert!(matches!(s.card, Some(Card::Budget { limit, day: false }) if limit == 1.0), "{:?}", s.card);
    assert!(w.ai_send(sid, "noch was", 0).unwrap_err().contains("Kostengrenze"));
    w.ai_answer(sid, Answer::Continue, 0).unwrap();
    assert_eq!(sess(&w, sid).limit, 2.0);
    wait_idle(&mut w);
    assert_eq!(sess(&w, sid).status, Status::Done);
    h.join().unwrap();
    // without a card, but over the limit: sending is refused
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().cost = 3.0;
    assert!(w.ai_send(sid, "x", 0).unwrap_err().contains("anheben"));
    w.ai_set_limit(sid, 0.0).unwrap();
    assert!(w.ai_set_limit(sid, -1.0).is_err());
}

#[test]
fn messages_sent_while_working_wait_in_the_queue() {
    let (base, h) = serve(vec![text("eins"), text("zwei")]);
    let (mut w, sid, _p) = kern(&base);
    w.ai_send(sid, "Erste Frage", 0).unwrap();
    assert!(w.ai_busy());
    w.ai_send(sid, "Zweite Frage", 0).unwrap();
    w.ai_send(sid, "Dritte Frage", 0).unwrap();
    assert_eq!(sess(&w, sid).queue, ["Zweite Frage", "Dritte Frage"]);
    // take one out again
    assert_eq!(w.ai_queue_remove(sid, 1).unwrap(), "Dritte Frage");
    assert!(w.ai_queue_remove(sid, 5).is_err());
    wait_idle(&mut w);
    // after the first answer the second question goes out
    let t = Instant::now();
    while sess(&w, sid).msgs.iter().filter(|m| m.who == Who::Agent).count() < 2 {
        w.poll_ai();
        assert!(t.elapsed() < super::ANSWER_TIMEOUT);
        std::thread::yield_now();
    }
    assert!(sess(&w, sid).queue.is_empty());
    let reqs = h.join().unwrap();
    assert!(reqs[1].to_string().contains("Zweite Frage"));
}

/// Core with a working copy of Mehrzweckhalle Nord (hold it as `_p`: it is deleted on drop).
fn open_copy(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("flow-{tag}"));
    let w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, p)
}

#[test]
fn settings_proposal_waits_for_the_planner_even_in_automatic_mode() {
    use kxsdk::api::settings::SettingsHost;
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = open_copy("auto-settings");
    let key = "numbering.terminal_insert";
    let before = w.settings(key).unwrap()[0]["value"].clone();
    let value = if before == "next" { "between" } else { "next" };
    let (base, h) =
        serve(vec![call("read", "settings_read", json!({"query":key})), call("change", "settings_propose", json!({"key":key,"previous":before,"value":value})), text("Nummerierung vorgeschlagen.")]);
    setup(&mut w, &base);
    let sid = w.ai_new_task(1).unwrap();
    w.ai_set_mode(sid, "automatisch").unwrap();
    w.ai_send(sid, "Schlage die Projekteinstellung für die Klemmennummerierung vor.", 12).unwrap();
    wait_idle(&mut w);
    h.join().unwrap();
    assert_eq!(sess(&w, sid).status, Status::Waiting);
    assert_eq!(w.ai_snapshot().proposal.unwrap().settings[0].value, value);
    assert!(w.gate_state().is_ok());
    w.accept_proposal().unwrap();
    assert_eq!(w.settings(key).unwrap()[0]["value"], value);
    assert!(w.undo());
    assert_eq!(w.settings(key).unwrap()[0]["value"], before);
}

#[test]
fn automatic_mode_accepts_a_clean_proposal() {
    let (base, h) = serve(vec![call("t1", "add_text", json!({"x": 300, "y": 300, "text": "Hinweis"})), text("Text gesetzt.")]);
    let (mut w, _p) = open_copy("auto");
    setup(&mut w, &base);
    let sid = w.ai_new_task(1).unwrap();
    w.ai_set_mode(sid, "automatisch").unwrap();
    w.ai_send(sid, "Setze einen Hinweis", 12).unwrap();
    wait_idle(&mut w);
    let s = sess(&w, sid);
    assert!(w.doc.proposal.current.is_none(), "übernommen");
    assert!(s.msgs.iter().any(|m| m.text.starts_with("Automatisch übernommen")), "{:?}", s.msgs.iter().map(|m| &m.text).collect::<Vec<_>>());
    assert_eq!(s.status, Status::Done);
    assert!(w.info().can_undo, "ein Rückgängig-Schritt wie von Hand");
    h.join().unwrap();
}

#[test]
fn an_open_question_survives_a_restart() {
    let dir = temp_dir("persist");
    let (base, h) = serve(vec![call("q9", "ask_user", json!({"question": "Welches Blatt?"}))]);
    let (mut w, proj) = open_copy("persist-a");
    setup(&mut w, &base);
    w.ai.tasks_dir = Some(dir.clone());
    let sid = w.ai_new_task(7).unwrap();
    w.ai_send(sid, "Zeichne", 0).unwrap();
    wait_idle(&mut w);
    w.ai_persist();
    h.join().unwrap();
    drop(w);
    // same schematic path as before (the tasks belong to the project)
    let mut w = Workspace::open(proj.path());
    setup(&mut w, "http://127.0.0.1:9/v1");
    w.ai.tasks_dir = Some(dir);
    w.ai_open_task(sid).unwrap();
    let s = sess(&w, sid);
    assert_eq!(s.status, Status::Waiting, "nicht unterbrochen: das Gespräch wartet nur auf die Antwort");
    assert!(matches!(&s.card, Some(Card::Question { id, .. }) if id == "q9"));
}

#[test]
fn a_cancelled_tool_reply_is_discarded_before_dispatch() {
    let (base, server) = serve(vec![call("late", "ask_user", json!({"question":"late?"}))]);
    let (mut w, sid, _copy) = kern(&base);
    let mark = w.doc.step_mark();
    w.ai_send(sid, "Prüfe die Auswahl", 102).unwrap();
    assert_eq!(server.join().unwrap().len(), 1);
    w.ai_stop(sid);
    w.poll_ai();
    assert!(!w.ai_busy() && sess(&w, sid).card.is_none());
    assert!(!w.proposal_open());
    assert_eq!(mark, w.doc.step_mark());
}

#[test]
fn an_open_plant_request_cannot_start_with_a_drawing_tool() {
    let (base, h) = serve(vec![text("Welchen Heizkreis meinst du?")]);
    let (mut w, task, _copy) = kern(&base);
    let before = w.doc.gen;
    w.ai_send(task, "Zeichne mir eine Heizung.", 102).unwrap();
    wait_idle(&mut w);
    let requests = h.join().unwrap();
    let tools = requests[0]["tools"].as_array().unwrap();
    assert!(!tools.iter().any(|t| t["function"]["name"] == "add_text"));
    assert!(w.ai_tool(task, "add_text", &json!({"x":200,"y":300,"text":"Too early"})).is_err());
    assert!(!w.proposal_open());
    assert_eq!(w.doc.gen, before);
}
