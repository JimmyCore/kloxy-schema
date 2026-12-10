//! Connecting by name on the sample project.

use super::fx::Fx;
use kxmodel::End;
use serde_json::json;

/// A conductor from pin to pin is deleted and drawn again by name; `get_page` says that it connects exactly these two.
#[test]
fn connect_draws_by_names_and_checks_the_ends() {
    let page = 101;
    let mut fx = Fx::sample("connect", page);
    // the ends of a wire as `get_page` tells them
    let (v, _) = fx.ok("get_page", json!({}));
    let ends_of = |v: &serde_json::Value, h: u64| -> Option<(String, String)> {
        let e = v["wires"].as_array()?.iter().find(|w| w["handle"] == h)?["ends"].as_array()?.clone();
        Some((e[0].as_str()?.to_string(), e[1].as_str()?.to_string()))
    };
    let (from, to, wires) = {
        let m = fx.session.as_ref().unwrap().model(page).unwrap();
        m.conductors
            .iter()
            .filter(|c| matches!((c.a, c.b), (End::Pin(_), End::Pin(_))) && c.taps.is_empty())
            .filter(|c| m.nets[c.net].conductors.len() == 1 && m.nets[c.net].pins.len() == 2)
            .filter_map(|c| {
                let (a, b) = ends_of(&v, kxewf::model::handle(*c.wires.first()?))?;
                Some((a, b, c.wires.clone()))
            })
            .find(|(a, b, _)| a.starts_with('-') && b.starts_with('-'))
            .expect("ein Leiter von Anschluss zu Anschluss auf Blatt 101")
    };
    let handles: Vec<u64> = wires.iter().map(|w| kxewf::model::handle(*w)).collect();
    fx.ok("delete_objects", json!({ "handles": handles }));

    let (v, line) = fx.ok("connect", json!({"links": [{"from": from, "to": to}]}));
    assert_eq!(line, "1 verbunden");
    let new: Vec<u64> = v["connected"][0]["handles"].as_array().unwrap().iter().map(|h| h.as_u64().unwrap()).collect();
    assert!(!new.is_empty(), "{v}");
    let (page_now, _) = fx.ok("get_page", json!({}));
    let (a, b) = ends_of(&page_now, new[0]).expect("ein Leiter");
    let mut ends = [a, b];
    ends.sort();
    let mut want = [from.clone(), to.clone()];
    want.sort();
    assert_eq!(ends, want, "{v}");
    for w in v["connected"][0]["path"].as_array().unwrap().windows(2) {
        assert!(w[0][0] == w[1][0] || w[0][1] == w[1][1], "rechtwinklig: {v}");
    }

    // already connected, unknown device, unknown pin: domain messages, nothing drawn
    let n = fx.objects();
    assert!(fx.err("connect", json!({"links": [{"from": from, "to": to}]})).contains("schon verbunden"));
    let e = fx.err("connect", json!({"links": [{"from": "-Q99:1", "to": to}]}));
    assert!(e.starts_with("Kein Gerät '-Q99' auf Blatt 101. Geräte: "), "{e}");
    let tag = from.rsplit_once(':').unwrap().0;
    let e = fx.err("connect", json!({"links": [{"from": format!("{tag}:ZZ"), "to": to}]}));
    assert!(e.contains("hat keinen Anschluss 'ZZ'. Anschlüsse: "), "{e}");
    let e = fx.err("connect", json!({"links": [{"from": "K1", "to": to}]}));
    assert!(e.starts_with("'K1' ist weder ein Anschluss (Kennzeichen:Anschluss, z. B. '-K1:13') noch eine Schiene des Blatts"), "{e}");
    assert_eq!(fx.objects(), n);
}

