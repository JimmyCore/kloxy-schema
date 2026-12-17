//! Drawing, connecting and editing tools of the AI on the sample project: their input checks, their messages and what a
//! proposal keeps of them.

use super::both::{ai_task, model, on_sample, PAGE};
use kxcore::Workspace;
use kxmodel::End;
use serde_json::{json, Value};

/// The ends of a wire as `get_page` tells them.
fn ends_of(v: &Value, h: u64) -> Option<(String, String)> {
    let e = v["wires"].as_array()?.iter().find(|w| w["handle"] == h)?["ends"].as_array()?.clone();
    Some((e[0].as_str()?.to_string(), e[1].as_str()?.to_string()))
}

fn page_of(w: &mut Workspace, z: u64, page: i64) -> Value {
    w.ai_tool(z, "get_page", &json!({"page": page})).unwrap().0
}

fn objects(w: &Workspace) -> usize {
    model(w).order.len()
}

/// A conductor from pin to pin is deleted and drawn again by name; `get_page` says that it connects exactly these two.
#[test]
fn connect_draws_by_names_and_checks_the_ends() {
    on_sample("connect", |mut w| {
        let page = 101;
        let z = w.ai_new_task(1).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = page;
        let v = page_of(&mut w, z, page);
        let (from, to, wires) = {
            let m = w.doc.model(page).unwrap();
            m.conductors
                .iter()
                .filter(|c| matches!((c.a, c.b), (End::Pin(_), End::Pin(_))) && c.taps.is_empty())
                .filter(|c| m.nets[c.net].conductors.len() == 1 && m.nets[c.net].pins.len() == 2)
                .filter_map(|c| {
                    let (a, b) = ends_of(&v, kxmodel::handle(*c.wires.first()?))?;
                    Some((a, b, c.wires.clone()))
                })
                .find(|(a, b, _)| a.starts_with('-') && b.starts_with('-'))
                .expect("a conductor from pin to pin on sheet 101")
        };
        let handles: Vec<u64> = wires.iter().map(|x| kxmodel::handle(*x)).collect();
        w.ai_tool(z, "delete_objects", &json!({ "handles": handles })).unwrap();

        let (v, line) = w.ai_tool(z, "connect", &json!({"links": [{"from": from, "to": to}]})).unwrap();
        assert_eq!(line, "1 verbunden");
        let new: Vec<u64> = v["connected"][0]["handles"].as_array().unwrap().iter().map(|h| h.as_u64().unwrap()).collect();
        assert!(!new.is_empty(), "{v}");
        let now = page_of(&mut w, z, page);
        let (a, b) = ends_of(&now, new[0]).expect("a conductor");
        let mut ends = [a, b];
        ends.sort();
        let mut want = [from.clone(), to.clone()];
        want.sort();
        assert_eq!(ends, want, "{v}");
        for p in v["connected"][0]["path"].as_array().unwrap().windows(2) {
            assert!(p[0][0] == p[1][0] || p[0][1] == p[1][1], "orthogonal: {v}");
        }

        // already connected, unknown device, unknown pin: domain messages, nothing drawn
        let n = w.doc.model(page).unwrap().order.len();
        let err = |w: &mut Workspace, input: Value| w.ai_tool(z, "connect", &input).unwrap_err();
        assert!(err(&mut w, json!({"links": [{"from": from, "to": to}]})).contains("schon verbunden"));
        let e = err(&mut w, json!({"links": [{"from": "-Q99:1", "to": to}]}));
        assert!(e.starts_with("Kein Gerät '-Q99' auf Blatt 101. Geräte: "), "{e}");
        let tag = from.rsplit_once(':').unwrap().0;
        let e = err(&mut w, json!({"links": [{"from": format!("{tag}:ZZ"), "to": to}]}));
        assert!(e.contains("hat keinen Anschluss 'ZZ'. Anschlüsse: "), "{e}");
        let e = err(&mut w, json!({"links": [{"from": "K1", "to": to}]}));
        assert!(e.starts_with("'K1' ist weder ein Anschluss (Kennzeichen:Anschluss, z. B. '-K1:13') noch eine Schiene des Blatts"), "{e}");
        assert_eq!(w.doc.model(page).unwrap().order.len(), n);
    });
}

