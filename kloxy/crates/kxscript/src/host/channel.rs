//! Length-prefixed messages. Neither process accepts paths or serialized authority.
use super::*;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::sync::{atomic::Ordering, mpsc};
use std::time::{Duration, Instant};

const LIMIT: usize = 8 << 20;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    probe: Option<(String, u16)>,
    modules: bool,
    body: String,
    sdk: String,
    bridge: String,
    tools: Vec<String>,
    limits: Limits,
    check_only: bool,
}
#[derive(Serialize, Deserialize)]
enum Message {
    Call(String, Value),
    Done(Result<Outcome, Failure>),
}

struct Bounded<'a> {
    bytes: &'a mut Vec<u8>,
    limit: usize,
}
impl Write for Bounded<'_> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if data.len() > self.limit - self.bytes.len() {
            return Err(std::io::ErrorKind::FileTooLarge.into());
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// Charge each payload before writing even its header. The two peers share one byte budget.
fn send(out: &mut impl Write, value: &impl Serialize, left: &mut usize) -> Result<(), ()> {
    let mut bytes = Vec::new();
    serde_json::to_writer(Bounded { bytes: &mut bytes, limit: *left }, value).map_err(|_| ())?;
    *left = left.checked_sub(bytes.len()).ok_or(())?;
    out.write_all(&(bytes.len() as u32).to_le_bytes()).and_then(|()| out.write_all(&bytes)).and_then(|()| out.flush()).map_err(|_| ())
}
fn receive<T: serde::de::DeserializeOwned>(input: &mut impl Read, left: &mut usize) -> Result<T, ()> {
    let mut size = [0; 4];
    input.read_exact(&mut size).map_err(|_| ())?;
    let len = u32::from_le_bytes(size) as usize;
    *left = left.checked_sub(len).ok_or(())?;
    let mut bytes = vec![0; len];
    input.read_exact(&mut bytes).map_err(|_| ())?;
    serde_json::from_slice(&bytes).map_err(|_| ())
}
fn failure(message: &str) -> Failure {
    Failure { message: message.into(), calls: 0, line: None, log: vec![] }
}

pub(super) fn serve() -> Result<(), ()> {
    let mut input = std::io::stdin().lock();
    let mut out = std::io::stdout().lock();
    let mut left = LIMIT;
    let start: Start = receive(&mut input, &mut left)?;
    if let Some((file, port)) = start.probe {
        let read = std::fs::File::open(&file).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
        let write = std::fs::OpenOptions::new().write(true).open(&file).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
        let network = crate::isolate::network_denied(port);
        let child = std::process::Command::new(std::env::current_exe().map_err(|_| ())?).arg("--kloxy-script-worker").stdin(std::process::Stdio::null()).output().is_err();
        let value = serde_json::json!({"readDenied":read,"writeDenied":write,"loopbackDenied":network,"childDenied":child});
        send(&mut out, &Message::Done(Ok(Outcome { calls: 0, log: vec![], value })), &mut left)?;
        return Ok(());
    }
    let result = super::check::strict(&start.body, &start.sdk, start.modules).map_err(|e| failure(&e)).and_then(|checked| {
        if start.check_only {
            return Ok(Outcome { calls: 0, log: vec![], value: checked.history });
        }
        let body = checked.code.unwrap_or(start.body);
        let code = if start.bridge.is_empty() { body } else { format!("{}\nreturn ((kx)=>{{\n{}\n}})(api(globalThis.kx));", start.bridge, body) };
        let names = start.tools.iter().map(String::as_str).collect::<Vec<_>>();
        crate::run(&code, &names, &start.limits, |name, args| {
            send(&mut out, &Message::Call(name.to_owned(), args), &mut left).map_err(|_| "workerOutputLimit")?;
            receive(&mut input, &mut left).map_err(|_| "workerResponseLimit")?
        })
        .map(|mut outcome| {
            if start.modules {
                outcome.value = checked.history;
            }
            outcome
        })
    });
    send(&mut out, &Message::Done(result), &mut left)?;
    Ok(())
}

