//! Tasks persist. Saving, list, restart, resuming, renaming, pinning,
//! deleting. Requests go to a mini server on 127.0.0.1; the storage is a throwaway folder.

use kxagents::agents::{Agent, Perms, Status, Store, Who};
use kxagents::tasks::project_folder;
use kxai::{AiConfig, ProviderConfig, ProviderKind};
use kxcore::Workspace;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kxcore-tasks-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Mini server: one connection, fixed answer; returns the address and the body of the request.
pub(super) fn serve_once(text: &str) -> (String, std::thread::JoinHandle<Value>) {
    let body = json!({"choices": [{"message": {"content": text}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 20, "completion_tokens": 4}}).to_string().into_bytes();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let h = std::thread::spawn(move || {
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
        let reply = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
        c.write_all(reply.as_bytes()).unwrap();
        c.write_all(&body).unwrap();
        serde_json::from_slice(&buf[head_end..]).unwrap()
    });
    (base, h)
}

/// Core without document with storage in `dir` and an agent "Fragen" (id always the same, also after the "restart").
fn kern(dir: &std::path::Path, base: &str) -> (Workspace, u64) {
    let mut w = Workspace::default();
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(dir.to_path_buf());
    w.ai.legacy_key = String::new();
    let mut p = ProviderConfig::new(ProviderKind::OpenAiCompatible, "lokal");
    p.base_url = base.into();
    p.models.strong = "test-modell".into();
    p.models.fast = "test-schnell".into();
    p.stream = false;
    w.ai.config = AiConfig { providers: vec![p], default_provider: "lokal".into(), ..AiConfig::default() };
    let id = w.agent_create(Agent { name: "Fragen".into(), prompt: "Beantworte Fragen.".into(), perms: Perms { draw: false, ..Perms::default() }, ..Agent::default() }).unwrap();
    (w, id)
}

pub(super) fn wait_done(w: &mut Workspace) {
    let t = Instant::now();
    while w.ai_busy() {
        w.poll_ai();
        assert!(t.elapsed() < super::ANSWER_TIMEOUT, "die Antwort kam nicht");
        std::thread::sleep(Duration::from_millis(10));
    }
    w.poll_ai();
}

fn ask(w: &mut Workspace, sid: u64, q: &str, a: &str) -> Value {
    let (base, h) = serve_once(a);
    w.ai.config.providers[0].base_url = base;
    w.ai_send(sid, q, 0).unwrap();
    wait_done(w);
    h.join().unwrap()
}

/// Roles of the messages of a request (without system prompt).
fn roles(req: &Value) -> Vec<String> {
    req["messages"].as_array().unwrap().iter().map(|m| m["role"].as_str().unwrap().to_string()).filter(|r| r != "system").collect()
}

#[test]
fn tasks_survive_a_restart_and_continue_the_conversation() {
    let dir = temp_dir("restart");
    let (mut w, agent) = kern(&dir, "http://127.0.0.1:9/v1");
    let sid = w.ai_session_for(agent).unwrap();
    // an empty task does not appear and is not saved
    assert!(w.ai_tasks().is_empty());
    assert!(w.ai_persist().is_empty());
    assert!(!dir.join(project_folder(None)).exists());

    ask(&mut w, sid, "Was ist ein Schütz?", "Ein elektrisch betätigter Schalter.");
    assert!(w.ai_persist().is_empty());
    let folder = dir.join(project_folder(None));
    assert!(folder.join("index.json").is_file() && folder.join(format!("{sid}.json")).is_file());
    let list = w.ai_tasks();
    assert_eq!(list.len(), 1);
    assert_eq!((list[0].id, list[0].title.as_str(), list[0].status.as_str()), (sid, "Was ist ein Schütz?", "fertig"));
    assert!(list[0].last.contains("elektrisch"));

    // unchanged: nothing is rewritten
    std::fs::remove_file(folder.join(format!("{sid}.json"))).unwrap();
    w.ai_persist();
    assert!(!folder.join(format!("{sid}.json")).exists());
    w.ai.sessions[0].title = "Schütz".into();
    w.ai_persist();
    assert!(folder.join(format!("{sid}.json")).exists(), "geändert: wird geschrieben");

    // "restart": new core, same storage. The list comes from the index, the task only when opened.
    drop(w);
    let (mut w, agent) = kern(&dir, "http://127.0.0.1:9/v1");
    assert!(w.ai.sessions.is_empty());
    let list = w.ai_tasks();
    assert_eq!((list.len(), list[0].id, list[0].title.as_str(), list[0].loaded), (1, sid, "Schütz", false));
    // the agent choice shows the last task of the agent, as its session used to
    assert_eq!(w.ai_session_for(agent), Some(sid));
    let s = &w.ai.sessions[0];
    assert_eq!((s.msgs.len(), s.status, s.conversation.len()), (2, Status::Done, 2));
    assert_eq!(s.msgs[0].who, Who::User);

    // ask on: the model gets the whole earlier conversation
    let req = ask(&mut w, sid, "Und ein Relais?", "Ein kleiner Schalter.");
    let all = req.to_string();
    assert!(all.contains("Was ist ein Schütz?") && all.contains("elektrisch betätigter") && all.contains("Und ein Relais?"), "{all}");
    assert_eq!(roles(&req), ["user", "assistant", "user"]);
}

/// What a task was asked to place survives a restart with what became of each item; a change of an item alone is saved.
#[test]
fn requested_items_survive_a_restart() {
    use kxagents::requests::ItemState;
    let dir = temp_dir("requests");
    let (mut w, agent) = kern(&dir, "http://127.0.0.1:9/v1");
    let sid = w.ai_session_for(agent).unwrap();
    ask(&mut w, sid, "Setz zwei Pumpen.", "Gemacht.");
    let s = &mut w.ai.sessions[0];
    s.requests.ask("pumpe 3~#1", "Pumpe 3~", "");
    s.requests.ask("pumpe 3~#2", "Pumpe 3~", "");
    assert!(w.ai_persist().is_empty());
    w.ai.sessions[0].requests.set("pumpe 3~#1", ItemState::Placed { page: 106, ids: vec![112, 118] });
    w.ai.sessions[0].requests.set("pumpe 3~#2", ItemState::Pending { reason: "kein Platz mehr auf Blatt 106".into() });
    assert!(w.ai_persist().is_empty());
    // the user drops the open one: the task notes it, and it stays dropped after a restart
    let line = w.ai_task_drop_items(sid, &[], false).unwrap();
    assert_eq!(line, "Gestrichen (Nutzer): Pumpe 3~ #2");
    assert!(w.ai.sessions[0].msgs.last().is_some_and(|m| m.text == line));
    assert!(w.ai_task_drop_items(sid, &[], false).unwrap_err().contains("Nichts ist offen"));
    assert!(w.ai_persist().is_empty());
    let asked = w.ai.sessions[0].requests.clone();
    assert_eq!((asked.placed(), asked.open().count()), (1, 0));
    drop(w);
    let (mut w, _) = kern(&dir, "http://127.0.0.1:9/v1");
    w.ai_open_task(sid).unwrap();
    assert_eq!(w.ai.sessions[0].requests, asked);
    // dropping is taken back: the item is open again with what it was
    w.ai_task_drop_items(sid, &["pumpe 3~#2".into()], true).unwrap();
    assert_eq!(w.ai.sessions[0].requests.get("pumpe 3~#2").unwrap().state, ItemState::Pending { reason: "kein Platz mehr auf Blatt 106".into() });
}

#[test]
fn an_interrupted_task_resumes_with_a_hint() {
    let dir = temp_dir("interrupt");
    let (mut w, agent) = kern(&dir, "http://127.0.0.1:9/v1");
    let sid = w.ai_session_for(agent).unwrap();
    ask(&mut w, sid, "Erste Frage", "Erste Antwort");
    // as when closing in the middle of a request: message in the conversation, answer missing
    let s = &mut w.ai.sessions[0];
    s.push(Who::User, "Zweite Frage", vec![]);
    s.conversation.push(kxai::Message::user_text("Zweite Frage"));
    s.status = Status::Running;
    w.ai_persist();
    drop(w);

    let (mut w, _) = kern(&dir, "http://127.0.0.1:9/v1");
    assert_eq!(w.ai_tasks()[0].status, "arbeitet", "die Liste zeigt den gespeicherten Stand");
    w.ai_open_task(sid).unwrap();
    let s = &w.ai.sessions[0];
    assert_eq!(s.status, Status::Interrupted);
    assert!(s.msgs.last().unwrap().text.starts_with("Unterbrochen"));
    assert_eq!(w.ai_tasks()[0].status, "unterbrochen");
    // resume: hint to the model, and the roles alternate despite an open user message
    let req = ask(&mut w, sid, "Bitte mach weiter.", "Weiter.");
    assert!(req.to_string().contains("neu gestartet"));
    assert_eq!(roles(&req), ["user", "assistant", "user"]);
    assert_eq!(w.ai.sessions[0].status, Status::Done);
}

#[test]
fn new_rename_pin_and_delete() {
    let dir = temp_dir("manage");
    let (mut w, agent) = kern(&dir, "http://127.0.0.1:9/v1");
    let first = w.ai_session_for(agent).unwrap();
    ask(&mut w, first, "Alpha", "a");
    // "+": new task, the old one stays; an empty one is not doubled
    let second = w.ai_new_task(agent).unwrap();
    assert_ne!(first, second);
    assert_eq!(w.ai_new_task(agent), Some(second));
    assert_eq!(w.ai_tasks().len(), 1, "der leere erscheint noch nicht");
    ask(&mut w, second, "Beta", "b");
    let ids: Vec<u64> = w.ai_tasks().iter().map(|t| t.id).collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&first) && ids.contains(&second));
    assert_eq!(w.ai_session_for(agent), Some(ids[0]), "die Agentenwahl nimmt den jüngsten");

    w.ai_task_rename(first, "  Erster Auftrag  ").unwrap();
    assert!(w.ai_task_rename(first, "   ").is_err());
    w.ai_task_pin(first, true).unwrap();
    let t = w.ai_tasks().into_iter().find(|t| t.id == first).unwrap();
    assert_eq!((t.title.as_str(), t.pinned), ("Erster Auftrag", true));
    w.ai_persist();

    // a working task cannot be deleted
    let i = w.ai.sessions.iter().position(|s| s.id == second).unwrap();
    w.ai.sessions[i].status = Status::Running;
    assert!(w.ai_task_delete(second).unwrap_err().contains("arbeitet"));
    w.ai.sessions[i].status = Status::Done;
    w.ai_task_delete(second).unwrap();
    w.ai_persist();
    let folder = dir.join(project_folder(None));
    assert!(!folder.join(format!("{second}.json")).exists());
    drop(w);
    let (mut w, _) = kern(&dir, "http://127.0.0.1:9/v1");
    let list = w.ai_tasks();
    assert_eq!(list.len(), 1);
    assert_eq!((list[0].id, list[0].title.as_str(), list[0].pinned), (first, "Erster Auftrag", true));
    assert!(w.ai_open_task(second).is_err());
}

