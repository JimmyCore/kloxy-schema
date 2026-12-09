//! Styles: reading a page's look, matching another page's look, setting text styles.

use super::*;

pub(super) fn page_styles(ctx: &mut ToolCtx, a: args::OnPage) -> ToolResult {
    let p = a.page.unwrap_or(ctx.page);
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    s.ensure_loaded(p).map_err(|_| format!("Blatt {p} gibt es nicht"))?;
    let doc = s.doc(p).ok_or("Blatt nicht gefunden")?;
    Ok((style_summary(doc, p), format!("Stile von Blatt {p} gelesen")))
}

pub(super) fn match_style(ctx: &mut ToolCtx, a: args::MatchStyle) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    // internal: several model pages ('like_pages'), then per text kind the most common style over all applies
    let like = match a.like_pages.first() {
        Some(l) => *l,
        None => a.like_page.ok_or("Parameter 'like_page' fehlt (das Blatt, das als Vorbild dient)")?,
    };
    let likes = if a.like_pages.is_empty() { vec![like] } else { a.like_pages.clone() };
    let mut targets = a.pages.clone();
    if targets.is_empty() {
        targets.push(page);
    }
    targets.sort();
    targets.dedup();
    targets.retain(|t| !likes.contains(t));
    if targets.is_empty() {
        return Err(format!("Vorbild und Ziel sind dasselbe Blatt {like}. Nenne mit 'pages' die Blätter, die wie Blatt {like} aussehen sollen."));
    }
    let texts = a.what.is_empty() || a.what.contains(&args::StylePart::Texte);
    let wires = a.what.is_empty() || a.what.contains(&args::StylePart::Leitungen);
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    for l in &likes {
        s.ensure_loaded(*l).map_err(|_| format!("Blatt {l} gibt es nicht"))?;
    }
    for t in &targets {
        s.ensure_loaded(*t).map_err(|_| format!("Blatt {t} gibt es nicht"))?;
    }
    // the model is one page: its most common text styles per text kind, its free texts and its line width
    let like_doc = s.doc(like).ok_or("Blatt nicht gefunden")?;
    let has_wires = likes.iter().filter_map(|l| s.doc(*l)).any(|d| d.objects.iter().any(|o| !o.is_locked() && kxewf::session::nets::is_wire(o)));
    let free_model = free_texts(like_doc);
    let base = crate::standard::drawing::Standard {
        check_texts: texts,
        check_wires: wires && has_wires,
        check_grid: false,
        check_terminals: false,
        check_bands: false,
        check_tags: false,
        check_symbols: false,
        ..Default::default()
    };
    let std = crate::standard::drawing::learn_pages(&base, s, Some(&likes));
    let mut model: Vec<String> = std
        .texts
        .iter()
        .filter_map(|t| t.size.map(|sz| format!("{} {} pt{}", crate::standard::drawing::text_kind_name(&t.kind), kxewf::num::fmt_num(sz), if t.bold == Some(true) { " fett" } else { "" })))
        .collect();
    if !texts {
        model.clear();
    }
    // free texts (title of a cover page, labels): the style of the text at the same place in the model;
    // what has no counterpart gets the style almost all free texts of the model have (if there is one)
    let usual_free = {
        let mut m: std::collections::BTreeMap<(i64, i32, String), usize> = std::collections::BTreeMap::new();
        for f in &free_model {
            *m.entry(((f.1 * 100.0).round() as i64, f.2 & 1, f.3.clone())).or_default() += 1;
        }
        m.into_iter().max_by_key(|e| e.1).filter(|e| e.1 * 10 >= free_model.len() * 6).map(|e| (e.0 .0 as f64 / 100.0, e.0 .1, e.0 .2))
    };
    if texts {
        if let Some((sz, face, _)) = &usual_free {
            model.push(format!("Freier Text {} pt{}", kxewf::num::fmt_num(*sz), if face & 1 == 1 { " fett" } else { "" }));
        } else if !free_model.is_empty() {
            model.push(format!("{} freie Texte in verschiedenen Grössen (gelten für Texte an derselben Stelle)", free_model.len()));
        }
    }
    if model.is_empty() && !(wires && has_wires) {
        return Err(format!("Blatt {like} hat nichts, von dem sich ein Stil ablesen lässt (keine Texte, keine Leitungen)."));
    }
    let mut fixes: Vec<crate::standard::drawing::StdFix> = Vec::new();
    let mut changed: Vec<Value> = Vec::new();
    for t in &targets {
        let (Some(doc), Some(m)) = (s.doc(*t), s.model(*t)) else { continue };
        for f in crate::standard::drawing::check_page(&std, *t, doc, &m, &|_| None, &|_| String::new()) {
            if let Some(fix @ crate::standard::drawing::StdFix::Styles { .. }) = f.fix {
                changed.push(json!({"page": t, "what": f.text, "objects": f.objs.len()}));
                fixes.push(fix);
            }
        }
        if texts && !free_model.is_empty() {
            let mut changes: Vec<(kxmodel::ElementId, kxewf::style::Attr, String)> = Vec::new();
            let (mut n, mut left) = (0, 0);
            for (i, pos, sz, face, font) in free_texts_at(doc) {
                // counterpart: the nearest free text of the model, at most 60 pt away
                let twin = free_model
                    .iter()
                    .map(|m| (((m.0[0] - pos[0]).powi(2) + (m.0[1] - pos[1]).powi(2)).sqrt(), m))
                    .filter(|x| x.0 <= 60.0)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|x| (x.1 .1, x.1 .2 & 1, x.1 .3.clone()));
                let Some((wsz, wbold, wfont)) = twin.or_else(|| usual_free.clone()) else {
                    left += 1;
                    continue;
                };
                let before = changes.len();
                if (sz - wsz).abs() > 0.01 {
                    changes.push((i, kxewf::style::Attr::Tsize, kxewf::num::fmt_num(wsz)));
                }
                if face & 1 != wbold {
                    changes.push((i, kxewf::style::Attr::Tface, ((face & !1) | wbold).to_string()));
                }
                if !wfont.is_empty() && !font.eq_ignore_ascii_case(&wfont) {
                    changes.push((i, kxewf::style::Attr::Tfont, wfont));
                }
                if changes.len() > before {
                    n += 1;
                }
            }
            if n > 0 {
                changed.push(json!({"page": t, "what": format!("Freie Texte: {n} an das Vorbild angeglichen"), "objects": n}));
                fixes.push(crate::standard::drawing::StdFix::Styles { page: *t, changes });
            }
            if left > 0 {
                changed.push(json!({"page": t, "what": format!("{left} freie Texte ohne Gegenstück im Vorbild bleiben, wie sie sind (set_style ändert sie einzeln)"), "objects": 0}));
            }
        }
    }
    // only new things: what the proposal drew on its page (existing ones keep their look)
    if a.only_new {
        if let Some((pp, from)) = ctx.proposal.as_ref().map(|p| (p.page, p.new_from(s, p.page))) {
            for f in fixes.iter_mut() {
                if let crate::standard::drawing::StdFix::Styles { page, changes } = f {
                    if *page == pp {
                        changes.retain(|c| c.0 >= from);
                    }
                }
            }
            fixes.retain(|f| !matches!(f, crate::standard::drawing::StdFix::Styles { changes, .. } if changes.is_empty()));
        }
    }
    if fixes.is_empty() {
        let empty: Vec<i64> = targets.iter().copied().filter(|t| s.doc(*t).is_some_and(|d| !d.objects.iter().any(|o| !o.is_locked() && o.text().is_some_and(|x| !x.trim().is_empty())))).collect();
        let note = if empty.is_empty() {
            format!("Nichts zu ändern: Was sich von Blatt {like} ablesen lässt, ist auf den Zielblättern schon gleich.")
        } else {
            format!("Nichts zu ändern: Blatt {} hat keine eigenen Texte (nur das Formular).", kxewf::session::pages::compact_pages(&empty))
        };
        return Ok((json!({"applied": 0, "model": model, "left": changed, "note": note}), format!("Stil wie Blatt {like}: nichts zu ändern")));
    }
    let n = crate::standard::drawing::apply_fixes(s, &fixes, &crate::standard::drawing::follow_route, true).map_err(|e| e.to_string())?;
    ctx.changed = true;
    Ok((
        json!({"applied": n, "like_page": like, "pages": targets, "model": model, "changed": changed, "note": "model = was das Vorbild hat, changed = was auf welchem Blatt angeglichen wurde. Nenne dem Nutzer die Grössen."}),
        format!("Stil wie Blatt {like} auf {}: {n} Änderungen", kxewf::session::pages::compact_pages(&targets)),
    ))
}

