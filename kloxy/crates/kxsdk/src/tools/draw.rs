//! Drawing tools: symbols, wires, connections, junctions, texts, tags, deleting and moving.

use super::*;
use kxmodel::edit::{Edit, Wires};

pub(super) fn place_symbol(ctx: &mut ToolCtx, a: args::PlaceSymbol) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    let id = filled(&a.symbol_id, "symbol_id")?;
    let grid = ctx.grid;
    let idx = ctx.index();
    let info = idx.iter().find(|s| s.id.eq_ignore_ascii_case(&id)).ok_or_else(|| format!("Symbol '{id}' nicht gefunden. Erst search_symbols verwenden."))?;
    // page grid: from its origin (like the kits and field feeders), else pins lie 4 pt off
    let h = ctx.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.header()).ok_or("Blatt nicht gefunden")?;
    let zero = h.zero;
    let snap = |v: f64, z: f64| z + ((v - z) / grid).round() * grid;
    let x = snap(x_of(&h, page, a.x, a.path)?, zero[0]);
    // page layout: symbols with a fixed height (terminals, cables, field devices, protection, contactors, PLC channels) go to
    // the height of their kind, whatever the model gives (or whether it gives one); free=true keeps the given height
    let want = match (ctx.layout.as_ref(), ctx.session.as_ref().and_then(|s| s.doc(page))) {
        (Some(l), Some(d)) if !a.free => l.place_y(d, &info.kind, a.y.unwrap_or(f64::NAN)),
        _ => None,
    };
    let mut moved: Option<String> = None;
    let y = match (a.y.map(|y| snap(y, zero[1])), want) {
        (Some(y), Some((w, band))) if (w - y).abs() > 0.5 => {
            moved = Some(format!("y {} → {}: {} liegen nach dem Blattaufbau auf y {}. Schliesse an den zurückgegebenen Anschlusspunkten an.", r1(y), r1(w), band.name(), r1(w)));
            w
        }
        (_, Some((w, _))) => w,
        (Some(y), None) => y,
        (None, None) => return Err(format!("Parameter 'y' fehlt: Symbole der Art '{}' haben keine feste Höhe nach dem Blattaufbau", info.kind.trim())),
    };
    ctx.within_paper(x, y)?;
    let sym = cached_symbol(ctx.symbols, &info.path).ok_or_else(|| format!("Symbol '{id}' ist defekt"))?;
    let tag = a.tag.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    let tag = tag.map(|t| if t.starts_with(['-', '=', '+']) { t } else { s.tag_text(&t) });
    let range = crate::ops::place(s, page, &sym, [x, y], tag.as_deref()).map_err(|e| format!("Symbol konnte nicht platziert werden: {e}"))?;
    let doc = s.doc(page).ok_or("Blatt nicht gefunden")?;
    let m = kxewf::model::sheet(doc);
    let dev = m.devices.iter().find(|d| range.first() == Some(&d.id)).cloned().ok_or("Symbol konnte nicht platziert werden")?;
    let pins: Vec<Value> = dev.pins.iter().map(|p| json!({"text": p.name, "x": r1(p.at[0]), "y": r1(p.at[1])})).collect();
    let (ken, bb) = (dev.tag(), dev.bbox);
    ctx.changed = true;
    let line = format!("{} {} platziert ({}, {})", info.id, ken, x, y);
    let mut v = json!({"handle": kxewf::model::handle(dev.id), "tag": ken, "bbox": bb.map(|b| b.map(r1)), "pins": pins});
    if let Some(m) = moved {
        v["moved"] = json!(m);
    }
    Ok((v, line))
}

pub(super) fn draw_wire(ctx: &mut ToolCtx, a: args::DrawWire) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    let pts = a.points;
    if pts.len() < 2 {
        return Err("Mindestens zwei Punkte nötig".into());
    }
    for w in pts.windows(2) {
        let (dx, dy) = ((w[1][0] - w[0][0]).abs(), (w[1][1] - w[0][1]).abs());
        if dx > 0.01 && dy > 0.01 {
            return Err(format!("Segment ({}, {}) → ({}, {}) ist nicht rechtwinklig", w[0][0], w[0][1], w[1][0], w[1][1]));
        }
    }
    for p in &pts {
        ctx.within_paper(p[0], p[1])?;
    }
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    let pieces: Vec<(kxmodel::P, kxmodel::P)> = pts.windows(2).filter(|w| w[0] != w[1]).map(|w| (w[0], w[1])).collect();
    let n = pieces.len();
    crate::ops::add_wires(s, page, &pieces, None, false);
    ctx.changed = true;
    Ok((json!({"segments": n}), format!("Leitung gezeichnet ({n} Segmente)")))
}

