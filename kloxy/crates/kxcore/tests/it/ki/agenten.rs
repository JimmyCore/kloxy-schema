//! Tests of the agent management and the agent pointer without window and without network.
//! The agents live in a throwaway file, never in the user's real settings.

use kxagents::agents::{Agent, Memory, Perms, Scope, Status, Store};
use kxagents::runtime::{load_agents_file, save_agents_file};
use kxai::{AiConfig, ProviderKind, Tier};
use kxcore::Workspace;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kxcore-agents-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Core without document with the delivered agents, saved in a throwaway folder.
fn fresh(tag: &str) -> (Workspace, PathBuf) {
    let file = temp_dir(tag).join("agenten.json");
    let mut w = Workspace::default();
    w.ai.agents = Store::default();
    w.ai.config = AiConfig::default();
    w.ai.legacy_key = String::new();
    w.ai.store_path = Some(file.clone());
    // never read the user's real tasks
    w.ai.tasks_dir = None;
    (w, file)
}

fn draft(name: &str) -> Agent {
    Agent { name: name.into(), prompt: "Prüfe die Klemmen.".into(), ..Agent::default() }
}

fn names(w: &Workspace) -> Vec<String> {
    w.ai.agents.agents.iter().map(|a| a.name.clone()).collect()
}

// ------------------------------------------------------------------ Managing

#[test]
fn the_overview_lists_the_standard_agents() {
    let (w, _) = fresh("overview");
    let o = w.agents_overview();
    assert_eq!(o.agents.len(), 8);
    assert!(o.agents.iter().all(|r| r.usable && r.standard));
    // on top the dispatcher kloxy (conversation, distributes tasks, never draws)
    assert!(o.agents[0].agent.perms.dispatch && !o.agents[0].agent.perms.draw);
    let zeichner = o.agents.iter().find(|r| r.agent.id == 1).unwrap();
    assert_eq!(zeichner.agent.name, "Zeichner");
    assert!(zeichner.agent.perms.draw);
    assert_eq!(o.providers[0].id, "anthropic");
    assert_eq!(o.default_provider, "anthropic");
    // the checker works without AI: no key problem
    let pruefer = o.agents.iter().find(|r| r.agent.builtin.is_some()).unwrap();
    assert!(pruefer.problem.is_none());
}

