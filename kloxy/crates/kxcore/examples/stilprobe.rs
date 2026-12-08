//! Probe „mach die Schrift wie auf Blatt X“: liest die Stile von Vorbild und Ziel, gleicht an, liest das Ziel noch einmal.
//! Schreibt nichts (der Vorschlag wird verworfen).
//! `cargo run -p kxcore --example stilprobe -- <Schema.ewf> <Zielblatt> <Vorbild>`
use serde_json::{json, Value};

fn show(v: &Value) -> String {
    let rows: Vec<String> = v["texts"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|t| {
                    let others: Vec<String> = t["others"].as_array().map(|o| o.iter().map(|x| format!("{} pt × {}", x["size"], x["count"])).collect()).unwrap_or_default();
                    format!(
                        "  {:<20} {:>3} Texte, üblich {} pt{}{}",
                        t["name"].as_str().unwrap_or(""),
                        t["count"],
                        t["usual"]["size"],
                        if t["usual"]["bold"] == true { " fett" } else { "" },
                        if others.is_empty() { String::new() } else { format!(", daneben {}", others.join(", ")) }
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    format!("{}\n  Leitungen {} pt", rows.join("\n"), v["wire_width"])
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut w = kxcore::Workspace::open(std::path::Path::new(&a[1]));
    w.ai.agents = kxcore::ai::agents::Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(std::env::temp_dir().join("stilprobe-auftraege"));
    let (page, like): (i64, i64) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let z = w.ai_new_task(7).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = page;
    if let Some((_, state)) = w.ai_brief(z, page) {
        println!("Stand:{state}\n");
    }
    println!("Vorbild Blatt {like}:\n{}", show(&w.ai_tool(z, "page_styles", &json!({"page": like})).unwrap().0));
    println!("Blatt {page} vorher:\n{}", show(&w.ai_tool(z, "page_styles", &json!({})).unwrap().0));
    let t = std::time::Instant::now();
    match w.ai_tool(z, "match_style", &json!({"like_page": like})) {
        Ok((v, line)) => println!("\n{line} ({:?})\nVorbild: {}\nGeändert: {}", t.elapsed(), v["model"], v["changed"]),
        Err(e) => println!("match_style: {e}"),
    }
    println!("\nBlatt {page} nachher:\n{}", show(&w.ai_tool(z, "page_styles", &json!({})).unwrap().0));
    match w.gate_state() {
        Ok(()) => println!("Prüf-Tor: ok"),
        Err(f) => println!("Prüf-Tor: {f:?}"),
    }
    let _ = w.discard_proposal();
}
