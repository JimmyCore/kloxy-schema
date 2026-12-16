//! Checking a page against the company standard and fixing what can be fixed.

use super::*;
use crate::standard::drawing::{apply_looks_and_moves, check_schematic, Standard, StdFinding, StdFix};

/// The deviations from the standard on every sheet of the open schematic.
fn deviations(ctx: &mut ToolCtx, std: &Standard) -> Result<Vec<StdFinding>, String> {
    let (libs, read) = (ctx.libs, ctx.read);
    let syms = crate::symbols::style::new_symbols(&std.symbol_map, &|id| find_symbol(libs, read, id));
    Ok(check_schematic(std, ctx.drawn()?, &|id| syms.get(id.trim()).cloned()))
}

pub(super) fn check_standard(ctx: &mut ToolCtx, a: args::OnPage) -> ToolResult {
    let std = ctx.standard.clone().ok_or("Kein Firmenstandard eingerichtet (Einstellungen › Firmenstandard)")?;
    let p = a.page.unwrap_or(ctx.page);
    ctx.sheet(p).map_err(|_| format!("Blatt {p} gibt es nicht"))?;
    let found: Vec<StdFinding> = deviations(ctx, &std)?.into_iter().filter(|f| f.page == p).collect();
    let f: Vec<Value> = found
        .into_iter()
        .map(|f| {
            let handles: Vec<u64> = f.objs.iter().map(|i| kxmodel::handle(*i)).collect();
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
    let (libs, read) = (ctx.libs, ctx.read);
    let syms = crate::symbols::style::new_symbols(&std.symbol_map, &|id| find_symbol(libs, read, id));
    let k = ctx.schematic()?;
    let mut n = apply_looks_and_moves(k, &fixes, true);
    let devices = k.devices();
    let (swapped, errors) = crate::symbols::style::apply_swaps(k, &fixes, &crate::symbols::style::shown_in(&devices), &|id| syms.get(id.trim()).cloned());
    n += swapped;
    ctx.changed = true;
    ctx.clear_selection = true;
    Ok((json!({"applied": n, "not_applied": errors, "note": "Ersetzte Symbole haben neue Handles, die übrigen bleiben gültig."}), format!("Standard angewendet: {n} Änderungen")))
}
