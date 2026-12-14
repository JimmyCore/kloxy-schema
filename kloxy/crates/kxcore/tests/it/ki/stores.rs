//! The page, style, standard and field tools of the AI give the same on an EWF project and on its kloxy twin, inside a
//! proposal that is accepted or discarded the same way. On the sample project Mehrzweckhalle Nord.

use super::both::{ai_task, model, on_both, PAGE};
use kxcore::{exec, Workspace};
use kxsdk::standard::drawing::Standard;
use serde_json::{json, Value};

/// What a sheet shows of its text styles and wire widths: per text its size, bold and font, per wire its width.
type Looks = (Vec<(String, i64, bool, String)>, Vec<i64>);

fn looks(w: &Workspace, page: i64) -> Looks {
    let m = w.doc.model(page).expect("sheet there");
    let size = |v: f64| (v * 100.0).round() as i64;
    let mut texts: Vec<_> = m.dev_texts().map(|t| (t.text.clone(), size(t.size), t.bold, t.font.clone())).collect();
    texts.extend(m.texts.iter().map(|t| (t.text.clone(), size(t.size), t.bold, t.font.clone())));
    let mut wires: Vec<i64> = m.wires.iter().map(|x| size(x.width)).collect();
    texts.sort();
    wires.sort();
    (texts, wires)
}

fn pages(w: &Workspace) -> Vec<(i64, String)> {
    w.doc.book_pages()
}

/// Accepting is one undo step that undo takes back whole.
fn accept_and_undo(w: &mut Workspace, check: impl Fn(&Workspace)) {
    w.accept_proposal().unwrap();
    assert!(w.info().can_undo, "accepting is an undo step");
    check(w);
    assert!(exec(w, "edit.undo").ok);
    assert!(!w.info().can_undo, "exactly one step");
}

/// A sheet other than the model sheet has its text styles matched to the model; the tool reads the styles first. Discarding
/// gives the sheet back, accepting is one undo step.
#[test]
fn page_styles_and_match_style_give_the_same_on_both_stores() {
    let (ewf, kloxy) = on_both("stile", |mut w| {
        let z = ai_task(&mut w);
        let target = 103;
        let before = looks(&w, target);
        let (styles, _) = w.ai_tool(z, "page_styles", &json!({"page": target})).unwrap();
        assert!(!w.proposal_open(), "reading opens no proposal");
        assert!(w.ai_tool(z, "page_styles", &json!({"page": 999})).unwrap_err().contains("999"));

        let (v, line) = w.ai_tool(z, "match_style", &json!({"like_page": PAGE, "pages": [target]})).unwrap();
        assert!(v["applied"].as_u64().unwrap() > 0, "{v}");
        assert!(line.contains("Stil wie Blatt"), "{line}");
        assert!(w.proposal_open());
        let matched = looks(&w, target);
        assert_ne!(matched, before, "the target takes the model's styles");
        let (after, _) = w.ai_tool(z, "page_styles", &json!({"page": target})).unwrap();
        // what is matched reads as the model sheet reads
        let (model_styles, _) = w.ai_tool(z, "page_styles", &json!({"page": PAGE})).unwrap();
        let usual = |v: &Value| ["size", "bold", "font"].map(|k| v["texts"][0]["usual"][k].clone());
        assert_eq!(usual(&after), usual(&model_styles));

        // the target is the model: nothing to match
        assert!(w.ai_tool(z, "match_style", &json!({"like_page": PAGE, "pages": [PAGE]})).unwrap_err().contains("dasselbe Blatt"));

        w.discard_proposal();
        assert_eq!(looks(&w, target), before, "discarding gives the sheet back");
        assert!(!w.info().can_undo && !w.info().dirty);

        w.ai_tool(z, "match_style", &json!({"like_page": PAGE, "pages": [target]})).unwrap();
        accept_and_undo(&mut w, |w| assert_eq!(looks(w, target), matched));
        assert_eq!(looks(&w, target), before);
        (styles, v, matched)
    });
    assert_eq!(ewf, kloxy, "the same styles, the same matching on both stores");
}

