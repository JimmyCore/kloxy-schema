//! Auftragsmappe und Blattaufbau (`ai/brief.rs`, `msproject::aufbau`): Jeder zeichnende Agent weiss von Anfang an, auf
//! welcher Höhe was liegt, und die Werkzeuge halten es ein. Kein Motor mitten im Blatt, kein neues Blatt mit dem
//! Formular des Deckblatts, kein Nummerieren des ganzen Projekts aus Versehen.

use msai::{AiConfig, ProviderConfig, ProviderKind};
use mscore::ai::agents::Store;
use mscore::Workspace;
use msproject::aufbau::Band;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

fn text(t: &str) -> Value {
    json!({"choices": [{"message": {"content": t}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 20, "completion_tokens": 4}})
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
    let dir = std::env::temp_dir().join(format!("mscore-aufbau-{tag}-{}", std::process::id()));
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

/// Ein Stromlaufblatt mit Klemmen (das Beispiel hat mehrere).
fn circuit_page(w: &mut Workspace) -> i64 {
    let nums: Vec<i64> = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
    let s = w.session.as_mut().unwrap();
    nums.into_iter().find(|n| s.ensure_loaded(*n).is_ok() && s.doc(*n).is_some_and(|d| !msproject::feldabgang::terminal_rows(d).is_empty())).expect("ein Blatt mit Klemmen")
}

#[test]
fn a_drawing_agent_starts_with_the_sheet_layout_and_the_state_of_its_sheet() {
    let (base, h) = serve(vec![text("Verstanden."), text("Geprüft.")]);
    let mut w = kern("brief", &base);
    let page = circuit_page(&mut w);
    // der Zeichner: Blattaufbau im Systemprompt, Stand des Blatts in der Nachricht
    let z = w.ai_new_task(1).unwrap();
    w.ai_send(z, "Zeichne eine Pumpe", page).unwrap();
    wait_idle(&mut w);
    // ein Agent, der nur liest (Listen), bekommt beides nicht: es wäre nur Ballast
    let l = w.ai_new_task(5).unwrap();
    w.ai_send(l, "Welche Blätter gibt es?", page).unwrap();
    wait_idle(&mut w);
    let reqs = h.join().unwrap();
    let (sys, user) = (reqs[0]["messages"][0]["content"].as_str().unwrap().to_string(), reqs[0]["messages"][1].to_string());
    for want in ["Blattaufbau (", "Klemmen: y ", "Feldgeräte (Motor, Pumpe", "Schrank oben, Feld unten", "Pfade ", "Bausteine für build_typicals", "Pumpe 3~"] {
        assert!(sys.contains(want), "im Systemprompt fehlt „{want}“:\n{sys}");
    }
    assert!(user.contains(&format!("Blatt {page} „")) && user.contains("Freie Pfade") && user.contains("Schienen"), "{user}");
    // die Mappe bleibt im Gespräch gleich (sonst greift der Zwischenspeicher des Anbieters nicht) und wird gespeichert
    let brief = w.ai.sessions.iter().find(|s| s.id == z).unwrap().brief.clone();
    assert!(!brief.is_empty() && sys.contains(&brief));
    let other = reqs[1]["messages"][0]["content"].as_str().unwrap();
    assert!(!other.contains("Blattaufbau (") && !reqs[1]["messages"][1].to_string().contains("Freie Pfade"));
    // ob abgelesen oder Vorgabe (die Blätter des Beispiels sind nicht einheitlich): Schrank oben, Feld unten
    let s = w.session.as_mut().unwrap();
    let a = msproject::aufbau::learn(s, page);
    assert!(a.sheets >= 2, "{a:?}");
    assert!(a.rails > a.protect && a.protect > a.terminals && a.terminals > a.cable && a.cable > a.field && a.field > 0.0, "{a:?}");
    assert_eq!(sys.contains("abgelesen aus"), a.is_learned(Band::Terminals), "die Mappe sagt ehrlich, woher die Höhen stammen");
}

#[test]
fn the_drawing_tools_keep_to_the_layout_whatever_height_the_model_names() {
    let mut w = kern("tools", "http://127.0.0.1:9/v1");
    let page = circuit_page(&mut w);
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = page;
    // was das Blatt verlangt
    let (field, terminals, top) = {
        let s = w.session.as_mut().unwrap();
        let a = msproject::aufbau::learn(s, page);
        let doc = s.doc(page).unwrap();
        let h = doc.header();
        let a = a.for_page(doc);
        (a.y(&h, Band::Field), a.y(&h, Band::Terminals), h.frame[1] + h.frame[3])
    };
    assert!(field < terminals, "Feld unter der Klemmenlinie");
    // ein Motor, den das Modell weit oben im Blatt haben will, landet auf der Höhe der Feldgeräte
    let (hits, _) = w.ai_tool(z, "search_symbols", &json!({"query": "MGer_M"})).unwrap();
    let motor = hits.as_array().unwrap().iter().find(|s| s["kind"].as_str().is_some_and(|k| k.trim() == "MGer_M")).expect("ein Motor")["id"].as_str().unwrap().to_string();
    let wrong = ((top - 250.0) / 10.0).round() * 10.0;
    assert!(wrong > terminals + 100.0);
    let (v, line) = w.ai_tool(z, "place_symbol", &json!({"symbol_id": motor, "x": 700, "y": wrong})).unwrap();
    assert!(line.ends_with(&format!(", {field})")), "{line} (erwartet y {field})");
    assert!(v["moved"].as_str().is_some_and(|m| m.contains("Feldgeräte")), "{v}");
    // E3.2: ohne Koordinaten, nur der Pfad; die Höhe kommt aus dem Blattaufbau
    let (mid, last) = {
        let h = w.session.as_ref().unwrap().doc(page).unwrap().header();
        (h.path_mid(h.first_path() + 2), h.last_path())
    };
    let first = w.session.as_ref().unwrap().doc(page).unwrap().header().first_path();
    let (v, line) = w.ai_tool(z, "place_symbol", &json!({"symbol_id": motor, "path": first + 2})).unwrap();
    assert!(line.ends_with(&format!("({mid}, {field})")), "{line} (erwartet Mitte von Pfad {} auf y {field})", first + 2);
    assert!(v.get("moved").is_none(), "keine Höhe genannt, nichts verschoben: {v}");
    let e = w.ai_tool(z, "place_symbol", &json!({"symbol_id": motor, "path": last + 1})).unwrap_err();
    assert_eq!(e, format!("Pfad {} gibt es nicht; Blatt {page} hat die Pfade {first} bis {last}", last + 1));
    assert_eq!(w.ai_tool(z, "place_symbol", &json!({"symbol_id": motor})).unwrap_err(), "Parameter 'path' oder 'x' fehlt");
    // die Prüfung hat an den neuen Motoren nichts auszusetzen
    let (v, _) = w.ai_tool(z, "check_consistency", &json!({})).unwrap();
    assert!(v.get("layout_findings").is_none(), "{v}");
    w.discard_proposal().unwrap();
}

#[test]
fn numbering_without_a_target_needs_an_explicit_all() {
    let mut w = kern("num", "http://127.0.0.1:9/v1");
    let page = circuit_page(&mut w);
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = page;
    for (id, key) in [("term.number", "leiste="), ("cable.number", "kabel=")] {
        let e = w.ai_tool(z, "run_command", &json!({"id": id, "arg": "start=1"})).unwrap_err();
        assert!(e.contains("ganze Projekt") && e.contains(key) && e.contains("alle=ja"), "{e}");
        assert!(w.ai.proposal.is_none(), "die Ablehnung lässt keinen leeren Vorschlag zurück");
    }
}

#[test]
fn helpers_share_a_sheet_by_paths_and_need_none_on_sheets_of_their_own() {
    let mut w = kern("paths", "http://127.0.0.1:9/v1");
    let page = circuit_page(&mut w);
    let other = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).find(|n| *n != page).unwrap();
    let lead = w.ai_new_task(7).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == lead).unwrap().ctx_page = page;
    let i = w.ai.sessions.iter().position(|s| s.id == lead).unwrap();
    let (first, last) = {
        let h = w.session.as_ref().unwrap().doc(page).unwrap().header();
        let first = h.first_path();
        (first, first + (((h.frame[0] + h.frame[2] - h.zero[0]) / h.path_width()).floor() as i64 - 1))
    };
    assert!(last - first >= 3, "das Beispielblatt hat mindestens vier Pfade");
    let two = |a: [i64; 2], b: [i64; 2]| json!({"tasks": [{"agent": "Zeichner", "task": "a", "paths": a}, {"agent": "Standard", "task": "b", "paths": b}]});
    // nebeneinander: jeder seine Pfade über die ganze Blatthöhe
    assert_eq!(w.ai_parse_subs_for_test(i, &two([first, first + 1], [first + 2, last])), Ok(2));
    assert!(w.ai_parse_subs_for_test(i, &two([first, first + 2], [first + 2, last])).unwrap_err().contains("überschneiden"));
    assert!(w.ai_parse_subs_for_test(i, &two([first, first + 1], [first + 2, last + 5])).unwrap_err().contains("hat die Pfade"));
    // zugleich auf demselben Blatt ohne Pfade: nein; auf verschiedenen Blättern: ja
    assert!(w.ai_parse_subs_for_test(i, &json!({"tasks": [{"agent": "Zeichner", "task": "a"}, {"agent": "Standard", "task": "b"}]})).unwrap_err().contains("eigene Pfade"));
    assert_eq!(w.ai_parse_subs_for_test(i, &json!({"tasks": [{"agent": "Zeichner", "task": "a", "page": page}, {"agent": "Standard", "task": "b", "page": other}]})), Ok(2));
}

