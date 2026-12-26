//! QuickJS runs stripped TypeScript on a worker thread. Only the calling thread owns
//! the workspace, checks dispatch and rolls back a failed transaction.

mod dts;
pub mod host;
#[cfg(windows)]
mod isolate;
mod strip;

pub use dts::{closed_type, dts, ToolDoc};

use serde_json::Value;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Per-script resource limits.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Limits {
    /// Wall time including tools.
    pub time: Duration,
    /// Script memory in bytes.
    pub memory: usize,
    /// Tool calls.
    pub calls: usize,
    /// Console lines.
    pub log_lines: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { time: Duration::from_secs(120), memory: 64 << 20, calls: 400, log_lines: 200 }
    }
}

/// Successful completion.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Outcome {
    /// The script return value, null by default.
    pub value: Value,
    pub log: Vec<String>,
    pub calls: usize,
}

const LIMIT_REACHED: &str = "Skript abgebrochen oder Grenze erreicht.";

/// Script failure.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Failure {
    pub message: String,
    /// One-based script line.
    pub line: Option<u32>,
    pub log: Vec<String>,
    pub calls: usize,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(l) => write!(f, "Zeile {l}: {}", self.message),
            None => write!(f, "{}", self.message),
        }
    }
}

/// Message to the host thread.
enum Msg {
    Call(String, String),
    Done(Result<(Value, Vec<String>), Thrown>),
}

/// Worker failure with generated source position.
struct Thrown {
    message: String,
    at: Option<(u32, u32)>,
    log: Vec<String>,
}

/// Match only frames of the user script.
const FILE: &str = "skript";

/// Bind host tools before evaluating user code.
const PRELUDE: &str = r#"
(() => {
  const log = [];
  const max = globalThis.__MAXLOG;
  const text = (x) => (typeof x === "string" ? x : JSON.stringify(x));
  const put = (...a) => { if (log.length < max) log.push(a.map(text).join(" ")); else if (log.length === max) log.push("… (weitere Ausgaben abgeschnitten)"); };
  globalThis.console = Object.freeze({ log: put, info: put, warn: put, error: put });
  globalThis.__log = log;
  const call = globalThis.__call;
  const kx = {};
  for (const name of JSON.parse(globalThis.__TOOLS)) {
    kx[name] = (args) => {
      const r = JSON.parse(call(name, JSON.stringify(args === undefined ? {} : args)));
      if ("err" in r) throw new Error(name + ": " + r.err);
      return r.ok;
    };
  }
  globalThis.kx = Object.freeze(kx);
  delete globalThis.__call;
  delete globalThis.__TOOLS;
  delete globalThis.__MAXLOG;
})();
"#;

/// Run a script against the supplied tools.
pub fn run(code: &str, tools: &[&str], limits: &Limits, call: impl FnMut(&str, Value) -> Result<Value, String>) -> Result<Outcome, Failure> {
    run_until(code, tools, limits, std::sync::Arc::default(), call)
}

/// A cancelled or exhausted job cannot commit even if JavaScript caught the error.
pub fn run_until(
    code: &str,
    tools: &[&str],
    limits: &Limits,
    cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
    mut call: impl FnMut(&str, Value) -> Result<Value, String>,
) -> Result<Outcome, Failure> {
    let start = Instant::now();
    let stopped = || cancelled.load(std::sync::atomic::Ordering::Relaxed) || start.elapsed() >= limits.time;
    let abort = |message: &str, calls| Failure { message: message.into(), calls, line: None, log: vec![] };
    if stopped() || code.len() > limits.memory.min(1 << 20) {
        return Err(abort("Skript abgebrochen oder zu gross.", 0));
    }
    let mut exhausted = false;
    let mut remaining = limits.memory.min(8 << 20);
    let interrupt = cancelled.clone();
    // Keep the wrapper on the first line for source locations.
    let wrapped = format!("(() => {{{code}\n}})()");
    let js = strip::strip(&wrapped).map_err(|(message, line)| Failure { message, line, log: vec![], calls: 0 })?;
    let names = serde_json::to_string(tools).expect("Namen sind Text");
    let (to_host, from_js) = mpsc::channel::<Msg>();
    let (to_js, from_host) = mpsc::channel::<Result<String, String>>();
    let mut calls = 0usize;
    let mut done: Option<Result<(Value, Vec<String>), Thrown>> = None;
    std::thread::scope(|sc| {
        let (code, lim) = (js.code.as_str(), limits.clone());
        sc.spawn(move || {
            let r = engine(code, &names, &lim, to_host.clone(), from_host, interrupt);
            let _ = to_host.send(Msg::Done(r));
        });
        for m in from_js.iter() {
            match m {
                Msg::Call(name, args) => {
                    calls += 1;
                    let r = if exhausted || stopped() || !tools.contains(&name.as_str()) || args.len() > remaining {
                        exhausted = true;
                        Err(LIMIT_REACHED.into())
                    } else if calls > limits.calls {
                        Err(format!("mehr als {} Aufrufe in einem Skript; fasse zusammen (ein Aufruf kann mehrere Dinge tun)", limits.calls))
                    } else {
                        match serde_json::from_str(&args) {
                            Ok(v) => {
                                remaining -= args.len();
                                let response = call(&name, v).map(|v| v.to_string());
                                let bytes = match &response {
                                    Ok(text) | Err(text) => text.len(),
                                };
                                if bytes > remaining {
                                    exhausted = true;
                                    Err("Datenlimit des Skripts erreicht.".into())
                                } else {
                                    remaining -= bytes;
                                    response
                                }
                            }
                            Err(e) => Err(format!("Argumente sind kein JSON: {e}")),
                        }
                    };
                    let _ = to_js.send(r);
                }
                Msg::Done(r) => {
                    done = Some(r);
                    break;
                }
            }
        }
    });
    match done {
        Some(Ok((value, log))) => {
            if stopped() || exhausted || calls > limits.calls || value.to_string().len().saturating_add(log.iter().map(String::len).sum::<usize>()) > remaining {
                Err(abort(LIMIT_REACHED, calls))
            } else {
                Ok(Outcome { value, log, calls })
            }
        }
        Some(Err(t)) => Err(Failure { message: t.message, line: t.at.and_then(|(l, c)| js.line_of(l, c)), log: t.log, calls }),
        None => Err(Failure { message: "Das Skript endete ohne Ergebnis.".into(), line: None, log: vec![], calls }),
    }
}

