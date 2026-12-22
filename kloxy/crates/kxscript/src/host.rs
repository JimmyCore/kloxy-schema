//! One disposable worker per script. The application retains the only tool dispatcher.
use super::{Failure, Limits, Outcome};
use serde_json::Value;
use std::sync::{atomic::AtomicBool, Arc};
#[cfg(windows)]
mod channel;
#[cfg(windows)]
mod check;

static INSTALLED: AtomicBool = AtomicBool::new(false);

pub fn installed() -> bool {
    INSTALLED.load(std::sync::atomic::Ordering::Acquire)
}

pub fn enter() {
    INSTALLED.store(true, std::sync::atomic::Ordering::Release);
    if std::env::args_os().nth(1).is_some_and(|a| a == "--kloxy-script-worker") {
        #[cfg(windows)]
        if crate::isolate::restricted() && channel::serve().is_ok() {
            std::process::exit(0);
        }
        std::process::exit(3);
    }
}

pub struct Request<'a> {
    pub modules: bool,
    pub body: &'a str,
    pub sdk: &'a str,
    pub bridge: &'a str,
    pub tools: &'a [&'a str],
    pub limits: &'a Limits,
    pub check_only: bool,
}

pub fn execute(request: Request<'_>, stop: Arc<AtomicBool>, call: impl FnMut(&str, Value) -> Result<Value, String>) -> Result<Outcome, Failure> {
    #[cfg(windows)]
    {
        channel::execute(request, stop, call, None)
    }
    #[cfg(not(windows))]
    {
        let _ = (request, stop, call);
        Err(Failure { message: "workerIsolationUnavailable".into(), line: None, calls: 0, log: vec![] })
    }
}

/// Library harnesses can run trusted fixtures without starting the application.
pub fn application(body: &str, sdk: &str, tools: &[&str], limits: &Limits, call: impl FnMut(&str, Value) -> Result<Value, String>) -> Result<Outcome, Failure> {
    if !installed() {
        return crate::run(body, tools, limits, call);
    }
    execute(Request { modules: false, body, sdk, bridge: "", tools, limits, check_only: false }, Arc::default(), call)
}

pub fn verify() -> Result<Value, Failure> {
    #[cfg(windows)]
    {
        channel::verify()
    }
    #[cfg(not(windows))]
    {
        Err(Failure { message: "workerIsolationUnavailable".into(), line: None, calls: 0, log: vec![] })
    }
}

/// Exercise communication and interruption through the installed process, without a project.
pub fn diagnostics() -> Result<Value, Failure> {
    let mut report = verify()?;
    let run = |cancel: bool, limit: usize| {
        let stop = Arc::<AtomicBool>::default();
        let limits = Limits { calls: limit, time: std::time::Duration::from_secs(15), ..Default::default() };
        let request = Request {
            modules: false,
            body: "kx.step(); try { kx.step(); } catch {} return 1;",
            sdk: "declare const kx: {step():number};",
            bridge: "",
            tools: &["step"],
            limits: &limits,
            check_only: false,
        };
        let mut count = 0;
        let result = execute(request, stop.clone(), |_, _| {
            count += 1;
            if count > 1 {
                return Err("revoked".into());
            }
            if cancel {
                stop.store(true, std::sync::atomic::Ordering::Release);
            }
            Ok(Value::from(count))
        });
        (count, result.err().map(|e| e.message))
    };
    let (n, err) = run(true, 2);
    report["cancelled"] = Value::Bool(n == 1 && err.as_deref() == Some("workerCancelled"));
    let (n, err) = run(false, 2);
    report["revoked"] = Value::Bool(n == 2 && err.as_deref() == Some("revoked"));
    let (n, err) = run(false, 1);
    report["bounded"] = Value::Bool(n == 1 && err.is_some());
    Ok(report)
}