#[test]
fn the_dispatcher_hands_everything_to_one_main_agent_in_one_running_conversation() {
    let (base, h) = serve(vec![text("Erledigt."), text("Auch erledigt."), text("Neues Thema erledigt.")]);
    let mut w = kern("haupt", &base);
    let page = circuit_page(&mut w);
    let other = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).find(|n| *n != page).unwrap();
    // Echtzeit-Gespräch: Meldungen gehen an die Oberfläche, nicht an ein Textmodell
    w.ai_voice_live(true);
    // der Hauptagent ist der mitgelieferte Leiter: starke Klasse, zeichnet, nummeriert, vergibt Unteraufträge
    let main = w.main_agent().expect("ein Hauptagent");
    assert_eq!((main.id, main.tier, main.perms.draw && main.perms.tag && main.perms.delegate), (7, Some(msai::Tier::Strong), true));
    // ohne Agent zu nennen: der Auftrag geht an ihn, in den Worten des Nutzers
    let v = w.ai_dispatch_call("start_task", &json!({"task": "Mach die Schrift gleich gross wie auf Blatt 130", "page": page})).unwrap();
    assert_eq!((v["agent"].as_str(), v.get("continued")), (Some(main.name.as_str()), None), "{v}");
    let first = v["task_id"].as_u64().unwrap();
    wait_idle(&mut w);
    // der nächste Auftrag läuft im selben Gespräch weiter, für das Blatt, das der Nutzer jetzt sieht
    let v = w.ai_dispatch_call("start_task", &json!({"task": "Und hier dasselbe", "page": other})).unwrap();
    assert_eq!((v["task_id"].as_u64(), v["continued"].as_bool()), (Some(first), Some(true)), "{v}");
    assert_eq!(w.ai.sessions.iter().find(|s| s.id == first).unwrap().ctx_page, other);
    wait_idle(&mut w);
    // ein neues Thema beginnt ein neues Gespräch
    let v = w.ai_dispatch_call("start_task", &json!({"task": "Etwas ganz anderes", "new": true})).unwrap();
    assert_ne!(v["task_id"].as_u64(), Some(first));
    wait_idle(&mut w);
    let reqs = h.join().unwrap();
    // zweite Anfrage: das ganze bisherige Gespräch ist dabei (der Agent weiss, was „dasselbe“ heisst)
    let second = reqs[1]["messages"].to_string();
    assert!(second.contains("wie auf Blatt 130") && second.contains("Und hier dasselbe") && second.contains(&format!("Blatt des Nutzers: {other}")), "{second}");
    // er hat die Werkzeuge für das Aussehen, und seine Anweisung sagt, wie er Bezüge auflöst
    let first_req = reqs[0].to_string();
    for want in ["\"match_style\"", "\"page_styles\"", "\"set_style\"", "leitende Ingenieur", "Auffällig"] {
        assert!(first_req.contains(want), "in der Anfrage fehlt {want}");
    }
    // die Zentrale führt den Hauptagenten zuoberst
    let sys = mscore::ai::dispatch::system_prompt("kloxy", "Projekt", page, "- Leiter (Hauptagent, bekommt alle Aufträge; zeichnet): …", "(keine)", true);
    assert!(sys.contains("Ohr und Stimme") && sys.contains("wörtlich") && !sys.contains("gehen an den Zeichner"), "{sys}");
}

