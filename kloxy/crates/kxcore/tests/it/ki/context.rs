//! What a drawing task's request carries beside the conversation, on the sample: a follow-up names what changed since
//! the task's last request and only that; a task that goes on after a restart gets its open items and their evidence.
//! Requests go to a mini server on 127.0.0.1.

use super::auftraege::{serve_once, wait_done};
use super::both::on_kloxy_sample;
use kxagents::agents::{Agent, Perms, Source, Store};
use kxagents::requests::ItemState;
use kxai::{AiConfig, ProviderConfig, ProviderKind};
use kxcore::Workspace;
use kxmodel::edit::Edit;
use kxmodel::Field;
use serde_json::Value;

/// A local provider and a drawing agent; the agent's id is the same in every workspace set up so.
fn drafter(w: &mut Workspace) -> u64 {
    w.ai.legacy_key = String::new();
    let mut p = ProviderConfig::new(ProviderKind::OpenAiCompatible, "lokal");
    p.base_url = "http://127.0.0.1:9/v1".into();
    p.models.strong = "test-modell".into();
    p.models.fast = "test-schnell".into();
    p.stream = false;
    w.ai.config = AiConfig { providers: vec![p], default_provider: "lokal".into(), ..AiConfig::default() };
    w.agent_create(Agent { name: "Kontextzeichner".into(), prompt: "Zeichne.".into(), perms: Perms { draw: true, ..Perms::default() }, ..Agent::default() }).unwrap()
}

/// Sends `q` and gives the request the provider got.
fn send(w: &mut Workspace, task: u64, q: &str) -> Value {
    let (base, h) = serve_once("Erledigt.");
    w.ai.config.providers[0].base_url = base;
    w.ai_send(task, q, 102).unwrap();
    wait_done(w);
    h.join().unwrap()
}

/// The text of the last user message of a request: the context and the question.
fn last_user(req: &Value) -> String {
    let m = req["messages"].as_array().unwrap().iter().rev().find(|m| m["role"] == "user").expect("a user message");
    match &m["content"] {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
        other => other.to_string(),
    }
}

fn task(w: &mut Workspace, id: u64) -> &mut kxagents::agents::ChatSession {
    w.ai.sessions.iter_mut().find(|s| s.id == id).unwrap()
}

/// The sensor -104R2 on sheet 104 and its function text.
fn sensor(w: &Workspace) -> (u64, kxmodel::ElementId) {
    let m = w.doc.model(104).unwrap();
    let d = m.devices.iter().find(|d| d.tag() == "-104R2").expect("-104R2");
    (kxmodel::handle(d.id), d.text(&Field::Text(2)).expect("function text").id)
}

#[test]
fn a_follow_up_carries_the_manual_change_and_leaves_unchanged_sheets_and_the_catalogue_out() {
    on_kloxy_sample("ctx-follow-up", |mut w| {
        let agent = drafter(&mut w);
        let t = w.ai_new_task(agent).unwrap();
        // the task placed the sensor on 104 earlier; its user works on 102
        let (r2, function) = sensor(&w);
        let s = task(&mut w, t);
        s.requests.ask("fühler#1", "Fühler PT1000", "Aussenluft");
        s.requests.set("fühler#1", ItemState::Placed { page: 104, ids: vec![r2] });
        let first_req = send(&mut w, t, "Was hängt am Aussenluftfühler?");
        let first = last_user(&first_req);
        assert!(first.contains("Blatt 102 „Leistungsteil Ventilatoren“") && first.contains("Anlage: =L01"), "{first}");

        // the user changes the function of the sensor by hand
        crate::projekt::apply_edit(&mut w, 104, |sheet| Edit::SetText { sheet, text: function, to: "Fortlufttemperatur".into() });
        let second_req = send(&mut w, t, "Und jetzt?");
        let second = last_user(&second_req);
        assert!(second.contains("Blatt 104") && second.contains("„Aussenlufttemperatur“ → „Fortlufttemperatur“"), "the new value: {second}");
        assert!(second.contains("[Unverändert seit deiner letzten Nachricht] Blatt 102."), "{second}");
        for gone in ["„Leistungsteil Ventilatoren“", "Anlage:", "Firmenkatalog", "Firmenstandard"] {
            assert!(!second.contains(gone), "{gone} again: {second}");
        }

        // a change of the catalogue is one line in the next request
        let cat = kxcore::settings::catalog_dir();
        std::fs::create_dir_all(&cat).unwrap();
        std::fs::write(cat.join("neu.json"), "{}").unwrap();
        let third = last_user(&send(&mut w, t, "Nimm einen Artikel aus dem Katalog."));
        assert!(third.contains("Firmenkatalog") && !third.contains("Blatt 104:"), "{third}");
        let size = |r: &Value| r.to_string().len();
        println!("context bytes: first {}, follow-up {}; request bytes: first {}, follow-up {}", first.len(), second.len(), size(&first_req), size(&second_req));
        assert!(second.len() < first.len(), "the follow-up context is smaller: {} vs {}", second.len(), first.len());
    });
}

#[test]
fn a_resumed_task_recovers_its_outstanding_items_and_citations() {
    on_kloxy_sample("ctx-resume", |mut w| {
        let tasks = kxtest::Temp::new("ctx-resume-tasks");
        w.ai.tasks_dir = Some(tasks.path().to_path_buf());
        let agent = drafter(&mut w);
        let t = w.ai_new_task(agent).unwrap();
        send(&mut w, t, "Setz zwei PT1000-Fühler für die Aussenluft.");
        let (r2, _) = sensor(&w);
        let s = task(&mut w, t);
        s.requests.ask("fühler#1", "Fühler PT1000", "Aussenluft");
        s.requests.ask("fühler#2", "Fühler PT1000", "Aussenluft");
        s.requests.set("fühler#1", ItemState::Placed { page: 104, ids: vec![r2] });
        s.requests.cite("fühler#1", vec!["Pt1000: Artikel QAE2120".into()]);
        s.requests.set("fühler#2", ItemState::Pending { reason: "kein Platz mehr auf Blatt 104".into() });
        s.push_cited("Datenblatt gelesen.", vec![], vec![Source { title: "Datenblatt QAE2120".into(), url: "https://example.com/qae2120.pdf".into() }]);
        assert!(w.ai_persist().is_empty());
        let path = w.doc.path.clone().expect("the sample's path");

        // restart: a new core on the same project and task folder
        let mut again = Workspace::open(&path);
        again.ai.agents = Store::default();
        again.ai.store_path = None;
        again.ai.tasks_dir = Some(tasks.path().to_path_buf());
        assert_eq!(drafter(&mut again), agent);
        again.ai_open_task(t).unwrap();
        let ctx = last_user(&send(&mut again, t, "Mach weiter."));
        assert!(ctx.contains("[Offen]") && ctx.contains("Fühler PT1000 (Aussenluft) #2: kein Platz mehr auf Blatt 104"), "{ctx}");
        assert!(ctx.contains("[Belege]") && ctx.contains("Fühler PT1000 (Aussenluft): Pt1000: Artikel QAE2120") && ctx.contains("https://example.com/qae2120.pdf"), "{ctx}");
        // the next request knows they were sent
        let next = last_user(&send(&mut again, t, "Danke."));
        assert!(!next.contains("[Offen]") && !next.contains("[Belege]"), "{next}");
    });
}
