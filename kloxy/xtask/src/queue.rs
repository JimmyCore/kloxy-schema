//! One heavy job at a time on this machine: full checks and merges take a ticket in `.git/kloxy/queue/` and wait
//! until theirs is the oldest. Several deep checks at once take as long each as all of them in a row, so the first
//! one waits least in a queue. A ticket of a process that ended (killed, crashed) no longer counts.

use crate::util;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Set for child processes of a job that holds the turn, so a check run by `merge` does not queue behind itself.
pub const HELD: &str = "KLOXY_QUEUE_HELD";

/// The turn of this process; leaving the queue when dropped.
pub struct Turn(Option<PathBuf>);

impl Turn {
    /// Waits until no older job of a live process is in the queue.
    pub fn wait(what: &str) -> Result<Turn, String> {
        if std::env::var_os(HELD).is_some() {
            return Ok(Turn(None));
        }
        let dir = util::git_common_dir()?.join("kloxy").join("queue");
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let ticket = dir.join(ticket_name(std::process::id()));
        std::fs::write(&ticket, what).map_err(|e| format!("{}: {e}", ticket.display()))?;
        let turn = Turn(Some(ticket.clone()));
        let mut shown = String::new();
        loop {
            let ahead = ahead_of(&dir, &ticket);
            if ahead.is_empty() {
                return Ok(turn);
            }
            let line = format!("queue: {} ahead, running: {}", ahead.len(), ahead[0]);
            if line != shown {
                println!("{line}");
                shown = line;
            }
            std::thread::sleep(Duration::from_secs(5));
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        if let Some(t) = &self.0 {
            let _ = std::fs::remove_file(t);
        }
    }
}

/// `<millis>-<pid>`: names sort by the time the ticket was taken.
fn ticket_name(pid: u32) -> String {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    format!("{ms:015}-{pid}")
}

/// What the live tickets older than `mine` are waiting for, oldest first; tickets of ended processes are removed.
fn ahead_of(dir: &Path, mine: &Path) -> Vec<String> {
    let Some(mine) = mine.file_name().map(|n| n.to_string_lossy().to_string()) else { return Vec::new() };
    let mut older: Vec<(String, PathBuf)> =
        std::fs::read_dir(dir).map(|r| r.flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.path())).filter(|(n, _)| *n < mine).collect()).unwrap_or_default();
    older.sort();
    older
        .into_iter()
        .filter(|(name, path)| {
            let live = name.rsplit('-').next().and_then(|p| p.parse().ok()).is_some_and(alive);
            if !live {
                let _ = std::fs::remove_file(path);
            }
            live
        })
        .map(|(_, path)| std::fs::read_to_string(path).unwrap_or_default())
        .collect()
}

/// Whether a process with this id runs.
fn alive(pid: u32) -> bool {
    if cfg!(windows) {
        let filter = format!("PID eq {pid}");
        let out = std::process::Command::new("tasklist").args(["/FI", &filter, "/NH", "/FO", "CSV"]).output();
        out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(&format!("\"{pid}\"")))
    } else {
        std::process::Command::new("kill").args(["-0", &pid.to_string()]).status().is_ok_and(|s| s.success())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticket_waits_for_older_live_ones_and_drops_those_of_ended_processes() {
        let dir = std::env::temp_dir().join(format!("kloxy-queue-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut ended = std::process::Command::new("git").arg("--version").stdout(std::process::Stdio::null()).spawn().unwrap();
        let ended_pid = ended.id();
        ended.wait().unwrap();

        let me = std::process::id();
        std::fs::write(dir.join(format!("{:015}-{ended_pid}", 1)), "crashed").unwrap();
        std::fs::write(dir.join(format!("{:015}-{me}", 2)), "check a").unwrap();
        let mine = dir.join(format!("{:015}-{me}", 3));
        std::fs::write(&mine, "merge b").unwrap();
        std::fs::write(dir.join(format!("{:015}-{me}", 4)), "check c").unwrap();

        assert_eq!(ahead_of(&dir, &mine), vec!["check a".to_string()]);
        assert!(!dir.join(format!("{:015}-{ended_pid}", 1)).exists(), "the ticket of an ended process is removed");
        assert!(ahead_of(&dir, &dir.join(format!("{:015}-{me}", 2))).is_empty(), "the oldest live ticket runs");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
