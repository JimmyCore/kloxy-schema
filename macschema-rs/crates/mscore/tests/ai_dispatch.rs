//! Zentrale „kloxy“ ohne Modell und ohne Netz: Aufträge starten, Stand lesen, Meldungen an das Echtzeit-Gespräch,
//! Sitzung des Echtzeit-Gesprächs (Anweisung und Werkzeuge). Die Ablage ist ein Wegwerf-Ordner.

use msai::AiConfig;
use mscore::ai::agents::{Status, Store, Who};
use mscore::Workspace;
use serde_json::json;

fn fresh(tag: &str) -> Workspace {
    let dir = std::env::temp_dir().join(format!("mscore-dispatch-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut w = Workspace::default();
    w.ai.agents = Store::default();
    w.ai.config = AiConfig::default();
    w.ai.legacy_key = String::new();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(dir);
    w
}

#[test]
fn the_dispatcher_starts_tasks_and_hears_back() {
    let mut w = fresh("start");
    let d = w.ai_dispatcher().expect("Zentrale vorhanden");
    assert_eq!(w.ai_snapshot().agents[0].id, d, "zuoberst in der Agentenwahl");
    let ds = w.ai_dispatch_session().unwrap();
    // ein unbekannter Agent: Fehler mit der Liste
    let e = w.ai_dispatch_call("start_task", &json!({ "agent": "Hellseher", "task": "x" })).unwrap_err();
    assert!(e.contains("Zeichner") && e.contains("Leiter"), "{e}");
    // sich selbst beauftragen geht nicht
    assert!(w.ai_dispatch_call("start_task", &json!({ "agent": "kloxy", "task": "x" })).is_err());
    // der Prüfer arbeitet ohne KI: Auftrag läuft sofort (ohne Projekt hält er mit einem Hinweis an)
    w.ai_voice_live(true);
    let v = w.ai_dispatch_call("start_task", &json!({ "agent": "Prüfer", "task": "Prüf das Projekt" })).unwrap();
    let id = v["task_id"].as_u64().unwrap();
    assert_eq!(v["agent"], "Prüfer");
    // der Gesprächsverlauf zeigt den Schritt
    let s = w.ai.sessions.iter().find(|s| s.id == ds).unwrap();
    assert!(s.msgs.iter().any(|m| m.items.iter().any(|i| i.text.contains("Auftrag an Prüfer"))));
    // im Stand steht er, die Zentrale selbst nicht
    let list = w.ai_dispatch_call("list_tasks", &json!({})).unwrap();
    let tasks = list["tasks"].as_array().unwrap();
    assert!(tasks.iter().any(|t| t["task_id"] == id));
    assert!(!tasks.iter().any(|t| t["agent"] == "kloxy"));
    // Meldung ans Echtzeit-Gespräch, genau einmal
    w.poll_ai();
    let notes = w.ai_take_voice_notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].starts_with("[Meldung]") && notes[0].contains("Prüfer"), "{}", notes[0]);
    w.poll_ai();
    assert!(w.ai_take_voice_notes().is_empty());
    // Einzelheiten
    let det = w.ai_dispatch_call("task_detail", &json!({ "task_id": id })).unwrap();
    assert!(det["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("Kein Projekt")));
    // ohne Vorschlag gibt es nichts zu übernehmen
    assert!(w.ai_dispatch_call("decide_proposal", &json!({ "accept": true })).unwrap_err().contains("Kein Vorschlag"));
}

#[test]
fn spoken_words_go_into_the_conversation_and_the_realtime_session_has_the_tools() {
    let mut w = fresh("log");
    w.ai_dispatch_log(true, "Zeichne eine Heizgruppe").unwrap();
    w.ai_dispatch_log(false, "Mach ich, der Leiter ist dran.").unwrap();
    w.ai_dispatch_log(false, "Er meldet sich.").unwrap();
    let ds = w.ai_dispatch_session().unwrap();
    let s = w.ai.sessions.iter().find(|s| s.id == ds).unwrap();
    assert_eq!(s.title, "Zeichne eine Heizgruppe");
    assert_eq!(s.msgs.iter().map(|m| m.who).collect::<Vec<_>>(), vec![Who::User, Who::Agent, Who::Agent]);
    // im Gespräch für das Textmodell wechseln sich die Rollen ab (Gleiches hängt an)
    assert_eq!(s.conversation.len(), 2);
    assert!(s.conversation[1].text().contains("Er meldet sich."));
    assert_eq!(s.status, Status::Ready);
    // Sitzung des Echtzeit-Gesprächs: Anweisung mit Agenten, Stimme, Werkzeuge
    let rt = w.ai_realtime_session();
    let inst = rt["instructions"].as_str().unwrap();
    assert!(inst.contains("kloxy") && inst.contains("Leiter") && inst.contains("Prinzipschemas"));
    assert_eq!(rt["audio"]["output"]["voice"], "marin");
    let names: Vec<&str> = rt["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "start_task",
            "list_tasks",
            "task_detail",
            "answer_task",
            "decide_proposal",
            "show_page",
            "typicals",
            "project_pages",
            "plants",
            "copy_plant",
            "copy_sheets",
            "delete_sheets",
            "page_devices",
            "search_articles",
            "set_article",
            "report_problem"
        ]
    );
    // ohne Schema: Blatt zeigen und Artikel setzen melden es
    assert!(w.ai_dispatch_call("show_page", &json!({ "page": 3 })).unwrap_err().contains("gibt es nicht"));
    assert!(w.ai_dispatch_call("set_article", &json!({ "page": 3, "tag": "-M1", "article": "Biral A 401" })).is_err());
    // Artikelsuche liefert immer eine Antwort (leer mit Hinweis, wenn nichts passt)
    let a = w.ai_dispatch_call("search_articles", &json!({ "query": "gibtsnichtxyz" })).unwrap();
    assert!(a["catalog"].as_array().unwrap().is_empty() && !a["hint"].as_str().unwrap().is_empty());
    // ein anderer Agent hat die Werkzeuge der Zentrale nicht
    let z = w.ai_session_for(1).unwrap();
    assert!(w.ai_tool(z, "start_task", &json!({ "agent": "Prüfer", "task": "x" })).unwrap_err().contains("Zentrale"));
}

fn copy_dir(src: &std::path::Path, dst: &std::path::Path) {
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
fn the_dispatcher_reads_pages_shows_them_and_sets_an_article_type() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let dst = std::env::temp_dir().join(format!("mscore-dispatch-real-{}", std::process::id())).join("Schema_A3.ewf");
    let _ = std::fs::remove_dir_all(dst.parent().unwrap());
    copy_dir(&src, &dst);
    let mut w = Workspace::open(&dst);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(dst.parent().unwrap().join("auftraege"));
    let pages = w.ai_dispatch_call("project_pages", &json!({})).unwrap();
    let list = pages.to_string();
    // ein Blatt mit Geräten suchen
    let nums: Vec<i64> = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
    assert!(!nums.is_empty() && list.contains(&nums[0].to_string()));
    let (page, tag) = nums
        .iter()
        .find_map(|&p| {
            let v = w.ai_dispatch_call("page_devices", &json!({ "page": p })).ok()?;
            let t = v["devices"].as_array()?.iter().filter_map(|d| d["tag"].as_str()).find(|t| t.starts_with('-') && t.len() > 1)?.to_string();
            Some((p, t))
        })
        .expect("ein Blatt mit Geräten");
    w.ai_dispatch_call("show_page", &json!({ "page": page })).unwrap();
    assert_eq!(w.ai_snapshot().goto, Some(page));
    assert_eq!(w.ai_snapshot().goto, None, "nur einmal");
    let r = w.ai_dispatch_call("set_article", &json!({ "page": page, "tag": tag, "article": "TESTTYP 123" })).unwrap();
    assert_eq!(r["ok"], true, "{r}");
    assert!(w.ai_dispatch_call("set_article", &json!({ "page": page, "tag": "-ZZ999", "article": "x" })).unwrap_err().contains("kein Gerät"));
}

#[test]
fn a_task_on_page_zero_works_on_a_real_page_and_problems_can_be_reported() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let dst = std::env::temp_dir().join(format!("mscore-dispatch-zero-{}", std::process::id())).join("Schema_A3.ewf");
    let _ = std::fs::remove_dir_all(dst.parent().unwrap());
    copy_dir(&src, &dst);
    let mut w = Workspace::open(&dst);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(dst.parent().unwrap().join("auftraege"));
    // die Oberfläche hat noch kein Blatt gemeldet: der Auftrag nimmt ein vorhandenes, neue Blätter gehen
    w.set_view_page(0);
    let zid = w.ai_new_task(1).unwrap();
    // ohne Modell: nur den Kontext setzen lassen (ai_send scheitert am fehlenden Zugang, das Blatt ist dann gesetzt)
    let _ = w.ai_send(zid, "Neues Blatt", 0);
    let first = w.session.as_ref().unwrap().page_list()[0].0;
    let ctx = w.ai.sessions.iter().find(|s| s.id == zid).unwrap().ctx_page;
    assert_eq!(ctx, first, "Blatt 0 gibt es nicht: das erste Blatt gilt");
    let r = w.ai_tool(zid, "add_page", &json!({ "title": "Heizgruppe" })).unwrap();
    assert!(r.1.contains("angelegt"), "{}", r.1);
}