#[test]
fn create_update_duplicate_delete_and_order_are_saved() {
    let (mut w, file) = fresh("crud");
    assert!(!file.exists(), "ohne Änderung keine Datei");
    let id = w
        .agent_create(Agent {
            name: "  Klemmenprüfer ".into(),
            desc: "Klemmen".into(),
            prompt: " Prüfe alle Klemmen. ".into(),
            perms: Perms { read: true, draw: true, tag: false, save: false, web: false, delegate: false, dispatch: false },
            tier: Some(Tier::Fast),
            effort: "LOW".into(),
            ..Agent::default()
        })
        .unwrap();
    assert!(id >= 8, "neue ids kommen nach den mitgelieferten: {id}");
    let a = w.ai.agents.get(id).unwrap().clone();
    assert_eq!((a.name.as_str(), a.prompt.as_str(), a.effort.as_str()), ("Klemmenprüfer", "Prüfe alle Klemmen.", "low"));
    assert!(file.exists());
    // the file contains the agent and is read again
    let back = load_agents_file(&file).expect("gespeicherte Agenten lesbar");
    assert_eq!(back.get(id).map(|a| a.name.as_str()), Some("Klemmenprüfer"));
    assert_eq!(back.agents.len(), 9);

    // change
    w.agent_update(Agent {
        name: "Klemmen 2".into(),
        desc: "neu".into(),
        tier: Some(Tier::Balanced),
        perms: Perms { read: false, draw: true, tag: true, save: false, web: false, delegate: false, dispatch: false },
        ..a.clone()
    })
    .unwrap();
    let b = w.ai.agents.get(id).unwrap();
    assert_eq!((b.name.as_str(), b.desc.as_str(), b.tier), ("Klemmen 2", "neu", Some(Tier::Balanced)));
    assert!(b.perms.read, "Zeichnen setzt Lesen voraus");
    assert_eq!(load_agents_file(&file).unwrap().get(id).unwrap().name, "Klemmen 2");

    // duplicate: copy right behind the original, unique name
    let copy = w.agent_duplicate(id).unwrap();
    let copy2 = w.agent_duplicate(id).unwrap();
    assert_eq!(w.ai.agents.get(copy).unwrap().name, "Klemmen 2 Kopie");
    assert_eq!(w.ai.agents.get(copy2).unwrap().name, "Klemmen 2 Kopie 2");
    assert_eq!(w.ai.agents.get(copy).unwrap().prompt, w.ai.agents.get(id).unwrap().prompt);
    let at = |x: u64| w.ai.agents.index_of(x).unwrap();
    assert_eq!((at(copy2), at(copy)), (at(id) + 1, at(id) + 2), "Kopien stehen direkt hinter dem Original");
    // the copy of the checker is an AI agent with its instruction, not a second built-in checker
    let pruefer = w.ai.agents.agents.iter().find(|a| a.builtin.is_some()).unwrap().id;
    let pc = w.agent_duplicate(pruefer).unwrap();
    assert!(w.ai.agents.get(pc).unwrap().builtin.is_none());

    // order
    w.agent_move(id, 0).unwrap();
    assert_eq!(w.ai.agents.agents[0].id, id);
    w.agent_move(id, 1000).unwrap();
    assert_eq!(w.ai.agents.agents.last().unwrap().id, id);
    assert_eq!(load_agents_file(&file).unwrap().agents.last().unwrap().id, id, "Reihenfolge gespeichert");

    // delete
    let n = w.ai.agents.agents.len();
    w.agent_delete(copy).unwrap();
    assert_eq!(w.ai.agents.agents.len(), n - 1);
    assert!(w.ai.agents.get(copy).is_none());
    assert_eq!(load_agents_file(&file).unwrap().agents.len(), n - 1);
    // ids are not reused
    let again = w.agent_create(draft("Neu")).unwrap();
    assert!(again > copy2.max(pc));
    // every change reports to the UI through the counter
    let rev = w.ai.rev;
    w.agent_move(again, 0).unwrap();
    assert!(w.ai.rev > rev);
}

#[test]
fn input_is_checked_and_cleaned() {
    let (mut w, _) = fresh("check");
    let err = |w: &mut Workspace, a: Agent| w.agent_create(a).unwrap_err();
    assert!(err(&mut w, draft("   ")).contains("Namen"));
    assert!(err(&mut w, draft(&"x".repeat(41))).contains("zu lang"));
    assert!(err(&mut w, draft("zeichner")).contains("schon einen Agenten"), "Namen sind ohne Gross-/Kleinschreibung eindeutig");
    assert!(err(&mut w, Agent { prompt: "  ".into(), ..draft("Leer") }).contains("Auftrag"));
    assert!(err(&mut w, Agent { effort: "ultra".into(), ..draft("Stufe") }).contains("Denkstufe"));
    assert!(err(&mut w, Agent { provider: "gibts-nicht".into(), ..draft("Anbieter") }).contains("gibt es nicht"));
    assert!(err(&mut w, Agent { prompt: "x".repeat(8001), ..draft("Lang") }).contains("zu lang"));
    // project agent without a matching project
    assert!(err(&mut w, Agent { scope: Scope::Project("C:/a.ewf".into()), ..draft("Proj") }).contains("geöffnete Projekt"));
    assert_eq!(w.ai.agents.agents.len(), 8, "nichts angelegt");
    // a built-in checker needs no instruction and keeps its function
    let p = w.ai.agents.agents.iter().find(|a| a.builtin.is_some()).unwrap().clone();
    w.agent_update(Agent { prompt: String::new(), desc: "Prüft ohne KI".into(), builtin: None, ..p.clone() }).unwrap();
    let p2 = w.ai.agents.get(p.id).unwrap();
    assert_eq!((p2.builtin.as_deref(), p2.desc.as_str()), (Some("check"), "Prüft ohne KI"));
    // limits are kept instead of rejected
    let id = w.agent_create(Agent { reset_min: 0, max_sessions: 99, ..draft("Grenzen") }).unwrap();
    let g = w.ai.agents.get(id).unwrap();
    assert_eq!((g.reset_min, g.max_sessions), (1, 8));
    // the own name is no duplicate when changing
    w.agent_update(Agent { desc: "x".into(), ..w.ai.agents.get(id).unwrap().clone() }).unwrap();
    assert!(w.agent_update(Agent { id: 4242, ..draft("Weg") }).is_err());
}

