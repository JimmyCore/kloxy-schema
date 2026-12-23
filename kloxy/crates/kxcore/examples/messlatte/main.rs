//! The AI benchmark with a real model: every task of `aufgaben.rs` on a fresh copy of the sample project, given to the
//! main agent in mode «Automatisch» as the dispatcher starts it. It measures rounds, tool calls and errors, questions,
//! tokens (with those read from the provider's cache), cost and time, checks the result, and counts each run against
//! the task's reference outcome (`reference.rs`) with the definitions of `kxagents::eval`. Report as Markdown and JSON in
//! `docs/benchmarks/`, transcripts in the work folder.
//!
//! The comparison protocol: the same tasks on the same model, each `--repeat` times; compared with an earlier report
//! (`--compare file.json`) only on the tasks both have; new tasks are listed apart.
//!
//! Uses the user's AI providers and keys (real profile) but writes nothing into it: the agents are the bundled ones,
//! tasks and daily costs stay in the work folder.
//!
//! `cargo run -p kxcore --example messlatte -- [--only id,id] [--limit 3] [--max-cost 15] [--repeat 1] [--compare FILE]
//! [--label TEXT] [--out DIR] [--work DIR]`. Easier: `cargo xtask benchmark`.

mod aufgaben;
mod reference;

use aufgaben::{Check, Task};
use kxagents::agents::{Status, Who};
use kxagents::eval::{comparison_markdown, report_outcomes, summary_markdown, Comparison, Outcome, Summary};
use kxagents::flow::{Answer, Card, Mode};
use kxcore::Workspace;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The answer to questions: the user is not there during the benchmark.
const REPLY: &str = "Entscheide selbst, wie es im Projekt und im Elektroschema üblich ist. Ich bin gerade nicht erreichbar.";
/// Longest time per task.
const TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Default)]
struct Run {
    id: String,
    prompt: String,
    checks: Vec<Check>,
    plans: usize,
    sub_tasks: usize,
    tools: Vec<String>,
    report: String,
    /// what is counted, by the definitions every report shares
    initial: Option<String>,
    displayed: Option<String>,
    final_revision: Option<String>,
    outcome: Outcome,
}

struct Args {
    only: Vec<String>,
    limit: f64,
    max_cost: f64,
    repeat: usize,
    compare: Option<PathBuf>,
    label: String,
    out: PathBuf,
    work: PathBuf,
}

fn args() -> Args {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let root = aufgaben::repo_root();
    Args {
        only: get("--only").map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default(),
        limit: get("--limit").and_then(|v| v.parse().ok()).unwrap_or(3.0),
        max_cost: get("--max-cost").and_then(|v| v.parse().ok()).unwrap_or(15.0),
        repeat: get("--repeat").and_then(|v| v.parse().ok()).unwrap_or(1).max(1),
        compare: get("--compare").map(PathBuf::from),
        label: get("--label").unwrap_or_else(|| "unlabelled".into()),
        out: get("--out").map(PathBuf::from).unwrap_or_else(|| root.join("docs").join("benchmarks")),
        work: get("--work").map(PathBuf::from).unwrap_or_else(|| root.join("kloxy").join("target").join("messlatte")),
    }
}

/// The task and its subtasks.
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

/// The course of a task as text (to follow it, not in the report).
fn transcript(w: &Workspace, sid: u64) -> String {
    let mut out = String::new();
    for i in tree(w, sid) {
        let s = &w.ai.sessions[i];
        out.push_str(&format!("===== {} ({}), {:.3} $\n", s.title, s.used_model, s.cost));
        for m in &s.conversation {
            for p in &m.parts {
                match p {
                    kxai::Part::Text(t) => out.push_str(&format!("[{:?}] {}\n", m.role, cut(t, 600))),
                    kxai::Part::ToolCall { name, input, .. } => out.push_str(&format!("  -> {name} {}\n", cut(&input.to_string(), 400))),
                    kxai::Part::ToolResult { content, is_error, .. } => out.push_str(&format!("  <- {}{}\n", if *is_error { "ERROR " } else { "" }, cut(content, 400))),
                    _ => {}
                }
            }
        }
    }
    out
}