/// `set_style` changes the texts of a device or a free text on both stores.
#[test]
fn set_style_changes_the_texts_the_same_on_both_stores() {
    let (ewf, kloxy) = on_both("setstil", |mut w| {
        let z = ai_task(&mut w);
        let before = looks(&w, PAGE);
        let dev = model(&w).devices.iter().find(|d| !d.tag().is_empty()).expect("a device with a tag").clone();
        let (v, _) = w.ai_tool(z, "set_style", &json!({"handles": [kxewf::model::handle(dev.id)], "size": 20, "bold": true})).unwrap();
        assert!(v["changed_texts"].as_u64().unwrap() > 0, "{v}");
        let now = looks(&w, PAGE);
        assert_ne!(now, before);
        assert!(w.ai_tool(z, "set_style", &json!({"handles": [kxewf::model::handle(dev.id)]})).unwrap_err().contains("Nichts zu ändern"));
        w.discard_proposal();
        assert_eq!(looks(&w, PAGE), before);
        (v, now)
    });
    assert_eq!(ewf, kloxy);
}

fn standard_of(wire_width: f64, texts: bool) -> Standard {
    let mut s = Standard::default();
    (s.check_texts, s.check_grid, s.check_terminals, s.check_bands, s.check_symbols, s.check_tags) = (texts, false, false, false, false, false);
    s.check_wires = true;
    s.wire_width = wire_width;
    s
}