#[test]
fn every_project_has_its_own_folder() {
    let a = project_folder(Some("C:\\Projekte\\Haus A\\Schema.ewf"));
    let b = project_folder(Some("C:\\Projekte\\Haus B\\Schema.ewf"));
    assert!(a.starts_with("schema-") && b.starts_with("schema-") && a != b, "{a} {b}");
    assert_eq!(a, project_folder(Some("c:\\projekte\\haus a\\schema.ewf")), "Windows-Pfade ohne Gross/klein");
    assert_eq!(project_folder(None), "ohne-projekt");
    assert!(project_folder(Some("C:\\x\\Ä ö:?.ewf")).chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
}

#[test]
fn titles_come_from_the_first_line() {
    use kxagents::tasks::title_from;
    assert_eq!(title_from("Nochmals prüfen nach Änderung"), "Nochmals prüfen nach Änderung");
    assert_eq!(title_from("\n  Erste Zeile\nzweite Zeile"), "Erste Zeile");
    let long = "Fussbodenheizung Gruppe 1 mit Vorlaufpumpe, Vorlauffühler und Mischventil 0–10 V, Klemmen in +ZS1";
    let t = title_from(long);
    assert!(t.ends_with('…') && t.chars().count() <= 61 && long.starts_with(t.trim_end_matches('…')), "{t}");
    assert!(!t.contains(",…"), "{t}");
}
