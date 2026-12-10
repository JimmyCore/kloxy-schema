//! Field devices and the field feeder tool.

use super::*;

pub(super) fn list_field_devices(ctx: &mut ToolCtx, _: NoArgs) -> ToolResult {
    let idx = ctx.index();
    let devs = crate::wiring::feeder::field_devices(&idx);
    if devs.is_empty() {
        return Err("Keine Feldgeräte in den Bibliotheken (Motoren, Fühler, Ventile mit Anschlüssen in einer Reihe; Einstellungen › Bibliotheken)".into());
    }
    let b = ctx.standard.as_ref().map(|s| s.bands).unwrap_or_default();
    let v: Vec<Value> = devs
        .iter()
        .map(|s| {
            let minx = s.pins.iter().map(|p| p.1[0]).fold(f64::MAX, f64::min);
            json!({"device": s.name.trim(), "kind": s.kind.trim(), "conductors": s.pins.len(), "pins": s.pins.iter().map(|p| json!({"name": p.0, "dx": r1(p.1[0] - minx)})).collect::<Vec<_>>()})
        })
        .collect();
    let n = v.len();
    Ok((
        json!({"devices": v, "bands": {"cable_below_terminals": b.cable, "device_below_terminals": b.device}, "note": "dx = Abstand der Ader von der linken Ader (place_field_feeder 'x' ist die x-Lage der linken Ader)."}),
        format!("Feldgeräte gelesen ({n})"),
    ))
}

pub(super) fn place_field_feeder(ctx: &mut ToolCtx, a: args::PlaceFieldFeeder) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    let device = filled(&a.device, "device")?;
    let (x, y_in, free) = (a.x, a.y, a.free);
    let idx = ctx.index();
    let roles = ctx.standard.as_ref().map(|s| s.symbol_roles.clone()).unwrap_or_default();
    let fp = crate::wiring::feeder::resolve(&idx, &roles, &device)?;
    let loaded = |ctx: &mut ToolCtx, p: &Path| cached_symbol(ctx.symbols, p).ok_or_else(|| format!("Symbol {} ist defekt", p.display()));
    let sym_device = loaded(ctx, &fp.device)?;
    let (sf, sn, cf, cn) = (loaded(ctx, &fp.term_first)?, loaded(ctx, &fp.term_next)?, loaded(ctx, &fp.cab_first)?, loaded(ctx, &fp.cab_next)?);
    let sp = match &fp.term_pe {
        Some(p) => Some(loaded(ctx, p)?),
        None => None,
    };
    let sno = match &fp.term_n {
        Some(p) => Some(loaded(ctx, p)?),
        None => None,
    };
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    s.ensure_loaded(page).map_err(|e| e.to_string())?;
    // page layout of this page (terminal line, cable and device below)
    let lay = ctx.layout.as_ref().and_then(|l| s.doc(page).map(|d| l.for_page(d)));
    let head = s.doc(page).map(|d| d.header()).ok_or("Blatt nicht gefunden")?;
    let (zero, minx) = (head.zero, fp.pins.iter().map(|p| p.1[0]).fold(f64::MAX, f64::min));
    // pins of library devices lie on the 10 pt grid from the page's origin
    let snap = |v: f64, z: f64| z + ((v - z) / 10.0).round() * 10.0;
    let lx = snap(x, zero[0]);
    // terminal line: the page layout's; another height only with free=true (a deliberate second row) or without a layout
    let line_y = lay.as_ref().map(|l| l.y(&head, crate::standard::sheet_layout::Band::Terminals));
    let k = match (line_y, y_in) {
        (Some(l), Some(y)) if free => s.model(page).map(|m| crate::wiring::feeder::snap_line(&m, [lx, snap(y, zero[1])])).unwrap_or(l),
        (Some(l), _) => l,
        (None, Some(y)) => s.model(page).map(|m| crate::wiring::feeder::snap_line(&m, [lx, snap(y, zero[1])])).ok_or("Blatt nicht gefunden")?,
        (None, None) => return Err("Parameter 'y' fehlt (Höhe der Klemmenlinie)".into()),
    };
    // bands: company standard, else the page layout, else as drawn in the schematic (this page or its neighbours)
    let bands = match (ctx.standard.as_ref(), lay.as_ref()) {
        (Some(st), _) => st.bands,
        (None, Some(l)) => l.bands_at(&head, k),
        (None, None) => crate::wiring::feeder::page_layout(s, page).and_then(|l| l.1).unwrap_or_default(),
    };
    let mut pl = crate::wiring::feeder::plan(&fp.pins, lx - minx, k, &bands)?;
    // without stubs (typicals): the wires start at the terminals, no open end remains
    if !a.stub {
        for w in pl.wires.iter_mut() {
            w.0[1] = k;
        }
    }
    let lowest = k - bands.device - 60.0;
    within_paper(Some(&*s), page, lx, k + crate::wiring::feeder::STUB)?;
    within_paper(Some(&*s), page, lx, lowest)?;
    let names: Vec<String> = pl.xs.iter().map(|px| fp.pins.iter().find(|p| ((pl.device[0] + p.1[0]) - px).abs() < 0.01).map(|p| p.0.trim().to_string()).unwrap_or_default()).collect();
    let sym = crate::ops::symbol;
    let syms = crate::wiring::feeder::FieldSyms {
        device: sym(&sym_device),
        term_first: sym(&sf),
        term_next: sym(&sn),
        term_pe: sp.as_deref().map(sym),
        term_n: sno.as_deref().map(sym),
        cab_first: sym(&cf),
        cab_next: sym(&cn),
    };
    let sheet = crate::ops::sheet_id(s, page).map_err(|e| e.to_string())?;
    let placed = crate::wiring::feeder::place(s, sheet, &pl, &names, &syms, true, false);
    let handle = placed.objects.first().map(|id| kxewf::model::handle(*id));
    ctx.changed = true;
    let conductors: Vec<Value> = pl.xs.iter().zip(&names).map(|(px, n)| json!({"name": n, "x": r1(*px), "stub_top_y": r1(k + crate::wiring::feeder::STUB)})).collect();
    let line = format!("Feldabgang {} gesetzt (Klemmenlinie y {}): {} {}, Kabel {}, Gerät {}", fp.name, r1(k), placed.strip_tag, placed.terminals.join(" "), placed.cable_tag, placed.device_tag);
    Ok((
        json!({
            "handle": handle,
            "terminal_line_y": r1(k), "terminals": placed.terminals, "terminal_strip": placed.strip_tag, "cable": placed.cable_tag, "device_tag": placed.device_tag,
            "conductors": conductors,
            "note": "Die Leitungen enden oben auf stub_top_y. Mit connect anschliessen, die Klemme als Ende (z. B. '-X5:1'): connect setzt am offenen Ende an. Klemmen, Kabel, Gerät und Leitungen stehen schon und sind nummeriert.",
        }),
        line,
    ))
}