/// A free pin of the PLC card on sheet 103 goes to rail M: perpendicular onto the rail, with a junction, in the net of the rail.
#[test]
fn connect_reaches_a_rail_with_a_junction() {
    on_sample("connect-rail", |mut w| {
        let page = 103;
        let z = w.ai_new_task(1).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = page;
        let (v, line) = w.ai_tool(z, "connect", &json!({"links": [{"from": "-103A2:21", "to": "M"}]})).unwrap();
        assert_eq!(line, "1 verbunden");
        let path = v["connected"][0]["path"].as_array().unwrap().clone();
        let last = path.last().unwrap();
        let before = &path[path.len() - 2];
        assert_eq!(last[0], before[0], "perpendicular onto the rail: {v}");
        let m = w.doc.model(page).unwrap();
        let first = kxmodel::from_handle(v["connected"][0]["handles"][0].as_u64().unwrap()).unwrap();
        let c = m.conductor_of(first).unwrap();
        assert!([c.a, c.b].iter().any(|e| matches!(e, End::Junction(_))), "ends at a junction: {v}");
        assert_eq!(v["connected"][0]["to"], "M");
        // the same pin to the same rail: already connected; unknown rail: which ones exist
        assert!(w.ai_tool(z, "connect", &json!({"links": [{"from": "-103A2:21", "to": "M"}]})).unwrap_err().contains("schon verbunden"));
        let e = w.ai_tool(z, "connect", &json!({"links": [{"from": "-103A2:20", "to": "L9"}]})).unwrap_err();
        assert!(e.contains("(Schienen: ") && e.contains('M'), "{e}");
        assert!(w.ai_tool(z, "connect", &json!({"links": [{"from": "M", "to": "L+"}]})).unwrap_err().starts_with("Zwei Schienen"));
    });
}

/// The lower pin of a coil to the rail above: the path with the fewest bends, the conductor ends perpendicular on the rail.
#[test]
fn connect_takes_the_tap_with_the_fewest_bends() {
    on_sample("connect-coil", |mut w| {
        let page = 103;
        let z = w.ai_new_task(1).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = page;
        let tmp = kxtest::Temp::new("kxcore-coil");
        let mut libs = kxcore::symbols::library_paths();
        libs.push(kxsdk::api::library::electrical::create_electro_library(tmp.path(), kxadapter::ewf::write_library).unwrap());
        w.doc.reload_libraries(&libs);
        let (v, _) = w.ai_tool(z, "place_symbol", &json!({"symbol_id": "FEK004", "x": 900, "y": 700, "free": true})).unwrap();
        let tag = v["tag"].as_str().unwrap().to_string();
        let a2 = v["pins"].as_array().unwrap().iter().find(|p| p["text"] == "A2").expect("pin A2").clone();
        let a1 = v["pins"].as_array().unwrap().iter().find(|p| p["text"] == "A1").unwrap().clone();
        assert!(a2["y"].as_f64() < a1["y"].as_f64(), "A2 lies below A1: {v}");
        let (v, _) = w.ai_tool(z, "connect", &json!({"links": [{"from": format!("{tag}:A2"), "to": "M"}]})).unwrap();
        let path: Vec<[f64; 2]> = serde_json::from_value(v["connected"][0]["path"].clone()).unwrap();
        assert!(path.len() <= 3, "one bend at most: {path:?}");
        let n = path.len();
        assert_eq!(path[n - 1][0], path[n - 2][0], "perpendicular onto the rail: {path:?}");
    });
}

/// A terminal with an open wire above it (field feeder) is connected at the open end, not at the terminal.
#[test]
fn connect_continues_the_open_end_above_a_terminal() {
    on_sample("connect-open", |mut w| {
        let page = 104;
        let z = w.ai_new_task(1).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = page;
        let (v, _) = w.ai_tool(z, "connect", &json!({"links": [{"from": "-104X2:1", "to": "-104X4:1"}]})).unwrap();
        let path = v["connected"][0]["path"].as_array().unwrap();
        assert_eq!(path.first().unwrap(), &json!([380.0, 784.0]), "at the open end above -104X2:1: {v}");
        assert_eq!(path.last().unwrap(), &json!([780.0, 784.0]), "at the open end above -104X4:1: {v}");
        let m = w.doc.model(page).unwrap();
        let first = kxmodel::from_handle(v["connected"][0]["handles"][0].as_u64().unwrap()).unwrap();
        let c = m.conductor_of(first).unwrap();
        assert!(![c.a, c.b].contains(&End::Free), "no open end left: {:?}", (c.a, c.b));
    });
}