pub(super) fn set_style(ctx: &mut ToolCtx, a: args::SetStyle) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    let ids = ids_of(ctx.session.as_ref(), page, &a.handles)?;
    let (size, bold) = (a.size, a.bold);
    let font = a.font.as_deref().map(str::trim).filter(|f| !f.is_empty()).map(String::from);
    let kind = a.kind.map(|k| k.code());
    if size.is_none() && bold.is_none() && font.is_none() {
        return Err("Nichts zu ändern: 'size', 'bold' oder 'font' angeben.".into());
    }
    if size.is_some_and(|z| !(3.0..=96.0).contains(&z)) {
        return Err("'size' ist die Schriftgrösse in pt (3 bis 96).".into());
    }
    let s = ctx.session.as_mut().ok_or("Kein Dokument geöffnet")?;
    let doc = s.doc(page).ok_or("Blatt nicht gefunden")?;
    // targets: a text itself, or for a device its texts (all, or only the kind `kind`)
    let m = kxewf::model::sheet(doc);
    let wanted = |field: &kxmodel::Field| kind.is_none_or(|k| kxewf::model::field_kind(field).eq_ignore_ascii_case(k));
    let mut ids_to: Vec<kxmodel::ElementId> = Vec::new();
    let add = |i: kxmodel::ElementId, to: &mut Vec<kxmodel::ElementId>| {
        if !to.contains(&i) {
            to.push(i);
        }
    };
    for id in ids {
        match m.device_of(id) {
            Some(d) => {
                // a text of the device itself (not a pin), without text kind: only it; else the device's texts
                let own = d.texts.iter().find(|t| t.id == id && t.field != kxmodel::Field::Pin && !t.text.trim().is_empty());
                match own {
                    Some(t) if kind.is_none() => add(t.id, &mut ids_to),
                    _ => d.texts.iter().filter(|t| !t.text.trim().is_empty() && wanted(&t.field)).for_each(|t| add(t.id, &mut ids_to)),
                }
            }
            // a free text (a text kind applies only to device texts)
            None if kind.is_none() && m.texts.iter().any(|t| t.id == id && !t.text.trim().is_empty()) => add(id, &mut ids_to),
            None => {}
        }
    }
    let targets: Vec<(kxmodel::ElementId, i32)> = ids_to.iter().map(|id| (*id, doc.obj(*id).map_or(0, |o| o.style.tface()))).collect();
    if targets.is_empty() {
        return Err("Unter diesen Handles ist kein Text. Texte der Geräte erreichst du über das Handle des Geräts (mit 'kind', z. B. 'sKen' für Kennzeichen).".into());
    }
    for (i, face) in &targets {
        if let Some(z) = size {
            s.set_obj_style(page, *i, kxewf::style::Attr::Tsize, &kxewf::num::fmt_num(z));
        }
        if let Some(b) = bold {
            s.set_obj_style(page, *i, kxewf::style::Attr::Tface, &((face & !1) | b as i32).to_string());
        }
        if let Some(f) = &font {
            s.set_obj_style(page, *i, kxewf::style::Attr::Tfont, f);
        }
    }
    let n = targets.len();
    ctx.changed = true;
    Ok((json!({"changed_texts": n}), format!("Schrift geändert ({n} Texte)")))
}

