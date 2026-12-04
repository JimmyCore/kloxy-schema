//! Server-Sent Events: zeilenweise lesen, Ereignisse zustellen.
//!
//! Bewusst klein: nur `event:` und `data:` zählen, Kommentarzeilen (`:`) und
//! andere Felder werden übergangen. Mehrere `data:`-Zeilen eines Ereignisses
//! werden mit `\n` verbunden. Eine Leerzeile schliesst ein Ereignis ab.

use super::{ErrorKind, LlmError};
use std::io::BufRead;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Event {
    /// Wert von `event:` (leer, wenn nicht angegeben)
    pub name: String,
    pub data: String,
}

/// Liest Ereignisse, bis der Strom endet oder `on_event` `Ok(false)` liefert.
/// Ein Ereignis ohne abschliessende Leerzeile am Stromende wird noch zugestellt.
pub(crate) fn read_events<R: BufRead>(mut r: R, on_event: &mut dyn FnMut(Event) -> Result<bool, LlmError>) -> Result<(), LlmError> {
    let mut name = String::new();
    let mut data: Vec<String> = Vec::new();
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let n = r.read_until(b'\n', &mut buf).map_err(|e| LlmError::new(ErrorKind::Network, 0, format!("Verbindung während der Antwort unterbrochen: {e}")))?;
        let eof = n == 0;
        let line = String::from_utf8_lossy(&buf);
        let line = line.trim_end_matches(['\n', '\r']);
        if eof || line.is_empty() {
            if !data.is_empty() {
                let ev = Event { name: std::mem::take(&mut name), data: data.join("\n") };
                data.clear();
                if !on_event(ev)? {
                    return Ok(());
                }
            } else {
                name.clear();
            }
            if eof {
                return Ok(());
            }
            continue;
        }
        if line.starts_with(':') {
            continue;
        }
        let (field, value) = match line.split_once(':') {
            Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
            None => (line, ""),
        };
        match field {
            "event" => name = value.to_string(),
            "data" => data.push(value.to_string()),
            _ => {}
        }
    }
}

#[cfg(test)]
pub(crate) fn events_of(text: &str) -> Vec<Event> {
    let mut out = Vec::new();
    read_events(std::io::Cursor::new(text.as_bytes()), &mut |e| {
        out.push(e);
        Ok(true)
    })
    .unwrap();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_comments_multiline_and_crlf() {
        let ev = events_of(": ping\r\nevent: a\r\ndata: {\"x\":1}\r\n\r\ndata:eins\ndata: zwei\n\n\nevent: leer\n\ndata: ende");
        assert_eq!(ev.len(), 3);
        assert_eq!((ev[0].name.as_str(), ev[0].data.as_str()), ("a", "{\"x\":1}"));
        assert_eq!((ev[1].name.as_str(), ev[1].data.as_str()), ("", "eins\nzwei"));
        // Ereignis ohne Leerzeile am Stromende, Name von „leer“ ohne Daten verworfen
        assert_eq!((ev[2].name.as_str(), ev[2].data.as_str()), ("", "ende"));
    }

    #[test]
    fn stops_when_asked() {
        let mut n = 0;
        read_events(std::io::Cursor::new(b"data: 1\n\ndata: 2\n\ndata: 3\n\n".as_slice()), &mut |_| {
            n += 1;
            Ok(n < 2)
        })
        .unwrap();
        assert_eq!(n, 2);
    }
}
