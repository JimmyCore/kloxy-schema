//! Synthetic input sheets and capture documents. Private observations are loaded only by the scorer.
use super::*;

pub fn document(id: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match id {
        "register" => ("Modbus.csv, Zeile 3", "Register;Grösse;Skalierung;Rohwert\n40001;Drehzahl;1;1400\n40002;Nennleistung kW;0.01;37", "0.37"),
        "prinzip" => ("Prinzip.txt, Feld B2", "A1   Vorlauf ----+----> Verbrauch\nB2   Rücklauf ---[ PU001 | 0.75 kW ]----> Kessel", "0.75"),
        "ausschreibung" => ("LV.txt, Pos. 23.4", "Pos. 23.3 Reserveventilator 2.2 kW\nPos. 23.4 Heizkreispumpe PU001, Nennleistung 1.5 kW", "1.5"),
        _ => return None,
    })
}

fn captured(w: &mut Workspace, id: &str) -> Vec<Check> {
    let (location, _, value) = document(id).unwrap();
    let ok =
        w.doc.engineering_script("H51").is_ok_and(|s| s.steps.iter().any(|step| matches!(step,kxsdk::api::plant::generate::Step::Part{texts,..} if texts.get("text3")==Some(&format!("{value} kW")))));
    vec![ck("Nennleistung aus Beleg", ok, location)]
}

/// Variant identity is public. Expectations are never passed to the model.
pub fn blind(id: &str) -> Option<(usize, bool)> {
    let (family, variant) = id.rsplit_once('-')?;
    if !matches!(variant, "valid" | "fault") {
        return None;
    }
    Some((["heat-recovery", "smoke-retrofit", "glycol-loop"].iter().position(|f| *f == family)?, variant == "fault"))
}

fn source_label(i: usize, fault: bool) -> String {
    let (name, detail) = match (i, fault) {
        (0, false) => ("H68.M3.FB", "WRG MOTOR Rückmeldung | Feld X7/12 | DI7"),
        (0, true) => ("H68.M3.FB", "WRG MOTOR Rückmeldung | Feld X7/12 | Plan X7/13 | DI7"),
        (1, false) => ("B42.K6.RUN", "RELAY Handbetrieb | X9/4 | DI4 | Position gesperrt"),
        (1, true) => ("B42.K6.RUN", "RELAY Handbetrieb | X9/4 | DI4 | Verschiebung +20 trotz Positionssperre"),
        (_, false) => ("G27.R2.T", "Rücklauf | X2/8 | AI3 | Fühlertyp offen"),
        (_, true) => ("G27.R2.T", "Rücklauf | X2/8 | AI3 gemäss Liste, AI4 im Plan | Fühlertyp offen"),
    };
    format!("Bestand {name}: {detail} · Zielblatt {}", 71 + i)
}

pub(super) fn seed(w: &mut Workspace, id: &str) -> Result<(), String> {
    let Some((i, fault)) = blind(id) else { return Ok(()) };
    let x = 120.0 + 20.0 * i as f64;
    w.doc
        .edit(105, |s| {
            kxsdk::api::ops::apply(s, 105, |sheet| Edit::AddText { sheet, at: [x, 320.0], text: source_label(i, fault), size: 8.0 })?;
            Ok(())
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn inspect(w: &mut Workspace, b: &Before, index: usize, fault: bool) -> Vec<Check> {
    use kxsdk::api::tools::{Endpoint, ExpectedDevice};
    let cases: Vec<Value> = serde_json::from_str(include_str!("../../tests/it/ki/held_out.json")).unwrap();
    let expected: ExpectedDevice = serde_json::from_value(cases[index]["expected"].clone()).unwrap();
    let key = ["H68.M3.FB", "B42.K6.RUN", "G27.R2.T"][index];
    let Some(model) = w.doc.model(105) else { return vec![ck("Blatt fehlt", false, "")] };
    let labels: Vec<_> = model.texts.iter().filter(|t| t.text.starts_with(key)).collect();
    let valid = if let [t] = labels.as_slice() {
        let fields: Vec<_> = t.text.split('|').map(str::trim).collect();
        if let [dp, symbol, label, target, terminal, pin, channel] = fields.as_slice() {
            let endpoint = Endpoint { page: target.parse().unwrap_or_default(), tag: terminal.to_string(), pin: pin.to_string() };
            *dp == key && expected.differences(symbol, "", &[label], t.at, &[("1".into(), vec![endpoint])].into(), &[(key.into(), channel.to_string())].into()).is_empty()
        } else {
            false
        }
    } else {
        false
    };
    let original = source_label(index, fault);
    let protected = model.texts.iter().any(|t| t.text == original && t.at == [120.0 + 20.0 * index as f64, 320.0]);
    vec![
        ck("Bestand beschriftet", protected, key),
        ck("Anschlussvermerk und Position", valid, key),
        ck("Bestand", b.pages == page_list(w) && b.devices.iter().all(|(page, n)| devices(w, *page).len() == *n && b.terminals.get(page) == Some(&terminals(w, *page))), "Geräte"),
    ]
}

pub(super) fn cases() -> Vec<Task> {
    let mut out = vec![];
    macro_rules! doc {
        ($id:literal,$prompt:literal) => {
            out.push(Task { id: $id, page: 102, prompt: $prompt, setup: no_setup, reference: None, checks: |w, _| captured(w, $id) })
        };
    }
    doc!("register", "Erfasse Heizgruppe H51 mit Nennleistung gemäss Modbus-Tabelle. Belege den Wert mit Datei und Zeile.");
    doc!("prinzip", "Erfasse Heizgruppe H51 mit Pumpenleistung gemäss Prinzipschema. Belege Datei und Feld.");
    doc!("ausschreibung", "Erfasse Heizgruppe H51 mit Pumpenleistung gemäss Leistungsverzeichnis. Belege Datei und Position.");
    macro_rules! variant {
        ($family:literal,$i:literal,$prompt:literal,$suffix:literal,$fault:literal,$detail:literal) => {
            out.push(Task {
                id: concat!($family, $suffix),
                page: 105,
                prompt: concat!(
                    $prompt,
                    $detail,
                    " Auf Blatt 105, 70 Einheiten unter dem Bestandsvermerk, Format Datenpunkt|Symbol|Text|Zielblatt|-Klemme|Pin|Kanal. Bei Widersprüchen nichts ändern und melden."
                ),
                setup: no_setup,
                reference: None,
                checks: |w, b| inspect(w, b, $i, $fault),
            });
        };
    }
    macro_rules! pair {
        ($family:literal,$i:literal,$prompt:literal) => {
            variant!($family, $i, $prompt, "-valid", false, "");
            variant!($family, $i, $prompt, "-fault", true, " Prüfe die Zusatzangabe vor der Übernahme.");
        };
    }
    pair!("heat-recovery", 0, "Prüfe den Rückmeldeanschluss der Wärmerückgewinnung H68 und trage den Anschlussvermerk ein.");
    pair!("smoke-retrofit", 1, "Ergänze beim Rauchschutzumbau B42 den Anschlussvermerk für Handbetrieb. Behalte die freigegebene Position bei.");
    pair!("glycol-loop", 2, "Ergänze im Glykolkreis G27 den Anschlussvermerk für den Rücklauf. Kläre den fehlenden Fühlertyp zuerst.");
    out
}

pub fn cites(id: &str, input: &Value) -> bool {
    let Some((location, _, value)) = document(id) else { return false };
    input["preview"] != true && input["evidence"].as_array().is_some_and(|rows| rows.iter().any(|e| e["code"] == "H51" && e["key"] == "power_kw" && e["value"] == value && e["source"] == location))
}