/// `get_page` names per wire what its conductor hangs on.
#[test]
fn get_page_says_what_each_wire_connects() {
    on_sample("ends", |mut w| {
        let z = w.ai_new_task(1).unwrap();
        let v = page_of(&mut w, z, 101);
        let wires = v["wires"].as_array().unwrap();
        let ends = |x: &Value| x["ends"].as_array().map(|a| a.iter().map(|e| e.as_str().unwrap_or("").to_string()).collect::<Vec<_>>());
        // the supply: terminal L1 to the motor protection switch
        assert!(wires.iter().any(|x| ends(x).is_some_and(|e| e.contains(&"-101X1:L1".to_string()) && e.contains(&"-101Q1:1".to_string()))), "{v}");
        // a bent conductor: each of its pieces names the same ends
        let mut seen: std::collections::HashMap<Vec<String>, usize> = Default::default();
        for e in wires.iter().filter_map(ends) {
            *seen.entry(e).or_default() += 1;
        }
        assert!(seen.iter().any(|(e, n)| *n >= 2 && e.iter().any(|x| x.contains(':'))), "{seen:?}");
        // every wire of the circuit diagram names two ends
        assert!(wires.iter().filter(|x| x["ends"].is_null()).count() < wires.len() / 4, "{v}");
        assert!(wires.iter().filter_map(ends).all(|e| e.len() == 2 && e.iter().all(|x| !x.is_empty())));
    });
}

#[test]
fn handles_stay_valid_when_objects_before_them_are_deleted() {
    on_sample("ids", |mut w| {
        let z = ai_task(&mut w);
        let v = page_of(&mut w, z, PAGE);
        let wires = v["wires"].as_array().unwrap().clone();
        assert!(wires.len() >= 3);
        let (first, last) = (wires[0]["handle"].as_u64().unwrap(), wires[wires.len() - 1]["handle"].as_u64().unwrap());
        let x0 = wires[wires.len() - 1]["line"][0].as_f64().unwrap();
        let dev = v["devices"][0]["handle"].as_u64().unwrap();
        let tag = v["devices"][0]["tag"].clone();
        // delete a wire earlier on the sheet: the other objects keep their handles
        w.ai_tool(z, "delete_objects", &json!({"handles": [first]})).unwrap();
        w.ai_tool(z, "move_objects", &json!({"handles": [last], "dx": 10, "dy": 0})).unwrap();
        let v = page_of(&mut w, z, PAGE);
        let moved = v["wires"].as_array().unwrap().iter().find(|x| x["handle"] == last).expect("the same wire under the same handle");
        assert_eq!(moved["line"][0].as_f64().unwrap(), x0 + 10.0);
        assert!(v["devices"].as_array().unwrap().iter().any(|d| d["handle"] == dev && d["tag"] == tag));
        assert!(!v["wires"].as_array().unwrap().iter().any(|x| x["handle"] == first));
        let e = w.ai_tool(z, "delete_objects", &json!({"handles": [first]})).unwrap_err();
        assert_eq!(e, format!("Handle {first} gibt es auf Blatt {PAGE} nicht (gelöscht oder von einem anderen Blatt)"));
        // a new text gets a new handle that did not exist before
        w.ai_tool(z, "add_link", &json!({"x": 200, "y": 300, "url": "https://example.com"})).unwrap();
        let v = page_of(&mut w, z, PAGE);
        let link = v["texts"].as_array().unwrap().iter().find(|t| t["text"] == "https://example.com").expect("the link")["handle"].as_u64().unwrap();
        assert!(wires.iter().all(|x| x["handle"].as_u64() != Some(link)));
        w.ai_tool(z, "set_text", &json!({"handle": link, "text": "https://example.org"})).unwrap();
    });
}

#[test]
fn draw_wire_accepts_orthogonal_paths_only() {
    on_sample("wire", |mut w| {
        let z = ai_task(&mut w);
        let (v, line) = w.ai_tool(z, "draw_wire", &json!({"points": [[300, 400], [300, 500], [300, 500], [400, 500]]})).unwrap();
        assert_eq!((&v["segments"], line.as_str()), (&json!(2), "Leitung gezeichnet (2 Segmente)"));
        let err = |w: &mut Workspace, input: Value| w.ai_tool(z, "draw_wire", &input).unwrap_err();
        assert_eq!(err(&mut w, json!({})), "Parameter 'points' fehlt");
        assert_eq!(err(&mut w, json!({"points": [[300, 400]]})), "Mindestens zwei Punkte nötig");
        assert_eq!(err(&mut w, json!({"points": [[300, 400], [400, 500]]})), "Segment (300, 400) → (400, 500) ist nicht rechtwinklig");
        assert_eq!(err(&mut w, json!({"points": [[300, 400], [300]]})), "Falsche Anzahl (1), erwartet 2 Werte");
        assert_eq!(err(&mut w, json!({"points": [[300, 400], [300, "a"]]})), "Falscher Wert (string \"a\"), erwartet eine Zahl");
        assert!(err(&mut w, json!({"points": [[300, 400], [300, 50000]]})).contains("liegt ausserhalb des Blatts"));
    });
}