/// x from `x` or the middle of path `path` (number as on the page border); a path outside the page is an error.
pub(super) fn x_of(h: &kxmodel::PageHeader, page: i64, x: Option<f64>, path: Option<i64>) -> Result<f64, String> {
    match (x, path) {
        (Some(x), _) => Ok(x),
        (None, Some(p)) => {
            let (first, last) = (h.first_path(), h.last_path());
            if !h.has_frame() || p < first || p > last {
                return Err(format!("Pfad {p} gibt es nicht; Blatt {page} hat die Pfade {first} bis {last}"));
            }
            Ok(h.path_mid(p))
        }
        (None, None) => Err("Parameter 'path' oder 'x' fehlt".into()),
    }
}

pub(super) fn connect(ctx: &mut ToolCtx, a: args::Connect) -> ToolResult {
    ctx.ensure_proposal()?;
    let (page, grid) = (ctx.page, ctx.grid);
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    let style = default_line_style();
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    for l in &a.links {
        match crate::wiring::connect::connect(s, page, &l.from, &l.to, &style, grid) {
            Ok(d) => done.push(json!({"from": d.from, "to": d.to, "path": d.path.iter().map(|p| [r1(p[0]), r1(p[1])]).collect::<Vec<_>>(), "handles": d.wires.iter().map(|w| kxewf::model::handle(*w)).collect::<Vec<_>>()})),
            Err(e) => failed.push(json!({"from": l.from, "to": l.to, "error": e})),
        }
    }
    if done.is_empty() {
        return Err(failed.iter().filter_map(|f| f["error"].as_str()).collect::<Vec<_>>().join(" / "));
    }
    ctx.changed = true;
    let line = match failed.len() {
        0 => format!("{} verbunden", done.len()),
        n => format!("{} verbunden, {n} ohne Weg", done.len()),
    };
    Ok((json!({"connected": done, "failed": failed}), line))
}

pub(super) fn add_junction(ctx: &mut ToolCtx, a: args::At) -> ToolResult {
    ctx.ensure_proposal()?;
    let (x, y) = (a.x, a.y);
    ctx.within_paper(x, y)?;
    let page = ctx.page;
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    crate::ops::apply(s, page, |sheet| Edit::AddJunction { sheet, at: [x, y] })?;
    ctx.changed = true;
    Ok((json!({"ok": true}), format!("Verbindungspunkt ({x}, {y})")))
}

pub(super) fn add_text(ctx: &mut ToolCtx, a: args::AddText) -> ToolResult {
    ctx.ensure_proposal()?;
    let (x, y) = (a.x, a.y);
    let text = filled(&a.text, "text")?;
    let size = a.size.unwrap_or(10.0).clamp(4.0, 72.0);
    ctx.within_paper(x, y)?;
    let page = ctx.page;
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    crate::ops::apply(s, page, |sheet| Edit::AddText { sheet, at: [x, y], text: text.clone(), size })?;
    ctx.changed = true;
    Ok((json!({"ok": true}), format!("Text „{}“", text.replace('\n', " "))))
}

pub(super) fn set_device_tag(ctx: &mut ToolCtx, a: args::SetDeviceTag) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    let tag = filled(&a.tag, "tag")?;
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    let tag = if tag.starts_with(['-', '=', '+']) { tag } else { s.tag_text(&tag) };
    let doc = s.doc(page).ok_or("Blatt nicht gefunden")?;
    let m = kxewf::model::sheet(doc);
    let dev = kxewf::model::from_handle(a.handle).and_then(|id| m.device_of(id)).ok_or("Handle ist kein Gerät")?;
    let field = dev.text(&kxmodel::Field::Tag).ok_or("Gerät hat kein Kennzeichenfeld")?.id;
    // as F2: renames the device when this view carries it, else gives the view to the device of that name
    let device = crate::ops::set_text_by_hand(s, page, field, &tag)?;
    ctx.hand_tags.extend(device);
    ctx.changed = true;
    Ok((json!({"ok": true}), format!("Kennzeichen {tag}")))
}

