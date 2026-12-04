//! Kostenschätzung. Bekannt sind nur die Anthropic-Listenpreise; für andere
//! Anbieter trägt der Kunde Preise ein, sonst wird keine Zahl erfunden.

use crate::chat::Usage;
use crate::config::{ProviderConfig, ProviderKind};

/// Anthropic-Listenpreis in USD pro 1 Mio. Tokens (Eingabe, Ausgabe).
pub fn anthropic_list_price(model: &str) -> Option<(f64, f64)> {
    let m = model;
    Some(if m.contains("haiku-5-5") {
        (0.10, 0.50)
    } else if m.contains("sonnet-5") {
        (2.0, 10.0)
    } else if m.contains("opus-5-5") {
        (4.0, 20.0)
    } else if m.contains("opus") {
        (5.0, 25.0)
    } else if m.contains("fable-5-2") {
        (8.0, 40.0)
    } else {
        return None;
    })
}

/// Preis eines Modells: eigener Eintrag vor Listenpreis.
pub fn price(p: &ProviderConfig, model: &str) -> Option<(f64, f64)> {
    if let Some([i, o]) = p.prices.get(model) {
        return Some((*i, *o));
    }
    match p.kind {
        ProviderKind::Anthropic => anthropic_list_price(model),
        _ => None,
    }
}

/// Geschätzte Kosten einer Antwort in USD. Cache-Lesen 10 %, Cache-Schreiben 125 % der Eingabe
/// (Anthropic); bei OpenAI wird Cache-Lesen ebenfalls mit 10 % angesetzt.
pub fn cost(p: &ProviderConfig, model: &str, u: &Usage) -> Option<f64> {
    let (i, o) = price(p, model)?;
    Some((u.input as f64 * i + u.cache_read as f64 * i * 0.1 + u.cache_write as f64 * i * 1.25 + u.output as f64 * o) / 1_000_000.0)
}
