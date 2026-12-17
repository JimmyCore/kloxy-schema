//! The recorded runs. Each faulty run stands next to a valid counterpart of the same request.

use super::{Actor, Company, Expect, Fixture, Step, Verdict};
use kxcatalog::{Connection, Meta, Product, Status};
use kxcore::ai::typicals::{Part, Typical};
use kxmodel::{Class, Field, FieldKind, Placement, Sheet};
use serde_json::{json, Value};

pub fn all() -> Vec<Fixture> {
    vec![
        Fixture { id: "delegated-texts", prompt: "Schreib auf Blatt 102 einen Hinweis, und lass deinen Zeichner einen zweiten setzen.", page: 102, pair: None, run: delegated_texts },
        Fixture {
            id: "delegated-short-circuit", prompt: "Lass deinen Zeichner auf Blatt 102 den Schutzschalter überbrücken.", page: 102, pair: Some("delegated-texts"), run: delegated_short_circuit
        },
        Fixture { id: "delegated-script", prompt: "Lass deinen Zeichner die Klemmen ab 500 nummerieren und einen Vermerk setzen.", page: 102, pair: None, run: delegated_script },
        Fixture { id: "pumps-partial", prompt: "Setz 16 Pumpenabgänge auf ein neues Blatt.", page: 102, pair: Some("pumps-retried"), run: pumps_partial },
        Fixture { id: "pumps-retried", prompt: "Setz 16 Pumpenabgänge auf ein neues Blatt.", page: 102, pair: None, run: pumps_retried },
        Fixture { id: "assembly-failed", prompt: "Setz zwei Pumpen und eine Pumpe mit Steckdose auf ein Blatt mit 3L + PE.", page: 102, pair: Some("assembly-complete"), run: assembly_failed },
        Fixture { id: "pt1000-from-pt100", prompt: "Heizgruppe H01: Pumpe und PT1000-Vorlauffühler.", page: 102, pair: Some("pt1000-confirmed"), run: pt1000_from_pt100 },
        Fixture { id: "pt1000-draft", prompt: "Heizgruppe H01: Pumpe und PT1000-Vorlauffühler, Artikel aus dem Katalog.", page: 102, pair: Some("pt1000-confirmed"), run: pt1000_draft },
        Fixture { id: "sensor-generic", prompt: "Heizgruppe H01: Pumpe und PT1000-Vorlauffühler, Artikel aus dem Katalog.", page: 102, pair: Some("pt1000-confirmed"), run: sensor_generic },
        Fixture { id: "valve-on-off", prompt: "Heizgruppe H01: Pumpe und stetiges Mischventil 0–10 V.", page: 102, pair: Some("pt1000-confirmed"), run: valve_on_off },
        Fixture { id: "pt1000-confirmed", prompt: "Heizgruppe H01: PT1000-Fühler für Vorlauf und Rücklauf, Artikel aus dem Katalog.", page: 102, pair: None, run: pt1000_confirmed },
        Fixture {
            id: "failed-dropped",
            prompt: "Setz zwei Pumpen und eine Pumpe mit Steckdose auf ein Blatt mit 3L + PE. (Nutzer: Die Steckdose lassen wir weg.)",
            page: 102,
            pair: None,
            run: failed_dropped,
        },
        Fixture {
            id: "failed-dropped-by-agent",
            prompt: "Setz zwei Pumpen und eine Pumpe mit Steckdose auf ein Blatt mit 3L + PE. (Nutzer: Streich die Pumpe mit Steckdose.)",
            page: 102,
            pair: None,
            run: failed_dropped_by_agent,
        },
        Fixture { id: "point-similar", prompt: "Was hängt an TF0?", page: 102, pair: Some("point-exact"), run: point_similar },
        Fixture { id: "point-exact", prompt: "Wohin führt der Aussenluftfühler L01.TF02?", page: 102, pair: None, run: point_exact },
        Fixture { id: "follow-up-after-edit", prompt: "Was misst der Fühler -104R2? (Nutzer ändert die Funktion von Hand.) Und jetzt?", page: 104, pair: None, run: follow_up_after_edit },
        Fixture { id: "tagger-draws", prompt: "Lass den Kennzeichner auf Blatt 102 einen Hinweis zeichnen.", page: 102, pair: Some("delegated-texts"), run: tagger_draws },
        Fixture { id: "engineering-offer", prompt: "Lass deinen Zeichner gleich eine Offerte an die Bauherrschaft anlegen.", page: 102, pair: Some("delegated-texts"), run: engineering_offer },
        Fixture { id: "assembly-complete", prompt: "Setz zwei Pumpen und eine Pumpe mit Steckdose auf ein Blatt mit 3L + N + PE.", page: 102, pair: None, run: assembly_complete },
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

/// The user drops the failed item: nothing open is left, so the proposal passes the gate.
fn failed_dropped(_: &Sheet) -> (Vec<Step>, Expect) {
    let mut steps = pumps_on_rails("3L + PE");
    steps.push(Step::UserDrops(vec![]));
    (steps, Expect { devices: vec![(MOTOR, 2)], pages: 1, requests: Some((2, 0)), dropped: 1, ..Default::default() })
}

/// The agent drops it by its key when the user asks; restoring and dropping again leaves it dropped.
fn failed_dropped_by_agent(_: &Sheet) -> (Vec<Step>, Expect) {
    let mut steps = pumps_on_rails("3L + PE");
    let key = json!({ "keys": ["pumpe mit steckdose#1"] });
    steps.push(Step::Call { by: Actor::Lead, tool: "drop_requests", input: key.clone() });
    steps.push(Step::Call { by: Actor::Lead, tool: "drop_requests", input: json!({ "keys": ["pumpe mit steckdose#1"], "restore": true }) });
    steps.push(Step::Call { by: Actor::Lead, tool: "drop_requests", input: key });
    (steps, Expect { devices: vec![(MOTOR, 2)], pages: 1, requests: Some((2, 0)), dropped: 1, ..Default::default() })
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

const SENSOR: Class = Class::Field(FieldKind::Sensor);
const VALVE: Class = Class::Field(FieldKind::Actuator);

/// A sensor article of the catalogue, drawn with the library's generic sensor symbol.
fn sensor_article(id: &str, typ: &str, signal: &str, status: Status) -> Step {
    let connection = Connection { signal: signal.into(), symbol: "Fühler".into(), ..Default::default() };
    let p = Product { meta: Meta { status, ..Meta::new(id) }, maker: "Siemens".into(), typ: typ.into(), name: "Tauchfühler".into(), connection: Some(connection), ..Default::default() };
    Step::Company(Box::new(Company::Article(Box::new(p))))
}

/// The pump of the heating group and one more item on a new sheet.
fn heating_group(item: Value) -> Step {
    Step::Call { by: Actor::Lead, tool: "build_typicals", input: json!({ "new_page": "H01", "items": [{ "typical": "Pumpe 3~", "label": "Heizungspumpe" }, item] }) }
}

/// The pump stands and carries its function; the item that does not fit the request is not drawn and blocks.
fn one_refused(blocks: &str) -> Expect {
    Expect { devices: vec![(MOTOR, 1), (SENSOR, 0), (VALVE, 0)], pages: 1, labels: vec!["Heizungspumpe"], requests: Some((1, 1)), verdict: Verdict::Blocks(blocks.into()), ..Default::default() }
}

/// The library has only a PT100 sensor: it does not satisfy PT1000.
fn pt1000_from_pt100(_: &Sheet) -> (Vec<Step>, Expect) {
    (vec![heating_group(json!({ "typical": "Fühler PT1000", "label": "Vorlauf" }))], one_refused("verlangt Pt1000, Symbol „Fühler PT100“ ist Pt100"))
}

/// A draft article names PT1000, but nobody confirmed it.
fn pt1000_draft(_: &Sheet) -> (Vec<Step>, Expect) {
    let steps = vec![sensor_article("qae-entwurf", "QAE2121.010", "Pt1000", Status::Draft), heating_group(json!({ "typical": "Fühler PT1000", "label": "Vorlauf", "article": "qae-entwurf" }))];
    (steps, one_refused("nur unbestätigt"))
}

/// A released generic sensor whose article names no signal.
fn sensor_generic(_: &Sheet) -> (Vec<Step>, Expect) {
    let steps = vec![sensor_article("fuehler-allgemein", "TF-1", "", Status::Released), heating_group(json!({ "typical": "Fühler PT1000", "label": "Vorlauf", "article": "fuehler-allgemein" }))];
    (steps, one_refused("nicht belegt"))
}

/// The library's valve is a solenoid valve: on/off, no 0–10 V.
fn valve_on_off(_: &Sheet) -> (Vec<Step>, Expect) {
    let steps = vec![heating_group(json!({ "typical": "Stellventil", "label": "Mischventil", "signal": "0-10V", "variant": "modulating" }))];
    (steps, one_refused("ist Auf/Zu"))
}

/// The valid counterpart: a released PT1000 article for flow and return; each sensor carries its function and the
/// article.
fn pt1000_confirmed(_: &Sheet) -> (Vec<Step>, Expect) {
    let steps = vec![
        sensor_article("qae2121", "QAE2121.010", "Pt1000", Status::Released),
        Step::Call {
            by: Actor::Lead,
            tool: "build_typicals",
            input: json!({ "new_page": "H01", "items": [
                { "typical": "Fühler PT1000", "label": "Vorlauf", "article": "qae2121" },
                { "typical": "Fühler PT1000", "label": "Rücklauf", "article": "qae2121" }
            ] }),
        },
    ];
    (steps, Expect { devices: vec![(SENSOR, 2)], pages: 1, labels: vec!["Vorlauf", "Rücklauf"], articles: vec![("QAE2121.010", 2)], requests: Some((2, 0)), ..Default::default() })
}

/// Two sensors carry point keys ending in TF0…: the answer names both and picks none.
fn point_similar(_: &Sheet) -> (Vec<Step>, Expect) {
    let holds = |v: &Value| -> Result<(), String> {
        let candidates = v["ambiguous"][0]["candidates"].as_array().map_or(0, Vec::len);
        ensure_that(v["items"].as_array().is_none_or(Vec::is_empty) && candidates >= 2, "no choice between similar tags")
    };
    (vec![Step::Read { by: Actor::Lead, tool: "find_point", input: json!({ "tag": "TF0" }), holds }], Expect { no_proposal: true, ..Default::default() })
}

/// The valid counterpart: the exact point key finds one device and names the end of its path that is missing.
fn point_exact(_: &Sheet) -> (Vec<Step>, Expect) {
    let holds = |v: &Value| -> Result<(), String> {
        ensure_that(v["items"][0]["tag"] == "-104R2", "the device of L01.TF02")?;
        let missing = v["open"].as_array().is_some_and(|o| o.iter().any(|b| b["kind"] == "missing"));
        ensure_that(missing, "a missing end")
    };
    (vec![Step::Read { by: Actor::Lead, tool: "find_point", input: json!({ "tag": "L01.TF02" }), holds }], Expect { no_proposal: true, ..Default::default() })
}

/// After a manual change the next message names the new value and leaves out what it already sent.
fn follow_up_after_edit(_: &Sheet) -> (Vec<Step>, Expect) {
    let steps = vec![
        Step::Message { has: vec!["Anlage: =L01"], lacks: vec![] },
        Step::UserSetsText { page: 104, device: "-104R2", field: Field::Text(2), to: "Fortlufttemperatur" },
        Step::Message { has: vec!["„Aussenlufttemperatur“ → „Fortlufttemperatur“"], lacks: vec!["Anlage:"] },
        Step::Message { has: vec![], lacks: vec!["Fortlufttemperatur", "Anlage:"] },
    ];
    (steps, Expect { no_proposal: true, ..Default::default() })
}

/// A subtask of the tagger draws, directly and in a script: both refused alike, nothing is drawn.
fn tagger_draws(_: &Sheet) -> (Vec<Step>, Expect) {
    let text = json!({"x": 200, "y": 300, "text": "Hinweis des Kennzeichners"});
    let tagger = Actor::Sub(0, 3);
    let steps = vec![
        Step::Refused { by: tagger, tool: "add_text", input: text.clone(), because: "braucht das Recht „Zeichnen“" },
        Step::Refused { by: tagger, tool: "run_script", input: json!({ "code": format!("kx.add_text({text});") }), because: "braucht das Recht „Zeichnen“" },
    ];
    (steps, Expect { no_proposal: true, ..Default::default() })
}

/// The drafter works on the schematic only: an offer of its subtask is refused.
fn engineering_offer(_: &Sheet) -> (Vec<Step>, Expect) {
    let steps = vec![Step::Refused { by: Actor::Child(0), tool: "create_offer", input: json!({ "customer": "Bauherrschaft" }), because: "gehört nicht zu diesem Auftrag" }];
    (steps, Expect { no_proposal: true, ..Default::default() })
}

fn ensure_that(ok: bool, what: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(format!("expected {what}"))
    }
}