/// Run the prelude and the script on the worker thread.
fn engine(
    code: &str,
    tools: &str,
    limits: &Limits,
    to_host: mpsc::Sender<Msg>,
    from_host: mpsc::Receiver<Result<String, String>>,
    cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<(Value, Vec<String>), Thrown> {
    use rquickjs::context::EvalOptions;
    use rquickjs::{Context, Ctx, Function, Runtime};
    let fail = |message: String| Thrown { message, at: None, log: vec![] };
    let rt = Runtime::new().map_err(|e| fail(e.to_string()))?;
    rt.set_memory_limit(limits.memory);
    rt.set_max_stack_size(1 << 20);
    let start = Instant::now();
    let time = limits.time;
    rt.set_interrupt_handler(Some(Box::new(move || cancelled.load(std::sync::atomic::Ordering::Relaxed) || start.elapsed() > time)));
    let ctx = Context::full(&rt).map_err(|e| fail(e.to_string()))?;
    let (memory, secs) = (limits.memory, limits.time.as_secs());
    ctx.with(|ctx: Ctx| {
        let host = Function::new(ctx.clone(), move |name: String, args: String| -> String {
            if to_host.send(Msg::Call(name, args)).is_err() {
                return r#"{"err":"Das Programm wartet nicht mehr auf das Skript."}"#.into();
            }
            match from_host.recv() {
                Ok(Ok(v)) => format!("{{\"ok\":{v}}}"),
                Ok(Err(e)) => serde_json::json!({ "err": e }).to_string(),
                Err(_) => r#"{"err":"Das Programm wartet nicht mehr auf das Skript."}"#.into(),
            }
        })
        .map_err(|e| fail(e.to_string()))?;
        let g = ctx.globals();
        g.set("__call", host).map_err(|e| fail(e.to_string()))?;
        g.set("__TOOLS", tools).map_err(|e| fail(e.to_string()))?;
        g.set("__MAXLOG", limits.log_lines.min(i32::MAX as usize) as i32).map_err(|e| fail(e.to_string()))?;
        ctx.eval::<(), _>(PRELUDE).map_err(|e| fail(format!("Vorspann: {e}")))?;
        let log = |ctx: &Ctx| ctx.globals().get::<_, Vec<String>>("__log").unwrap_or_default();
        let mut opts = EvalOptions::default();
        opts.strict = false;
        opts.filename = Some(FILE.into());
        match ctx.eval_with_options::<rquickjs::Value, _>(code, opts) {
            Ok(v) => {
                let value = match ctx.json_stringify(v) {
                    Ok(Some(s)) => serde_json::from_str(&s.to_string().unwrap_or_default()).unwrap_or(Value::Null),
                    Ok(None) => Value::Null,
                    Err(e) => return Err(Thrown { message: format!("Das Ergebnis lässt sich nicht als JSON ausgeben: {e}"), at: None, log: log(&ctx) }),
                };
                Ok((value, log(&ctx)))
            }
            Err(e) => {
                let (message, stack) = match e {
                    rquickjs::Error::Exception => {
                        let thrown = ctx.catch();
                        match thrown.as_exception() {
                            Some(x) => (x.message().unwrap_or_default(), x.stack().unwrap_or_default()),
                            None => (ctx.json_stringify(thrown).ok().flatten().and_then(|s| s.to_string().ok()).unwrap_or_else(|| "Ausnahme".into()), String::new()),
                        }
                    }
                    other => (other.to_string(), String::new()),
                };
                let message = match message.as_str() {
                    "interrupted" => format!("Zeitgrenze von {secs} s überschritten (Endlosschleife?)"),
                    "out of memory" => format!("Speichergrenze von {} MB überschritten", memory >> 20),
                    _ => message,
                };
                Err(Thrown { message, at: position(&stack), log: log(&ctx) })
            }
        }
    })
}

/// First user frame on the stack.
fn position(stack: &str) -> Option<(u32, u32)> {
    let at = stack.find(&format!("{FILE}:"))? + FILE.len() + 1;
    let mut nums = stack[at..].split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty());
    Some((nums.next()?.parse().ok()?, nums.next()?.parse().ok()?))
}

#[cfg(test)]
mod tests;
