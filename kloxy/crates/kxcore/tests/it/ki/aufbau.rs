//! Task brief and sheet layout (`ai/brief.rs`, `kxsdk::standard::sheet_layout`): every drawing agent knows from the start at
//! which height what lies, and the tools keep to it. No motor in the middle of the sheet, no new sheet with the
//! form of the cover sheet, no numbering of the whole project by accident.

use kxagents::agents::Store;
use kxai::{AiConfig, ProviderConfig, ProviderKind};
use kxcore::Workspace;
use kxsdk::standard::sheet_layout::Band;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::time::{Duration, Instant};

fn text(t: &str) -> Value {
    json!({"choices": [{"message": {"content": t}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 20, "completion_tokens": 4}})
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
    let proj = kxtest::Projekt::mehrzweckhalle(&format!("aufbau-{tag}"));
    let mut w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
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
    (w, proj)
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

/// A circuit sheet with terminals (the sample has several).
fn circuit_page(w: &mut Workspace) -> i64 {
    let nums: Vec<i64> = w.doc.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
    let s = w.doc.session.as_mut().unwrap();
    nums.into_iter().find(|n| s.ensure_loaded(*n).is_ok() && s.doc(*n).is_some_and(|d| !kxsdk::wiring::feeder::terminal_rows(d).is_empty())).expect("ein Blatt mit Klemmen")
}

#[test]
fn a_drawing_agent_starts_with_the_sheet_layout_and_the_state_of_its_sheet() {
    let (base, h) = serve(vec![text("Verstanden."), text("Geprüft.")]);
    let (mut w, _p) = kern("brief", &base);
    let page = circuit_page(&mut w);
    // the drawer: sheet layout in the system prompt, state of the sheet in the message
    let z = w.ai_new_task(1).unwrap();
    w.ai_send(z, "Zeichne eine Pumpe", page).unwrap();
    wait_idle(&mut w);
    // an agent that only reads (lists) gets neither: it would be only ballast
    let l = w.ai_new_task(5).unwrap();
    w.ai_send(l, "Welche Blätter gibt es?", page).unwrap();
    wait_idle(&mut w);
    let reqs = h.join().unwrap();
    let (sys, user) = (reqs[0]["messages"][0]["content"].as_str().unwrap().to_string(), reqs[0]["messages"][1].to_string());
    for want in ["Blattaufbau (", "Klemmen: y ", "Feldgeräte (Motor, Pumpe", "Schrank oben, Feld unten", "Pfade ", "Bausteine für build_typicals", "Pumpe 3~"] {
        assert!(sys.contains(want), "im Systemprompt fehlt „{want}“:\n{sys}");
    }
    assert!(user.contains(&format!("Blatt {page} „")) && user.contains("Freie Pfade") && user.contains("Schienen"), "{user}");
    // the brief stays the same in the conversation (else the provider's cache does not hit) and is saved
    let brief = w.ai.sessions.iter().find(|s| s.id == z).unwrap().brief.clone();
    assert!(!brief.is_empty() && sys.contains(&brief));
    let other = reqs[1]["messages"][0]["content"].as_str().unwrap();
    assert!(!other.contains("Blattaufbau (") && !reqs[1]["messages"][1].to_string().contains("Freie Pfade"));
    // whether read off or default (the sample's sheets are not uniform): cabinet on top, field below
    let s = w.doc.session.as_mut().unwrap();
    let a = kxsdk::standard::sheet_layout::learn(s, page);
    assert!(a.sheets >= 2, "{a:?}");
    assert!(a.rails > a.protect && a.protect > a.terminals && a.terminals > a.cable && a.cable > a.field && a.field > 0.0, "{a:?}");
    assert_eq!(sys.contains("abgelesen aus"), a.is_learned(Band::Terminals), "die Mappe sagt ehrlich, woher die Höhen stammen");
}

#[test]
fn the_drawing_tools_keep_to_the_layout_whatever_height_the_model_names() {
    let (mut w, _p) = kern("tools", "http://127.0.0.1:9/v1");
    // power part: terminals above the motors, plenty of room above
    let page = 102;
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = page;
    // what the sheet demands
    let (field, terminals, top) = {
        let s = w.doc.session.as_mut().unwrap();
        let a = kxsdk::standard::sheet_layout::learn(s, page);
        let doc = s.doc(page).unwrap();
        let h = doc.header();
        let a = a.for_page(doc);
        (a.y(&h, Band::Field), a.y(&h, Band::Terminals), h.frame[1] + h.frame[3])
    };
    assert!(field < terminals, "Feld unter der Klemmenlinie");
    // a motor the model wants far up in the sheet ends up at the height of the field devices
    let (hits, _) = w.ai_tool(z, "search_symbols", &json!({"query": "MGer_M"})).unwrap();
    let motor = hits.as_array().unwrap().iter().find(|s| s["kind"].as_str().is_some_and(|k| k.trim() == "MGer_M")).expect("ein Motor")["id"].as_str().unwrap().to_string();
    let wrong = ((top - 250.0) / 10.0).round() * 10.0;
    assert!(wrong > terminals + 100.0);
    let (v, line) = w.ai_tool(z, "place_symbol", &json!({"symbol_id": motor, "x": 700, "y": wrong})).unwrap();
    assert!(line.ends_with(&format!(", {field})")), "{line} (erwartet y {field})");
    assert!(v["moved"].as_str().is_some_and(|m| m.contains("Feldgeräte")), "{v}");
    // no coordinates, only the path; the height comes from the sheet layout
    let (mid, last) = {
        let h = w.doc.session.as_ref().unwrap().doc(page).unwrap().header();
        (h.path_mid(h.first_path() + 2), h.last_path())
    };
    let first = w.doc.session.as_ref().unwrap().doc(page).unwrap().header().first_path();
    let (v, line) = w.ai_tool(z, "place_symbol", &json!({"symbol_id": motor, "path": first + 2})).unwrap();
    assert!(line.ends_with(&format!("({mid}, {field})")), "{line} (erwartet Mitte von Pfad {} auf y {field})", first + 2);
    assert!(v.get("moved").is_none(), "keine Höhe genannt, nichts verschoben: {v}");
    let e = w.ai_tool(z, "place_symbol", &json!({"symbol_id": motor, "path": last + 1})).unwrap_err();
    assert_eq!(e, format!("Pfad {} gibt es nicht; Blatt {page} hat die Pfade {first} bis {last}", last + 1));
    assert_eq!(w.ai_tool(z, "place_symbol", &json!({"symbol_id": motor})).unwrap_err(), "Parameter 'path' oder 'x' fehlt");
    // the check has nothing to object to on the new motors
    let (v, _) = w.ai_tool(z, "check_consistency", &json!({})).unwrap();
    assert!(v.get("layout_findings").is_none(), "{v}");
    w.discard_proposal().unwrap();
}

#[test]
fn numbering_without_a_target_needs_an_explicit_all() {
    let (mut w, _p) = kern("num", "http://127.0.0.1:9/v1");
    let page = circuit_page(&mut w);
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = page;
    for id in ["term.number", "cable.number"] {
        let e = w.ai_tool(z, "run_command", &json!({"id": id, "start": 1})).unwrap_err();
        assert!(e.contains("ganze Projekt") && e.contains("'target'") && e.contains("'all'"), "{e}");
        assert!(w.doc.proposal.current.is_none(), "die Ablehnung lässt keinen leeren Vorschlag zurück");
    }
}

#[test]
fn helpers_share_a_sheet_by_paths_and_need_none_on_sheets_of_their_own() {
    let (mut w, _p) = kern("paths", "http://127.0.0.1:9/v1");
    let page = circuit_page(&mut w);
    let other = w.doc.session.as_ref().unwrap().page_list().iter().map(|p| p.0).find(|n| *n != page).unwrap();
    let lead = w.ai_new_task(7).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == lead).unwrap().ctx_page = page;
    let i = w.ai.sessions.iter().position(|s| s.id == lead).unwrap();
    let (first, last) = {
        let h = w.doc.session.as_ref().unwrap().doc(page).unwrap().header();
        let first = h.first_path();
        (first, first + (((h.frame[0] + h.frame[2] - h.zero[0]) / h.path_width()).floor() as i64 - 1))
    };
    assert!(last - first >= 3, "das Beispielblatt hat mindestens vier Pfade");
    let two = |a: [i64; 2], b: [i64; 2]| json!({"tasks": [{"agent": "Zeichner", "task": "a", "paths": a}, {"agent": "Standard", "task": "b", "paths": b}]});
    // side by side: each gets its paths over the full sheet height
    assert_eq!(w.ai_parse_subs_for_test(i, &two([first, first + 1], [first + 2, last])), Ok(2));
    assert!(w.ai_parse_subs_for_test(i, &two([first, first + 2], [first + 2, last])).unwrap_err().contains("überschneiden"));
    assert!(w.ai_parse_subs_for_test(i, &two([first, first + 1], [first + 2, last + 5])).unwrap_err().contains("hat die Pfade"));
    // at once on the same sheet without paths: no; on different sheets: yes
    assert!(w.ai_parse_subs_for_test(i, &json!({"tasks": [{"agent": "Zeichner", "task": "a"}, {"agent": "Standard", "task": "b"}]})).unwrap_err().contains("eigene Pfade"));
    assert_eq!(w.ai_parse_subs_for_test(i, &json!({"tasks": [{"agent": "Zeichner", "task": "a", "page": page}, {"agent": "Standard", "task": "b", "page": other}]})), Ok(2));
}

#[test]
fn the_dispatcher_hands_everything_to_one_main_agent_in_one_running_conversation() {
    let (base, h) = serve(vec![text("Erledigt."), text("Auch erledigt."), text("Neues Thema erledigt.")]);
    let (mut w, _p) = kern("haupt", &base);
    let page = circuit_page(&mut w);
    let other = w.doc.session.as_ref().unwrap().page_list().iter().map(|p| p.0).find(|n| *n != page).unwrap();
    // realtime conversation: messages go to the UI, not to a text model
    w.ai_voice_live(true);
    // the main agent is the delivered lead: strong class, draws, numbers, gives subtasks
    let main = w.main_agent().expect("ein Hauptagent");
    assert_eq!((main.id, main.tier, main.perms.draw && main.perms.tag && main.perms.delegate), (7, Some(kxai::Tier::Strong), true));
    // without naming an agent: the task goes to it, in the user's words
    let v = w.ai_dispatch_call("start_task", &json!({"task": "Mach die Schrift gleich gross wie auf Blatt 130", "page": page})).unwrap();
    assert_eq!((v["agent"].as_str(), v.get("continued")), (Some(main.name.as_str()), None), "{v}");
    let first = v["task_id"].as_u64().unwrap();
    wait_idle(&mut w);
    // the next task goes on in the same conversation, for the sheet the user sees now
    let v = w.ai_dispatch_call("start_task", &json!({"task": "Und hier dasselbe", "page": other})).unwrap();
    assert_eq!((v["task_id"].as_u64(), v["continued"].as_bool()), (Some(first), Some(true)), "{v}");
    assert_eq!(w.ai.sessions.iter().find(|s| s.id == first).unwrap().ctx_page, other);
    wait_idle(&mut w);
    // a new topic starts a new conversation
    let v = w.ai_dispatch_call("start_task", &json!({"task": "Etwas ganz anderes", "new": true})).unwrap();
    assert_ne!(v["task_id"].as_u64(), Some(first));
    wait_idle(&mut w);
    let reqs = h.join().unwrap();
    // second request: the whole earlier conversation comes along (the agent knows what "dasselbe" means)
    let second = reqs[1]["messages"].to_string();
    assert!(second.contains("wie auf Blatt 130") && second.contains("Und hier dasselbe") && second.contains(&format!("Blatt des Nutzers: {other}")), "{second}");
    // it has the tools for the look, and its instruction says how it resolves references
    let first_req = reqs[0].to_string();
    for want in ["\"match_style\"", "\"page_styles\"", "\"set_style\"", "leitende Ingenieur", "Auffällig"] {
        assert!(first_req.contains(want), "in der Anfrage fehlt {want}");
    }
    // the dispatcher leads with the main agent on top
    let sys = kxcore::ai::dispatch::system_prompt("kloxy", "Projekt", page, "- Leiter (Hauptagent, bekommt alle Aufträge; zeichnet): …", "(keine)", true);
    assert!(sys.contains("Ohr und Stimme") && sys.contains("wörtlich") && !sys.contains("gehen an den Zeichner"), "{sys}");
}

/// Sample project Mehrzweckhalle Nord (own project, not uniform: every sheet has its terminal row).
fn mehrzweckhalle(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = kxtest::Projekt::mehrzweckhalle(&format!("aufbau-mzh-{tag}"));
    let mut w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    (w, proj)
}

/// The number after `key` (e.g. "Klemmen: y ") in the text.
fn height_in(text: &str, key: &str) -> f64 {
    let at = text.find(key).unwrap_or_else(|| panic!("„{key}“ fehlt in:\n{text}")) + key.len();
    text[at..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<String>().parse().unwrap()
}

#[test]
fn what_the_brief_says_is_what_the_tools_draw_on_a_new_sheet() {
    // The brief named terminals at 734 (from sheet 102), build_typicals put them at 454; the agent
    // saw the contradiction and needed 105 tool calls. Both numbers must come from the same source.
    let (mut w, _p) = mehrzweckhalle("quelle");
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = 102;
    let (brief, state) = w.ai_brief(z, 102).unwrap();
    let said = height_in(&brief, "Klemmen: y ");
    // a non-uniform project: the brief says existing sheets keep their own heights, and the sheet
    // names them
    assert!(brief.contains("Er gilt für neue Blätter"), "{brief}");
    assert!(state.contains("eigenen Höhen") && state.contains("Klemmen y 734"), "{state}");
    // on a new sheet the tool puts the terminals exactly where the brief says
    let (v, _) = w.ai_tool(z, "build_typicals", &json!({"new_page": "L02 Probe", "items": [{"typical": "Fühler PT100"}]})).unwrap();
    let page = v["page"].as_i64().unwrap();
    let rows = kxsdk::wiring::feeder::terminal_rows(w.doc.session.as_ref().unwrap().doc(page).unwrap());
    assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), vec![said], "Mappe: Klemmen auf {said}");
    // on an existing sheet the height the context names
    w.discard_proposal();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = 104;
    let (_, state) = w.ai_brief(z, 104).unwrap();
    let (v, _) = w.ai_tool(z, "place_field_feeder", &json!({"device": "Fühler PT100", "x": 1160})).unwrap();
    assert_eq!(v["terminal_line_y"].as_f64(), Some(height_in(&state, "Klemmen y ")), "{state}");
    w.discard_proposal();
}