pub(super) fn verify() -> Result<Value, Failure> {
    let fail = |_| failure("workerProbeFailed");
    let socket = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(fail)?;
    let path = std::env::temp_dir().join(format!("kloxy-isolation-{}.tmp", std::process::id()));
    let file = std::fs::File::create_new(&path).map_err(fail)?;
    drop(file);
    let limits = Limits { time: Duration::from_secs(10), ..Default::default() };
    let request = Request { modules: false, body: "", sdk: "", bridge: "", tools: &[], limits: &limits, check_only: true };
    let result = execute(request, Arc::default(), |_, _| Err("denied".into()), Some((path.to_string_lossy().into_owned(), socket.local_addr().map_err(fail)?.port())));
    std::fs::remove_file(path).map_err(fail)?;
    result.map(|r| r.value)
}

pub(super) fn execute(r: Request<'_>, stop: Arc<AtomicBool>, mut call: impl FnMut(&str, Value) -> Result<Value, String>, probe: Option<(String, u16)>) -> Result<Outcome, Failure> {
    let start = Instant::now();
    let abort = || failure("workerCancelled");
    let expired = || stop.load(Ordering::Acquire) || start.elapsed() >= r.limits.time;
    if expired() {
        return Err(abort());
    }
    if r.body.len() > 65536 {
        return Err(failure("inputLimit"));
    }
    let crate::isolate::Child { mut input, mut output, job, process } = crate::isolate::launch().map_err(|_| failure("workerIsolationUnavailable"))?;
    let timeout = r.limits.time;
    std::thread::scope(|scope| {
        let (finished, watch) = mpsc::channel::<()>();
        let signal = stop.clone();
        scope.spawn(move || {
            while !signal.load(Ordering::Acquire) && start.elapsed() < timeout {
                if !matches!(watch.recv_timeout(Duration::from_millis(25)), Err(mpsc::RecvTimeoutError::Timeout)) {
                    break;
                }
            }
            drop(job);
        });
        let io = |_| if expired() { abort() } else { failure("workerProtocol") };
        let mut left = LIMIT;
        let mut calls = 0;
        send(
            &mut input,
            &Start {
                probe,
                modules: r.modules,
                body: r.body.into(),
                sdk: r.sdk.into(),
                bridge: r.bridge.into(),
                tools: r.tools.iter().map(|s| s.to_string()).collect(),
                limits: r.limits.clone(),
                check_only: r.check_only,
            },
            &mut left,
        )
        .map_err(io)?;
        loop {
            let message: Message = receive(&mut output, &mut left).map_err(io)?;
            if expired() {
                return Err(abort());
            }
            match message {
                Message::Call(name, args) => {
                    calls += 1;
                    if r.check_only || calls > r.limits.calls || !r.tools.contains(&name.as_str()) {
                        return Err(failure("workerScope"));
                    }
                    let value = call(&name, args).map_err(|e| failure(&e))?;
                    if expired() {
                        return Err(abort());
                    }
                    send(&mut input, &Ok::<_, String>(value), &mut left).map_err(|()| if expired() { abort() } else { failure("workerOutputLimit") })?;
                }
                Message::Done(result) => {
                    let done = crate::isolate::completed(&process);
                    drop(finished);
                    if !done || expired() || result.as_ref().is_ok_and(|v| v.calls != calls) {
                        return Err(io(()));
                    }
                    return result;
                }
            }
        }
    })
}

#[test]
fn messages_charge_both_directions_before_transfer() {
    let mut wire = Vec::new();
    let mut left = 8;
    send(&mut wire, &"abc", &mut left).unwrap();
    let mut reader = wire.as_slice();
    let mut peer = 8;
    assert_eq!(receive::<String>(&mut reader, &mut peer).unwrap(), "abc");
    assert_eq!(left, peer);
    assert_eq!(peer, 3);
    let mut response = Vec::new();
    assert!(send(&mut response, &"ab", &mut peer).is_err());
    assert!(response.is_empty());
    send(&mut response, &"a", &mut peer).unwrap();
    assert_eq!(receive::<String>(&mut response.as_slice(), &mut left).unwrap(), "a");
    assert_eq!((left, peer), (0, 0));
}
