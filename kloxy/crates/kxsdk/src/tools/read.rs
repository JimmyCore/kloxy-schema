//! Reading tools: pages, a page's content, symbols and the consistency check.

use super::*;

pub(super) fn list_pages(ctx: &mut ToolCtx, _: NoArgs) -> ToolResult {
    let s = ctx.session.as_ref().ok_or("Kein Dokument geöffnet")?;
    let v: Vec<Value> = s.page_list().into_iter().map(|(n, t)| json!({"page": n, "title": t})).collect();
    Ok((json!(v), "Blattliste gelesen".into()))
}

pub(super) fn get_page(ctx: &mut ToolCtx, a: args::GetPage) -> ToolResult {
    let p = a.page.unwrap_or(ctx.page);
    let view = View::new(a.area, a.overview);
    let what = match (view.area.is_some(), view.overview) {
        (_, true) => "Übersicht",
        (true, false) => "Ausschnitt",
        _ => "gelesen",
    };
    page_view(ctx.session.as_mut(), p, &view).map(|v| (v, format!("Blatt {p} {what}")))
}

/// Result of `search_symbols` (a runtime tool, `kxcore::ai::register`): one term gives the hit list (up to 20), several
/// give up to 8 hits per term under `results`. `each(term, at_most)` searches.
pub fn symbol_search(terms: &[String], mut each: impl FnMut(&str, usize) -> Vec<Value>) -> (Value, String) {
    if let [q] = terms {
        let hits = each(q, 20);
        let n = hits.len();
        return (json!(hits), format!("Symbole gesucht: „{q}“ ({n})"));
    }
    let results: Vec<Value> = terms.iter().map(|q| json!({"query": q, "hits": each(q, 8)})).collect();
    let n: usize = results.iter().map(|r| r["hits"].as_array().map_or(0, |h| h.len())).sum();
    (json!({ "results": results }), format!("Symbole gesucht: {} Begriffe ({n})", terms.len()))
}

pub(super) fn get_symbol(ctx: &mut ToolCtx, a: args::GetSymbol) -> ToolResult {
    let id = filled(&a.symbol_id, "symbol_id")?;
    let idx = ctx.index();
    let s = idx.iter().find(|s| s.id.eq_ignore_ascii_case(&id)).ok_or_else(|| format!("Symbol '{id}' nicht gefunden"))?;
    let pins: Vec<Value> = s.pins.iter().map(|(t, p)| json!({"text": t, "dx": r1(p[0]), "dy": r1(p[1])})).collect();
    Ok((json!({"id": s.id, "name": s.name, "kind": s.kind, "device": s.device, "frame": s.frame.map(r1), "pins": pins}), format!("Symbol {} gelesen", s.id)))
}

pub(super) fn check_consistency(ctx: &mut ToolCtx, _: NoArgs) -> ToolResult {
    let std = ctx.standard.clone();
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    let (set, _) = gate_snapshot(s, None, ctx.libs);
    // what the gate before accepting would block: consistency, connections, standard
    let new: Vec<String> = match ctx.proposal.as_ref() {
        Some(p) => p.new_findings(s, std.as_ref(), ctx.libs),
        None => Vec::new(),
    };
    // page layout: what the proposal drew new and is not at the height of its kind (does not block,
    // but should be corrected)
    let layout: Vec<Value> = match (ctx.layout.as_ref(), ctx.proposal.as_ref()) {
        (Some(l), Some(p)) => s
            .doc(p.page)
            .map(|d| crate::standard::sheet_layout::check(l, d, p.new_from(s, p.page)).into_iter().take(12).map(|(id, t)| json!({"handle": kxewf::model::handle(id), "text": t})).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let mut line = if new.is_empty() { "Konsistenz geprüft: ok".to_string() } else { format!("Konsistenz geprüft: {} {}", new.len(), if new.len() == 1 { "neuer Befund" } else { "neue Befunde" }) };
    let mut v = json!({"total_findings": set.len(), "new_findings": new});
    if !layout.is_empty() {
        line.push_str(&format!(", {} neben dem Blattaufbau", layout.len()));
        v["layout_findings"] = json!(layout);
        v["layout_note"] = json!("Diese Symbole liegen nicht auf der Höhe ihrer Art. Verschiebe sie mit move_objects (dy bis zur richtigen Höhe), ausser der Auftrag verlangt die Lage.");
    }
    Ok((v, line))
}
