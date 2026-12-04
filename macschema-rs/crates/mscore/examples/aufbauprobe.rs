//! Probe der Auftragsmappe: was ein Agent beim Start weiss, und ob die Zeichenwerkzeuge den Blattaufbau einhalten.
//! Spielt den Fall nach, der schiefging: Der Nutzer steht auf dem Deckblatt und verlangt eine Heizgruppe auf einem neuen
//! Blatt. Schreibt nichts (der Vorschlag wird verworfen).
//! `cargo run -p mscore --example aufbauprobe -- <Schema.ewf> [Blatt des Nutzers] [Titel des neuen Blatts]`
use serde_json::json;

fn rows(w: &mscore::Workspace, page: i64) -> Vec<(f64, f64, String, String)> {
    let doc = w.session.as_ref().unwrap().doc(page).unwrap();
    let mut rows = Vec::new();
    for (g0, g1) in doc.groups() {
        let Some(o) = (g0..=g1).map(|i| &doc.objects[i]).find(|o| o.raw_kind() == "Symb") else { continue };
        let kind = o.raw_get("kind").unwrap_or_default().trim().to_string();
        if kind.contains("Abb_") {
            continue;
        }
        let tag = (g0..=g1).map(|i| &doc.objects[i]).find(|x| x.raw_kind() == "sKen").and_then(|x| x.text()).unwrap_or_default().trim().replace('\n', " ");
        let pt = o.raw_nums("pt").unwrap_or_default();
        rows.push((pt[1], pt[0], kind, tag));
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    rows
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut w = mscore::Workspace::open(std::path::Path::new(&a[1]));
    w.ai.agents = mscore::ai::agents::Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(std::env::temp_dir().join("aufbauprobe-auftraege"));
    let user_page: i64 = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(1);
    let title = a.get(3).cloned().unwrap_or_else(|| "H14 Heizgruppe Pumpe / Ventil / Temperatur".to_string());
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = user_page;

    let t = std::time::Instant::now();
    let (brief, state) = w.ai_brief(z, user_page).unwrap();
    println!("== Auftragsmappe ({:?}, {} Zeichen) ==\n{brief}\n== Stand ==\n{}\n", t.elapsed(), brief.chars().count(), state.trim());

    // 1. die Gruppe in einem Aufruf, auf einem neuen Blatt
    let t = std::time::Instant::now();
    let (v, line) = w
        .ai_tool(
            z,
            "build_typicals",
            &json!({ "new_page": title, "items": [{"typical": "Pumpe 3~", "label": "Umwälzpumpe"}, {"typical": "Fühler PT100", "label": "Vorlauf"}, {"typical": "Abgang 1~"}] }),
        )
        .unwrap();
    let page = v["page"].as_i64().unwrap();
    // die Schrift des Neuen: wie im Projekt, nicht wie in der Bibliothek
    let (st, _) = w.ai_tool(z, "page_styles", &json!({})).unwrap();
    let sizes: Vec<String> = st["texts"].as_array().map(|a| a.iter().map(|t| format!("{} {} pt", t["name"].as_str().unwrap_or(""), t["usual"]["size"])).collect()).unwrap_or_default();
    println!("Schrift auf Blatt {page}: {}", sizes.join(", "));
    println!("== build_typicals ({:?}) ==\n{line}\nFehler: {}", t.elapsed(), v["errors"]);

    // 2. ein einzelnes Symbol, für das das Modell eine Höhe mitten im Blatt nennt
    let (hits, _) = w.ai_tool(z, "search_symbols", &json!({"query": "MGer_Y"})).unwrap();
    if let Some(id) = hits.as_array().and_then(|h| h.first()).and_then(|s| s["id"].as_str()) {
        match w.ai_tool(z, "place_symbol", &json!({"symbol_id": id, "x": 1220, "y": 774})) {
            Ok((v, line)) => println!("== place_symbol {id} mit y 774 ==\n{line}\n{}", v["moved"]),
            Err(e) => println!("place_symbol: {e}"),
        }
    }
    // 3. ein Feldabgang ohne Höhe
    match w.ai_tool(z, "place_field_feeder", &json!({"device": "Fühler PT100", "x": 1400})) {
        Ok((_, line)) => println!("== place_field_feeder ohne y ==\n{line}"),
        Err(e) => println!("place_field_feeder: {e}"),
    }
    // 4. Nummerieren ohne Ziel
    println!("== term.number ohne Ziel ==\n{}", w.ai_tool(z, "run_command", &json!({"id": "term.number", "arg": "start=1"})).unwrap_err());

    println!("\n== Blatt {page} ==");
    for (y, x, k, t) in rows(&w, page) {
        println!("y={y:>6.1} x={x:>6.1} {k:<10} {t}");
    }
    let (v, line) = w.ai_tool(z, "check_consistency", &json!({})).unwrap();
    println!("\n{line}\n{}", v.get("layout_findings").map(|f| f.to_string()).unwrap_or_else(|| "Blattaufbau: alles auf seiner Höhe".into()));
    match w.gate_state() {
        Ok(()) => println!("Prüf-Tor: ok"),
        Err(f) => println!("Prüf-Tor: {f:?}"),
    }
    let _ = w.discard_proposal();
}