pub(super) fn delete_objects(ctx: &mut ToolCtx, a: args::Objects) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    let handles = ids_of(ctx.session.as_ref(), page, &a.handles)?;
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    let before = s.doc(page).map(|d| d.objects.len()).unwrap_or(0);
    crate::ops::apply(s, page, |sheet| Edit::Delete { sheet, ids: handles.clone() })?;
    let after = s.doc(page).map(|d| d.objects.len()).unwrap_or(0);
    ctx.clear_selection = true;
    ctx.changed = true;
    let n = before.saturating_sub(after);
    Ok((json!({"removed_objects": n}), format!("{} gelöscht ({n} Objekte)", handles.len())))
}

pub(super) fn move_objects(ctx: &mut ToolCtx, a: args::MoveObjects) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    let handles = ids_of(ctx.session.as_ref(), page, &a.handles)?;
    let grid = ctx.grid;
    let (dx, dy) = ((a.dx / grid).round() * grid, (a.dy / grid).round() * grid);
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    crate::ops::apply(s, page, |sheet| Edit::Move { sheet, ids: handles.clone(), by: [dx, dy], wires: Wires::Follow })?;
    ctx.changed = true;
    Ok((json!({"ok": true, "dx": dx, "dy": dy}), format!("{} verschoben ({dx}, {dy})", handles.len())))
}

pub(super) fn set_text(ctx: &mut ToolCtx, a: args::SetText) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    let (h, text) = (a.handle, filled(&a.text, "text")?);
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    let doc = s.doc(page).ok_or("Blatt nicht gefunden")?;
    let (id, o) = kxewf::model::from_handle(h).and_then(|id| Some((id, doc.obj(id)?))).ok_or_else(|| format!("Handle {h} gibt es auf Blatt {page} nicht"))?;
    if o.is_locked() || o.text().is_none() {
        return Err("Das ist kein änderbarer Text (Formularteile sind gesperrt)".into());
    }
    let device = crate::ops::set_text_by_hand(s, page, id, &text)?;
    ctx.hand_tags.extend(device);
    ctx.changed = true;
    Ok((json!({"ok": true}), format!("Text geändert: „{}“", text.replace('\n', " "))))
}

/// The device of a tag the model gives (`-P3`, `P3`).
fn device_of_tag(s: &Session, tag: &str) -> Result<kxmodel::DeviceId, String> {
    let t = tag.trim().rsplit('-').next().unwrap_or_default();
    s.devices().by_tag(t).map(|d| d.id).ok_or_else(|| format!("Ein Gerät -{t} gibt es nicht. Kennzeichen aus get_page oder read_list (geraete)."))
}

pub(super) fn link_to_device(ctx: &mut ToolCtx, a: args::LinkToDevice) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    let handles = ids_of(ctx.session.as_ref(), page, &a.handles)?;
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    let t = a.tag.trim().rsplit('-').next().unwrap_or_default();
    let (to, tag) = s
        .devices()
        .tagged_by_tag(t)
        .map(|x| (x.id(), x.tag().to_string()))
        .ok_or_else(|| format!("Ein Gerät oder Kabel -{t} gibt es nicht. Kennzeichen aus get_page oder read_list (geraete, kabel)."))?;
    for h in &handles {
        crate::devices::link(s, page, *h, to)?;
    }
    ctx.changed = true;
    Ok((json!({"linked": handles.len(), "tag": format!("-{tag}")}), format!("{} Symbol(e) mit -{tag} verknüpft", handles.len())))
}

pub(super) fn add_device_terminals(ctx: &mut ToolCtx, a: args::AddDeviceTerminals) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    for i in 0..a.pins.len() {
        ctx.within_paper(a.x + 40.0 * i as f64, a.y)?;
    }
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    let dev = device_of_tag(s, &a.tag)?;
    let mut out = Vec::new();
    for (i, pin) in a.pins.iter().enumerate() {
        let at = [a.x + 40.0 * i as f64, a.y];
        let view = crate::devices::add_terminal(s, page, at, dev, Some(pin.trim()))?;
        out.push(json!({"handle": kxewf::model::handle(view), "pin": pin.trim(), "x": r1(at[0]), "y": r1(at[1])}));
    }
    ctx.changed = true;
    let tag = s.devices().device(dev).map(|d| d.tag.clone()).unwrap_or_default();
    Ok((json!({"terminals": out, "tag": format!("-{tag}")}), format!("Anschlüsse {} von -{tag} gesetzt", a.pins.join(", "))))
}