#[test]
fn delete_keeps_the_last_agent_and_running_ones() {
    let (mut w, _) = fresh("delete");
    // a working agent stays
    let sid = w.ai_session_for(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().status = Status::Running;
    assert!(w.agent_busy(1));
    let e = w.agent_delete(1).unwrap_err();
    assert!(e.contains("arbeitet"), "{e}");
    let row = |w: &Workspace| w.agents_overview().agents.into_iter().find(|r| r.agent.id == 1).unwrap();
    assert_eq!(row(&w).keep.as_deref(), Some(e.as_str()));
    assert!(row(&w).status == "arbeitet");
    // if it waits for the approval of a proposal, it stays too
    w.ai.sessions[0].status = Status::Waiting;
    assert!(w.agent_delete(1).is_err());
    // done: gone, with its session
    w.ai.sessions[0].status = Status::Done;
    w.agent_delete(1).unwrap();
    assert!(w.ai.sessions.is_empty());
    assert!(w.agent_delete(1).is_err(), "gibt es nicht mehr");
    // delete all but one: the last one stays
    let ids: Vec<u64> = w.ai.agents.agents.iter().map(|a| a.id).collect();
    for id in &ids[..ids.len() - 1] {
        w.agent_delete(*id).unwrap();
    }
    assert_eq!(w.ai.agents.agents.len(), 1);
    let last = w.ai.agents.agents[0].id;
    assert!(w.agent_delete(last).unwrap_err().contains("letzte"));
    // and the only global one stays too if there are project agents
    w.doc.path = Some(PathBuf::from("C:/proj/A.ewf"));
    w.agent_create(Agent { scope: Scope::Project("C:/proj/A.ewf".into()), ..draft("Nur hier") }).unwrap();
    assert!(w.agent_delete(last).unwrap_err().contains("alle Schemas"));
    let mut a = w.ai.agents.get(last).unwrap().clone();
    a.scope = Scope::Project("C:/proj/A.ewf".into());
    assert!(w.agent_update(a).unwrap_err().contains("alle Schemas"));
}

#[test]
fn provider_and_model_per_agent() {
    let (mut w, _) = fresh("provider");
    let id = w.ai.config.add(ProviderKind::OpenAiCompatible);
    {
        let p = w.ai.config.providers.iter_mut().find(|p| p.id == id).unwrap();
        p.name = "Ollama Büro".into();
        p.models.fast = "llama-klein".into();
        p.known_models = vec!["llama-gross".into()];
    }
    let a = w.agent_create(Agent { provider: id.clone(), model: "llama-gross".into(), ..draft("Lokal") }).unwrap();
    let o = w.agents_overview();
    let row = o.agents.iter().find(|r| r.agent.id == a).unwrap();
    assert_eq!(row.model, "Ollama Büro / llama-gross");
    let prov = o.providers.iter().find(|p| p.id == id).unwrap();
    assert!(prov.models.contains(&"llama-gross".to_string()) && prov.models.contains(&"llama-klein".to_string()));
    assert_eq!(prov.tiers[0], "llama-klein");
    // class with a fixed provider
    let b = w.agent_create(Agent { provider: id.clone(), tier: Some(Tier::Fast), ..draft("Lokal schnell") }).unwrap();
    assert_eq!(w.agents_overview().agents.iter().find(|r| r.agent.id == b).unwrap().model, "Ollama Büro / llama-klein");
    // if the provider is switched off, the agent reports that instead of missing
    w.ai.config.providers.iter_mut().find(|p| p.id == id).unwrap().enabled = false;
    let row = w.agents_overview().agents.into_iter().find(|r| r.agent.id == a).unwrap();
    assert!(row.problem.unwrap().contains("ausgeschaltet"));
}

#[test]
fn project_agents_are_visible_only_in_their_project() {
    let (mut w, _) = fresh("project");
    w.doc.path = Some(PathBuf::from("C:/proj/A.ewf"));
    let id = w.agent_create(Agent { scope: Scope::Project("C:/proj/A.ewf".into()), ..draft("Nur A") }).unwrap();
    assert!(w.ai_snapshot().agents.iter().any(|a| a.id == id));
    assert!(w.agents_overview().agents.iter().find(|r| r.agent.id == id).unwrap().usable);
    w.doc.path = Some(PathBuf::from("C:/proj/B.ewf"));
    assert!(!w.ai_snapshot().agents.iter().any(|a| a.id == id), "im anderen Projekt nicht wählbar");
    assert!(!w.agents_overview().agents.iter().find(|r| r.agent.id == id).unwrap().usable, "aber in der Verwaltung sichtbar");
    assert_eq!(w.ai_snapshot().agents.len(), 8);
    // making it global always works
    let mut a = w.ai.agents.get(id).unwrap().clone();
    a.scope = Scope::Global;
    w.agent_update(a).unwrap();
    assert!(w.ai_snapshot().agents.iter().any(|a| a.id == id));
}

#[test]
fn restore_standard_brings_back_deleted_ones_only() {
    let (mut w, _) = fresh("restore");
    w.agent_delete(5).unwrap();
    w.agent_update(Agent { desc: "meine".into(), ..w.ai.agents.get(1).unwrap().clone() }).unwrap();
    assert_eq!(w.agents_restore_standard().unwrap(), 1);
    assert_eq!(w.ai.agents.get(5).unwrap().name, "Listen");
    assert_eq!(w.ai.agents.get(1).unwrap().desc, "meine", "Bestehendes bleibt");
    assert_eq!(w.agents_restore_standard().unwrap(), 0);
    // an agent created by hand with that name does not block the return by being a duplicate
    w.agent_delete(5).unwrap();
    w.agent_create(draft("Listen")).unwrap();
    assert_eq!(w.agents_restore_standard().unwrap(), 0);
}

// ------------------------------------------------------------------ Saving

#[test]
fn saving_never_writes_keys_and_survives_reload() {
    let (mut w, file) = fresh("secret");
    w.ai.legacy_key = "sk-ant-geheim-123".into();
    w.agent_create(draft("Geheim")).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("sk-ant-geheim-123"));
    assert!(!text.to_lowercase().contains("api_key") && !text.contains("legacy_key"));
    // read, change, write: same agents
    let store = load_agents_file(&file).unwrap();
    assert_eq!(store.agents.len(), 9);
    let other = file.with_file_name("zweite.json");
    save_agents_file(&other, &store).unwrap();
    assert_eq!(load_agents_file(&other).unwrap().agents.iter().map(|a| a.name.clone()).collect::<Vec<_>>(), names(&w));
    assert!(!file.with_extension("json.tmp").exists(), "keine Zwischendatei bleibt liegen");
    // broken or missing file: no crash
    std::fs::write(&other, "{ kaputt").unwrap();
    assert!(load_agents_file(&other).is_none());
    assert!(load_agents_file(Path::new("Z:/gibt/es/nicht.json")).is_none());
}

