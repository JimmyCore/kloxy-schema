//! Messlatte der KI mit echtem Modell (Etappe E0, `docs/kloxy-engine-plan.md`): jeder Auftrag aus `aufgaben.rs` auf
//! einer frischen Kopie des Beispielprojekts, an den Hauptagenten im Modus «Automatisch», wie ihn die Zentrale startet.
//! Gemessen werden Runden, Werkzeugaufrufe, Fehler, Rückfragen, Token, Kosten, Zeit und ob das Ergebnis die Prüfungen
//! besteht. Ergebnis als Markdown und JSON nach `docs/messlatte/`, Verläufe in den Arbeitsordner.
//!
//! Nutzt die KI-Anbieter und Schlüssel des Nutzers (echtes Profil), schreibt aber nichts hinein: Agenten sind die
//! mitgelieferten, Aufträge und Tageskosten liegen im Arbeitsordner.
//!
//! `cargo run -p mscore --example messlatte -- [--nur id,id] [--grenze 3] [--max-kosten 15] [--stand TEXT] [--ausgabe DIR] [--arbeit DIR]`
//! Bequemer: `tools/messlatte.ps1`.

mod aufgaben;

use aufgaben::{Check, Task};
use mscore::ai::agents::{Status, Who};
use mscore::ai::flow::{Answer, Card, Mode};
use mscore::Workspace;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Antwort auf Rückfragen: der Nutzer ist bei der Messlatte nicht da.
const REPLY: &str = "Entscheide selbst, wie es im Projekt und im Elektroschema üblich ist. Ich bin gerade nicht erreichbar.";
/// Längste Zeit je Auftrag.
const TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Default)]
struct Run {
    id: String,
    prompt: String,
    checks: Vec<Check>,
    accepted: bool,
    gate: Vec<String>,
    rounds: usize,
    tool_calls: usize,
    tool_errors: usize,
    questions: usize,
    plans: usize,
    sub_tasks: usize,
    tokens: (u64, u64),
    cost: f64,
    seconds: f64,
    model: String,
    tools: Vec<String>,
    report: String,
    stopped: Option<String>,
}

impl Run {
    fn passed(&self) -> bool {
        self.stopped.is_none() && self.accepted && self.checks.iter().all(|c| c.ok)
    }
}

struct Args {
    only: Vec<String>,
    limit: f64,
    max_cost: f64,
    stand: String,
    out: PathBuf,
    work: PathBuf,
}

fn args() -> Args {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let root = aufgaben::repo_root();
    Args {
        only: get("--nur").map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default(),
        limit: get("--grenze").and_then(|v| v.parse().ok()).unwrap_or(3.0),
        max_cost: get("--max-kosten").and_then(|v| v.parse().ok()).unwrap_or(15.0),
        stand: get("--stand").unwrap_or_else(|| "ohne Angabe".into()),
        out: get("--ausgabe").map(PathBuf::from).unwrap_or_else(|| root.join("docs").join("messlatte")),
        work: get("--arbeit").map(PathBuf::from).unwrap_or_else(|| root.join("macschema-rs").join("target").join("messlatte")),
    }
}

/// Der Auftrag und seine Unteraufträge.
fn tree(w: &Workspace, sid: u64) -> Vec<usize> {
    w.ai.sessions.iter().enumerate().filter(|(_, s)| s.id == sid || s.parent == Some(sid)).map(|(i, _)| i).collect()
}

fn cut(s: &str, n: usize) -> String {
    let s = s.replace('\n', " ");
    if s.chars().count() > n {
        format!("{}…", s.chars().take(n).collect::<String>())
    } else {
        s
    }
}

/// Verlauf eines Auftrags als Text (zum Nachvollziehen, nicht im Bericht).
fn transcript(w: &Workspace, sid: u64) -> String {
    let mut out = String::new();
    for i in tree(w, sid) {
        let s = &w.ai.sessions[i];
        out.push_str(&format!("===== {} ({}), {:.3} $\n", s.title, s.used_model, s.cost));
        for m in &s.conversation {
            for p in &m.parts {
                match p {
                    msai::Part::Text(t) => out.push_str(&format!("[{:?}] {}\n", m.role, cut(t, 600))),
                    msai::Part::ToolCall { name, input, .. } => out.push_str(&format!("  -> {name} {}\n", cut(&input.to_string(), 400))),
                    msai::Part::ToolResult { content, is_error, .. } => out.push_str(&format!("  <- {}{}\n", if *is_error { "FEHLER " } else { "" }, cut(content, 400))),
                    _ => {}
                }
            }
        }
    }
    out
}

