//! Agent-Werkzeuge auf einer Arbeitskopie des Beispielschemas (ohne Herstellerordner übersprungen).

use super::*;
use crate::testutil;
use serde_json::json;

/// Document context on a scratch copy of the sample schema (tests are skipped without the vendor folder).
struct Fx {
    _base: testutil::Scratch,
    session: Option<Session>,
    libs: Vec<Library>,
    symbols: HashMap<PathBuf, Option<Rc<SymbolFile>>>,
    index: Option<Rc<Vec<SymInfo>>>,
    proposal: Option<Proposal>,
    page: i64,
    changed: bool,
    cleared: bool,
    standard: Option<crate::standard::Standard>,
    layout: Option<crate::aufbau::Aufbau>,
}

impl Fx {
    fn new(name: &str) -> Option<Fx> {
        let (base, dir) = testutil::setup(name)?;
        let lib = testutil::library()?;
        let mut s = Session::open(&dir).unwrap();
        s.ensure_loaded(10).unwrap();
        Some(Fx { _base: base, session: Some(s), libs: vec![lib], symbols: HashMap::new(), index: None, proposal: None, page: 10, changed: false, cleared: false, standard: None, layout: None })
    }

    /// Am eigenen Beispielprojekt Mehrzweckhalle Nord, Blatt `page`, ohne Symbolbibliothek.
    fn sample(name: &str, page: i64) -> Option<Fx> {
        let (base, dir) = testutil::sample(name)?;
        let mut s = Session::open(&dir).unwrap();
        s.ensure_loaded(page).unwrap();
        Some(Fx { _base: base, session: Some(s), libs: vec![], symbols: HashMap::new(), index: None, proposal: None, page, changed: false, cleared: false, standard: None, layout: None })
    }

    /// Handle (feste Kennung) des Objekts an Platz `slot` des Blatts.
    fn handle_at(&self, slot: usize) -> u64 {
        msformat::model::handle_at(self.session.as_ref().unwrap().doc(self.page).unwrap(), slot).unwrap()
    }

    /// Platz des Objekts mit Handle `h` im Blatt.
    fn slot(&self, h: u64) -> usize {
        msformat::model::slot_of_handle(self.session.as_ref().unwrap().doc(self.page).unwrap(), h).unwrap()
    }

    fn call_as(&mut self, session_id: u64, agent: &str, name: &str, input: Value) -> ToolResult {
        let mut ctx = ToolCtx {
            session: &mut self.session,
            libs: &self.libs,
            symbols: &mut self.symbols,
            index: &mut self.index,
            proposal: &mut self.proposal,
            session_id,
            agent: agent.to_string(),
            page: self.page,
            grid: 10.0,
            changed: false,
            clear_selection: false,
            switched_page: None,
            standard: self.standard.clone(),
            layout: self.layout.clone(),
        };
        // wie im Programm (`run_logged`): die Änderung des Werkzeugs gehört zum Vorschlag
        let tx = ctx.session.as_ref().map(|s| s.begin());
        let r = run_tool(&mut ctx, name, &input);
        self.changed = ctx.changed;
        self.cleared = ctx.clear_selection;
        if let Some(p) = ctx.switched_page {
            self.page = p;
        }
        if let (Some(tx), Some(p), Some(s)) = (tx, self.proposal.as_mut(), self.session.as_ref()) {
            if p.session_id == session_id {
                p.record(&tx, s);
            }
        }
        r
    }

    fn call(&mut self, name: &str, input: Value) -> ToolResult {
        self.call_as(1, "Zeichner", name, input)
    }

    fn ok(&mut self, name: &str, input: Value) -> (Value, String) {
        self.call(name, input).unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    fn err(&mut self, name: &str, input: Value) -> String {
        self.call(name, input).err().unwrap_or_else(|| panic!("{name} should fail"))
    }

    fn objects(&self) -> usize {
        self.session.as_ref().and_then(|s| s.doc(self.page)).map(|d| d.objects.len()).unwrap()
    }
}

#[test]
fn reading_tools_change_nothing() {
    let Some(mut fx) = Fx::new("at-read") else { return };
    let (v, line) = fx.ok("list_pages", json!({}));
    assert_eq!(line, "Blattliste gelesen");
    assert!(v.as_array().unwrap().iter().any(|p| p["page"] == 10 && p["title"] == "Einspeisung"));
    let (v, line) = fx.ok("get_page", json!({}));
    assert_eq!(line, "Blatt 10 gelesen");
    assert_eq!(v["page"], 10);
    assert!(!v["devices"].as_array().unwrap().is_empty());
    assert!(v["wires_total"].as_u64().unwrap() > 0);
    assert_eq!(v["paper"].as_array().unwrap().len(), 4);
    let (_, line) = fx.ok("get_page", json!({"page": 2}));
    assert_eq!(line, "Blatt 2 gelesen");
    let (v, _) = fx.ok("check_consistency", json!({}));
    assert_eq!(v["new_findings"], json!([]));
    assert!(fx.proposal.is_none(), "reading opens no proposal");
    assert!(!fx.changed && !fx.cleared);
}

/// Gesucht wird in der Laufzeit (`search_symbols` im Register von `mscore`, geprüft in `mscore/tests/symbolsuche.rs`);
/// hier nur die Kennung des ersten Symbols einer Art, wie sie ein Test zum Setzen braucht.
fn symbol_of_kind(fx: &mut Fx, kind: &str) -> String {
    let idx = sym_index(&mut fx.index, &fx.libs);
    idx.iter().find(|s| s.device && s.kind.trim().contains(kind)).unwrap_or_else(|| panic!("kein Symbol der Art {kind}")).id.clone()
}

#[test]
fn symbols_are_described() {
    let Some(mut fx) = Fx::new("at-sym") else { return };
    let (v, line) = fx.ok("get_symbol", json!({"symbol_id": "etk001"}));
    assert_eq!(line, "Symbol ETK001 gelesen");
    assert_eq!(v["kind"], "MKon_K");
    assert_eq!(v["pins"][1], json!({"text": "A2", "dx": 0.0, "dy": -40.0}));
    assert_eq!(fx.err("get_symbol", json!({"symbol_id": "NOPE"})), "Symbol 'NOPE' nicht gefunden");
    assert!(fx.index.is_some(), "the symbol index is built once and kept");
}

#[test]
fn without_document_everything_fails_politely() {
    let Some(mut fx) = Fx::new("at-nodoc") else { return };
    fx.session = None;
    assert_eq!(fx.err("list_pages", json!({})), "Kein Dokument geöffnet");
    assert_eq!(fx.err("get_page", json!({})), "Kein Dokument geöffnet");
    assert_eq!(fx.err("check_consistency", json!({})), "Kein Dokument geöffnet");
    assert_eq!(fx.err("add_junction", json!({"x": 10, "y": 10})), "Kein Dokument geöffnet");
    assert!(fx.proposal.is_none());
}

#[test]
fn unknown_tool_is_named() {
    let Some(mut fx) = Fx::new("at-unknown") else { return };
    assert_eq!(fx.err("frobnicate", json!({})), "Unbekanntes Werkzeug 'frobnicate'");
}

#[test]
fn place_symbol_opens_the_proposal_and_snaps_to_the_grid() {
    let Some(mut fx) = Fx::new("at-place") else { return };
    let before = fx.objects();
    let (v, line) = fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 303, "y": 397, "tag": "Q5"}));
    assert!(fx.changed && !fx.cleared);
    // Raster des Blatts: 10 pt ab seinem Nullpunkt (40, 114), wie die Geräte, die schon im Schema stehen
    assert_eq!(line, "ETK001 -Q5 platziert (300, 394)");
    assert_eq!(v["tag"], "-Q5");
    assert_eq!(v["handle"], fx.handle_at(before));
    assert_eq!(v["pins"][0], json!({"text": "A1", "x": 300.0, "y": 394.0}));
    assert_eq!(v["pins"][1], json!({"text": "A2", "x": 300.0, "y": 354.0}));
    assert!(v.get("moved").is_none(), "ohne Blattaufbau bleibt die genannte Höhe");
    let p = fx.proposal.take().expect("proposal opened");
    assert_eq!((p.session_id, p.agent.as_str(), p.page), (1, "Zeichner", 10));
    assert!(fx.objects() > before);
    let s = fx.session.as_mut().unwrap();
    assert!(v["handle"].as_u64().unwrap() >= msformat::model::handle(p.new_from(s, 10)), "the new device is new for the proposal");
    // one device, however many objects it has
    let adds: Vec<kxmodel::op::Op> = p.tx.page_ops(s, 10).into_iter().filter(|o| o.act == kxmodel::op::Act::Add).collect();
    assert_eq!(adds.iter().filter(|o| matches!(&o.elem, kxmodel::op::Elem::Device { tag, .. } if tag == "-Q5")).count(), 1, "{adds:?}");
    assert!(p.new_findings(s, None, &fx.libs).is_empty(), "a clean placement is acceptable");
}

