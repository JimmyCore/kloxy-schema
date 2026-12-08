//! Skripte der KI (Etappe E4, `docs/kloxy-engine-plan.md` 3.5): Ein Agent schreibt ein kurzes TypeScript-Skript gegen
//! die Werkzeuge, statt jedes einzeln über das Modell aufzurufen; Schleifen über Blätter, Bedingungen und
//! Zwischenergebnisse laufen im Skript. Hier fallen die Typen weg (oxc), und QuickJS führt es aus.
//!
//! Das Skript sieht nur die Werkzeuge (`kx.<name>(args)`), `console.log` und die Sprache: keine Dateien, kein Netz.
//! Grenzen für Zeit, Speicher und Zahl der Aufrufe. Fehler nennen die Zeile, wie der Agent das Skript geschrieben hat.
//!
//! Die Kiste kennt keine andere des Programms: Wer sie nutzt, nennt die Werkzeuge und gibt eine Funktion, die eines
//! ausführt. QuickJS läuft in einem eigenen Thread; jeder Aufruf geht über einen Kanal an den aufrufenden Thread
//! zurück, der den Arbeitsbereich hält. Was ein Skript ändert, ist Sache des Aufrufers (Transaktion, Vorschlag).

mod dts;
mod strip;

pub use dts::{dts, ToolDoc};

use serde_json::Value;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Grenzen eines Skripts.
#[derive(Clone, Debug)]
pub struct Limits {
    /// ganze Laufzeit (die Werkzeuge eingerechnet)
    pub time: Duration,
    /// Speicher des Skripts in Byte
    pub memory: usize,
    /// Aufrufe von Werkzeugen
    pub calls: usize,
    /// Zeilen von `console.log`
    pub log_lines: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { time: Duration::from_secs(120), memory: 64 << 20, calls: 400, log_lines: 200 }
    }
}

/// Ein Skript lief durch.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// was das Skript mit `return` zurückgab (`null` ohne)
    pub value: Value,
    pub log: Vec<String>,
    pub calls: usize,
}

/// Ein Skript brach ab.
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub message: String,
    /// Zeile im Skript (ab 1)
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

/// Vom Skript-Thread an den Aufrufer.
enum Msg {
    Call(String, String),
    Done(Result<(Value, Vec<String>), Thrown>),
}

/// Ein Abbruch im Skript-Thread: Meldung, Stelle im JavaScript (Zeile, Spalte), Ausgaben bis dahin.
struct Thrown {
    message: String,
    at: Option<(u32, u32)>,
    log: Vec<String>,
}

/// Dateiname des Skripts in QuickJS: an ihm erkennt man im Stapel die Zeilen des Skripts.
const FILE: &str = "skript";

/// Was jedes Skript vorfindet: `kx` mit einer Funktion je Werkzeug und `console.log`. `__call` und `__TOOLS` setzt
/// [`run`]; ein Werkzeug antwortet mit `{"ok": …}` oder `{"err": "…"}`.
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

/// Führt `code` (TypeScript oder JavaScript, Ergebnis mit `return`) aus. `tools` sind die Namen, die als
/// `kx.<name>(args)` erscheinen; `call(name, args)` führt eines aus und gibt sein Ergebnis oder seine Meldung.
pub fn run(code: &str, tools: &[&str], limits: &Limits, mut call: impl FnMut(&str, Value) -> Result<Value, String>) -> Result<Outcome, Failure> {
    // als Funktion, damit `return` geht; der Rahmen steht auf Zeile 1, die Zeilen des Skripts bleiben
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
            let r = engine(code, &names, &lim, to_host.clone(), from_host);
            let _ = to_host.send(Msg::Done(r));
        });
        for m in from_js.iter() {
            match m {
                Msg::Call(name, args) => {
                    calls += 1;
                    let r = if calls > limits.calls {
                        Err(format!("mehr als {} Aufrufe in einem Skript; fasse zusammen (ein Aufruf kann mehrere Dinge tun)", limits.calls))
                    } else {
                        match serde_json::from_str(&args) {
                            Ok(v) => call(&name, v).map(|v| v.to_string()),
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
        Some(Ok((value, log))) => Ok(Outcome { value, log, calls }),
        Some(Err(t)) => Err(Failure { message: t.message, line: t.at.and_then(|(l, c)| js.line_of(l, c)), log: t.log, calls }),
        None => Err(Failure { message: "Das Skript endete ohne Ergebnis.".into(), line: None, log: vec![], calls }),
    }
}

/// QuickJS: Vorspann, dann das Skript. Läuft im eigenen Thread.
fn engine(code: &str, tools: &str, limits: &Limits, to_host: mpsc::Sender<Msg>, from_host: mpsc::Receiver<Result<String, String>>) -> Result<(Value, Vec<String>), Thrown> {
    use rquickjs::context::EvalOptions;
    use rquickjs::{Context, Ctx, Function, Runtime};
    let fail = |message: String| Thrown { message, at: None, log: vec![] };
    let rt = Runtime::new().map_err(|e| fail(e.to_string()))?;
    rt.set_memory_limit(limits.memory);
    rt.set_max_stack_size(1 << 20);
    let start = Instant::now();
    let time = limits.time;
    rt.set_interrupt_handler(Some(Box::new(move || start.elapsed() > time)));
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

/// Erste Stelle des Skripts im Stapel: `… (skript:3:5)`.
fn position(stack: &str) -> Option<(u32, u32)> {
    let at = stack.find(&format!("{FILE}:"))? + FILE.len() + 1;
    let mut nums = stack[at..].split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty());
    Some((nums.next()?.parse().ok()?, nums.next()?.parse().ok()?))
}

#[cfg(test)]
mod tests;
