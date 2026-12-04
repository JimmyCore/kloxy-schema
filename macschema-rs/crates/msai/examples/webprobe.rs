//! webprobe [model] [pdf]: one live request with web search/fetch (and an attached PDF)
//! through the Anthropic provider of the settings key. Prints activities, block types, usage.
use msai::{Attachment, ChatRequest, Message, ProviderConfig, ProviderKind, WebTools};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let model = a.get(1).cloned().unwrap_or_else(|| "claude-haiku-5-5".into());
    let cfg = if model.starts_with("gpt") { ProviderConfig::new(ProviderKind::OpenAi, "openai") } else { ProviderConfig::new(ProviderKind::Anthropic, "anthropic") };
    let Some(key) = msai::secrets::key_for(&cfg) else {
        println!("kein Schlüssel für anthropic");
        return;
    };
    let mut files = Vec::new();
    if let Some(p) = a.get(2) {
        files.push(Attachment::from_bytes("Anhang.pdf", &std::fs::read(p).unwrap()).unwrap());
    }
    let req = ChatRequest {
        model,
        effort: "low".into(),
        system: "Antworte auf Deutsch, sehr knapp.".into(),
        messages: vec![Message::user_with("Suche im Web das Datenblatt des Belimo NV24A-MP-TPC und nenne die Anschlussklemmen (Nummer und Funktion), höchstens 5 Zeilen. Wenn ein PDF angehängt ist: nenne zusätzlich seinen Titel in einer Zeile.", files)],
        max_tokens: 3000,
        web: WebTools { search: true, fetch: true, max_uses: 2, ..Default::default() },
        ..Default::default()
    };
    let b = msai::connect(&cfg, Some(key));
    let r = b.stream(&req, &mut |d| {
        if let msai::Delta::Activity(x) = d {
            println!("AKTIVITÄT {x}")
        }
    });
    match r {
        Ok(r) => {
            for p in &r.message.parts {
                match p {
                    msai::Part::Opaque { data, .. } => println!("BLOCK {}", data["type"]),
                    msai::Part::Text(t) => println!("TEXT {t}"),
                    o => println!("TEIL {o:?}"),
                }
            }
            println!("STOP {:?} USAGE {:?}", r.stop, r.usage);
            println!(
                "--- ANZEIGE ---
{}
---",
                r.message.text()
            );
            // zweite Runde im selben Gespräch: die Antwort (mit Quellen, Denken, Suche) geht unverändert zurück
            let mut req2 = req.clone();
            req2.messages.push(r.message.clone());
            req2.messages.push(Message::user_text("Fasse das in einem Satz zusammen."));
            match b.stream(&req2, &mut |_| {}) {
                Ok(r2) => println!("RUNDE 2 ok: {} (STOP {:?})", r2.message.text(), r2.stop),
                Err(e) => println!("RUNDE 2 FEHLER {e}"),
            }
        }
        Err(e) => println!("FEHLER {e}"),
    }
}