#[test]
fn place_symbol_checks_its_input() {
    let Some(mut fx) = Fx::new("at-place-err") else { return };
    assert_eq!(fx.err("place_symbol", json!({"symbol_id": "ETK001", "y": 400})), "Parameter 'path' oder 'x' fehlt");
    assert_eq!(fx.err("place_symbol", json!({"x": 1, "y": 400})), "Parameter 'symbol_id' fehlt");
    assert_eq!(fx.err("place_symbol", json!({"symbol_id": "NOPE", "x": 300, "y": 400})), "Symbol 'NOPE' nicht gefunden. Erst search_symbols verwenden.");
    assert_eq!(fx.err("place_symbol", json!({"symbol_id": "ETK001", "x": 5000, "y": 400})), "Punkt (5000, 404) liegt ausserhalb des Blatts (x 0..1680, y 0..1188)");
    assert!(!fx.changed);
    // the failed calls still opened the proposal (as before): nothing was drawn
    assert!(fx.proposal.as_ref().unwrap().count(fx.session.as_ref().unwrap()).is_empty());
}

#[test]
fn tag_prefix_is_kept_and_set_device_tag_changes_it() {
    let Some(mut fx) = Fx::new("at-tag") else { return };
    let (v, _) = fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 300, "y": 400, "tag": "=A+B-Q7"}));
    assert_eq!(v["tag"], "=A+B-Q7");
    let h = v["handle"].as_u64().unwrap();
    let (v, line) = fx.ok("set_device_tag", json!({"handle": h, "tag": "-K9"}));
    assert_eq!((v, line.as_str()), (json!({"ok": true}), "Kennzeichen -K9"));
    let (v, _) = fx.ok("get_page", json!({}));
    assert!(v["devices"].as_array().unwrap().iter().any(|d| d["handle"] == h && d["tag"] == "-K9"));
    assert_eq!(fx.err("set_device_tag", json!({"handle": 99999, "tag": "K10"})), "Handle ist kein Gerät");
    assert_eq!(fx.err("set_device_tag", json!({"tag": "K10"})), "Parameter 'handle' fehlt");
}

#[test]
fn draw_wire_accepts_orthogonal_paths_only() {
    let Some(mut fx) = Fx::new("at-wire") else { return };
    let (v, line) = fx.ok("draw_wire", json!({"points": [[300, 400], [300, 500], [300, 500], [400, 500]]}));
    assert_eq!((v, line.as_str()), (json!({"segments": 2}), "Leitung gezeichnet (2 Segmente)"));
    assert_eq!(fx.err("draw_wire", json!({})), "Parameter 'points' fehlt");
    assert_eq!(fx.err("draw_wire", json!({"points": [[300, 400]]})), "Mindestens zwei Punkte nötig");
    assert_eq!(fx.err("draw_wire", json!({"points": [[300, 400], [400, 500]]})), "Segment (300, 400) → (400, 500) ist nicht rechtwinklig");
    assert_eq!(fx.err("draw_wire", json!({"points": [[300, 400], [300]]})), "Falsche Anzahl (1), erwartet 2 Werte");
    assert_eq!(fx.err("draw_wire", json!({"points": [[300, 400], [300, "a"]]})), "Falscher Wert (string \"a\"), erwartet eine Zahl");
    assert_eq!(fx.err("draw_wire", json!({"points": [[300, 400], [300, 5000]]})), "Punkt (300, 5000) liegt ausserhalb des Blatts (x 0..1680, y 0..1188)");
}

