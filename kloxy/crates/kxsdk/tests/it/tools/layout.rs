//! Placing on the sheet layout (height per device kind).

use super::fx::{with_kasten_a3, Fx};
use kxsdk::standard::sheet_layout::Aufbau;
use kxsdk::tools::sym_index;
use serde_json::json;

/// Id of the first symbol of a kind, as a test needs it for placing (the search itself runs in the runtime and is
/// tested in `kxcore/tests/it/symbole/suche.rs`).
fn symbol_of_kind(fx: &mut Fx, kind: &str) -> String {
    let idx = sym_index(&mut fx.index, &fx.libs);
    idx.iter().find(|s| s.device && s.kind.trim().contains(kind)).unwrap_or_else(|| panic!("kein Symbol der Art {kind}")).id.clone()
}

/// Page layout for the tests: terminal line 434, cable 354, field devices 274, protection 914 (page with frame from y 40).
fn test_layout() -> Aufbau {
    Aufbau {
        terminals: 394.0,
        cable: 314.0,
        field: 234.0,
        protect: 874.0,
        sheets: 12,
        learned: vec!["terminals".into(), "cable".into(), "field".into(), "protect".into()],
        ..Aufbau::default_for(1108.0)
    }
}

#[test]
fn with_a_sheet_layout_a_motor_never_lands_in_the_middle_of_the_sheet() {
    let mut fx = with_kasten_a3("at-layout-place");
    fx.layout = Some(test_layout());
    let frame = fx.session.as_ref().unwrap().doc(11).unwrap().header().frame;
    assert_eq!((frame[1], frame[3]), (40.0, 1108.0), "the heights below apply to this form");
    // the motor: the model names a height in the middle of the sheet, it lands at the bottom, in the field. The sheet has
    // its terminal row at 454 (a variant of the layout, 434): the field devices follow it at the distance of the layout
    // (160), so 294
    let motor = symbol_of_kind(&mut fx, "MGer_M");
    let (v, line) = fx.ok("place_symbol", json!({"symbol_id": motor, "x": 1400, "y": 700}));
    assert!(line.ends_with("(1400, 294)"), "{line}");
    assert!(v["moved"].as_str().unwrap().contains("Feldgeräte") && v["moved"].as_str().unwrap().contains("294"), "{v}");
    // a terminal likewise: onto the terminal line. This sheet already has a row at 454, close to the layout (434): new
    // ones join it there
    let term = symbol_of_kind(&mut fx, "Kle_X");
    let (_, line) = fx.ok("place_symbol", json!({"symbol_id": term, "x": 1400, "y": 830}));
    assert!(line.ends_with("(1400, 454)"), "{line}");
    // the given height stays only when the task demands it
    let (v, line) = fx.ok("place_symbol", json!({"symbol_id": motor, "x": 1200, "y": 704, "free": true}));
    assert!(line.ends_with("(1200, 704)") && v.get("moved").is_none(), "free=true keeps the height: {line}");
    // the check names what lies beside the layout (the freely placed one), and only that
    let (v, line) = fx.ok("check_consistency", json!({}));
    let f = v["layout_findings"].as_array().expect("finding about the sheet layout");
    assert_eq!(f.len(), 1, "{v}");
    assert!(f[0]["text"].as_str().unwrap().contains("richtig ist y 294") && line.contains("neben dem Blattaufbau"), "{v} {line}");
}

#[test]
fn with_a_sheet_layout_the_feeder_needs_no_height() {
    let mut fx = with_kasten_a3("at-layout-feeder");
    fx.layout = Some(test_layout());
    // without y: the terminal line (this sheet has its row at 454, close to the layout), cable and device below
    let (v, line) = fx.ok("place_field_feeder", json!({"device": "Pumpe 3~", "x": 1400}));
    assert!(line.starts_with("Feldabgang Pumpe 3~ gesetzt (Klemmenlinie y 454)"), "{line}");
    assert_eq!(v["terminal_line_y"], 454.0);
    // a y in the middle of the sheet does not count ...
    let (v, _) = fx.ok("place_field_feeder", json!({"device": "Pumpe 1~", "x": 1160, "y": 830}));
    assert_eq!(v["terminal_line_y"], 454.0);
    // ... unless the task asks for a row of its own
    let (v, _) = fx.ok("place_field_feeder", json!({"device": "Pumpe 1~", "x": 900, "y": 834, "free": true}));
    assert_eq!(v["terminal_line_y"], 834.0);
    let s = fx.session.as_ref().unwrap();
    let doc = s.doc(11).unwrap();
    let (ids, from) = (doc.ids(), fx.proposal.as_ref().unwrap().new_from(s, 11).as_u32());
    let ys = |want: &str| -> Vec<f64> {
        let mut v: Vec<f64> = doc
            .groups()
            .into_iter()
            .filter(|(a, _)| ids[*a] >= from)
            .filter_map(|(a, b)| (a..=b).map(|i| &doc.objects[i]).find(|o| o.raw_kind() == "Symb"))
            .filter(|o| o.raw_get("kind").unwrap_or_default().contains(want))
            .filter_map(|o| o.raw_nums("pt").map(|p| p[1]))
            .collect();
        v.sort_by(f64::total_cmp);
        v.dedup();
        v
    };
    // the cables of the sheet are at 414 (close to the layout: that counts), the field devices follow the terminal row
    // 454 at the distance of the layout (160), at 294
    assert!(ys("Kab_W").contains(&414.0), "Kabel: {:?}", ys("Kab_W"));
    assert!(ys("Ger_M").contains(&294.0), "Feldgeräte: {:?}", ys("Ger_M"));
    // without a layout the height is needed as before
    fx.layout = None;
    assert!(fx.err("place_field_feeder", json!({"device": "Pumpe 1~", "x": 700})).contains("'y' fehlt"));
}