#[test]
fn the_dispatcher_copies_and_deletes_whole_sheets_in_one_step() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let dst = std::env::temp_dir().join(format!("mscore-dispatch-copy-{}", std::process::id())).join("Schema_A3.ewf");
    let _ = std::fs::remove_dir_all(dst.parent().unwrap());
    copy_dir(&src, &dst);
    let mut w = Workspace::open(&dst);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(dst.parent().unwrap().join("auftraege"));
    let pages: Vec<(i64, String)> = w.session.as_ref().unwrap().page_list();
    // ein Blatt mit Geräten, deren Kennzeichen die Blattnummer tragen, gibt es im Beispiel nicht: Titel und Texte reichen
    let (p0, t0) = pages.iter().find(|(n, _)| *n >= 10).cloned().unwrap();
    let word = t0.split_whitespace().find(|w| w.chars().all(|c| c.is_alphabetic()) && w.len() > 3).unwrap_or("Blatt").to_string();
    let before = pages.len();
    let r = w.ai_dispatch_call("copy_sheets", &json!({ "pages": [p0], "replace": [{ "from": word, "to": "Kopiewort" }] })).unwrap();
    let to = r["copied"][0]["to"].as_i64().unwrap();
    assert_eq!(to % 10, 0, "der nächste freie Zehnerblock: {r}");
    let now = w.session.as_ref().unwrap().page_list();
    assert_eq!(now.len(), before + 1);
    let title = now.iter().find(|p| p.0 == to).unwrap().1.clone();
    assert!(t0.contains(&word) && title.contains("Kopiewort") && !title.split_whitespace().any(|x| x == word), "{t0} → {title}");
    // gleiche Zahl Geräte auf der Kopie
    let count = |w: &mut Workspace, n: i64| {
        let s = w.session.as_mut().unwrap();
        s.ensure_loaded(n).unwrap();
        s.doc(n).unwrap().objects.iter().filter(|o| o.raw_kind() == "Symb").count()
    };
    assert_eq!(count(&mut w, p0), count(&mut w, to));
    let snap = w.ai_snapshot();
    assert!(snap.pages && snap.goto == Some(to));
    // gespeichert: die Datei des Blatts liegt auf der Platte
    w.session.as_mut().unwrap().save().unwrap();
    // löschen: erst nachfragen, sofort noch einmal gilt nicht, nach der Antwort schon
    let ask = w.ai_dispatch_call("delete_sheets", &json!({ "pages": [to] })).unwrap();
    assert_eq!(ask["needs_confirmation"], true);
    assert!(w.ai_dispatch_call("delete_sheets", &json!({ "pages": [to] })).unwrap()["needs_confirmation"] == true, "nicht im selben Atemzug");
    assert_eq!(w.session.as_ref().unwrap().page_list().len(), before + 1, "noch nichts gelöscht");
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let d = w.ai_dispatch_call("delete_sheets", &json!({ "pages": [to] })).unwrap();
    assert!(d["message"].as_str().unwrap().contains(&to.to_string()), "{d}");
    assert_eq!(w.session.as_ref().unwrap().page_list().len(), before);
    // die Nummer ist gleich wieder frei, obwohl die Datei bis zum Speichern noch da ist
    let again = w.ai_dispatch_call("copy_sheets", &json!({ "pages": [p0], "start": to })).unwrap();
    assert_eq!(again["copied"][0]["to"].as_i64(), Some(to), "{again}");
    w.session.as_mut().unwrap().save().unwrap();
    assert!(Workspace::open(&dst).session.as_ref().unwrap().page_list().iter().any(|p| p.0 == to), "nach dem Speichern da");
    assert!(w.ai_dispatch_call("delete_sheets", &json!({ "pages": [99999] })).unwrap_err().contains("gibt es nicht"));
    // Anlagen nach Titeln: eine unbekannte nennt die vorhandenen
    let e = w.ai_dispatch_call("copy_plant", &json!({ "from": "Q77", "to": "Q78" })).unwrap_err();
    assert!(e.contains("Q77 gibt es nicht"), "{e}");
}