#[test]
fn without_a_storage_place_changes_still_apply() {
    let (mut w, file) = fresh("nostore");
    w.ai.store_path = None;
    w.agent_create(draft("Flüchtig")).unwrap();
    assert!(!file.exists());
    assert!(names(&w).contains(&"Flüchtig".to_string()));
    // not writable: the change applies, the error is reported
    w.ai.store_path = Some(file.join("nicht/möglich/a.json"));
    std::fs::write(&file, "x").unwrap();
    let e = w.agent_create(draft("Zweiter")).unwrap_err();
    assert!(e.contains("nicht gespeichert"), "{e}");
    assert!(names(&w).contains(&"Zweiter".to_string()));
}

// ------------------------------------------------------------------ Memory

#[test]
fn finished_sessions_stay() {
    // no agent clears its conversation any more, not even with the old value "reset after every task"
    let (mut w, _) = fresh("stay");
    assert_eq!(w.ai.agents.get(1).unwrap().memory, Memory::Reset);
    w.ai_session_for(1).unwrap();
    w.ai.sessions[0].push(kxagents::agents::Who::User, "Zeichne", vec![]);
    w.ai.sessions[0].status = Status::Done;
    w.ai.sessions[0].done_at = Instant::now().checked_sub(Duration::from_secs(3600));
    w.poll_ai();
    assert_eq!(w.ai.sessions[0].msgs.len(), 1);
}

// ------------------------------------------------------------------ Agent pointer

