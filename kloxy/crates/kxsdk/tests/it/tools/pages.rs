//! New sheets and links.

use super::fx::Fx;
use serde_json::json;

#[test]
fn add_page_takes_the_form_and_the_agent_draws_there() {
    let mut fx = Fx::new_a3("at-page");
    let pages = fx.ok("list_pages", json!({})).0;
    let form_parts = fx.session.as_ref().unwrap().doc(10).unwrap().objects.iter().filter(|o| o.is_locked()).count();
    let (v, line) = fx.ok("add_page", json!({"title": "Klappenantriebe", "like_page": 10}));
    let n = v["page"].as_i64().unwrap();
    assert!(n > 10 && !pages.as_array().unwrap().iter().any(|p| p["page"] == n), "a free number after the model page");
    assert_eq!(line, format!("Blatt {n} „Klappenantriebe“ angelegt (Formular wie Blatt 10)"));
    assert_eq!(fx.page, n, "the editor follows the agent to the new page");
    let s = fx.session.as_ref().unwrap();
    assert!(s.page_list().iter().any(|(p, t)| *p == n && t == "Klappenantriebe"));
    let d = s.doc(n).unwrap();
    assert_eq!(d.objects.len(), form_parts, "only the form, no devices or wires");
    assert_eq!(d.groups().len(), 0);
    let p = fx.proposal.as_ref().unwrap();
    assert_eq!((p.page, p.new_from(s, n)), (n, kxmodel::ElementId::from_u32(0)), "on a new page everything is new");
    // drawing goes to the new page and counts as new there
    fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 300, "y": 400}));
    fx.ok("add_link", json!({"x": 300, "y": 300, "url": "https://www.belimo.com/datenblatt.pdf", "label": "Datenblatt NV24A"}));
    let p = fx.proposal.as_ref().unwrap();
    let c = p.count(fx.session.as_ref().unwrap());
    assert!(c.pages == 1 && c.added >= 2, "the page, the device and the link: {c:?}");
    let texts = fx.ok("get_page", json!({})).0["texts"].clone();
    assert!(texts.as_array().unwrap().iter().any(|t| t["text"] == "Datenblatt NV24A https://www.belimo.com/datenblatt.pdf"));
    // discarding removes the page again
    let p = fx.proposal.take().unwrap();
    assert_eq!(p.discard(fx.session.as_mut().unwrap()), 0);
    assert!(!fx.session.as_ref().unwrap().page_list().iter().any(|(p, _)| *p == n));
}

#[test]
fn add_page_and_link_check_their_input() {
    let mut fx = Fx::new_a3("at-page-err");
    assert_eq!(fx.err("add_page", json!({"title": "X", "number": 10})), "Blatt 10 gibt es schon. Eine freie Nummer wählen oder 'number' weglassen.");
    assert_eq!(fx.err("add_page", json!({})), "Parameter 'title' fehlt");
    assert_eq!(fx.err("add_page", json!({"title": ""})), "Parameter 'title' fehlt oder ist leer");
    assert_eq!(fx.err("add_link", json!({"x": 300, "y": 300, "url": "www.belimo.com"})), "'url' muss eine vollständige Adresse mit https:// sein");
    assert!(fx
        .err("add_link", json!({"x": 1500, "y": 300, "url": "https://www.belimo.com/mam/general-documents/datasheets/de-ch/belimo_NV24A-MP-TPC_datasheet_de-ch.pdf"}))
        .contains("ragt bei x=1500 über den Zeichenrahmen"));
    let (v, line) = fx.ok("add_link", json!({"x": 300, "y": 300, "url": "https://belimo.com/a"}));
    assert_eq!((v["text"].as_str(), line.as_str()), (Some("https://belimo.com/a"), "Link https://belimo.com/a"));
    assert_eq!(fx.page, 10);
}
