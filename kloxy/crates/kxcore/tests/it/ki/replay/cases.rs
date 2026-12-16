//! The recorded runs. Each faulty run stands next to a valid counterpart of the same request.

use super::{Actor, Expect, Fixture, Step, Verdict};
use kxmodel::{Placement, Sheet};
use serde_json::json;

pub fn all() -> Vec<Fixture> {
    vec![
        Fixture { id: "delegated-texts", prompt: "Schreib auf Blatt 102 einen Hinweis, und lass deinen Zeichner einen zweiten setzen.", page: 102, run: delegated_texts },
        Fixture { id: "delegated-short-circuit", prompt: "Lass deinen Zeichner auf Blatt 102 den Schutzschalter überbrücken.", page: 102, run: delegated_short_circuit },
        Fixture { id: "delegated-script", prompt: "Lass deinen Zeichner die Klemmen ab 500 nummerieren und einen Vermerk setzen.", page: 102, run: delegated_script },
    ]
}

/// Lead and subtask each add a text, the user places a note in between: valid.
fn delegated_texts(_: &Sheet) -> (Vec<Step>, Expect) {
    let steps = vec![
        Step::Call { by: Actor::Lead, tool: "add_text", input: json!({"x": 600, "y": 300, "text": "Hinweis des Leiters"}) },
        Step::UserNote("Notiz des Nutzers"),
        Step::Call { by: Actor::Child(0), tool: "add_text", input: json!({"x": 200, "y": 300, "text": "Hinweis des Zeichners"}) },
    ];
    (steps, Expect { texts: vec!["Hinweis des Leiters", "Hinweis des Zeichners"], new_objects: 2, verdict: Verdict::Passes })
}

/// The faulty counterpart: after the lead's text the subtask bridges a breaker; its short circuit blocks the lead's
/// proposal.
fn delegated_short_circuit(sheet: &Sheet) -> (Vec<Step>, Expect) {
    let (dev, a, b) = open_pole(sheet);
    let steps = vec![
        Step::Call { by: Actor::Lead, tool: "add_text", input: json!({"x": 600, "y": 300, "text": "Hinweis des Leiters"}) },
        Step::UserNote("Notiz des Nutzers"),
        Step::Call { by: Actor::Child(0), tool: "draw_wire", input: json!({"points": [a, b]}) },
    ];
    (steps, Expect { texts: vec!["Hinweis des Leiters"], new_objects: 2, verdict: Verdict::Blocks(format!("Kurzschluss: {} ", dev.tag())) })
}

/// A subtask's script runs a command and adds a text: one change of the proposal, valid.
fn delegated_script(_: &Sheet) -> (Vec<Step>, Expect) {
    let code = "kx.run_command({ id: \"term.number\", all: true, start: 500 });\nkx.add_text({ x: 200, y: 300, text: \"Klemmen ab 500\" });";
    let steps = vec![Step::UserNote("Notiz des Nutzers"), Step::Call { by: Actor::Child(0), tool: "run_script", input: json!({ "code": code }) }];
    (steps, Expect { texts: vec!["Klemmen ab 500"], new_objects: 1, verdict: Verdict::Passes })
}

/// A device with poles 1 and 2 one above the other and the two pins.
fn open_pole(sheet: &Sheet) -> (Placement, kxmodel::P, kxmodel::P) {
    let pin = |d: &Placement, n: &str| d.pins.iter().find(|p| p.name == n).map(|p| p.at);
    sheet
        .devices
        .iter()
        .filter(|d| !d.tag().is_empty())
        .find_map(|d| pin(d, "1").zip(pin(d, "2")).filter(|(a, b)| (a[0] - b[0]).abs() < 0.01).map(|(a, b)| (d.clone(), a, b)))
        .expect("a device with poles 1-2 on the sheet")
}