fn open_copy(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = kxtest::Projekt::mehrzweckhalle(&format!("agents-{tag}"));
    let mut w = Workspace::open(proj.path());
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    (w, proj)
}

/// Working copy of Mehrzweckhalle Nord; hold it as `proj`, it is deleted on drop.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("review-fixes2-{tag}"))
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kxcore-rf2-t-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn the_pointer_follows_the_tool_calls_of_a_working_agent() {
    let (mut w, _p) = open_copy("pointer");
    let sid = w.ai_session_for(1).unwrap();
    w.ai.sessions[0].ctx_page = 102;
    assert!(w.ai_snapshot().pointers.is_empty(), "ohne Werkzeug kein Zeiger");
    // reading does not move the pointer
    w.ai_tool(sid, "get_page", &json!({"page": 102})).unwrap();
    assert!(w.ai.sessions[0].pointer.steps.is_empty());
    // set: sheet, frame around the symbol, point of the insertion position
    let sym = w.doc.book.search("schütz -11", false, 3).first().unwrap().id.clone();
    w.ai_tool(sid, "place_symbol", &json!({"symbol_id": sym, "x": 300, "y": 400})).unwrap();
    w.ai_tool(sid, "draw_wire", &json!({"points": [[300, 400], [300, 500], [340, 500]]})).unwrap();
    w.ai_tool(sid, "add_text", &json!({"x": 350, "y": 520, "text": "Pumpe"})).unwrap();
    // a failed call leaves no step
    assert!(w.ai_tool(sid, "place_symbol", &json!({"symbol_id": "NOPE", "x": 300, "y": 400})).is_err());
    // not working and just finished: stays for a moment so that the UI can fade it out
    let snap = w.ai_snapshot();
    assert_eq!(snap.pointers.len(), 1);
    let p = &snap.pointers[0];
    assert_eq!((p.session, p.agent, p.name.as_str(), p.active), (sid, 1, "Zeichner", false));
    assert_eq!(p.steps.len(), 3);
    assert_eq!(p.steps.iter().map(|s| s.tool.as_str()).collect::<Vec<_>>(), ["place_symbol", "draw_wire", "add_text"]);
    assert!(p.steps.windows(2).all(|w| w[1].seq == w[0].seq + 1));
    let place = &p.steps[0];
    assert_eq!((place.page, place.point), (102, [300.0, 400.0]));
    assert!(place.rect[0] < 300.0 && place.rect[2] > 300.0 && place.rect[1] < place.rect[3], "Rahmen des Symbols: {:?}", place.rect);
    let wire = &p.steps[1];
    assert_eq!(wire.path.len(), 3);
    assert_eq!(wire.rect, [300.0, 400.0, 340.0, 500.0]);
    assert!(p.steps[2].path.is_empty());
    // while the session works, the pointer is active; "thinking" as long as a request runs
    w.ai.sessions[0].status = Status::Running;
    assert!(w.ai_snapshot().pointers[0].active);
    // longer ago: the pointer disappears from the state picture
    w.ai.sessions[0].status = Status::Done;
    w.ai.sessions[0].pointer.at = Instant::now().checked_sub(Duration::from_secs(60));
    assert!(w.ai_snapshot().pointers.is_empty());
    // a new conversation clears the steps
    w.ai_reset(sid);
    assert!(w.ai.sessions[0].pointer.steps.is_empty());
}

#[test]
fn the_pointer_marks_deleted_and_moved_objects() {
    let (mut w, _p) = open_copy("pointer-del");
    let sid = w.ai_session_for(1).unwrap();
    w.ai.sessions[0].ctx_page = 102;
    let sym = w.doc.book.search("schütz -11", false, 3).first().unwrap().id.clone();
    let (v, _) = w.ai_tool(sid, "place_symbol", &json!({"symbol_id": sym, "x": 300, "y": 400})).unwrap();
    let h = v["handle"].as_u64().unwrap();
    let (_, _) = w.ai_tool(sid, "move_objects", &json!({"handles": [h], "dx": 50, "dy": 0})).unwrap();
    let (_, _) = w.ai_tool(sid, "delete_objects", &json!({"handles": [h]})).unwrap();
    let steps: Vec<_> = w.ai.sessions[0].pointer.steps.iter().cloned().collect();
    assert_eq!(steps.len(), 3);
    let (placed, moved, deleted) = (&steps[0], &steps[1], &steps[2]);
    assert!(moved.rect[0] > placed.rect[0], "verschoben: {:?} → {:?}", placed.rect, moved.rect);
    // deleted: the frame is from before (afterwards the object no longer exists)
    assert!(deleted.rect[2] > deleted.rect[0] && deleted.rect[3] > deleted.rect[1], "{:?}", deleted.rect);
    assert!(w.ai.sessions[0].pointer.shown(true));
}

