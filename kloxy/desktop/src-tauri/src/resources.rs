//! The profiling process only edits the adjacent private fixture named by the sampler.
use crate::kern::CoreHandle;
use kxcore::{exec, exec_arg, InputEv, Workspace};
use serde_json::{json, Value};
use std::path::Path;

fn prepare(w: &mut Workspace, page: i64) -> Result<u32, String> {
    w.set_view_page(page);
    w.view.set_sel_page(page);
    if !exec(w, "tool.text").ok {
        return Err("Textwerkzeug fehlt.".into());
    }
    let event = InputEv { kind: "down".into(), page, x: 305., y: 405., tol: 3., shift: false, ctrl: false, alt: false };
    if w.input(event).ask_text.is_none() {
        return Err("Textplatzierung fehlt.".into());
    }
    let label = "Kloxy replay baseline";
    let done = exec_arg(w, "tool.text.commit", Some(&format!("12\n{label}")));
    if !done.ok {
        return Err(done.message);
    }
    exec(w, "tool.select");
    w.doc.model(page).and_then(|m| m.texts.iter().rev().find(|t| t.text == label).map(|t| t.id.as_u32())).ok_or("Text fehlt.".into())
}

fn edit(w: &mut Workspace, page: i64, agent: bool) -> Result<Value, String> {
    let id = prepare(w, page)?;
    let task = if agent { Some(w.ai_new_task(1).ok_or("Agent fehlt.")?) } else { None };
    let mut reads = 0;
    let mut elapsed = Vec::new();
    for i in 1..=100 {
        let t = std::time::Instant::now();
        if let Some(task) = task.filter(|_| i % 10 == 0) {
            let (reply, _) = w.ai_tool(task, "get_page", &json!({"page":page}))?;
            if !reply.is_object() {
                return Err("Agentenantwort fehlt.".into());
            }
            reads += 1;
        }
        let before = w.doc.gen;
        let out = exec_arg(w, "text.set", Some(&format!("{id}\nStep {i}")));
        if !out.ok || w.doc.gen == before {
            return Err(format!("Änderung {i}: {}", out.message));
        }
        if i == 50 {
            drop(w.begin_desktop_save(None)?);
            if !w.doc.is_dirty() {
                return Err("Abbruch hat Änderungen verworfen.".into());
            }
        }
        elapsed.push(t.elapsed().as_micros() as u64);
    }
    for n in (0..100).rev() {
        let result = exec(w, "edit.undo");
        let expected = if n == 0 { "Kloxy replay baseline".to_string() } else { format!("Step {n}") };
        if !result.ok || !w.doc.model(page).is_some_and(|m| m.texts.iter().any(|t| t.id.as_u32() == id && t.text == expected)) {
            return Err(format!("Rückgängig fehlgeschlagen bei {n}."));
        }
    }
    if !exec(w, "edit.undo").ok {
        return Err("Ausgangsstand fehlt.".into());
    }
    Ok(json!({"edits":100,"cancelled":true,"undo":100,"reads":reads,"editUs":elapsed}))
}

fn sample(w: &mut Workspace) -> Value {
    let counts = w.doc.resource_counts();
    json!({"counts":counts,"open":w.doc.is_open(),"openMs":w.doc.open_ms,"ready":!w.doc.is_open()||(!w.follow_due()&&w.doc.lists_ready()&&!w.write_back_busy()),"pages":w.doc.page_nums().len()})
}

pub(crate) async fn run(core: &CoreHandle, report: &Path, phase: &str, page: i64) -> Result<Value, String> {
    let Ok(path) = std::env::var("KLOXY_REPLAY_COPY") else { return Ok(Value::Null) };
    let path = Path::new(&path).canonicalize().map_err(|e| e.to_string())?;
    let root = report.parent().ok_or("Messordner fehlt.")?.canonicalize().map_err(|e| e.to_string())?;
    if path.parent() != Some(&root) || !root.join("settings").is_dir() {
        return Err("Private Messkopie fehlt.".into());
    }
    let agent = std::env::var("KLOXY_REPLAY_AGENT").as_deref() == Ok("1");
    let phase = phase.to_owned();
    let mut data = core
        .call_r(move |w| {
            if phase == "open" {
                if w.doc.is_open() {
                    return Err("Schema noch offen.".into());
                }
                *w = Workspace::open(&path);
                if !w.doc.is_open() {
                    return Err("Öffnen fehlgeschlagen.".into());
                }
                w.doc.page_items(page);
                w.doc.model(page);
            } else if phase != "sample" {
                if w.doc.project_path().and_then(|p| p.canonicalize().ok()).as_ref() != Some(&path) {
                    return Err("Messkopie gewechselt.".into());
                }
                match phase.as_str() {
                    "edits" => return edit(w, page, agent),
                    "close" => {
                        if w.write_back_busy() || w.doc.is_dirty() {
                            return Err("Speichern noch nicht abgeschlossen.".into());
                        }
                        *w = Workspace::default();
                    }
                    "start" => {}
                    _ => return Err("Unbekannte Messphase.".into()),
                }
            }
            Ok(sample(w))
        })
        .await?;
    data["worker"] = core.worker_counts();
    data["agent"] = json!(agent);
    Ok(data)
}

#[test]
fn resource_replay_restores_the_fixture_with_and_without_local_reads() {
    use kxcore::pages::{new_project_as, ProjectFormat};
    let dir = kxtest::Temp::new("resource-replay");
    let _settings = kxcore::settings::SettingsHere::enter();
    let _company = kxcore::projdata::CompanyDirHere::enter(dir.path().join("Company"));
    let empty = Path::new("");
    let path = new_project_as("Replay", dir.path(), empty, empty, "H01", ProjectFormat::Kloxy).unwrap();
    for agent in [false, true] {
        let mut w = Workspace::open_kxs(&path, &[]);
        let result = edit(&mut w, 1, agent).unwrap();
        assert_eq!(result["reads"], if agent { 10 } else { 0 });
        assert_eq!(result["cancelled"], true);
        assert!(w.doc.model(1).unwrap().texts.is_empty());
        let saved = w.begin_desktop_save(None).unwrap().run().unwrap();
        assert!(w.finish_desktop_save(saved).ok);
    }
    for _ in 0..10 {
        let mut w = Workspace::open_kxs(&path, &[]);
        w.doc.page_items(1);
        let before = sample(&mut w);
        w.doc.page_items(1);
        assert_eq!(before["counts"], sample(&mut w)["counts"]);
        assert!(w.doc.model(1).unwrap().texts.is_empty());
        w = Workspace::default();
        let closed = sample(&mut w);
        assert_eq!(closed["counts"]["model_entries"], 0);
        assert_eq!(closed["counts"]["drawing_entries"], 0);
    }
}

#[test]
fn resource_replay_restores_the_linked_drawing() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("resource-linked");
    let mut w = Workspace::open(p.path());
    assert!(w.doc.twin.is_some());
    let model = w.doc.model(102).unwrap();
    let result = edit(&mut w, 102, true).unwrap();
    assert_eq!(result["reads"], 10);
    // Undo preserves the allocator high-water mark so deleted identifiers stay retired.
    let mut restored = (*w.doc.model(102).unwrap()).clone();
    assert!(restored.next_id.as_u32() >= model.next_id.as_u32());
    restored.next_id = model.next_id;
    assert!(restored == *model);
    let saved = w.begin_desktop_save(None).unwrap().run().unwrap();
    assert!(w.finish_desktop_save(saved).ok);
    assert!(!w.doc.is_dirty());
}