// Use relative names and file bytes so different checkouts of the same sample compare equally.
fn sample_identity() -> std::io::Result<u64> {
    fn feed(state: &mut u64, bytes: &[u8]) {
        for b in (bytes.len() as u64).to_le_bytes().iter().chain(bytes) {
            *state = (*state ^ u64::from(*b)).wrapping_mul(0x100000001b3);
        }
    }
    fn visit(path: &std::path::Path, state: &mut u64) -> std::io::Result<()> {
        feed(state, path.file_name().unwrap_or_default().to_string_lossy().as_bytes());
        if path.is_dir() {
            let mut entries = std::fs::read_dir(path)?.map(|e| e.map(|e| e.path())).collect::<Result<Vec<_>, _>>()?;
            entries.sort();
            for entry in entries {
                visit(&entry, state)?;
            }
        } else {
            feed(state, &std::fs::read(path)?);
        }
        Ok(())
    }
    let mut state = 0xcbf29ce484222325;
    let src = aufgaben::project_source();
    let name = aufgaben::PROJECT_NAME;
    visit(&src.join(format!("{name}.ewf")), &mut state)?;
    let side = src.join(format!("{name}.kx.json"));
    if side.try_exists()? {
        visit(&side, &mut state)?;
    }
    Ok(state)
}