/// Beispielprojekt Mehrzweckhalle Nord (eigenes Projekt, uneinheitlich aufgebaut: jedes Blatt hat seine Klemmenreihe).
fn mehrzweckhalle(tag: &str) -> Workspace {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = std::env::temp_dir().join(format!("mscore-aufbau-mzh-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.schemagpt.json"), dir.join("Mehrzweckhalle_Nord.schemagpt.json")).unwrap();
    let mut w = Workspace::open(&dir.join("Mehrzweckhalle_Nord.ewf"));
    assert!(w.is_open(), "{:?}", w.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    w
}

/// Die Zahl nach `key` (z. B. „Klemmen: y “) im Text.
fn height_in(text: &str, key: &str) -> f64 {
    let at = text.find(key).unwrap_or_else(|| panic!("„{key}“ fehlt in:\n{text}")) + key.len();
    text[at..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<String>().parse().unwrap()
}

#[test]
fn what_the_brief_says_is_what_the_tools_draw_on_a_new_sheet() {
    // Messlatte 4.12.: die Mappe nannte Klemmen auf 734 (vom Blatt 102), build_typicals setzte sie auf 454; der Agent
    // sah den Widerspruch und brauchte 105 Werkzeugaufrufe. Beide Zahlen müssen aus derselben Quelle kommen.
    let mut w = mehrzweckhalle("quelle");
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = 102;
    let (brief, state) = w.ai_brief(z, 102).unwrap();
    let said = height_in(&brief, "Klemmen: y ");
    // ein uneinheitliches Projekt: die Mappe sagt, dass bestehende Blätter ihre eigenen Höhen behalten, und das Blatt
    // nennt sie
    assert!(brief.contains("Er gilt für neue Blätter"), "{brief}");
    assert!(state.contains("eigenen Höhen") && state.contains("Klemmen y 734"), "{state}");
    // auf einem neuen Blatt setzt das Werkzeug die Klemmen genau dorthin, wo die Mappe es sagt
    let (v, _) = w.ai_tool(z, "build_typicals", &json!({"new_page": "L02 Probe", "items": [{"typical": "Fühler PT100"}]})).unwrap();
    let page = v["page"].as_i64().unwrap();
    let rows = msproject::feldabgang::terminal_rows(w.session.as_ref().unwrap().doc(page).unwrap());
    assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), vec![said], "Mappe: Klemmen auf {said}");
    // auf einem bestehenden Blatt die Höhe, die der Kontext nennt
    w.discard_proposal();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = 104;
    let (_, state) = w.ai_brief(z, 104).unwrap();
    let (v, _) = w.ai_tool(z, "place_field_feeder", &json!({"device": "Fühler PT100", "x": 1160})).unwrap();
    assert_eq!(v["terminal_line_y"].as_f64(), Some(height_in(&state, "Klemmen y ")), "{state}");
    w.discard_proposal();
}
