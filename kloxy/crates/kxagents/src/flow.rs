//! Course of a task: mode, cards, queue, cost limit.
//!
//! - **Mode**: Ask and Plan only read; drawing tools are refused with a reason. The tool list stays the same, the mode is
//!   part of every message's context. Auto accepts a proposal itself when the gate reports nothing new.
//! - **Cards** stop the agent loop until the user answers: a question (`ask_user`), a plan to approve (`make_plan`), the
//!   cost limit. Results of other tools of the same round wait in `held` and go back with the answer, so every tool call
//!   gets exactly one result.
//! - **Queue**: what the user sends while the agent works goes out afterwards, in order.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Ordered by what a task may do: a subtask works in the lower of its own mode and its lead's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Mode {
    /// nur lesen und antworten
    Ask,
    /// lesen, nachfragen, Plan zur Freigabe
    Plan,
    /// zeichnen als Vorschlag, der Nutzer übernimmt
    #[default]
    Approve,
    /// wie Approve, übernimmt selbst bei bestandenem Prüf-Tor
    Auto,
}

impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Mode::Ask => "fragen",
            Mode::Plan => "planen",
            Mode::Approve => "freigabe",
            Mode::Auto => "automatisch",
        }
    }

    pub fn from_key(k: &str) -> Option<Mode> {
        match k {
            "fragen" => Some(Mode::Ask),
            "planen" => Some(Mode::Plan),
            "freigabe" => Some(Mode::Approve),
            "automatisch" => Some(Mode::Auto),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Ask => "Fragen",
            Mode::Plan => "Planen",
            Mode::Approve => "Mit Freigabe",
            Mode::Auto => "Automatisch",
        }
    }

    /// darf Werkzeuge benutzen, die das Schema ändern
    pub fn draws(self) -> bool {
        matches!(self, Mode::Approve | Mode::Auto)
    }

    /// Zeile im Kontext jeder Nachricht an das Modell.
    pub fn context(self) -> &'static str {
        match self {
            Mode::Ask => "[Modus] Fragen: nur lesen und antworten. Ändere nichts am Schema; zeichnende Werkzeuge sind gesperrt.",
            Mode::Plan => {
                "[Modus] Planen: lies, frage bei Bedarf mit ask_user nach und schreibe den Plan mit make_plan (je Schritt das Blatt). Zeichne nicht: der Plan geht erst zur Freigabe an den Nutzer."
            }
            Mode::Approve => "[Modus] Mit Freigabe: zeichne als Vorschlag, der Nutzer übernimmt ihn.",
            Mode::Auto => "[Modus] Automatisch: zeichne als Vorschlag; besteht er das Prüf-Tor, wird er ohne Rückfrage übernommen. Prüfe darum sorgfältig.",
        }
    }
}

/// Was den Auftrag anhält, bis der Nutzer entscheidet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Card {
    /// Rückfrage des Agenten (`ask_user`); `id` = der Werkzeugaufruf, auf den die Antwort das Ergebnis ist
    Question { id: String, question: String, options: Vec<String>, multi: bool },
    /// Plan zur Freigabe (`make_plan`); die Schritte stehen im Plan der Sitzung
    Plan { id: String },
    /// Kostengrenze erreicht; `day` = die Tagesgrenze über alle Aufträge, sonst die des Auftrags
    Budget {
        limit: f64,
        #[serde(default)]
        day: bool,
    },
    /// wartet auf Unteraufträge (`run_agents`, K3); `id` = der Werkzeugaufruf, auf den ihre Berichte das Ergebnis sind
    Children { id: String, children: Vec<u64> },
    /// wartet auf Schreibrecht: ein Vorschlag eines anderen Auftrags ist offen. `calls` = die noch nicht ausgeführten
    /// Werkzeugaufrufe dieser Antwort (Id, Name, Eingabe), sie laufen, sobald der Vorschlag übernommen oder verworfen ist
    Lock { calls: Vec<(String, String, Value)>, owner: String },
}

impl Card {
    /// Kurzwort für die Liste („Braucht dich“).
    pub fn need(&self) -> &'static str {
        match self {
            Card::Question { .. } => "Rückfrage",
            Card::Plan { .. } => "Plan zur Freigabe",
            Card::Budget { day: true, .. } => "Tagesgrenze",
            Card::Budget { .. } => "Kostengrenze",
            Card::Children { .. } => "wartet auf Unteraufträge",
            Card::Lock { .. } => "wartet auf Schreibrecht",
        }
    }
}

/// Eingabe von `ask_user`.
#[derive(Deserialize, schemars::JsonSchema)]
pub struct AskUser {
    /// die Frage, kurz und gezielt
    pub question: String,
    /// mögliche Antworten, z. B. ['1~', '3~']
    #[serde(default)]
    #[schemars(length(max = 6))]
    pub options: Vec<String>,
    /// mehrere Antworten erlaubt
    #[serde(default)]
    pub multi: bool,
}

/// Rückfrage aus der Eingabe von `ask_user`.
pub fn parse_question(id: &str, input: &Value) -> Result<Card, String> {
    let a: AskUser = kxsdk::api::tools::registry::read_args(input)?;
    let q = Some(a.question.trim()).filter(|t| !t.is_empty()).ok_or("Parameter 'question' fehlt")?;
    let options: Vec<String> = a.options.iter().map(|o| o.trim().chars().take(60).collect::<String>()).filter(|o| !o.is_empty()).take(6).collect();
    Ok(Card::Question { id: id.to_string(), question: q.chars().take(500).collect(), options, multi: a.multi })
}

/// Antwort des Nutzers auf eine Karte.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum Answer {
    /// Rückfrage beantworten (Knopf oder eigener Text)
    Reply { text: String },
    /// Plan ausführen
    Run,
    /// Plan ändern lassen
    Change { text: String },
    /// Plan verwerfen
    Discard,
    /// Kostengrenze anheben und weiterarbeiten
    Continue,
    /// an der Kostengrenze anhalten
    Stop,
}

/// Neue Grenze nach „Weiter“: verdoppeln, bis sie über den Kosten liegt (ohne Grenze bleibt es ohne).
pub fn raised(limit: f64, cost: f64) -> f64 {
    if limit <= 0.0 {
        return 0.0;
    }
    let mut l = limit;
    while l <= cost {
        l *= 2.0;
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn questions_are_read_and_limited() {
        let c = parse_question("t1", &json!({"question": " 1~ oder 3~? ", "options": ["1~", " 3~ ", ""]})).unwrap();
        assert_eq!(c, Card::Question { id: "t1".into(), question: "1~ oder 3~?".into(), options: vec!["1~".into(), "3~".into()], multi: false });
        assert!(parse_question("t", &json!({"question": "  "})).is_err());
        assert_eq!(parse_question("t", &json!({"question": "?", "options": [4]})).unwrap_err(), "Falscher Wert (integer `4`), erwartet ein Text");
        assert_eq!(c.need(), "Rückfrage");
    }

    #[test]
    fn the_limit_doubles_until_it_is_above_the_cost() {
        assert_eq!(raised(2.0, 2.1), 4.0);
        assert_eq!(raised(2.0, 9.0), 16.0);
        assert_eq!(raised(0.0, 9.0), 0.0);
    }

    #[test]
    fn modes_round_trip() {
        for m in [Mode::Ask, Mode::Plan, Mode::Approve, Mode::Auto] {
            assert_eq!(Mode::from_key(m.key()), Some(m));
        }
        assert!(!Mode::Plan.draws() && Mode::Auto.draws());
    }
}
