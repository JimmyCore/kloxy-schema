//! Checking a page against the company standard and fixing what can be fixed.

use super::*;

pub(super) fn check_standard(ctx: &mut ToolCtx, a: args::OnPage) -> ToolResult {
    let std = ctx.standard.clone().ok_or("Kein Firmenstandard eingerichtet (Einstellungen › Firmenstandard)")?;
    let p = a.page.unwrap_or(ctx.page);
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    s.ensure_loaded(p).map_err(|e| e.to_string())?;
    let find = |id: &str| find_symbol(ctx.libs, id);
    let found: Vec<crate::standard::drawing::StdFinding> = crate::standard::drawing::check_with(&std, s, &find).into_iter().filter(|f| f.page == p).collect();
    let f: Vec<Value> = found
        .into_iter()
        .map(|f| {
            let handles: Vec<u64> = f.objs.iter().map(|i| kxewf::model::handle(*i)).collect();
            json!({"rule": f.rule.name(), "text": f.text, "fixable": matches!(f.fix, Some(crate::standard::drawing::StdFix::Styles { .. }) | Some(crate::standard::drawing::StdFix::Moves { .. }) | Some(crate::standard::drawing::StdFix::SymbolStyle { .. })), "handles": handles})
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
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    let find = |id: &str| find_symbol(ctx.libs, id);
    let fixes: Vec<crate::standard::drawing::StdFix> = crate::standard::drawing::check_with(&std, s, &find)
        .into_iter()
        .filter(|f| f.page == page && rule.as_ref().map(|r| f.rule.name().to_lowercase() == *r).unwrap_or(true))
        .filter_map(|f| f.fix)
        .filter(|f| !matches!(f, crate::standard::drawing::StdFix::TagProfile(_)))
        .collect();
    if fixes.is_empty() {
        return Ok((json!({"applied": 0}), "Standard: nichts zu korrigieren".into()));
    }
    let (n, errors) = crate::standard::drawing::apply_fixes_with(s, &fixes, &crate::standard::drawing::follow_route, true, &find).map_err(|e| e.to_string())?;
    ctx.changed = true;
    ctx.clear_selection = true;
    Ok((json!({"applied": n, "not_applied": errors, "note": "Ersetzte Symbole haben neue Handles, die übrigen bleiben gültig."}), format!("Standard angewendet: {n} Änderungen")))
}