#[test]
fn junction_and_text_are_added() {
    let Some(mut fx) = Fx::new("at-text") else { return };
    let n = fx.objects();
    let (_, line) = fx.ok("add_junction", json!({"x": 300, "y": 500}));
    assert_eq!(line, "Verbindungspunkt (300, 500)");
    let (_, line) = fx.ok("add_text", json!({"x": 500, "y": 500, "text": "Gross\nZwei", "size": 100}));
    assert_eq!(line, "Text „Gross Zwei“");
    assert_eq!(fx.objects(), n + 2);
    assert_eq!(fx.err("add_junction", json!({"x": 300})), "Parameter 'y' fehlt");
    assert_eq!(fx.err("add_junction", json!({"x": -5, "y": 500})), "Punkt (-5, 500) liegt ausserhalb des Blatts (x 0..1680, y 0..1188)");
    assert_eq!(fx.err("add_text", json!({"x": 5, "y": 5, "text": "  "})), "Parameter 'text' fehlt oder ist leer");
    // the added text is the object right after the junction and can be changed
    let h = fx.handle_at(n + 1);
    let (_, line) = fx.ok("set_text", json!({"handle": h, "text": "Neu\nText"}));
    assert_eq!(line, "Text geändert: „Neu Text“");
    // a text the proposal added and then changed is still just new
    assert_eq!(fx.proposal.as_ref().unwrap().count(fx.session.as_ref().unwrap()), kxmodel::op::Count { added: 2, ..Default::default() });
    assert_eq!(fx.session.as_ref().unwrap().doc(10).unwrap().objects[n + 1].text().as_deref(), Some("Neu\nText"));
    assert_eq!(fx.err("set_text", json!({"handle": 99999, "text": "x"})), "Handle 99999 gibt es auf Blatt 10 nicht");
    let (form, junction) = (fx.handle_at(0), fx.handle_at(n));
    assert_eq!(fx.err("set_text", json!({"handle": form, "text": "x"})), "Das ist kein änderbarer Text (Formularteile sind gesperrt)");
    assert_eq!(fx.err("set_text", json!({"handle": junction, "text": "x"})), "Das ist kein änderbarer Text (Formularteile sind gesperrt)");
}

#[test]
fn existing_objects_move_snapped_and_delete_with_counts() {
    let Some(mut fx) = Fx::new("at-edit") else { return };
    let (v, _) = fx.ok("get_page", json!({}));
    let wire = |i: usize| v["wires"][i]["handle"].as_u64().unwrap();
    let (w0, w1) = (wire(0), wire(1));
    let before_line = fx.session.as_ref().unwrap().doc(10).unwrap().objects[fx.slot(w0)].raw_nums("line").unwrap();
    let (v, line) = fx.ok("move_objects", json!({"handles": [w0], "dx": 13, "dy": -7}));
    assert_eq!((v, line.as_str()), (json!({"ok": true, "dx": 10.0, "dy": -10.0}), "1 verschoben (10, -10)"));
    let after_line = fx.session.as_ref().unwrap().doc(10).unwrap().objects[fx.slot(w0)].raw_nums("line").unwrap();
    assert_eq!((after_line[0], after_line[1]), (before_line[0] + 10.0, before_line[1] - 10.0));
    assert_eq!(fx.proposal.as_ref().unwrap().count(fx.session.as_ref().unwrap()).changed, 1);
    assert!(fx.changed && !fx.cleared);

    let n = fx.objects();
    let (v, line) = fx.ok("delete_objects", json!({"handles": [w1]}));
    assert_eq!(line, "1 gelöscht (1 Objekte)");
    assert_eq!(v["removed_objects"], 1);
    assert!(v.get("note").is_none(), "die anderen Handles bleiben gültig");
    assert_eq!(fx.objects(), n - 1);
    assert!(fx.cleared && fx.changed);
    let c = fx.proposal.as_ref().unwrap().count(fx.session.as_ref().unwrap());
    assert_eq!((c.removed, c.changed, c.added), (1, 1, 0), "one wire moved, one deleted");
}

#[test]
fn deleting_new_objects_keeps_the_boundary_and_counts_no_removal() {
    let Some(mut fx) = Fx::new("at-delnew") else { return };
    let n = fx.objects();
    let (v, _) = fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 300, "y": 400}));
    let h = v["handle"].as_u64().unwrap();
    let size = fx.objects() - n;
    let (v, line) = fx.ok("delete_objects", json!({"handles": [h]}));
    assert_eq!(v["removed_objects"], size);
    assert_eq!(line, format!("1 gelöscht ({size} Objekte)"));
    assert_eq!(fx.objects(), n);
    let c = fx.proposal.as_ref().unwrap().count(fx.session.as_ref().unwrap());
    assert_eq!((c.added, c.removed), (0, 0), "placed and deleted again: nothing new, nothing gone");
}

#[test]
fn locked_or_missing_handles_are_refused() {
    let Some(mut fx) = Fx::new("at-locked") else { return };
    let n = fx.objects();
    let form = fx.handle_at(0);
    assert_eq!(fx.err("move_objects", json!({"handles": [form], "dx": 10, "dy": 0})), format!("Handle {form} ist ein gesperrtes Formularteil und darf nicht geändert werden"));
    assert_eq!(fx.err("move_objects", json!({"handles": [], "dx": 10, "dy": 0})), "Keine Handles angegeben");
    assert_eq!(fx.err("move_objects", json!({"handles": [99999], "dx": 10, "dy": 0})), "Handle 99999 gibt es auf Blatt 10 nicht (gelöscht oder von einem anderen Blatt)");
    assert_eq!(fx.err("move_objects", json!({"handles": [0], "dx": 10, "dy": 0})), "Handle 0 gibt es auf Blatt 10 nicht (gelöscht oder von einem anderen Blatt)");
    assert_eq!(fx.err("move_objects", json!({"handles": ["a"], "dx": 10, "dy": 0})), "Falscher Wert (string \"a\"), erwartet eine ganze Zahl");
    assert_eq!(fx.err("delete_objects", json!({})), "Parameter 'handles' fehlt");
    assert_eq!(fx.err("delete_objects", json!({"handles": [form]})), format!("Handle {form} ist ein gesperrtes Formularteil und darf nicht geändert werden"));
    assert_eq!(fx.objects(), n);
    assert!(!fx.changed && !fx.cleared);
}

