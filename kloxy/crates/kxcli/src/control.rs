//! One bounded decision on the launching process's private pipe.
use super::Response;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    io::{BufRead, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};

type Error = (u8, &'static str);
pub(super) const CANCELLED: Error = (6, "cancelled");

#[derive(Deserialize)]
#[serde(deny_unknown_fields, tag = "action", rename_all = "camelCase")]
enum Decision {
    Apply {
        #[serde(rename = "previewId")]
        preview_id: String,
    },
    Discard,
}

fn read(input: impl BufRead) -> Result<String, Error> {
    let mut line = Vec::new();
    input.take(1025).read_until(b'\n', &mut line).map_err(|_| CANCELLED)?;
    if line.len() > 1024 {
        return Err((6, "inputLimit"));
    }
    if line.last() != Some(&b'\n') {
        return Err(CANCELLED);
    }
    match serde_json::from_slice(&line).map_err(|_| (2, "invalidDecision"))? {
        Decision::Discard => Err(CANCELLED),
        Decision::Apply { preview_id } => Ok(preview_id),
    }
}

pub(super) struct Control {
    pub stop: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    reply: mpsc::Receiver<Result<String, Error>>,
}

impl Control {
    pub fn confirm(&self, preview: &Value, id: &str) -> Result<(), Error> {
        let mut out = std::io::stdout().lock();
        self.ready.store(true, Ordering::Release);
        writeln!(out, "{}", json!({"status":"awaitingApproval","previewId":id,"preview":preview})).and_then(|_| out.flush()).map_err(|_| CANCELLED)?;
        let expected = self.reply.recv_timeout(Duration::from_secs(300)).map_err(|_| CANCELLED)??;
        if expected != id {
            return Err((4, "stalePreview"));
        }
        Ok(())
    }
}

pub(super) fn run(file: &str, job: Option<&str>) -> Response {
    let (tx, reply) = mpsc::channel();
    let control = Control { stop: Arc::default(), ready: Arc::default(), reply };
    let stop = control.stop.clone();
    let ready = control.ready.clone();
    std::thread::Builder::new()
        .spawn(move || {
            let decision = read(std::io::stdin().lock()).and_then(|id| if ready.load(Ordering::Acquire) { Ok(id) } else { Err((4, "earlyDecision")) });
            let cancelled = decision.is_err();
            let _ = tx.send(decision);
            if cancelled {
                stop.store(true, Ordering::Release)
            }
        })
        .map_err(|_| (3, "controlUnavailable"))?;
    let result = super::manifest::dispatch(file, job, Some(true), None, Some(&control));
    if result.is_err() && control.stop.load(Ordering::Acquire) {
        if let Ok(Err(reason)) = control.reply.try_recv() {
            return Err(reason);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_complete_bounded_decision_can_approve() {
        assert_eq!(read(b"{\"action\":\"discard\"}\n".as_slice()), Err(CANCELLED));
        assert_eq!(read(b"{\"action\":\"apply\",\"previewId\":\"abc\"}".as_slice()), Err(CANCELLED));
        assert_eq!(read(b"{\"action\":\"apply\",\"previewId\":\"abc\",\"job\":1}\n".as_slice()), Err((2, "invalidDecision")));
        assert_eq!(read(&[b'x'; 1025][..]), Err((6, "inputLimit")));
        assert_eq!(read(b"{\"action\":\"apply\",\"previewId\":\"abc\"}\r\n".as_slice()).unwrap(), "abc");
    }
}
