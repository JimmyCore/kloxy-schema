//! Checking a page against the company standard and fixing what can be fixed.

use super::*;
use crate::standard::drawing::{apply_fixes_with, apply_looks_and_moves, check_schematic, symbol_findings, Standard, StdFinding, StdFix};

/// The deviations from the standard on every sheet of the open schematic. The style of symbols is checked on EWF only.
fn deviations(ctx: &mut ToolCtx, std: &Standard) -> Result<Vec<StdFinding>, String> {
    let libs = ctx.libs;
    let find = |id: &str| find_symbol(libs, id);
    let mut symbols: HashMap<i64, Vec<StdFinding>> = HashMap::new();
    if let Some(s) = ctx.session.as_mut().filter(|s| std.check_symbols && s.project().is_some()) {
        for (n, _) in s.page_list() {
            if s.ensure_loaded(n).is_ok() {
                if let Some(doc) = s.doc(n) {
                    symbols.insert(n, symbol_findings(std, n, doc, &find));
                }
            }
        }
    }
    Ok(check_schematic(std, ctx.drawn()?, &|n| symbols.get(&n).cloned().unwrap_or_default()))
}

pub(super) fn check_standard(ctx: &mut ToolCtx, a: args::OnPage) -> ToolResult {
    let std = ctx.standard.clone().ok_or("Kein Firmenstandard eingerichtet (Einstellungen › Firmenstandard)")?;
    let p = a.page.unwrap_or(ctx.page);
    ctx.sheet(p).map_err(|_| format!("Blatt {p} gibt es nicht"))?;
    let found: Vec<StdFinding> = deviations(ctx, &std)?.into_iter().filter(|f| f.page == p).collect();
    let f: Vec<Value> = found
        .into_iter()
        .map(|f| {
            let handles: Vec<u64> = f.objs.iter().map(|i| kxewf::model::handle(*i)).collect();
            json!({"rule": f.rule.name(), "text": f.text, "fixable": matches!(f.fix, Some(StdFix::Styles { .. }) | Some(StdFix::Moves { .. }) | Some(StdFix::SymbolStyle { .. })), "handles": handles})
        })
        .collect();
    let n = f.len();
    Ok((
        json!({"page": p, "standard": format!("{} Version {}", std.name, std.version), "findings": f}),
        if n == 0 { format!("Firmenstandard geprüft, Blatt {p}: ok") } else { format!("Firmenstandard geprüft, Blatt {p}: {n} {}", if n == 1 { "Abweichung" } else { "Abweichungen" }) },
    ))
}

pub(super) fn fix_standard(ctx: &mut ToolCtx, a: args::FixStandard) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    let std = ctx.standard.clone().ok_or("Kein Firmenstandard eingerichtet (Einstellungen › Firmenstandard)")?;
    let rule = a.rule.map(|r| r.trim().to_lowercase()).filter(|r| !r.is_empty());
    let fixes: Vec<StdFix> = deviations(ctx, &std)?
        .into_iter()
        .filter(|f| f.page == page && rule.as_ref().map(|r| f.rule.name().to_lowercase() == *r).unwrap_or(true))
        .filter_map(|f| f.fix)
        .filter(|f| !matches!(f, StdFix::TagProfile(_)))
        .collect();
    if fixes.is_empty() {
        return Ok((json!({"applied": 0}), "Standard: nichts zu korrigieren".into()));
    }
    let libs = ctx.libs;
    let (n, errors) = match ctx.session.as_mut() {
        Some(s) => apply_fixes_with(s, &fixes, true, &|id| find_symbol(libs, id)).map_err(|e| e.to_string())?,
        None => (apply_looks_and_moves(ctx.schematic()?, &fixes, true), Vec::new()),
    };
    ctx.changed = true;
    ctx.clear_selection = true;
    Ok((json!({"applied": n, "not_applied": errors, "note": "Ersetzte Symbole haben neue Handles, die übrigen bleiben gültig."}), format!("Standard angewendet: {n} Änderungen")))
}