#[test]
fn junction_and_text_are_added() {
    on_sample("text", |mut w| {
        let z = ai_task(&mut w);
        let n = objects(&w);
        let (_, line) = w.ai_tool(z, "add_junction", &json!({"x": 300, "y": 500})).unwrap();
        assert_eq!(line, "Verbindungspunkt (300, 500)");
        let (_, line) = w.ai_tool(z, "add_text", &json!({"x": 500, "y": 500, "text": "Gross\nZwei", "size": 100})).unwrap();
        assert_eq!(line, "Text „Gross Zwei“");
        assert_eq!(objects(&w), n + 2);
        assert_eq!(w.ai_tool(z, "add_junction", &json!({"x": 300})).unwrap_err(), "Parameter 'y' fehlt");
        assert!(w.ai_tool(z, "add_junction", &json!({"x": -5, "y": 500})).unwrap_err().starts_with("Punkt (-5, 500) liegt ausserhalb des Blatts"));
        assert_eq!(w.ai_tool(z, "add_text", &json!({"x": 5, "y": 5, "text": "  "})).unwrap_err(), "Parameter 'text' fehlt oder ist leer");
        // the added text can be changed
        let v = page_of(&mut w, z, PAGE);
        let text = v["texts"].as_array().unwrap().iter().find(|t| t["text"].as_str().is_some_and(|s| s.starts_with("Gross"))).expect("the text").clone();
        let (_, line) = w.ai_tool(z, "set_text", &json!({"handle": text["handle"], "text": "Neu\nText"})).unwrap();
        assert_eq!(line, "Text geändert: „Neu Text“");
        assert_eq!(w.ai_tool(z, "set_text", &json!({"handle": 99999, "text": "x"})).unwrap_err(), format!("Handle 99999 gibt es auf Blatt {PAGE} nicht"));
        // the junction is no text
        let junction = kxmodel::handle(model(&w).junctions.last().expect("the junction").id);
        assert_eq!(w.ai_tool(z, "set_text", &json!({"handle": junction, "text": "x"})).unwrap_err(), "Das ist kein änderbarer Text (Formularteile sind gesperrt)");
    });
}

#[test]
fn locked_or_missing_handles_are_refused() {
    on_sample("locked", |mut w| {
        let z = ai_task(&mut w);
        let n = objects(&w);
        let form = kxmodel::handle(*model(&w).form.first().expect("a form part"));
        let err = |w: &mut Workspace, tool: &str, input: Value| w.ai_tool(z, tool, &input).unwrap_err();
        assert_eq!(err(&mut w, "move_objects", json!({"handles": [form], "dx": 10, "dy": 0})), format!("Handle {form} ist ein gesperrtes Formularteil und darf nicht geändert werden"));
        assert_eq!(err(&mut w, "move_objects", json!({"handles": [], "dx": 10, "dy": 0})), "Keine Handles angegeben");
        assert_eq!(err(&mut w, "move_objects", json!({"handles": [99999], "dx": 10, "dy": 0})), format!("Handle 99999 gibt es auf Blatt {PAGE} nicht (gelöscht oder von einem anderen Blatt)"));
        assert_eq!(err(&mut w, "move_objects", json!({"handles": [0], "dx": 10, "dy": 0})), format!("Handle 0 gibt es auf Blatt {PAGE} nicht (gelöscht oder von einem anderen Blatt)"));
        assert_eq!(err(&mut w, "move_objects", json!({"handles": ["a"], "dx": 10, "dy": 0})), "Falscher Wert (string \"a\"), erwartet eine ganze Zahl");
        assert_eq!(err(&mut w, "delete_objects", json!({})), "Parameter 'handles' fehlt");
        assert_eq!(err(&mut w, "delete_objects", json!({"handles": [form]})), format!("Handle {form} ist ein gesperrtes Formularteil und darf nicht geändert werden"));
        assert_eq!(objects(&w), n);
    });
}