/// A free pin of the PLC card on page 103 goes to rail M: perpendicular onto the rail, with a junction, in the net of
/// the rail.
#[test]
fn connect_reaches_a_rail_with_a_junction() {
    let page = 103;
    let mut fx = Fx::sample("connect-rail", page);
    let rails: Vec<String> = kxsdk::wiring::kits::rails_of(&fx.session.as_ref().unwrap().model(page).unwrap()).into_iter().map(|r| format!("{} y {} x {}..{}", r.name, r.y, r.x0, r.x1)).collect();
    let (v, line) = fx.call("connect", json!({"links": [{"from": "-103A2:21", "to": "M"}]})).unwrap_or_else(|e| panic!("{e}; Schienen {rails:?}"));
    assert_eq!(line, "1 verbunden");
    let path = v["connected"][0]["path"].as_array().unwrap().clone();
    let last = path.last().unwrap();
    let before = &path[path.len() - 2];
    assert_eq!(last[0], before[0], "senkrecht auf die Schiene: {v}");
    let m = fx.session.as_ref().unwrap().model(page).unwrap();
    let first = kxewf::model::from_handle(v["connected"][0]["handles"][0].as_u64().unwrap()).unwrap();
    let c = m.conductor_of(first).unwrap();
    assert!([c.a, c.b].iter().any(|e| matches!(e, End::Junction(_))), "endet an einem Punkt: {v}");
    assert_eq!(v["connected"][0]["to"], "M");
    // the same pin to the same rail: already connected; unknown rail: which ones exist
    assert!(fx.err("connect", json!({"links": [{"from": "-103A2:21", "to": "M"}]})).contains("schon verbunden"));
    let e = fx.err("connect", json!({"links": [{"from": "-103A2:20", "to": "L9"}]}));
    assert!(e.contains("(Schienen: ") && e.contains('M'), "{e}");
    assert!(fx.err("connect", json!({"links": [{"from": "M", "to": "L+"}]})).starts_with("Zwei Schienen"));
}

/// The lower pin of a coil to the rail above (safety chain). The tap straight above the pin needs a detour around the
/// coil and back (four bends); a grid step beside it needs one. connect takes the path with the fewest bends, the
/// conductor ends perpendicular on the rail.
#[test]
fn connect_takes_the_tap_with_the_fewest_bends() {
    let page = 103;
    let mut fx = Fx::sample("connect-coil", page);
    let tmp = kxtest::Temp::new("kxsdk-coil");
    fx.libs.push(kxewf::library::Library::open(&kxsdk::library::electrical::create_electro_library(tmp.path()).unwrap()));
    let (v, _) = fx.ok("place_symbol", json!({"symbol_id": "FEK004", "x": 900, "y": 700, "free": true}));
    let tag = v["tag"].as_str().unwrap().to_string();
    let a2 = v["pins"].as_array().unwrap().iter().find(|p| p["text"] == "A2").expect("Anschluss A2").clone();
    let a1 = v["pins"].as_array().unwrap().iter().find(|p| p["text"] == "A1").unwrap().clone();
    assert!(a2["y"].as_f64() < a1["y"].as_f64(), "A2 liegt unter A1: {v}");
    let (v, _) = fx.ok("connect", json!({"links": [{"from": format!("{tag}:A2"), "to": "M"}]}));
    let path: Vec<[f64; 2]> = serde_json::from_value(v["connected"][0]["path"].clone()).unwrap();
    assert!(path.len() <= 3, "höchstens ein Knick: {path:?}");
    let n = path.len();
    assert_eq!(path[n - 1][0], path[n - 2][0], "senkrecht auf die Schiene: {path:?}");
}

/// A terminal with an open wire above it (field feeder) is connected at the open end, not at the terminal.
#[test]
fn connect_continues_the_open_end_above_a_terminal() {
    let page = 104;
    let mut fx = Fx::sample("connect-open", page);
    let (v, _) = fx.ok("connect", json!({"links": [{"from": "-104X2:1", "to": "-104X4:1"}]}));
    let path = v["connected"][0]["path"].as_array().unwrap();
    assert_eq!(path.first().unwrap(), &json!([380.0, 784.0]), "am offenen Ende über -104X2:1: {v}");
    assert_eq!(path.last().unwrap(), &json!([780.0, 784.0]), "am offenen Ende über -104X4:1: {v}");
    let m = fx.session.as_ref().unwrap().model(page).unwrap();
    let first = kxewf::model::from_handle(v["connected"][0]["handles"][0].as_u64().unwrap()).unwrap();
    let c = m.conductor_of(first).unwrap();
    assert!(![c.a, c.b].contains(&End::Free), "kein offenes Ende mehr: {:?}", (c.a, c.b));
}
