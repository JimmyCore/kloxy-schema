//! K4 (docs/ki-agenten-konzept.md 3.6–3.7): Tagessumme, Tagesgrenze, Angaben je Auftrag für den Leitstand.
//! Anfragen gehen an einen Mini-Server auf 127.0.0.1, der nacheinander feste Antworten gibt und die Anfragen zurückmeldet.

use msai::{AiConfig, ProviderConfig, ProviderKind};
use mscore::ai::agents::{Status, Store, Who};
use mscore::ai::day::Ledger;
use mscore::ai::flow::{Answer, Card};
use mscore::ai::tasks::pages_text;
use mscore::{settings, Workspace};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mscore-day-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
/// Antwort mit Text.
fn text(t: &str) -> Value {
    json!({"choices": [{"message": {"content": t}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 20, "completion_tokens": 4}})
}

/// Antwort mit einem Werkzeugaufruf.
fn call(id: &str, name: &str, args: Value) -> Value {
    json!({"choices": [{"message": {"content": "", "tool_calls": [{"id": id, "type": "function", "function": {"name": name, "arguments": args.to_string()}}]}, "finish_reason": "tool_calls"}], "usage": {"prompt_tokens": 20, "completion_tokens": 4}})
}

/// Mini-Server: beantwortet die Verbindungen der Reihe nach mit `replies`; `delay` vor der ersten Antwort.
fn serve(replies: Vec<Value>, delay: Duration) -> (String, std::thread::JoinHandle<Vec<Value>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let h = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for (k, body) in replies.into_iter().enumerate() {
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
            if k == 0 {
                std::thread::sleep(delay);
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

fn setup(w: &mut Workspace, base: &str) {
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

fn kern(tag: &str, base: &str) -> (Workspace, u64) {
    let mut w = open_copy(tag);
    setup(&mut w, base);
    let sid = w.ai_new_task(7).unwrap();
    (w, sid)
}
fn wait_idle(w: &mut Workspace) {
    let t = Instant::now();
    while w.ai_busy() {
        w.poll_ai();
        assert!(t.elapsed() < Duration::from_secs(20), "die Antwort kam nicht");
        std::thread::sleep(Duration::from_millis(10));
    }
    w.poll_ai();
}

fn sess(w: &Workspace, id: u64) -> &mscore::ai::agents::ChatSession {
    w.ai.sessions.iter().find(|s| s.id == id).unwrap()
}
fn open_copy(tag: &str) -> Workspace {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let dst = temp_dir(tag).join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    let w = Workspace::open(&dst);
    assert!(w.is_open(), "{:?}", w.error);
    w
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


#[test]
fn plan_pages_are_written_short() {
    assert_eq!(pages_text(&[]), "");
    assert_eq!(pages_text(&[None, Some(12), Some(12)]), "12");
    assert_eq!(pages_text(&[Some(5), Some(3), Some(4), Some(8), Some(6), Some(7)]), "3–8");
    assert_eq!(pages_text(&[Some(12), Some(3), Some(7)]), "3, 7, 12");
}

#[test]
fn the_day_limit_stops_and_can_be_raised_for_today() {
    let dir = temp_dir("limit");
    settings::set_file(Some(dir.join("einstellungen.json")));
    settings::update(&json!({"tasks": {"day_limit": 1.0}})).unwrap();
    let (base, h) = serve(vec![call("c1", "list_pages", json!({})), text("weiter")], Duration::from_millis(200));
    let (mut w, sid) = kern("limit", &base);
    assert_eq!(w.ai_day().limit, 1.0);
    w.ai_send(sid, "Lies", 0).unwrap();
    // der Test-Server hat keinen Preis: die Tagessumme setzt der Test (andere Aufträge haben sie verbraucht)
    w.ai.day.cost = 1.5;
    wait_idle(&mut w);
    let s = sess(&w, sid);
    assert!(matches!(s.card, Some(Card::Budget { limit, day: true }) if limit == 1.0), "{:?}", s.card);
    assert_eq!(s.status, Status::Waiting);
    let t = w.ai_tasks().into_iter().find(|t| t.id == sid).unwrap();
    assert_eq!(t.need, "Tagesgrenze");
    assert!(w.ai_send(sid, "noch was", 0).unwrap_err().contains("Tagesgrenze"));
    // „Heute weiter“: nur für heute verdoppelt, die Einstellung bleibt
    w.ai_answer(sid, Answer::Continue, 0).unwrap();
    assert_eq!(w.ai_day().limit, 2.0);
    assert_eq!(settings::with(|x| x.tasks.day_limit), 1.0);
    wait_idle(&mut w);
    assert_eq!(sess(&w, sid).status, Status::Done);
    h.join().unwrap();
    // ein anderer Auftrag darf über der Grenze nicht mehr anfangen
    w.ai.day.cost = 2.5;
    let other = w.ai_new_task(7).unwrap();
    let e = w.ai_send(other, "x", 0).unwrap_err();
    assert!(e.contains("Tagesgrenze") && e.contains("2.50"), "{e}");
    // ohne Grenze: frei
    settings::update(&json!({"tasks": {"day_limit": 0}})).unwrap();
    assert_eq!(w.ai_day().limit, 0.0);
    settings::reset_for_tests();
    settings::set_file(None);
}

#[test]
fn the_day_total_is_kept_and_starts_new_each_day() {
    let dir = temp_dir("ledger");
    let mut w = open_copy("ledger");
    w.ai.tasks_dir = Some(dir.join("auftraege"));
    w.ai_set_clock(60);
    assert_eq!(w.ai_day().cost, 0.0);
    w.ai.day.cost = 0.75;
    w.ai.day.dirty = true;
    assert!(w.ai_persist().is_empty());
    let file = dir.join("auftraege").join("heute.json");
    let saved: Ledger = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved.cost, 0.75);
    // nächster Start am selben Tag: die Summe ist wieder da
    let mut w2 = open_copy("ledger2");
    w2.ai.tasks_dir = Some(dir.join("auftraege"));
    w2.ai_set_clock(60);
    assert_eq!(w2.ai_day().cost, 0.75);
    // ein Zähler von gestern gilt nicht mehr
    std::fs::write(&file, json!({"day": saved.day - 1, "cost": 9.0, "raised": 20.0}).to_string()).unwrap();
    let mut w3 = open_copy("ledger3");
    w3.ai.tasks_dir = Some(dir.join("auftraege"));
    w3.ai_set_clock(60);
    assert_eq!(w3.ai_day().cost, 0.0);
}

#[test]
fn the_list_knows_mode_steps_and_pages() {
    let mut w = open_copy("summary");
    setup(&mut w, "http://127.0.0.1:9/v1");
    let sid = w.ai_new_task(7).unwrap();
    {
        let s = w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap();
        s.push(Who::User, "Heizgruppen".to_string(), vec![]);
        s.plan = vec![("Gruppe 1".into(), true), ("Gruppe 2".into(), false), ("Prüfen".into(), false)];
        s.plan_pages = vec![Some(12), Some(13), None];
    }
    let t = w.ai_tasks().into_iter().find(|t| t.id == sid).unwrap();
    assert_eq!(t.mode, "freigabe");
    assert_eq!(t.steps, (1, 3));
    assert_eq!(t.pages, "12–13");
    // die Liste im Index liest die neuen Felder auch ohne sie (ältere Dateien)
    let old: mscore::ai::tasks::TaskSummary = serde_json::from_value(json!({"id": 1, "agent": 7, "title": "alt"})).unwrap();
    assert_eq!((old.steps, old.pages.as_str()), ((0, 0), ""));
    let _ = Value::Null;
}
