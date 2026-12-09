//! Probe: Typicals auf ein neues Blatt neben `<Blatt>` setzen und zeigen, wo Schutz, Klemmen, Kabel und Geräte landen.
//! Schreibt nichts. `cargo run -p kxcore --example typicalprobe -- <Schema.ewf> <Blatt> "Pumpe 3~" "Fühler PT100"`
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
    let s = w.doc.session.as_mut().unwrap();
    let doc = s.doc(page).unwrap();
    let mut rows = Vec::new();
    for (g0, g1) in doc.groups() {
        let Some(si) = (g0..=g1).find(|i| doc.objects[*i].raw_kind() == "Symb") else { continue };
        let o = &doc.objects[si];
        let kind = o.raw_get("kind").unwrap_or_default().trim().to_string();
        let tag = (g0..=g1).map(|i| &doc.objects[i]).find(|x| x.raw_kind() == "sKen").and_then(|x| x.text()).unwrap_or_default();
        let pt = o.raw_nums("pt").unwrap_or_default();
        rows.push((pt[1], pt[0], kind, tag));
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    for (y, x, k, t) in rows {
        println!("y={y:>6.1} x={x:>6.1} {k:<10} {t}");
    }
    match w.gate_state() {
        Ok(()) => println!("Prüf-Tor: ok"),
        Err(f) => println!("Prüf-Tor: {f:?}"),
    }
    println!("{:?} Regel nach Pfad: {} (eingefroren {})", w.accept_proposal_with(false), w.doc.tag_rule_on(), w.doc.tags_frozen());
    let doc = w.doc.session.as_ref().unwrap().doc(page).unwrap();
    let ids: Vec<i64> = doc.objects.iter().filter(|o| o.raw_kind() == "Symb").filter_map(|o| o.raw_int("sym")).collect();
    let pr = w.doc.session.as_ref().unwrap().project().unwrap();
    for id in ids {
        if let Some(r) = pr.sym(id) {
            println!("sym {id}: kind {:?} lage {:?} ken {:?} pge {:?}", r.get_str("kind"), r.get_str("lage"), r.get_str("ken"), r.get_str("pge"));
        }
    }
    println!("fixed {:?}", w.doc.kp.as_ref().map(|k| k.fixed_tags.len()));
    let doc = w.doc.session.as_ref().unwrap().doc(page).unwrap();
    println!("Kennzeichen: {:?}", doc.objects.iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).collect::<Vec<_>>());
}