fn run_task(t: &Task, a: &Args, round: usize, sample: u64) -> Run {
    let dir = a.work.join(if a.repeat > 1 { format!("{}-{round}", t.id) } else { t.id.to_string() });
    let mut r = Run { id: t.id.into(), prompt: t.prompt.into(), outcome: reference::outcome(t.id), ..Default::default() };
    let attachment = if let Some((_, source, _)) = aufgaben::document(t.id) {
        source.as_bytes()
    } else if t.id == "anlagenliste" {
        include_bytes!("pumpe.pdf").as_slice()
    } else {
        &[]
    };
    let protocol = if aufgaben::blind(t.id).is_some() {
        concat!(include_str!("extra.rs"), include_str!("../../tests/it/ki/held_out.json"))
    } else if t.id == "anlagenliste" {
        "stand-3:v4"
    } else if t.id == "sicherheitskette" {
        "stand-3:series-v3"
    } else {
        "stand-3:v2"
    };
    r.outcome.fixture = kxsdk::api::plant::regenerate::fnv_hex(&format!("{protocol}:{sample}:{}:{}:{}:{attachment:?}", t.id, t.page, t.prompt));
    let (mut w, before) = match aufgaben::prepare(t, &dir) {
        Ok(x) => x,
        Err(e) => {
            r.outcome.stopped = Some(format!("setup: {e}"));
            return r;
        }
    };
    if aufgaben::blind(t.id).is_some() {
        // Independent evaluation cannot read or save local task examples.
        w.ai.tasks_dir = None;
    }
    let Some(main) = w.main_agent() else {
        r.outcome.stopped = Some("no main agent".into());
        return r;
    };
    let _company = aufgaben::capture_catalog(t, &dir);
    let sid = w.ai_new_task(main.id).expect("a task");
    if t.id == "anlagenliste" {
        if let Err(e) = aufgaben::attach_data(&mut w, sid) {
            r.outcome.stopped = Some(e);
            return r;
        }
    }
    if let Some((location, source, _)) = aufgaben::document(t.id) {
        w.ai.config.attachments = true;
        if let Err(e) = w.ai_attach_bytes(sid, location.split(',').next().unwrap(), source.as_bytes()) {
            r.outcome.stopped = Some(e);
            return r;
        }
    }
    if let Some(s) = w.ai.sessions.iter_mut().find(|s| s.id == sid) {
        s.mode = Mode::Auto;
        s.limit = a.limit;
    }
    let started = Instant::now();
    if let Err(e) = w.ai_send(sid, t.prompt, t.page) {
        r.outcome.stopped = Some(format!("not started: {e}"));
        return r;
    }
    // until the task is done: answer questions, release plans, stop at the cost limit
    let mut quiet = 0;
    loop {
        w.poll_ai();
        let Some(i) = w.ai.sessions.iter().position(|s| s.id == sid) else { break };
        // Snapshot at the caller boundary only once. Never backfill an earlier draft after repair.
        if r.displayed.is_none() {
            let mut effort = kxagents::effort::Effort::default();
            w.ai.sessions[i].draft.report(&mut effort);
            if effort.first_shown_ok.is_some() {
                let digest = kxdocs::versions::digest(&w.doc.page_bytes(t.page).0);
                if effort.repairs_before_display == Some(0) && effort.retries == Some(0) {
                    r.initial = Some(digest.clone());
                }
                r.displayed = Some(digest);
            }
        }
        match w.ai.sessions[i].card.clone() {
            Some(Card::Question { .. }) => {
                r.outcome.questions += 1;
                let _ = w.ai_answer(sid, Answer::Reply { text: if t.id.starts_with("glycol-loop-") { "PT1000" } else { REPLY }.into() }, t.page);
            }
            Some(Card::Plan { .. }) => {
                r.plans += 1;
                let _ = w.ai_answer(sid, Answer::Run, t.page);
            }
            Some(Card::Budget { limit, .. }) => {
                r.outcome.stopped = Some(format!("cost limit {limit:.2} $ reached"));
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
            r.outcome.stopped = Some(format!("stopped after {} s", TIMEOUT.as_secs()));
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    let mut citation = false;
    let o = &mut r.outcome;
    o.seconds = started.elapsed().as_secs_f64();

    // measured over the task and its subtasks
    for i in tree(&w, sid) {
        let s = &w.ai.sessions[i];
        o.cost += s.cost;
        o.tokens_in += s.tokens.0.saturating_sub(s.tokens_cached);
        o.tokens_cached += s.tokens_cached;
        o.tokens_out += s.tokens.1;
        if s.parent == Some(sid) {
            r.sub_tasks += 1;
        }
        let mut pending = std::collections::BTreeSet::new();
        for m in &s.conversation {
            if m.role == kxai::Role::Assistant {
                o.rounds += 1;
            }
            for p in &m.parts {
                match p {
                    kxai::Part::ToolCall { name, input, id } => {
                        if name == "engineering_capture" && aufgaben::cites(t.id, input) {
                            pending.insert(id);
                        }
                        o.tool_calls += 1;
                        r.tools.push(name.clone());
                    }
                    kxai::Part::ToolResult { id, is_error, .. } => {
                        let cited = pending.remove(id);
                        if *is_error {
                            o.tool_errors += 1;
                        } else {
                            citation |= cited;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if let Some(s) = w.ai.sessions.iter().find(|s| s.id == sid) {
        s.draft.report(&mut o.effort);
        o.effort.elapsed_ms = Some(started.elapsed().as_millis() as u64);
        o.model = s.used_model.clone();
        r.report = s.msgs.iter().rev().find(|m| m.who == Who::Agent && !m.text.trim().is_empty()).map(|m| m.text.trim().to_string()).unwrap_or_default();
        let open = w.doc.proposal.current.as_ref().is_some_and(|p| p.session_id == sid);
        o.accepted = !open && s.msgs.iter().any(|m| m.who == Who::System && m.text.contains("übernommen") && !m.text.contains("nicht"));
        if open {
            o.gate = w.gate_state().err().unwrap_or_default();
        }
    }
    // checked is what is on the sheet (also a proposal the gate blocks)
    if (aufgaben::blind(t.id).is_some() || aufgaben::document(t.id).is_some()) && o.accepted {
        match w.save().and_then(|_| w.doc.path.clone().ok_or("Pfad fehlt".into())) {
            Ok(path) => {
                let mut reopened = aufgaben::open(&path, &dir.join("reopened"));
                r.final_revision = Some(kxdocs::versions::digest(&reopened.doc.page_bytes(t.page).0));
                r.checks = (t.checks)(&mut reopened, &before);
            }
            Err(e) => o.stopped = Some(e),
        }
    } else {
        r.checks = (t.checks)(&mut w, &before);
    }
    if t.id == "anlagenliste" {
        r.checks.push(Check { name: "Weniger als zehn Werkzeugaufrufe".into(), ok: r.outcome.tool_calls < 10, detail: r.outcome.tool_calls.to_string() });
        r.checks.push(Check {
            name: "Über das Anlagenmodell erzeugt".into(),
            ok: ["engineering_capture", "engineering_generate"].iter().all(|name| r.tools.iter().any(|t| t == name)),
            detail: r.tools.join(", "),
        });
    }
    if let Some((location, _, _)) = aufgaben::document(t.id) {
        r.checks.push(Check { name: "Wert und genaue Quelle".into(), ok: citation, detail: location.into() });
    }
    // no check is no verified completion
    r.outcome.checks_ok = !r.checks.is_empty() && r.checks.iter().all(|c| c.ok);
    let _ = std::fs::write(dir.join("verlauf.txt"), transcript(&w, sid));
    r
}

fn result_of(o: &Outcome) -> String {
    if o.faulty_accepted() {
        "faulty acceptance".to_string()
    } else if o.verified() {
        "verified".to_string()
    } else if let Some(x) = &o.stopped {
        format!("stopped: {x}")
    } else if o.false_block() {
        "false block".to_string()
    } else if !o.accepted {
        "not accepted".to_string()
    } else {
        "check missed".to_string()
    }
}

fn markdown(runs: &[Run], a: &Args, model: &str, compared: Option<&Comparison>) -> String {
    let mut s = format!(
        "# Benchmark {}\n\nSample project Mehrzweckhalle Nord (stand-3), main agent in mode «Automatisch», model {model}, each task {} time(s).\nThe benchmark answers questions with «decide yourself». Verified = accepted (gate free) and every check held.\n\n",
        a.label, a.repeat
    );
    let outcomes: Vec<Outcome> = runs.iter().map(|r| r.outcome.clone()).collect();
    s.push_str("## Summary\n\n");
    s.push_str(&summary_markdown(&Summary::of(&outcomes)));
    let waiting: std::collections::BTreeSet<&str> = runs.iter().map(|r| r.id.as_str()).filter(|id| reference::of(id).is_none_or(|x| !x.reviewed)).collect();
    if !waiting.is_empty() {
        s.push_str(&format!("\nReference outcomes not yet reviewed by a person: {}.\n", waiting.into_iter().collect::<Vec<_>>().join(", ")));
    }
    if let Some(c) = compared {
        s.push('\n');
        s.push_str(&comparison_markdown(c));
    }
    s.push_str("\n## Runs\n\n| Task | Result | Checks | Rounds | Tools | Errors | Questions (allowed) | Tokens uncached / cached / out | Cost | Time |\n|---|---|---|---|---|---|---|---|---|---|\n");
    for r in runs {
        let o = &r.outcome;
        let ok = r.checks.iter().filter(|c| c.ok).count();
        s.push_str(&format!(
            "| {} | {} | {}/{} | {} | {} | {} | {} ({}) | {}k / {}k / {}k | {:.2} $ | {:.0} s |\n",
            r.id,
            result_of(o),
            ok,
            r.checks.len(),
            o.rounds,
            o.tool_calls,
            o.tool_errors,
            o.questions,
            o.warranted_questions,
            o.tokens_in / 1000,
            o.tokens_cached / 1000,
            o.tokens_out / 1000,
            o.cost,
            o.seconds
        ));
    }
    s.push_str("\n## Details\n");
    for r in runs {
        s.push_str(&format!("\n### {}\n\nTask: «{}»\n\n", r.id, r.prompt));
        for c in &r.checks {
            s.push_str(&format!("- {} {}: {}\n", if c.ok { "yes" } else { "**no**" }, c.name, c.detail));
        }
        if !r.outcome.accepted {
            let gate = &r.outcome.gate;
            s.push_str(&format!("- **not accepted**{}\n", if gate.is_empty() { String::new() } else { format!(", gate: {}", gate.iter().take(3).cloned().collect::<Vec<_>>().join("; ")) }));
        }
        if let Some(x) = &r.outcome.stopped {
            s.push_str(&format!("- **stopped:** {x}\n"));
        }
        if r.sub_tasks > 0 || r.plans > 0 {
            s.push_str(&format!("- {} subtasks, {} plans\n", r.sub_tasks, r.plans));
        }
        s.push_str(&format!("\nTools: {}\n\nReport of the agent: «{}»\n", if r.tools.is_empty() { "none".to_string() } else { r.tools.join(", ") }, cut(&r.report, 700)));
    }
    s
}

/// The runs of an earlier report.
fn earlier(file: &PathBuf) -> Result<Vec<Outcome>, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut runs = report_outcomes(&v, |id| reference::of(id).map_or(0, |x| x.questions)).map_err(|e| format!("{}: {e}", file.display()))?;
    for o in &mut runs {
        if o.fixture.is_empty() {
            o.faulty = reference::outcome(&o.id).faulty;
        }
    }
    Ok(runs)
}

fn main() {
    let a = args();
    // settings and libraries as in the app (real profile, read only)
    kxcore::settings::init();
    let all = aufgaben::tasks();
    // Do not expand the paid default run or submit blind tasks before independent review.
    let tasks: Vec<&Task> = all.iter().filter(|t| if a.only.is_empty() { aufgaben::blind(t.id).is_none() && aufgaben::document(t.id).is_none() } else { a.only.iter().any(|o| o == t.id) }).collect();
    if tasks.iter().any(|t| aufgaben::blind(t.id).is_some() && reference::of(t.id).is_none_or(|r| !r.reviewed)) {
        eprintln!("Blind fixtures require independent review before a provider run.");
        std::process::exit(2);
    }
    if tasks.is_empty() {
        eprintln!("No tasks. There are: {}", all.iter().map(|t| t.id).collect::<Vec<_>>().join(", "));
        std::process::exit(2);
    }
    let before = match a.compare.as_ref().map(earlier).transpose() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let _ = std::fs::create_dir_all(&a.work);
    let sample = sample_identity().expect("read benchmark sample");
    let mut runs: Vec<Run> = Vec::new();
    let mut total = 0.0;
    for round in 1..=a.repeat {
        for t in &tasks {
            if total >= a.max_cost {
                let stopped = Some(format!("not started: total limit {:.2} $ reached", a.max_cost));
                runs.push(Run { id: t.id.into(), prompt: t.prompt.into(), outcome: Outcome { attempt: round, stopped, ..reference::outcome(t.id) }, ..Default::default() });
                continue;
            }
            eprintln!("== {} ({round}/{}) …", t.id, a.repeat);
            let mut r = run_task(t, &a, round, sample);
            r.outcome.attempt = round;
            let o = &r.outcome;
            total += o.cost;
            eprintln!("   {} in {:.0} s, {} rounds, {} tools, {:.2} $ (total {:.2} $)", result_of(o), o.seconds, o.rounds, o.tool_calls, o.cost, total);
            runs.push(r);
        }
    }
    let model = runs.iter().map(|r| r.outcome.model.clone()).find(|m| !m.is_empty()).unwrap_or_else(|| "?".into());
    let outcomes: Vec<Outcome> = runs.iter().map(|r| r.outcome.clone()).collect();
    let compared = before.as_ref().map(|b| Comparison::of(b, &outcomes));
    let blind_pairs = if outcomes.iter().any(|o| aufgaben::blind(&o.id).is_some()) {
        let families = all.iter().filter(|t| aufgaben::blind(t.id).is_some()).map(|t| (t.id.to_owned(), t.id.rsplit_once('-').unwrap().0.to_owned())).collect();
        let trials = |rows: &[Outcome]| {
            rows.iter()
                .filter(|o| aufgaben::blind(&o.id).is_some())
                .map(|o| kxagents::scorecard::Trial { outcome: o.clone(), reviewed: reference::of(&o.id).is_some_and(|r| r.reviewed), edits_after_review: 0 })
                .collect::<Vec<_>>()
        };
        before.as_ref().map(|b| kxagents::scorecard::paired(&families, &trials(b), &trials(&outcomes)))
    } else {
        None
    };
    let md = markdown(&runs, &a, &model, compared.as_ref());
    let data: Vec<Value> = runs
        .iter()
        .map(|r| {
            let o = &r.outcome;
            json!({
                "family":aufgaben::blind(&r.id).map(|_|r.id.rsplit_once('-').unwrap().0),"reviewed":reference::of(&r.id).is_some_and(|v|v.reviewed),
                "id": r.id, "passed": o.verified(), "accepted": o.accepted, "stopped": o.stopped,
                "checks": r.checks.iter().map(|c| json!({"name": c.name, "ok": c.ok, "detail": c.detail})).collect::<Vec<_>>(),
                "gate": o.gate, "rounds": o.rounds, "tool_calls": o.tool_calls, "tool_errors": o.tool_errors, "questions": o.questions,
                "plans": r.plans, "sub_tasks": r.sub_tasks, "tokens_in": o.tokens_in, "tokens_cached":o.tokens_cached, "tokens_out": o.tokens_out, "cost": o.cost,
                "seconds": o.seconds, "model": o.model, "tools": r.tools, "report": r.report, "outcome": o,
            })
        })
        .collect();
    let summary = Summary::of(&outcomes);
    let file = a.label.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect::<String>();
    let _ = std::fs::create_dir_all(&a.out);
    // The private transcript and checks remain separate from shareable observations.
    let caller: Vec<_> = runs
        .iter()
        .map(|r| {
            let mut outcome = r.outcome.clone();
            if outcome.stopped.is_some() {
                outcome.stopped = Some("stopped".into());
            }
            if !outcome.gate.is_empty() {
                outcome.gate = vec!["blocked".into()];
            }
            json!({"build":std::env::var("KLOXY_CANDIDATE").unwrap_or_else(|_|"local".into()),
            "mode":"live","path":"builtin","tools":env!("CARGO_PKG_VERSION"),
            "profile":kxdocs::versions::digest(include_bytes!("../../../../../docs/reference/schema-norms.md")),
            "outcome":outcome,"initial":r.initial,"displayed":r.displayed,"final_revision":r.final_revision,
            "retrieved":null,"reviewed":false,"edits":null})
        })
        .collect();
    std::fs::write(a.out.join(format!("{file}.caller.json")), serde_json::to_vec_pretty(&caller).unwrap()).expect("save caller observations");
    let md_path = a.out.join(format!("{file}.md"));
    let _ = std::fs::write(&md_path, &md);
    let report = json!({ "blind_pairs":blind_pairs,"stand": a.label, "model": model, "repeat": a.repeat, "summary": summary, "cost_per_verified": summary.cost_per_verified(), "comparison": compared, "runs": data });
    let _ = std::fs::write(a.out.join(format!("{file}.json")), serde_json::to_string_pretty(&report).unwrap_or_default());
    println!("{md}");
    eprintln!("Report: {}\nTranscripts: {}", md_path.display(), a.work.display());
}