/// The company standard is checked and fixed by the tools on both stores: the same findings, the same fix, in the proposal.
#[test]
fn check_standard_and_fix_standard_give_the_same_on_both_stores() {
    let (ewf, kloxy) = on_both("standard", |mut w| {
        // a company folder of its own (the settings of the run have their own, that is left when the run ends)
        let firma = std::env::temp_dir().join(format!("kxcore-stores-firma-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&firma);
        std::fs::create_dir_all(&firma).unwrap();
        let _firma = kxcore::projdata::CompanyDirHere::enter(firma.clone());
        let z = ai_task(&mut w);
        let e = w.ai_tool(z, "check_standard", &json!({})).unwrap_err();
        assert!(e.contains("Kein Firmenstandard"), "{e}");
        let mut std = standard_of(2.5, true);
        std.texts.iter_mut().find(|t| t.kind == "sKen").expect("a rule for the tag").size = Some(14.0);
        std.save_new_version(&firma, 0, "Strichstärke 2,5 und Kennzeichen 14 pt", "2026-01-01").unwrap();

        let before = looks(&w, PAGE);
        let (v, line) = w.ai_tool(z, "check_standard", &json!({})).unwrap();
        let rules: Vec<&str> = v["findings"].as_array().unwrap().iter().map(|f| f["rule"].as_str().unwrap()).collect();
        assert!(rules.contains(&"Leitungen") && rules.contains(&"Texte"), "{v}");
        assert!(!w.proposal_open(), "checking opens no proposal");

        let (fixed, _) = w.ai_tool(z, "fix_standard", &json!({})).unwrap();
        assert!(fixed["applied"].as_u64().unwrap() > 0, "{fixed}");
        let after = looks(&w, PAGE);
        assert!(after.1.iter().all(|x| *x == 250), "all wires 2.5 pt");
        assert!(after.0.iter().any(|t| t.1 == 1400), "the tag text is 14 pt");
        let (v2, _) = w.ai_tool(z, "check_standard", &json!({})).unwrap();
        assert!(v2["findings"].as_array().unwrap().is_empty(), "nothing left: {v2}");
        w.discard_proposal();
        assert_eq!(looks(&w, PAGE), before);

        w.ai_tool(z, "fix_standard", &json!({"rule": "Leitungen"})).unwrap();
        let wires_only = looks(&w, PAGE);
        assert!(wires_only.1.iter().all(|x| *x == 250) && wires_only.0 == before.0, "only the wire rule");
        accept_and_undo(&mut w, |w| assert_eq!(looks(w, PAGE), wires_only));
        assert_eq!(looks(&w, PAGE), before);
        let _ = line;
        (v["findings"].clone(), fixed["applied"].clone(), after)
    });
    assert_eq!(ewf, kloxy);
}

/// New sheets, copies, deletes, a link, opening a sheet and the plants on both stores: the same book, in the proposal,
/// and discarding gives the book back.
#[test]
fn the_page_tools_give_the_same_on_both_stores() {
    let (ewf, kloxy) = on_both("blaetter", |mut w| {
        let z = ai_task(&mut w);
        let book = pages(&w);
        let (plants, _) = w.ai_tool(z, "list_plants", &json!({})).unwrap();
        assert!(!w.proposal_open());

        // a new sheet with the form of its model; the tools work on it from then on
        let (v, _) = w.ai_tool(z, "add_page", &json!({"title": "Heizgruppe 1"})).unwrap();
        let new = v["page"].as_i64().unwrap();
        assert!(w.proposal_open());
        assert!(pages(&w).contains(&(new, "Heizgruppe 1".to_string())));
        assert!(v["frame"].is_array() && v["paper"].is_array(), "{v}");
        let (l, _) = w.ai_tool(z, "add_link", &json!({"url": "https://kloxy.ai", "label": "Hilfe", "x": 100, "y": 100})).unwrap();
        assert!(l["handle"].is_u64());
        assert!(w.doc.model(new).unwrap().texts.iter().any(|t| t.text.contains("https://kloxy.ai")), "the link is a text of the new sheet");
        assert!(w.ai_tool(z, "add_page", &json!({"title": "Doppelt", "number": new})).unwrap_err().contains("gibt es schon"));

        // copy a sheet, delete the copy, open another sheet
        let (c, _) = w.ai_tool(z, "copy_pages", &json!({"pages": [104]})).unwrap();
        let copy = c["copied"][0]["to"].as_i64().unwrap();
        // the tags that carried the number of the sheet are texts the copy changed
        assert!(c["texts_replaced"].as_u64().is_some_and(|n| n > 0), "{c}");
        assert!(pages(&w).iter().any(|p| p.0 == copy));
        assert!(w.gate_state().is_ok(), "a copy brings no new findings: {:?}", w.gate_state());
        let (o, _) = w.ai_tool(z, "open_page", &json!({"page": 101})).unwrap();
        assert_eq!(o["page"], 101);
        assert!(w.ai_tool(z, "open_page", &json!({"page": 999})).unwrap_err().contains("999"));
        w.ai_tool(z, "delete_pages", &json!({"pages": [copy]})).unwrap();
        assert!(!pages(&w).iter().any(|p| p.0 == copy));
        let last = pages(&w).iter().map(|p| p.0).collect::<Vec<_>>();
        assert!(w.ai_tool(z, "delete_pages", &json!({"pages": last})).unwrap_err().contains("letzte Blatt"));
        assert!(w.ai_tool(z, "delete_pages", &json!({"pages": [999]})).unwrap_err().contains("999"));

        let proposed = pages(&w);
        w.discard_proposal();
        assert_eq!(pages(&w), book, "discarding gives the book back");
        assert!(!w.info().can_undo);

        w.ai_tool(z, "add_page", &json!({"title": "Heizgruppe 1"})).unwrap();
        accept_and_undo(&mut w, |w| assert!(pages(w).iter().any(|p| p.1 == "Heizgruppe 1")));
        assert_eq!(pages(&w), book);
        (plants, v, c, proposed)
    });
    assert_eq!(ewf, kloxy);
}

/// A field feeder is placed on both stores with the same terminals, cable and device; the library's devices are listed.
#[test]
fn the_field_tools_give_the_same_on_both_stores() {
    let (ewf, kloxy) = on_both("feld", |mut w| {
        let z = ai_task(&mut w);
        let (list, _) = w.ai_tool(z, "list_field_devices", &json!({})).unwrap();
        let device = list["devices"][0]["device"].as_str().expect("a field device").to_string();
        assert!(!w.proposal_open());
        let before = model(&w);
        w.ai_tool(z, "open_page", &json!({"page": 104})).unwrap();
        let (v, line) = w.ai_tool(z, "place_field_feeder", &json!({"device": device, "x": 800})).unwrap();
        assert!(w.proposal_open(), "{line}");
        assert!(v["terminals"].as_array().is_some_and(|t| !t.is_empty()), "{v}");
        assert!(v["conductors"].as_array().is_some_and(|c| !c.is_empty()), "{v}");
        let placed = w.doc.model(104).unwrap().devices.len();
        w.discard_proposal();
        assert!(w.doc.model(104).unwrap().devices.len() < placed, "discarding takes the feeder back");
        assert_eq!(model(&w).devices.len(), before.devices.len());
        // the strip tag and the numbers follow the sheet, the same on both stores
        (list, v["terminals"].clone(), v["cable"].clone(), v["device_tag"].clone(), v["terminal_line_y"].clone())
    });
    assert_eq!(ewf, kloxy);
}