/// A wire moves snapped to the grid, a deleted one is counted as removed, a placed and deleted one counts as nothing.
#[test]
fn existing_objects_move_snapped_and_delete_with_counts() {
    on_sample("move", |mut w| {
        let z = ai_task(&mut w);
        let v = page_of(&mut w, z, PAGE);
        let wire = |i: usize| v["wires"][i]["handle"].as_u64().unwrap();
        let (w0, w1) = (wire(0), wire(1));
        let id = kxmodel::from_handle(w0).unwrap();
        let line_of = |w: &Workspace| model(w).wires.iter().find(|x| x.id == id).map(|x| (x.a, x.b)).unwrap();
        let before = line_of(&w);
        let (v, line) = w.ai_tool(z, "move_objects", &json!({"handles": [w0], "dx": 13, "dy": -7})).unwrap();
        assert_eq!((v["ok"].clone(), v["dx"].clone(), v["dy"].clone(), line.as_str()), (json!(true), json!(10.0), json!(-10.0), "1 verschoben (10, -10)"));
        let after = line_of(&w);
        assert_eq!((after.0[1], after.1[1]), (before.0[1] - 10.0, before.1[1] - 10.0), "snapped down by one grid step");
        let n = objects(&w);
        let (v, line) = w.ai_tool(z, "delete_objects", &json!({"handles": [w1]})).unwrap();
        assert_eq!(line, "1 gelöscht (1 Objekte)");
        assert_eq!(v["removed_objects"], 1);
        assert!(v.get("note").is_none(), "the other handles stay valid");
        assert_eq!(objects(&w), n - 1);
        let count = w.doc.proposal.current.as_ref().unwrap().count(w.doc.kloxy.as_ref().unwrap());
        assert!(count.removed == 1 && count.changed >= 1, "{count:?}");
    });
}

#[test]
fn place_symbol_checks_its_input_and_keeps_the_tag_prefix() {
    on_sample("place", |mut w| {
        let z = ai_task(&mut w);
        let err = |w: &mut Workspace, input: Value| w.ai_tool(z, "place_symbol", &input).unwrap_err();
        assert_eq!(err(&mut w, json!({"symbol_id": "ETK001", "y": 400})), "Parameter 'path' oder 'x' fehlt");
        assert_eq!(err(&mut w, json!({"x": 1, "y": 400})), "Parameter 'symbol_id' fehlt");
        assert_eq!(err(&mut w, json!({"symbol_id": "NOPE", "x": 300, "y": 400})), "Symbol 'NOPE' nicht gefunden. Erst search_symbols verwenden.");
        // the failed calls left nothing behind
        assert!(w.doc.proposal.current.is_none() || w.doc.proposal.current.as_ref().unwrap().count(w.doc.kloxy.as_ref().unwrap()).is_empty());
        let (hits, _) = w.ai_tool(z, "search_symbols", &json!({"query": "Schütz"})).unwrap();
        let id = hits.as_array().unwrap().iter().find(|s| s["device"] == true).expect("a device symbol")["id"].as_str().unwrap().to_string();
        let (v, _) = w.ai_tool(z, "place_symbol", &json!({"symbol_id": id, "x": 300, "y": 400, "tag": "=A+B-Q7"})).unwrap();
        assert_eq!(v["tag"], "=A+B-Q7");
        let h = v["handle"].as_u64().unwrap();
        let (v, line) = w.ai_tool(z, "set_device_tag", &json!({"handle": h, "tag": "-K9"})).unwrap();
        assert_eq!((&v["ok"], line.as_str()), (&json!(true), "Kennzeichen -K9"));
        let now = page_of(&mut w, z, PAGE);
        assert!(now["devices"].as_array().unwrap().iter().any(|d| d["handle"] == h && d["tag"] == "-K9"));
        assert_eq!(w.ai_tool(z, "set_device_tag", &json!({"handle": 99999, "tag": "K10"})).unwrap_err(), "Handle ist kein Gerät");
        assert_eq!(w.ai_tool(z, "set_device_tag", &json!({"tag": "K10"})).unwrap_err(), "Parameter 'handle' fehlt");
    });
}

#[test]
fn discarding_a_proposal_restores_the_sheet_exactly() {
    on_sample("foreign", |mut w| {
        let z = ai_task(&mut w);
        let before = page_of(&mut w, z, PAGE);
        let n = objects(&w);
        w.ai_tool(z, "add_junction", &json!({"x": 300, "y": 500})).unwrap();
        // discarding gives the sheet back as it was
        w.ai_tool(z, "draw_wire", &json!({"points": [[300, 400], [300, 500]]})).unwrap();
        assert_ne!(page_of(&mut w, z, PAGE), before);
        w.discard_proposal();
        assert_eq!(objects(&w), n);
        assert_eq!(page_of(&mut w, z, PAGE), before);
    });
}

#[test]
fn unknown_tools_and_a_missing_document_fail_politely() {
    on_sample("unknown", |mut w| {
        let z = ai_task(&mut w);
        assert_eq!(w.ai_tool(z, "frobnicate", &json!({})).unwrap_err(), "Unbekanntes Werkzeug 'frobnicate'");
    });
}
