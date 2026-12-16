//! The recorded runs. Each faulty run stands next to a valid counterpart of the same request.

use super::{Actor, Company, Expect, Fixture, Step, Verdict};
use kxcore::ai::typicals::{Part, Typical};
use kxmodel::{Class, FieldKind, Placement, Sheet};
use serde_json::{json, Value};

pub fn all() -> Vec<Fixture> {
    vec![
        Fixture { id: "delegated-texts", prompt: "Schreib auf Blatt 102 einen Hinweis, und lass deinen Zeichner einen zweiten setzen.", page: 102, run: delegated_texts },
        Fixture { id: "delegated-short-circuit", prompt: "Lass deinen Zeichner auf Blatt 102 den Schutzschalter überbrücken.", page: 102, run: delegated_short_circuit },
        Fixture { id: "delegated-script", prompt: "Lass deinen Zeichner die Klemmen ab 500 nummerieren und einen Vermerk setzen.", page: 102, run: delegated_script },
        Fixture { id: "pumps-partial", prompt: "Setz 16 Pumpenabgänge auf ein neues Blatt.", page: 102, run: pumps_partial },
        Fixture { id: "pumps-retried", prompt: "Setz 16 Pumpenabgänge auf ein neues Blatt.", page: 102, run: pumps_retried },
        Fixture { id: "assembly-failed", prompt: "Setz zwei Pumpen und eine Pumpe mit Steckdose auf ein Blatt mit 3L + PE.", page: 102, run: assembly_failed },
        Fixture { id: "assembly-complete", prompt: "Setz zwei Pumpen und eine Pumpe mit Steckdose auf ein Blatt mit 3L + N + PE.", page: 102, run: assembly_complete },
    ]
}

/// Lead and subtask each add a text, the user places a note in between: valid.
fn delegated_texts(_: &Sheet) -> (Vec<Step>, Expect) {
    let steps = vec![
        Step::Call { by: Actor::Lead, tool: "add_text", input: json!({"x": 600, "y": 300, "text": "Hinweis des Leiters"}) },
        Step::UserNote("Notiz des Nutzers"),
        Step::Call { by: Actor::Child(0), tool: "add_text", input: json!({"x": 200, "y": 300, "text": "Hinweis des Zeichners"}) },
    ];
    (steps, Expect { texts: vec!["Hinweis des Leiters", "Hinweis des Zeichners"], new_objects: Some(2), ..Default::default() })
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
    (steps, Expect { texts: vec!["Hinweis des Leiters"], new_objects: Some(2), verdict: Verdict::Blocks(format!("Kurzschluss: {} ", dev.tag())), ..Default::default() })
}

/// A subtask's script runs a command and adds a text: one change of the proposal, valid.
fn delegated_script(_: &Sheet) -> (Vec<Step>, Expect) {
    let code = "kx.run_command({ id: \"term.number\", all: true, start: 500 });\nkx.add_text({ x: 200, y: 300, text: \"Klemmen ab 500\" });";
    let steps = vec![Step::UserNote("Notiz des Nutzers"), Step::Call { by: Actor::Child(0), tool: "run_script", input: json!({ "code": code }) }];
    (steps, Expect { texts: vec!["Klemmen ab 500"], new_objects: Some(1), ..Default::default() })
}

const MOTOR: Class = Class::Field(FieldKind::Motor);

/// The same request as the model writes it each time: sixteen pump feeders.
fn sixteen_pumps(new_page: &str) -> Value {
    json!({ "new_page": new_page, "items": vec!["Pumpe 3~"; 16] })
}

/// A new sheet takes twelve pump feeders: the other four stay open and block the proposal.
fn pumps_partial(_: &Sheet) -> (Vec<Step>, Expect) {
    let steps = vec![Step::Call { by: Actor::Lead, tool: "build_typicals", input: sixteen_pumps("Pumpen") }];
    (steps, Expect { devices: vec![(MOTOR, 12)], pages: 1, requests: Some((12, 4)), verdict: Verdict::Blocks("nicht gesetzt".into()), ..Default::default() })
}

/// The valid counterpart: the same request again on a second sheet sets only the four open ones, and a replay adds
/// nothing, not even a sheet.
fn pumps_retried(_: &Sheet) -> (Vec<Step>, Expect) {
    let steps = vec![
        Step::Call { by: Actor::Lead, tool: "build_typicals", input: sixteen_pumps("Pumpen") },
        Step::Call { by: Actor::Lead, tool: "build_typicals", input: sixteen_pumps("Pumpen 2") },
        Step::Call { by: Actor::Lead, tool: "build_typicals", input: sixteen_pumps("Pumpen 3") },
    ];
    (steps, Expect { devices: vec![(MOTOR, 16)], pages: 2, requests: Some((16, 0)), ..Default::default() })
}

/// An own typical of two packages: the second needs the rail N.
fn pump_with_socket() -> Typical {
    let kit = |k: &str| Part { paket: k.into(), feldgeraet: String::new() };
    Typical { name: "Pumpe mit Steckdose".into(), teile: vec![kit("Motorabgang 3~"), kit("Abgang 1~")], ..Default::default() }
}

/// Two pumps and a pump with socket on a new sheet with the rails `rails`; the lead prepares the sheet, its drafter
/// draws, and the items count in the lead's task.
fn pumps_on_rails(rails: &str) -> Vec<Step> {
    vec![
        Step::Company(Box::new(Company::Typical(pump_with_socket()))),
        Step::Call { by: Actor::Lead, tool: "add_page", input: json!({ "title": "Pumpen" }) },
        Step::Call { by: Actor::Lead, tool: "run_command", input: json!({ "id": "insert.net", "target": rails }) },
        Step::Call { by: Actor::Child(0), tool: "build_typicals", input: json!({ "items": ["Pumpe 3~", "Pumpe mit Steckdose", "Pumpe 3~"] }) },
    ]
}

/// Without the rail N the socket of the second typical fails: its motor feeder goes back with it, the two pumps stay, and
/// the failed item blocks the proposal.
fn assembly_failed(_: &Sheet) -> (Vec<Step>, Expect) {
    (pumps_on_rails("3L + PE"), Expect { devices: vec![(MOTOR, 2)], pages: 1, requests: Some((2, 1)), verdict: Verdict::Blocks("nicht gesetzt".into()), ..Default::default() })
}

/// The valid counterpart: with N all three are set.
fn assembly_complete(_: &Sheet) -> (Vec<Step>, Expect) {
    (pumps_on_rails("3L + N + PE"), Expect { devices: vec![(MOTOR, 3)], pages: 1, requests: Some((3, 0)), ..Default::default() })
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