#[test]
fn a_duplicate_of_the_checker_can_be_saved_and_project_agents_follow_save_as() {
    use kxagents::agents::Scope;
    let proj = work_copy("agents");
    let orig = proj.path().to_path_buf();
    let mut w = Workspace::open(&orig);
    w.ai.store_path = Some(temp("agents-store").join("agenten.json"));
    // the checker has no instruction (from an older save)
    let pruefer = w.ai.agents.agents.iter().position(|a| a.builtin.is_some()).unwrap();
    w.ai.agents.agents[pruefer].prompt = String::new();
    let id = w.ai.agents.agents[pruefer].id;
    let dup = w.agent_duplicate(id).unwrap();
    let a = w.ai.agents.get(dup).unwrap().clone();
    assert!(a.builtin.is_none() && !a.prompt.trim().is_empty(), "das Duplikat hat einen Auftrag: {:?}", a.prompt);
    // and can be saved
    let mut edited = a.clone();
    edited.desc = "geändert".into();
    w.agent_update(edited).unwrap();
    // a project agent follows the schematic after "Save as"
    let key = orig.to_string_lossy().to_string();
    let pid = w.agent_create(kxagents::agents::Agent { name: "Nur hier".into(), prompt: "Prüfe.".into(), scope: Scope::Project(key.clone()), ..Default::default() }).unwrap();
    let target = orig.parent().unwrap().join("AgentenKopie.ewf");
    let r = kxcore::exec_arg(&mut w, "file.saveas", Some(target.to_str().unwrap()));
    assert!(r.ok, "{}", r.message);
    let new_key = w.doc.project_path().unwrap().to_string_lossy().to_string();
    assert_eq!(w.ai.agents.get(pid).unwrap().scope, Scope::Project(new_key.clone()));
    assert!(w.ai.agents.visible(Some(&new_key)).iter().any(|a| a.id == pid), "im neuen Schema sichtbar");
    assert!(!w.ai.agents.visible(Some(&key)).iter().any(|a| a.id == pid));
}

// ------------------------------------------------------------------ State report and sending

#[test]
fn the_state_report_lists_the_drafter_and_the_checker() {
    let (mut w, _p) = open_copy("state");
    let snap = w.ai_snapshot();
    assert!(snap.agents.iter().any(|a| a.name == "Zeichner" && a.draw), "{:?}", snap.agents.iter().map(|a| &a.name).collect::<Vec<_>>());
    assert!(snap.agents.iter().any(|a| a.name == "Prüfer"));
}

#[test]
fn an_agent_has_one_session() {
    let (mut w, _p) = open_copy("one-session");
    let id = w.ai_session_for(1).expect("session of the drafter");
    assert_eq!(w.ai_session_for(1).unwrap(), id, "one session per agent");
    assert_eq!(w.ai_snapshot().sessions.len(), 1);
}

#[test]
fn sending_without_a_key_explains_instead_of_hanging() {
    let (mut w, _p) = open_copy("no-key");
    // a provider without a key: the test does not hang but gets a system message at once, or starts
    let id = w.ai_session_for(1).expect("session of the drafter");
    let r = w.ai_send(id, "Zeichne eine Pumpe", 102);
    let snap = w.ai_snapshot();
    let s = &snap.sessions[0];
    assert!(s.msgs.iter().any(|m| m.who == "du" && m.text.contains("Pumpe")));
    match r {
        Err(e) => assert!(e.contains("Schlüssel") || e.contains("Anbieter"), "{e}"),
        // with a key set up the request really runs; cancel it at once
        Ok(()) => {
            assert_eq!(s.status, "arbeitet");
            w.ai_stop(id);
            assert_ne!(w.ai_snapshot().sessions[0].status, "arbeitet");
        }
    }
}