/// Free texts of a page (not locked, not empty, not part of a device): handle, place, size, face, font.
pub(super) fn free_texts_at(doc: &kxewf::doc::Doc) -> Vec<(kxmodel::ElementId, [f64; 2], f64, i32, String)> {
    let m = kxewf::model::sheet(doc);
    m.texts.iter().filter(|t| !t.text.trim().is_empty()).map(|t| (t.id, t.at, t.size, doc.obj(t.id).map_or(0, |o| o.style.tface()), t.font.clone())).collect()
}

pub(super) fn free_texts(doc: &kxewf::doc::Doc) -> Vec<([f64; 2], f64, i32, String)> {
    free_texts_at(doc).into_iter().map(|t| (t.1, t.2, t.3, t.4)).collect()
}

/// Styles of a page for `page_styles`: per text kind the usual font (size, bold, font name) and what
/// differs from it, plus the line width of the wires. So an agent sees how a page looks without reading every object.
pub(super) fn style_summary(doc: &kxewf::doc::Doc, page: i64) -> Value {
    use std::collections::BTreeMap;
    let mut texts: BTreeMap<String, BTreeMap<(i64, bool, String), usize>> = BTreeMap::new();
    let mut wires: BTreeMap<i64, usize> = BTreeMap::new();
    let m = kxewf::model::sheet(doc);
    let mut add = |key: String, size: f64, bold: bool, font: &str| *texts.entry(key).or_default().entry(((size * 100.0).round() as i64, bold, font.to_string())).or_default() += 1;
    for t in m.devices.iter().flat_map(|d| d.texts.iter()).filter(|t| !t.text.trim().is_empty()) {
        let code = kxewf::model::field_kind(&t.field);
        if crate::standard::drawing::TEXT_KINDS.iter().any(|k| k.0 == code) {
            add(code, t.size, t.bold, &t.font);
        }
    }
    for t in m.texts.iter().filter(|t| !t.text.trim().is_empty()) {
        add("Text".into(), t.size, t.bold, &t.font);
    }
    for w in &m.wires {
        *wires.entry((w.width * 100.0).round() as i64).or_default() += 1;
    }
    let rows: Vec<Value> = texts
        .into_iter()
        .map(|(kind, m)| {
            let mut v: Vec<((i64, bool, String), usize)> = m.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1));
            let total: usize = v.iter().map(|x| x.1).sum();
            let show = |x: &((i64, bool, String), usize)| json!({"size": x.0 .0 as f64 / 100.0, "bold": x.0 .1, "font": x.0 .2, "count": x.1});
            json!({
                "kind": kind,
                "name": if kind == "Text" { "Freier Text" } else { crate::standard::drawing::text_kind_name(&kind) },
                "count": total,
                "usual": show(&v[0]),
                "others": v.iter().skip(1).take(4).map(show).collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut w: Vec<(i64, usize)> = wires.into_iter().collect();
    w.sort_by(|a, b| b.1.cmp(&a.1));
    json!({
        "page": page,
        "texts": rows,
        "wire_width": w.first().map(|x| x.0 as f64 / 100.0),
        "other_wire_widths": w.iter().skip(1).take(3).map(|x| json!({"width": x.0 as f64 / 100.0, "count": x.1})).collect::<Vec<_>>(),
        "note": "usual = der häufigste Stil der Textart auf diesem Blatt. match_style überträgt die Stile der Gerätetexte und die Strichstärke auf andere Blätter, set_style ändert einzelne Texte.",
    })
}