#[test]
fn handles_stay_valid_when_objects_before_them_are_deleted() {
    let mut fx = Fx::sample("at-ids", 102).expect("Blatt 102 im Beispielprojekt");
    let (v, _) = fx.ok("get_page", json!({}));
    let wires = v["wires"].as_array().unwrap().clone();
    assert!(wires.len() >= 3);
    let (first, last) = (wires[0]["handle"].as_u64().unwrap(), wires[wires.len() - 1]["handle"].as_u64().unwrap());
    let x0 = wires[wires.len() - 1]["line"][0].as_f64().unwrap();
    let dev = v["devices"][0]["handle"].as_u64().unwrap();
    let tag = v["devices"][0]["tag"].clone();
    // eine Leitung weiter vorn im Blatt löschen: die übrigen Objekte rücken nach, ihre Handles bleiben
    fx.ok("delete_objects", json!({"handles": [first]}));
    fx.ok("move_objects", json!({"handles": [last], "dx": 10, "dy": 0}));
    let (v, _) = fx.ok("get_page", json!({}));
    let w = v["wires"].as_array().unwrap().iter().find(|w| w["handle"] == last).expect("dieselbe Leitung unter demselben Handle");
    assert_eq!(w["line"][0].as_f64().unwrap(), x0 + 10.0);
    assert!(v["devices"].as_array().unwrap().iter().any(|d| d["handle"] == dev && d["tag"] == tag));
    assert!(!v["wires"].as_array().unwrap().iter().any(|w| w["handle"] == first));
    assert_eq!(fx.err("delete_objects", json!({"handles": [first]})), format!("Handle {first} gibt es auf Blatt 102 nicht (gelöscht oder von einem anderen Blatt)"));
    // ein neuer Text bekommt ein neues Handle, das es vorher nicht gab
    fx.ok("add_link", json!({"x": 200, "y": 300, "url": "https://example.com"}));
    let (v, _) = fx.ok("get_page", json!({}));
    let link = v["texts"].as_array().unwrap().iter().find(|t| t["text"] == "https://example.com").expect("der Link")["handle"].as_u64().unwrap();
    assert!(wires.iter().all(|w| w["handle"].as_u64() != Some(link)));
    fx.ok("set_text", json!({"handle": link, "text": "https://example.org"}));
}

#[test]
fn a_foreign_proposal_blocks_other_sessions() {
    let Some(mut fx) = Fx::new("at-foreign") else { return };
    fx.ok("add_junction", json!({"x": 300, "y": 500}));
    let r = fx.call_as(2, "Prüfer", "add_junction", json!({"x": 310, "y": 500}));
    assert_eq!(r.err().unwrap(), "Ein anderer Vorschlag (Zeichner) ist offen. Der Nutzer muss ihn zuerst übernehmen oder verwerfen.");
    // reading is still allowed for everyone
    assert!(fx.call_as(2, "Prüfer", "get_page", json!({})).is_ok());
}

#[test]
fn check_consistency_reports_only_new_findings_while_a_proposal_is_open() {
    let Some(mut fx) = Fx::new("at-check") else { return };
    // a lone junction on no wire is a new finding of the connection check (the gate before accepting)
    fx.ok("add_junction", json!({"x": 300, "y": 500}));
    let (v, line) = fx.ok("check_consistency", json!({}));
    assert_eq!(v["new_findings"], json!(["Verbindung Blatt 10: Verbindungspunkt liegt auf keiner Leitung"]));
    assert_eq!(v["total_findings"], fx.proposal.as_ref().unwrap().base_findings.len() + 1);
    assert_eq!(line, "Konsistenz geprüft: 1 neuer Befund");
    // nothing changed: no proposal, nothing new
    let Some(mut fx) = Fx::new("at-check2") else { return };
    fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 300, "y": 400}));
    let (v, line) = fx.ok("check_consistency", json!({}));
    assert_eq!(v["new_findings"], json!([]));
    assert_eq!(line, "Konsistenz geprüft: ok");
}

#[test]
fn discarding_restores_the_document_exactly() {
    let Some(mut fx) = Fx::new("at-discard") else { return };
    let n = fx.objects();
    let before = fx.ok("get_page", json!({})).0;
    let (a, b) = (fx.handle_at(120), fx.handle_at(121));
    fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 300, "y": 400, "tag": "-Q1"}));
    fx.ok("draw_wire", json!({"points": [[300, 400], [300, 500]]}));
    fx.ok("move_objects", json!({"handles": [a], "dx": 20, "dy": 0}));
    fx.ok("delete_objects", json!({"handles": [b]}));
    assert_ne!(fx.ok("get_page", json!({})).0, before);
    let p = fx.proposal.take().unwrap();
    assert_eq!(p.discard(fx.session.as_mut().unwrap()), 0);
    assert_eq!(fx.objects(), n);
    assert_eq!(fx.ok("get_page", json!({})).0, before);
}