fn run_task(t: &Task, a: &Args) -> Run {
    let dir = a.work.join(t.id);
    let mut r = Run { id: t.id.into(), prompt: t.prompt.into(), ..Default::default() };
    let (mut w, before) = match aufgaben::prepare(t, &dir) {
        Ok(x) => x,
        Err(e) => {
            r.stopped = Some(format!("Vorbereitung: {e}"));
            return r;
        }
    };
    let Some(main) = w.main_agent() else {
        r.stopped = Some("kein Hauptagent".into());
        return r;
    };
    let sid = w.ai_new_task(main.id).expect("Auftrag anlegen");
    if let Some(s) = w.ai.sessions.iter_mut().find(|s| s.id == sid) {
        s.mode = Mode::Auto;
        s.limit = a.limit;
    }
    let started = Instant::now();
    if let Err(e) = w.ai_send(sid, t.prompt, t.page) {
        r.stopped = Some(format!("nicht gestartet: {e}"));
        return r;
    }
    // bis der Auftrag fertig ist: Rückfragen beantworten, Pläne freigeben, an der Kostengrenze anhalten
    let mut quiet = 0;
    loop {
        w.poll_ai();
        let Some(i) = w.ai.sessions.iter().position(|s| s.id == sid) else { break };
        match w.ai.sessions[i].card.clone() {
            Some(Card::Question { .. }) => {
                r.questions += 1;
                let _ = w.ai_answer(sid, Answer::Reply { text: REPLY.into() }, t.page);
            }
            Some(Card::Plan { .. }) => {
                r.plans += 1;
                let _ = w.ai_answer(sid, Answer::Run, t.page);
            }
            Some(Card::Budget { limit, .. }) => {
                r.stopped = Some(format!("Kostengrenze {limit:.2} $ erreicht"));
                let _ = w.ai_answer(sid, Answer::Stop, t.page);
                break;
            }
            _ => {}
        }
        let s = &w.ai.sessions[i];
        let idle = !w.ai_busy() && s.card.is_none() && s.status != Status::Running;
        quiet = if idle { quiet + 1 } else { 0 };
        if quiet >= 3 {
            break;
        }
        if started.elapsed() > TIMEOUT {
            r.stopped = Some(format!("nach {} s abgebrochen", TIMEOUT.as_secs()));
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    r.seconds = started.elapsed().as_secs_f64();

    // Messwerte über den Auftrag und seine Unteraufträge
    for i in tree(&w, sid) {
        let s = &w.ai.sessions[i];
        r.cost += s.cost;
        r.tokens.0 += s.tokens.0;
        r.tokens.1 += s.tokens.1;
        if s.parent == Some(sid) {
            r.sub_tasks += 1;
        }
        for m in &s.conversation {
            if m.role == msai::Role::Assistant {
                r.rounds += 1;
            }
            for p in &m.parts {
                match p {
                    msai::Part::ToolCall { name, .. } => {
                        r.tool_calls += 1;
                        r.tools.push(name.clone());
                    }
                    msai::Part::ToolResult { is_error: true, .. } => r.tool_errors += 1,
                    _ => {}
                }
            }
        }
    }
    if let Some(s) = w.ai.sessions.iter().find(|s| s.id == sid) {
        r.model = s.used_model.clone();
        r.report = s.msgs.iter().rev().find(|m| m.who == Who::Agent && !m.text.trim().is_empty()).map(|m| m.text.trim().to_string()).unwrap_or_default();
        let open = w.ai.proposal.as_ref().is_some_and(|p| p.session_id == sid);
        r.accepted = !open && s.msgs.iter().any(|m| m.who == Who::System && m.text.contains("übernommen") && !m.text.contains("nicht"));
        if open {
            r.gate = w.gate_state().err().unwrap_or_default();
        }
    }
    // geprüft wird, was im Blatt steht (auch ein Vorschlag, den das Prüf-Tor sperrt)
    r.checks = (t.checks)(&mut w, &before);
    let _ = std::fs::write(dir.join("verlauf.txt"), transcript(&w, sid));
    r
}

fn markdown(runs: &[Run], a: &Args, model: &str) -> String {
    let mut s = format!(
        "# Messlatte {}\n\nBeispielprojekt Mehrzweckhalle Nord (stand-3), Hauptagent im Modus «Automatisch», Modell {model}.\nRückfragen beantwortet die Messlatte mit «entscheide selbst». Bestanden = übernommen (Prüf-Tor frei) und alle Prüfungen erfüllt.\n\n",
        a.stand
    );
    s.push_str("| Auftrag | Ergebnis | Prüfungen | Runden | Werkzeuge | davon Fehler | Rückfragen | Token ein / aus | Kosten | Zeit |\n|---|---|---|---|---|---|---|---|---|---|\n");
    for r in runs {
        let ok = r.checks.iter().filter(|c| c.ok).count();
        let res = if r.passed() {
            "bestanden".to_string()
        } else if let Some(x) = &r.stopped {
            format!("abgebrochen: {x}")
        } else if !r.accepted {
            "nicht übernommen".to_string()
        } else {
            "Prüfung verfehlt".to_string()
        };
        s.push_str(&format!(
            "| {} | {} | {}/{} | {} | {} | {} | {} | {}k / {}k | {:.2} $ | {:.0} s |\n",
            r.id,
            res,
            ok,
            r.checks.len(),
            r.rounds,
            r.tool_calls,
            r.tool_errors,
            r.questions,
            r.tokens.0 / 1000,
            r.tokens.1 / 1000,
            r.cost,
            r.seconds
        ));
    }
    let n = runs.len();
    let passed = runs.iter().filter(|r| r.passed()).count();
    let sum = |f: &dyn Fn(&Run) -> f64| runs.iter().map(f).sum::<f64>();
    s.push_str(&format!(
        "| **Summe** | **{passed} von {n}** | | {} | {} | {} | {} | {}k / {}k | {:.2} $ | {:.0} s |\n\n",
        sum(&|r| r.rounds as f64),
        sum(&|r| r.tool_calls as f64),
        sum(&|r| r.tool_errors as f64),
        sum(&|r| r.questions as f64),
        sum(&|r| r.tokens.0 as f64) as u64 / 1000,
        sum(&|r| r.tokens.1 as f64) as u64 / 1000,
        sum(&|r| r.cost),
        sum(&|r| r.seconds)
    ));
    s.push_str("## Einzelheiten\n");
    for r in runs {
        s.push_str(&format!("\n### {}\n\nAuftrag: «{}»\n\n", r.id, r.prompt));
        for c in &r.checks {
            s.push_str(&format!("- {} {}: {}\n", if c.ok { "ja" } else { "**nein**" }, c.name, c.detail));
        }
        if !r.accepted {
            s.push_str(&format!(
                "- **nicht übernommen**{}\n",
                if r.gate.is_empty() { String::new() } else { format!(", Prüf-Tor: {}", r.gate.iter().take(3).cloned().collect::<Vec<_>>().join("; ")) }
            ));
        }
        if let Some(x) = &r.stopped {
            s.push_str(&format!("- **abgebrochen:** {x}\n"));
        }
        if r.sub_tasks > 0 || r.plans > 0 {
            s.push_str(&format!("- {} Unteraufträge, {} Pläne\n", r.sub_tasks, r.plans));
        }
        s.push_str(&format!("\nWerkzeuge: {}\n\nBericht des Agenten: «{}»\n", if r.tools.is_empty() { "keine".to_string() } else { r.tools.join(", ") }, cut(&r.report, 700)));
    }
    s
}

fn main() {
    let a = args();
    // Einstellungen und Bibliotheken wie in der App (echtes Profil, nur lesen)
    mscore::settings::init();
    let all = aufgaben::tasks();
    let tasks: Vec<&Task> = all.iter().filter(|t| a.only.is_empty() || a.only.iter().any(|o| o == t.id)).collect();
    if tasks.is_empty() {
        eprintln!("Keine Aufträge. Vorhanden: {}", all.iter().map(|t| t.id).collect::<Vec<_>>().join(", "));
        std::process::exit(2);
    }
    let _ = std::fs::create_dir_all(&a.work);
    let mut runs: Vec<Run> = Vec::new();
    let mut total = 0.0;
    for t in tasks {
        if total >= a.max_cost {
            runs.push(Run { id: t.id.into(), prompt: t.prompt.into(), stopped: Some(format!("nicht gestartet: Gesamtgrenze {:.2} $ erreicht", a.max_cost)), ..Default::default() });
            continue;
        }
        eprintln!("== {} …", t.id);
        let r = run_task(t, &a);
        total += r.cost;
        eprintln!(
            "   {} in {:.0} s, {} Runden, {} Werkzeuge, {:.2} $ (gesamt {:.2} $){}",
            if r.passed() { "bestanden" } else { "NICHT bestanden" },
            r.seconds,
            r.rounds,
            r.tool_calls,
            r.cost,
            total,
            r.stopped.as_ref().map(|x| format!(", {x}")).unwrap_or_default()
        );
        runs.push(r);
    }
    let model = runs.iter().map(|r| r.model.clone()).find(|m| !m.is_empty()).unwrap_or_else(|| "?".into());
    let md = markdown(&runs, &a, &model);
    let data: Vec<Value> = runs
        .iter()
        .map(|r| {
            json!({
                "id": r.id, "passed": r.passed(), "accepted": r.accepted, "stopped": r.stopped,
                "checks": r.checks.iter().map(|c| json!({"name": c.name, "ok": c.ok, "detail": c.detail})).collect::<Vec<_>>(),
                "gate": r.gate, "rounds": r.rounds, "tool_calls": r.tool_calls, "tool_errors": r.tool_errors, "questions": r.questions,
                "plans": r.plans, "sub_tasks": r.sub_tasks, "tokens_in": r.tokens.0, "tokens_out": r.tokens.1, "cost": r.cost,
                "seconds": r.seconds, "model": r.model, "tools": r.tools, "report": r.report,
            })
        })
        .collect();
    let file = a.stand.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect::<String>();
    let _ = std::fs::create_dir_all(&a.out);
    let md_path = a.out.join(format!("{file}.md"));
    let _ = std::fs::write(&md_path, &md);
    let _ = std::fs::write(a.out.join(format!("{file}.json")), serde_json::to_string_pretty(&json!({"stand": a.stand, "model": model, "runs": data})).unwrap_or_default());
    println!("{md}");
    eprintln!("Bericht: {}\nVerläufe: {}", md_path.display(), a.work.display());
}
