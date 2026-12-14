//! Reading tools: pages, a page's content, symbols and the consistency check.

use super::*;

pub(super) fn list_pages(ctx: &mut ToolCtx, _: NoArgs) -> ToolResult {
    let s = ctx.schematic()?;
    let v: Vec<Value> = s.sheets().into_iter().map(|p| json!({"page": p.number, "title": p.title})).collect();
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
    let m = ctx.sheet(p)?;
    sheet_view(&m, p, &view).map(|v| (v, format!("Blatt {p} {what}")))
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
    // what the gate before accepting would block: consistency, connections, standard. On EWF the tool asks the project
    // itself; on a kloxy project the caller has it checked beforehand.
    let (total, new) = match (ctx.checked.take(), ctx.session.as_mut()) {
        (Some(done), _) => done,
        (None, Some(s)) => {
            let std = ctx.standard.clone();
            let (set, _) = gate_snapshot(s, None, ctx.libs);
            (set.len(), ctx.proposal.as_ref().map(|p| p.new_findings(s, std.as_ref(), ctx.libs)).unwrap_or_default())
        }
        (None, None) => return Err(ewf_of(&mut *ctx.session, &*ctx.kloxy).err().unwrap_or_else(|| "Kein Dokument geöffnet".into())),
    };
    // page layout: what the proposal drew new and is not at the height of its kind (does not block,
    // but should be corrected)
    let layout: Vec<Value> = match (ctx.layout.clone(), ctx.proposal.as_ref().map(|p| (p.page, p.new_from_in(ctx.session.as_ref(), ctx.kloxy.as_ref())))) {
        (Some(l), Some((page, from))) => ctx
            .sheet(page)
            .map(|m| crate::standard::sheet_layout::check(&l, &m, from).into_iter().take(12).map(|(id, t)| json!({"handle": kxewf::model::handle(id), "text": t})).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let mut line = if new.is_empty() { "Konsistenz geprüft: ok".to_string() } else { format!("Konsistenz geprüft: {} {}", new.len(), if new.len() == 1 { "neuer Befund" } else { "neue Befunde" }) };
    let mut v = json!({"total_findings": total, "new_findings": new});
    if !layout.is_empty() {
        line.push_str(&format!(", {} neben dem Blattaufbau", layout.len()));
        v["layout_findings"] = json!(layout);
        v["layout_note"] = json!("Diese Symbole liegen nicht auf der Höhe ihrer Art. Verschiebe sie mit move_objects (dy bis zur richtigen Höhe), ausser der Auftrag verlangt die Lage.");
    }
    Ok((v, line))
}
