//! Probe: Typicals auf ein neues Blatt neben `<Blatt>` setzen und zeigen, wo Schutz, Klemmen, Kabel und Geräte landen.
//! Schreibt nichts. `cargo run -p kxcore --example typicalprobe -- <Schema.ewf oder .kxs> <Blatt> "Pumpe 3~" "Fühler PT100"`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut w = kxcore::Workspace::open(std::path::Path::new(&a[1]));
    w.ai.agents = kxagents::agents::Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(std::env::temp_dir().join("typicalprobe-auftraege"));
    let like: i64 = a[2].parse().unwrap();
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = like;
    let items: Vec<serde_json::Value> = a[3..].iter().map(|t| serde_json::json!({ "typical": t })).collect();
    let t = std::time::Instant::now();
    let (v, line) = w.ai_tool(z, "build_typicals", &serde_json::json!({ "new_page": "Probe", "items": items })).unwrap();
    println!("{line} ({:?})\n{}", t.elapsed(), v["errors"]);
    let page = v["page"].as_i64().unwrap();
    let m = w.doc.model(page).unwrap();
    let mut rows: Vec<(f64, f64, String, String)> = m.devices.iter().map(|d| (d.at[1], d.at[0], d.symbol_name.clone(), d.tag())).collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    for (y, x, k, t) in rows {
        println!("y={y:>6.1} x={x:>6.1} {k:<10} {t}");
    }
    match w.gate_state() {
        Ok(()) => println!("Prüf-Tor: ok"),
        Err(f) => println!("Prüf-Tor: {f:?}"),
    }
    println!("{:?} Regel nach Pfad: {} (eingefroren {})", w.accept_proposal_with(false), w.doc.tag_rule_on(), w.doc.tags_frozen());
    let m = w.doc.model(page).unwrap();
    println!("Kennzeichen: {:?}", m.devices.iter().map(|d| d.tag()).collect::<Vec<_>>());
}