#[test]
fn add_page_takes_the_form_and_the_agent_draws_there() {
    let Some(mut fx) = Fx::new("at-page") else { return };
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
    let Some(mut fx) = Fx::new("at-page-err") else { return };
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

#[test]
fn symbol_index_follows_the_cache_until_it_is_reset() {
    let Some(mut fx) = Fx::new("at-index") else { return };
    let a = sym_index(&mut fx.index, &fx.libs);
    let b = sym_index(&mut fx.index, &fx.libs);
    assert!(Rc::ptr_eq(&a, &b));
    assert!(a.iter().any(|s| s.id == "ETK001" && s.group.starts_with("Elektrotechnik")));
    fx.index = None;
    assert!(!Rc::ptr_eq(&a, &sym_index(&mut fx.index, &fx.libs)));
    let p = a.iter().find(|s| s.id == "ETK001").unwrap().path.clone();
    let c1 = cached_symbol(&mut fx.symbols, &p).unwrap();
    let c2 = cached_symbol(&mut fx.symbols, &p).unwrap();
    assert!(Rc::ptr_eq(&c1, &c2));
    assert!(cached_symbol(&mut fx.symbols, Path::new("/gibt/es/nicht.ewl")).is_none());
}

// ---------------------------------------------------------------- Feldabgang, Standard, Prüf-Tor (A1, A2)

/// Fixture with the company libraries "Firma Elektro" (terminals, cable cores) and the old "Firma Kasten" (field devices
/// as boxes) next to the EWF one, sheet 11 loaded.
fn with_kasten(name: &str) -> Option<(Fx, std::path::PathBuf)> {
    let mut fx = Fx::new(name)?;
    let tmp = std::env::temp_dir().join(format!("sg-at-kasten-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let rep = crate::kastenlib::build(&tmp, &fx.libs[0]).unwrap();
    fx.libs.push(Library::open(&rep.root));
    fx.libs.push(Library::open(&crate::elektrosymbols::create_electro_library(&tmp).unwrap()));
    fx.session.as_mut().unwrap().ensure_loaded(11).unwrap();
    fx.page = 11;
    Some((fx, tmp))
}

#[test]
fn field_devices_are_listed_from_the_company_library() {
    let Some((mut fx, tmp)) = with_kasten("at-fd-list") else { return };
    let (v, _) = fx.ok("list_field_devices", json!({}));
    let names: Vec<&str> = v["devices"].as_array().unwrap().iter().map(|d| d["device"].as_str().unwrap()).collect();
    assert!(names.contains(&"Pumpe 3~") && names.contains(&"Fühler 2-Leiter passiv"), "{names:?}");
    assert!(!names.contains(&"Drehstrom-Motor 3~") || names.len() >= 8);
    assert_eq!(v["bands"]["cable_below_terminals"], 40.0);
    let pump = v["devices"].as_array().unwrap().iter().find(|d| d["device"] == "Pumpe 3~").unwrap();
    assert_eq!(pump["conductors"], 4);
    assert_eq!(pump["pins"][3], json!({"name": "PE", "dx": 60.0}));
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn the_feeder_tool_draws_terminals_cable_and_device_in_their_bands() {
    let Some((mut fx, tmp)) = with_kasten("at-fd-place") else { return };
    assert!(fx.err("place_field_feeder", json!({"device": "Gibt es nicht", "x": 1480, "y": 704})).contains("Verfügbar: "));
    let (v, line) = fx.ok("place_field_feeder", json!({"device": "Pumpe 3~", "x": 1480, "y": 704}));
    assert!(fx.changed && !fx.cleared);
    assert!(line.starts_with("Feldabgang Pumpe 3~ gesetzt (Klemmenlinie y 704)"), "{line}");
    assert_eq!(v["terminal_line_y"], 704.0);
    assert_eq!(v["terminals"].as_array().unwrap().len(), 4);
    assert_eq!(v["conductors"][0], json!({"name": "U1", "x": 1480.0, "stub_top_y": 724.0}));
    assert!(v["cable"].as_str().unwrap().starts_with("-W") && v["device_tag"].as_str().unwrap().starts_with("-M"), "{v}");
    // the bands: terminals 704, cable 664, device pins 644
    let s = fx.session.as_ref().unwrap();
    let rows = crate::feldabgang::terminal_rows(s.doc(11).unwrap());
    assert!(rows.iter().any(|r| r.0 == 704.0 && r.1.len() == 4 && r.1[0] == 1480.0), "{rows:?}");
    assert!(crate::feldabgang::check_bands(s.doc(11).unwrap(), &Default::default()).is_empty());
    assert!(fx.proposal.is_some(), "the feeder is part of a proposal");
    // not on the sheet
    assert!(fx.err("place_field_feeder", json!({"device": "Pumpe 3~", "x": 5000, "y": 704})).contains("ausserhalb"));
    let _ = std::fs::remove_dir_all(&tmp);
}

/// Etappe E2.4: `get_page` nennt je Leitung, woran ihr Leiter hängt; am Beispielprojekt Mehrzweckhalle Nord.
#[test]
fn get_page_says_what_each_wire_connects() {
    let mut fx = Fx::sample("at-ends", 101).expect("Blatt 101 im Beispielprojekt");
    let (v, _) = fx.ok("get_page", json!({}));
    let wires = v["wires"].as_array().unwrap();
    let ends = |w: &Value| w["ends"].as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect::<Vec<_>>());
    // die Einspeisung: Klemme L1 zum Motorschutzschalter
    assert!(wires.iter().any(|w| ends(w).is_some_and(|e| e.contains(&"-101X1:L1".to_string()) && e.contains(&"-101Q1:1".to_string()))), "{v}");
    // ein geknickter Leiter: jedes seiner Stücke nennt dieselben Enden
    let mut seen: HashMap<Vec<String>, usize> = HashMap::new();
    for e in wires.iter().filter_map(ends) {
        *seen.entry(e).or_default() += 1;
    }
    assert!(seen.iter().any(|(e, n)| *n >= 2 && e.iter().any(|x| x.contains(':'))), "{seen:?}");
    // jede Leitung des Stromlaufs nennt zwei Enden
    assert!(wires.iter().filter(|w| w["ends"].is_null()).count() < wires.len() / 4, "{v}");
    assert!(wires.iter().filter_map(ends).all(|e| e.len() == 2 && e.iter().all(|x| !x.is_empty())));
}

#[test]
fn the_font_size_of_a_sheet_can_be_made_like_another_sheet() {
    let Some(mut fx) = Fx::new("at-style") else { return };
    fx.session.as_mut().unwrap().ensure_loaded(11).unwrap();
    // wie Blatt 11 aussieht: je Textart der übliche Stil
    let (v, _) = fx.ok("page_styles", json!({"page": 11}));
    let ken = v["texts"].as_array().unwrap().iter().find(|t| t["kind"] == "sKen").expect("Kennzeichen auf Blatt 11").clone();
    let usual = ken["usual"]["size"].as_f64().unwrap();
    assert!(usual > 3.0 && v["wire_width"].as_f64().is_some(), "{v}");
    // auf Blatt 10 die Kennzeichen eines Geräts verstellen (einzelne Texte: set_style)
    let (pg, _) = fx.ok("get_page", json!({"overview": true}));
    let dev = pg["devices"].as_array().unwrap().iter().find(|d| !d["tag"].as_str().unwrap_or("").is_empty()).expect("ein Gerät mit Kennzeichen")["handle"].as_u64().unwrap();
    assert!(fx.err("set_style", json!({"handles": [dev]})).contains("Nichts zu ändern"));
    let (v, line) = fx.ok("set_style", json!({"handles": [dev], "kind": "sKen", "size": usual + 7.0, "bold": true}));
    assert!(v["changed_texts"].as_u64().unwrap() >= 1 && line.starts_with("Schrift geändert"), "{v}");
    let odd = |fx: &mut Fx| -> bool {
        let (v, _) = fx.ok("page_styles", json!({"page": 10}));
        let k = v["texts"].as_array().unwrap().iter().find(|t| t["kind"] == "sKen").unwrap().clone();
        std::iter::once(&k["usual"]).chain(k["others"].as_array().unwrap().iter()).any(|x| x["size"].as_f64() == Some(usual + 7.0))
    };
    assert!(odd(&mut fx), "die verstellte Grösse ist zu sehen");
    // „mach die Schrift wie auf Blatt 11“: ein Aufruf
    let (v, line) = fx.ok("match_style", json!({"like_page": 11}));
    assert!(v["applied"].as_u64().unwrap() >= 1, "{v}");
    assert!(line.starts_with("Stil wie Blatt 11 auf 10"), "{line}");
    assert!(v["model"].as_array().unwrap().iter().any(|m| m.as_str().unwrap().starts_with("Kennzeichen")), "{v}");
    assert!(!odd(&mut fx), "nach dem Angleichen gibt es die verstellte Grösse nicht mehr");
    // ein zweites Mal ändert nichts; Vorbild = Ziel wird abgelehnt
    assert_eq!(fx.ok("match_style", json!({"like_page": 11})).0["applied"], 0);
    assert!(fx.err("match_style", json!({"like_page": 10})).contains("dasselbe Blatt"));
    assert!(fx.err("match_style", json!({})).contains("like_page"));
}

/// Blattaufbau für die Tests: Klemmenlinie 434, Kabel 354, Feldgeräte 274, Schutz 914 (Blatt mit Rahmen ab y 40).
fn test_layout() -> crate::aufbau::Aufbau {
    crate::aufbau::Aufbau {
        terminals: 394.0,
        cable: 314.0,
        field: 234.0,
        protect: 874.0,
        sheets: 12,
        learned: vec!["terminals".into(), "cable".into(), "field".into(), "protect".into()],
        ..crate::aufbau::Aufbau::default_for(1108.0)
    }
}

#[test]
fn with_a_sheet_layout_a_motor_never_lands_in_the_middle_of_the_sheet() {
    let Some((mut fx, tmp)) = with_kasten("at-layout-place") else { return };
    fx.layout = Some(test_layout());
    let frame = fx.session.as_ref().unwrap().doc(11).unwrap().header().frame;
    assert_eq!((frame[1], frame[3]), (40.0, 1108.0), "die Höhen unten gelten für dieses Formular");
    // der Motor: das Modell nennt eine Höhe mitten im Blatt, er landet unten im Feld. Das Blatt hat seine Klemmenreihe
    // auf 454 (eine Spielart des Aufbaus, 434): die Feldgeräte folgen ihr im Abstand des Aufbaus (160), also 294
    let motor = symbol_of_kind(&mut fx, "MGer_M");
    let (v, line) = fx.ok("place_symbol", json!({"symbol_id": motor, "x": 1400, "y": 700}));
    assert!(line.ends_with("(1400, 294)"), "{line}");
    assert!(v["moved"].as_str().unwrap().contains("Feldgeräte") && v["moved"].as_str().unwrap().contains("294"), "{v}");
    // eine Klemme ebenso: auf die Klemmenlinie. Dieses Blatt hat schon eine Reihe auf 454, nahe am Aufbau (434):
    // Neues reiht sich dort ein
    let term = symbol_of_kind(&mut fx, "Kle_X");
    let (_, line) = fx.ok("place_symbol", json!({"symbol_id": term, "x": 1400, "y": 830}));
    assert!(line.ends_with("(1400, 454)"), "{line}");
    // nur wenn der Auftrag es verlangt, bleibt die genannte Höhe
    let (v, line) = fx.ok("place_symbol", json!({"symbol_id": motor, "x": 1200, "y": 704, "free": true}));
    assert!(line.ends_with("(1200, 704)") && v.get("moved").is_none(), "free=true lässt die Höhe: {line}");
    // die Prüfung nennt, was neben dem Aufbau liegt (das frei gesetzte), und nur das
    let (v, line) = fx.ok("check_consistency", json!({}));
    let f = v["layout_findings"].as_array().expect("Befund zum Blattaufbau");
    assert_eq!(f.len(), 1, "{v}");
    assert!(f[0]["text"].as_str().unwrap().contains("richtig ist y 294") && line.contains("neben dem Blattaufbau"), "{v} {line}");
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn with_a_sheet_layout_the_feeder_needs_no_height() {
    let Some((mut fx, tmp)) = with_kasten("at-layout-feeder") else { return };
    fx.layout = Some(test_layout());
    // ohne y: die Klemmenlinie (dieses Blatt hat seine Reihe auf 454, nahe am Aufbau), Kabel und Gerät darunter
    let (v, line) = fx.ok("place_field_feeder", json!({"device": "Pumpe 3~", "x": 1400}));
    assert!(line.starts_with("Feldabgang Pumpe 3~ gesetzt (Klemmenlinie y 454)"), "{line}");
    assert_eq!(v["terminal_line_y"], 454.0);
    // ein y mitten im Blatt zählt nicht …
    let (v, _) = fx.ok("place_field_feeder", json!({"device": "Pumpe 1~", "x": 1160, "y": 830}));
    assert_eq!(v["terminal_line_y"], 454.0);
    // … ausser der Auftrag verlangt eine eigene Reihe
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
    // die Kabel des Blatts liegen auf 414 (nahe am Aufbau: gilt), die Feldgeräte folgen der Klemmenreihe 454 im Abstand
    // des Aufbaus (160) auf 294
    assert!(ys("Kab_W").contains(&414.0), "Kabel: {:?}", ys("Kab_W"));
    assert!(ys("Ger_M").contains(&294.0), "Feldgeräte: {:?}", ys("Ger_M"));
    // ohne Aufbau braucht es die Höhe wie bisher
    fx.layout = None;
    assert!(fx.err("place_field_feeder", json!({"device": "Pumpe 1~", "x": 700})).contains("'y' fehlt"));
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn a_placed_feeder_passes_the_gate_and_the_standard() {
    let Some((mut fx, tmp)) = with_kasten("at-fd-gate") else { return };
    fx.standard = Some(crate::standard::Standard { check_texts: false, ..Default::default() });
    fx.ok("place_field_feeder", json!({"device": "Pumpe 1~", "x": 1480, "y": 704}));
    let (v, line) = fx.ok("check_consistency", json!({}));
    assert_eq!(v["new_findings"], json!([]), "{v}");
    assert_eq!(line, "Konsistenz geprüft: ok");
    // raster, bands, terminals: the standard has nothing to say about the new feeder
    let (v, _) = fx.ok("check_standard", json!({}));
    assert_eq!(v["findings"], json!([]), "{v}");
    let _ = std::fs::remove_dir_all(&tmp);
}
fn only_wires(width: f64) -> crate::standard::Standard {
    crate::standard::Standard { check_texts: false, check_grid: false, check_terminals: false, check_bands: false, check_symbols: false, wire_width: width, ..Default::default() }
}

#[test]
fn standard_tools_find_and_fix_and_the_gate_counts_new_deviations() {
    let Some(mut fx) = Fx::new("at-std") else { return };
    assert_eq!(fx.err("check_standard", json!({})), "Kein Firmenstandard eingerichtet (Einstellungen › Firmenstandard)");
    fx.standard = Some(only_wires(2.0));
    let (v, line) = fx.ok("check_standard", json!({}));
    let f = v["findings"].as_array().unwrap();
    assert!(!f.is_empty() && f[0]["rule"] == "Leitungen" && f[0]["fixable"] == true, "{v}");
    assert!(line.contains("Abweichung"), "{line}");
    // a proposal starts; one more 1 pt wire of the AI is a new deviation, the gate says so (drawn by the tool: what
    // happens beside the AI's tools is the user's work and does not count)
    fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 300, "y": 400}));
    fx.ok("draw_wire", json!({"points": [[100, 100], [100, 160]]}));
    let std = fx.standard.clone();
    let s = fx.session.as_mut().unwrap();
    let p = fx.proposal.take().unwrap();
    let nf = p.new_findings(s, std.as_ref(), &fx.libs);
    assert!(nf.iter().any(|x| x.starts_with("Standard Leitungen Blatt 10: ") && x.contains("statt")), "{nf:?}");
    fx.proposal = Some(p);
    // fixing counts as an improvement: no new standard deviation any more
    let (v, line) = fx.ok("fix_standard", json!({"rule": "Leitungen"}));
    assert!(v["applied"].as_u64().unwrap() > 0 && line.starts_with("Standard angewendet"), "{v}");
    assert!(fx.cleared);
    let s = fx.session.as_mut().unwrap();
    let p = fx.proposal.take().unwrap();
    assert!(p.new_findings(s, std.as_ref(), &fx.libs).iter().all(|x| !x.starts_with("Standard")), "{:?}", p.new_findings(s, std.as_ref(), &fx.libs));
    let (v, _) = {
        fx.proposal = Some(p);
        fx.ok("check_standard", json!({}))
    };
    assert_eq!(v["findings"], json!([]));
    assert_eq!(fx.ok("fix_standard", json!({})).1, "Standard: nichts zu korrigieren");
}

#[test]
fn the_feeders_texts_follow_the_standard_sizes() {
    // the old box library (cable cores, terminals, devices) carries 12 pt tags and 9 pt other texts: chosen through the
    // roles of the company standard, the feeder adds no new text deviation
    let Some((mut fx, tmp)) = with_kasten("at-fd-texts") else { return };
    let mut std = crate::standard::Standard { check_wires: false, check_grid: false, check_terminals: false, check_bands: false, check_symbols: false, ..Default::default() };
    for t in std.texts.iter_mut() {
        t.size = Some(if t.kind == "sKen" { 12.0 } else { 9.0 });
    }
    for (role, id) in [("klemme.erste", "FKX001"), ("klemme.folgende", "FKX002"), ("klemme.pe", "FKX004"), ("klemme.n", "FKX003"), ("leiter.erste", "FKW001"), ("leiter.folgende", "FKW002")] {
        std.symbol_roles.insert(role.into(), id.into());
    }
    fx.standard = Some(std);
    fx.ok("place_field_feeder", json!({"device": "Pumpe 3~", "x": 1480, "y": 704}));
    let (v, _) = fx.ok("check_consistency", json!({}));
    assert_eq!(v["new_findings"], json!([]), "{v}");
    let _ = std::fs::remove_dir_all(&tmp);
}

/// Das Register (E3.1): jedes Werkzeug einmal, Schema aus dem Argumenttyp, Rechte wie bisher, Aufruf über den Namen.
#[test]
fn every_tool_is_registered_once_with_its_schema() {
    let all = tools();
    let mut names: Vec<&str> = all.iter().map(|t| t.name).collect();
    names.sort();
    let n = names.len();
    names.dedup();
    assert_eq!(names.len(), n, "doppelt im Register");
    for t in &all {
        let s = t.schema();
        let props = s["properties"].as_object().unwrap_or_else(|| panic!("{}: ohne properties", t.name));
        for r in s["required"].as_array().unwrap() {
            assert!(props.contains_key(r.as_str().unwrap()), "{}: Pflicht '{r}' ohne Eigenschaft", t.name);
        }
        let text = s.to_string();
        assert!(!text.contains("$ref") && !text.contains("\"default\"") && !text.contains("\"format\""), "{}: {text}", t.name);
        assert!(!t.doc.trim().is_empty(), "{}: ohne Beschreibung", t.name);
    }
    let need = |n: &str| all.iter().find(|t| t.name == n).unwrap().need;
    assert_eq!(need("get_page"), Need::Read);
    assert_eq!(need("draw_wire"), Need::Draw);
    assert_eq!(need("list_plants"), Need::Any);
    assert_eq!(need("set_device_tag"), Need::DrawOrTag);
    // nur lesen: kein Werkzeug, das zeichnet
    assert!(all.iter().filter(|t| t.allowed(true, false, false)).all(|t| matches!(t.need, Need::Read | Need::Any)));
    // Typicals setzen Felder, die das Modell nicht sieht
    assert!(tools().iter().find(|t| t.name == "place_field_feeder").unwrap().schema()["properties"].get("stub").is_none());
    assert!(tools().iter().find(|t| t.name == "add_page").unwrap().schema()["required"] == json!(["title"]));

    let mut fx = Fx::sample("register", 101).expect("Blatt 101 im Beispielprojekt");
    assert_eq!(fx.err("gibts_nicht", json!({})), "Unbekanntes Werkzeug 'gibts_nicht'");
}

/// E3.2: Verbinden nach Namen am Beispielprojekt. Ein Leiter von Anschluss zu Anschluss wird gelöscht und nach Namen
/// wieder gezogen; das Modell sagt, dass er genau diese beiden verbindet.
#[test]
fn connect_draws_by_names_and_checks_the_ends() {
    use kxmodel::End;
    let page = 101;
    let mut fx = Fx::sample("connect", page).expect("Blatt 101 im Beispielprojekt");
    let (from, to, wires) = {
        let m = fx.session.as_ref().unwrap().model(page).unwrap();
        m.conductors
            .iter()
            .filter(|c| matches!((c.a, c.b), (End::Pin(_), End::Pin(_))) && c.taps.is_empty())
            .filter(|c| m.nets[c.net].conductors.len() == 1 && m.nets[c.net].pins.len() == 2)
            .map(|c| (pagesummary::end_text(&m, c.a), pagesummary::end_text(&m, c.b), c.wires.clone()))
            .find(|(a, b, _)| a.starts_with('-') && b.starts_with('-'))
            .expect("ein Leiter von Anschluss zu Anschluss auf Blatt 101")
    };
    let handles: Vec<u64> = wires.iter().map(|w| msformat::model::handle(*w)).collect();
    fx.ok("delete_objects", json!({ "handles": handles }));

    let (v, line) = fx.ok("connect", json!({"links": [{"from": from, "to": to}]}));
    assert_eq!(line, "1 verbunden");
    let new: Vec<u64> = v["connected"][0]["handles"].as_array().unwrap().iter().map(|h| h.as_u64().unwrap()).collect();
    assert!(!new.is_empty(), "{v}");
    let m = fx.session.as_ref().unwrap().model(page).unwrap();
    let c = m.conductor_of(msformat::model::from_handle(new[0]).unwrap()).expect("ein Leiter");
    let mut ends = [pagesummary::end_text(&m, c.a), pagesummary::end_text(&m, c.b)];
    ends.sort();
    let mut want = [from.clone(), to.clone()];
    want.sort();
    assert_eq!(ends, want, "{v}");
    for w in v["connected"][0]["path"].as_array().unwrap().windows(2) {
        assert!(w[0][0] == w[1][0] || w[0][1] == w[1][1], "rechtwinklig: {v}");
    }

    // schon verbunden, unbekanntes Gerät, unbekannter Anschluss: Fachmeldungen, nichts gezeichnet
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

/// E3.2: an eine Schiene verbinden. Ein freier Anschluss der SPS-Karte auf Blatt 103 kommt an M: senkrecht auf die
/// Schiene, mit Verbindungspunkt, im Netz der Schiene.
#[test]
fn connect_reaches_a_rail_with_a_junction() {
    use kxmodel::End;
    let page = 103;
    let mut fx = Fx::sample("connect-rail", page).expect("Blatt 103 im Beispielprojekt");
    let rails: Vec<String> = crate::kits::rails_of(fx.session.as_ref().unwrap().doc(page).unwrap()).into_iter().map(|r| format!("{} y {} x {}..{}", r.name, r.y, r.x0, r.x1)).collect();
    let (v, line) = fx.call("connect", json!({"links": [{"from": "-103A2:21", "to": "M"}]})).unwrap_or_else(|e| panic!("{e}; Schienen {rails:?}"));
    assert_eq!(line, "1 verbunden");
    let path = v["connected"][0]["path"].as_array().unwrap().clone();
    let last = path.last().unwrap();
    let before = &path[path.len() - 2];
    assert_eq!(last[0], before[0], "senkrecht auf die Schiene: {v}");
    let m = fx.session.as_ref().unwrap().model(page).unwrap();
    let first = msformat::model::from_handle(v["connected"][0]["handles"][0].as_u64().unwrap()).unwrap();
    let c = m.conductor_of(first).unwrap();
    assert!([c.a, c.b].iter().any(|e| matches!(e, End::Junction(_))), "endet an einem Punkt: {v}");
    assert_eq!(v["connected"][0]["to"], "M");
    // derselbe Anschluss an dieselbe Schiene: schon verbunden; unbekannte Schiene: welche es gibt
    assert!(fx.err("connect", json!({"links": [{"from": "-103A2:21", "to": "M"}]})).contains("schon verbunden"));
    let e = fx.err("connect", json!({"links": [{"from": "-103A2:20", "to": "L9"}]}));
    assert!(e.contains("(Schienen: ") && e.contains('M'), "{e}");
    assert!(fx.err("connect", json!({"links": [{"from": "M", "to": "L+"}]})).starts_with("Zwei Schienen"));
}

/// E3.4 (Messlatte Sicherheitskette): der untere Anschluss einer Spule an die Schiene darüber. Der Abgriff senkrecht
/// über dem Anschluss verlangt einen Bogen um die Spule und zurück (vier Knicke); ein Raster daneben geht mit einem.
/// connect nimmt den Weg mit den wenigsten Knicken, der Leiter endet senkrecht auf der Schiene.
#[test]
fn connect_takes_the_tap_with_the_fewest_bends() {
    let page = 103;
    let mut fx = Fx::sample("connect-coil", page).expect("Blatt 103 im Beispielprojekt");
    let tmp = std::env::temp_dir().join(format!("sg-at-coil-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    fx.libs.push(Library::open(&crate::elektrosymbols::create_electro_library(&tmp).unwrap()));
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
    let _ = std::fs::remove_dir_all(&tmp);
}

/// E3.2: eine Klemme mit offener Leitung darüber (Feldabgang) wird am offenen Ende angeschlossen, nicht an der Klemme.
#[test]
fn connect_continues_the_open_end_above_a_terminal() {
    use kxmodel::End;
    let page = 104;
    let mut fx = Fx::sample("connect-open", page).expect("Blatt 104 im Beispielprojekt");
    let (v, _) = fx.ok("connect", json!({"links": [{"from": "-104X2:1", "to": "-104X4:1"}]}));
    let path = v["connected"][0]["path"].as_array().unwrap();
    assert_eq!(path.first().unwrap(), &json!([380.0, 784.0]), "am offenen Ende über -104X2:1: {v}");
    assert_eq!(path.last().unwrap(), &json!([780.0, 784.0]), "am offenen Ende über -104X4:1: {v}");
    let m = fx.session.as_ref().unwrap().model(page).unwrap();
    let first = msformat::model::from_handle(v["connected"][0]["handles"][0].as_u64().unwrap()).unwrap();
    let c = m.conductor_of(first).unwrap();
    assert!(![c.a, c.b].contains(&End::Free), "kein offenes Ende mehr: {:?}", (c.a, c.b));
}
