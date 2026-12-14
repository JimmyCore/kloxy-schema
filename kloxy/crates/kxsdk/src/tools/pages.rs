//! Page tools: new pages, plants, copying and deleting pages, opening a page, links.

use super::*;
use kxmodel::edit::{Edit, SheetEdit};
use kxmodel::form::SheetType;

/// The sheets of the book: number and title.
fn book_list(s: &mut dyn Schematic) -> Vec<(i64, String)> {
    s.sheets().into_iter().map(|p| (p.number, p.title)).collect()
}

pub(super) fn add_page(ctx: &mut ToolCtx, a: args::AddPage) -> ToolResult {
    let title = filled(&a.title, "title")?;
    ctx.ensure_proposal()?;
    let page = ctx.page;
    if ctx.session.as_ref().is_some_and(|s| s.project().is_none()) {
        return Err("Blätter gibt es nur in einem Projekt (.ewf)".into());
    }
    // model page when none is given: the task's page if it is a circuit page, else the next one (never the
    // cover page or an index just because the user is there)
    let like = match a.like_page {
        Some(l) => l,
        None => crate::standard::sheet_layout::model_sheet(ctx.schematic()?, page),
    };
    let assigned = ctx.sheet_forms.clone();
    let s = ctx.schematic()?;
    let list = book_list(s);
    if !list.iter().any(|(n, _)| *n == like) {
        return Err(format!("Blatt {like} gibt es nicht"));
    }
    let pages: HashSet<i64> = list.iter().map(|(n, _)| *n).collect();
    let num = match a.number {
        Some(n) if pages.contains(&n) => return Err(format!("Blatt {n} gibt es schon. Eine freie Nummer wählen oder 'number' weglassen.")),
        Some(n) => n,
        // to the plant in the title (H12 … after H12, H13 … into the next free block of ten), else after the model page
        None => crate::standard::sheet_layout::new_page_number(&list, &title, like).ok_or("Keine freie Blattnummer")?,
    };
    // the form the company gives the type of sheet, else that of the model page (only its frame and title block)
    let kind = if s.is_principle(like) { SheetType::Principle } else { SheetType::Circuit };
    let assigned = a.like_page.is_none().then(|| assigned.iter().find(|(t, _)| *t == kind).map(|(_, p)| p.clone())).flatten();
    let (form, from) = match assigned {
        Some(path) => {
            let bytes = std::fs::read(&path).map_err(|e| format!("Das Formular {} lässt sich nicht lesen: {e}", path.display()))?;
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let from = format!("Formular {name} der Blattart {}", kind.label());
            (std::sync::Arc::new(kxmodel::edit::FormDef { name, body: kxmodel::edit::SymbolBody::Ewf(bytes) }), from)
        }
        None => {
            let model_sheet = crate::ops::sheet_id(s, like).map_err(String::from)?;
            (s.form_definition(model_sheet).ok_or("Blatt nicht gefunden")?, format!("Formular wie Blatt {like}"))
        }
    };
    let made = s.apply_sheet(&SheetEdit::Add { number: num, title: title.clone(), form }).map_err(String::from)?;
    let grid = made.and_then(|id| s.form(id)).map(|f| form_json(&f));
    if let Some(p) = ctx.proposal.as_mut() {
        p.page = num;
    }
    ctx.page = num;
    ctx.switched_page = Some(num);
    ctx.changed = true;
    let h = ctx.sheet(num)?.header.clone();
    let mut out = json!({"page": num, "title": title, "paper": h.paper.map(r1), "frame": h.frame.map(r1), "note": format!("Alle weiteren Zeichenwerkzeuge arbeiten auf Blatt {num}.")});
    if let Some(g) = grid {
        out["drawing_area"] = g["drawing_area"].clone();
        out["paths"] = g["paths"].clone();
    }
    Ok((out, format!("Blatt {num} „{title}“ angelegt ({from})")))
}

/// The parts of a form an agent works with: drawing area, path grid and title block.
fn form_json(f: &kxmodel::form::layout::Form) -> Value {
    let z = &f.zones;
    let fields: Vec<Value> = f.title_block.fields.iter().map(|x| json!({"key": x.key.code(), "text": x.text})).collect();
    json!({
        "format": f.sheet.format,
        "landscape": f.sheet.landscape,
        "drawing_area": f.drawing_area.map(r1),
        "paths": {"first": z.first, "count": z.count, "width": r1(z.width), "x0": r1(z.x0)},
        "title_block": fields,
        "missing": kxmodel::form::required::missing(f).iter().map(|m| m.label()).collect::<Vec<_>>(),
    })
}

pub(super) fn read_form(ctx: &mut ToolCtx, a: args::OnPage) -> ToolResult {
    let page = a.page.unwrap_or(ctx.page);
    let s = ctx.schematic()?;
    let id = s.open_sheet(page).ok_or_else(|| format!("Blatt {page} gibt es nicht"))?;
    let f = s.form(id).ok_or("Das Blatt hat kein Formular")?;
    Ok((form_json(&f), format!("Formular von Blatt {page} gelesen")))
}

pub(super) fn list_plants(ctx: &mut ToolCtx, _: NoArgs) -> ToolResult {
    let pages: Vec<(i64, String)> = ctx.schematic()?.sheets().into_iter().map(|p| (p.number, p.title)).collect();
    let v: Vec<Value> = kxewf::session::pages::plants_of(&pages).into_iter().map(|(code, name, pages)| json!({"plant": code, "name": name, "pages": pages})).collect();
    let n = v.len();
    Ok((
        json!({"plants": v, "note": "Eine Anlage = alle Blätter, deren Titel mit ihrem Kürzel beginnt (Deckblatt und Stromlaufblätter). 'Wie H12' heisst: alle diese Blätter."}),
        format!("Anlagen gelesen ({n})"),
    ))
}

pub(super) fn copy_pages(ctx: &mut ToolCtx, a: args::CopyPages) -> ToolResult {
    ctx.ensure_proposal()?;
    let mut src = a.pages;
    let plant = a.plant.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
    let mut swaps: Vec<(String, String)> = a.replace.iter().map(|r| (r.from.trim().to_string(), r.to.trim().to_string())).filter(|(f, _)| !f.is_empty()).collect();
    let list = book_list(ctx.schematic()?);
    if let Some(code) = &plant {
        src.extend(kxewf::session::pages::plant_pages_of(&list, code));
        if let Some(to) = a.new_plant.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
            swaps.insert(0, (code.trim_start_matches('=').to_string(), to.trim_start_matches('=').to_string()));
        }
    }
    if src.is_empty() {
        return Err("Keine Blätter: 'pages' oder 'plant' angeben.".into());
    }
    let have: Vec<i64> = list.iter().map(|p| p.0).collect();
    let map = kxewf::session::pages::copy_targets(&have, &src, a.start)?;
    // titles and texts get the swaps, tags follow the new numbers, interruption points pair again
    let s = ctx.schematic()?;
    for (old, new) in &map {
        let sheet = s.open_sheet(*old).ok_or_else(|| format!("Blatt {old} gibt es nicht"))?;
        let title = kxmodel::words::swap_words(list.iter().find(|p| p.0 == *old).map(|p| p.1.as_str()).unwrap_or(""), &swaps);
        s.apply_sheet(&SheetEdit::Copy { sheet, number: *new, title, swaps: swaps.clone(), along: map.clone() }).map_err(|e| format!("Blatt {old}: {}", String::from(e)))?;
    }
    let mut replaced = 0;
    for (old, new) in &map {
        replaced += kxmodel::words::texts_changed(&*ctx.sheet(*old)?, &*ctx.sheet(*new)?);
    }
    ctx.schematic()?.apply_sheet(&SheetEdit::LinkBreaks).map_err(String::from)?;
    let mut boxes = 0;
    for (_, p) in &map {
        boxes += ctx.sheet(*p)?.devices.iter().filter(|x| x.role == kxmodel::Role::Linked && x.class.is_reference()).count();
    }
    let first = map[0].1;
    if let Some(p) = ctx.proposal.as_mut() {
        p.copied.extend(map.iter().copied());
        p.page = first;
    }
    ctx.page = first;
    ctx.switched_page = Some(first);
    ctx.changed = true;
    let olds: Vec<i64> = map.iter().map(|m| m.0).collect();
    let news: Vec<i64> = map.iter().map(|m| m.1).collect();
    Ok((
        json!({"copied": map.iter().map(|(o, n)| json!({"from": o, "to": n})).collect::<Vec<_>>(), "texts_replaced": replaced, "plc_boxes_without_channel": boxes, "note": "Kennzeichen folgen den neuen Blattnummern, Netzschienen sind verknüpft. SPS-Boxen der Kopie haben noch keinen Kanal."}),
        format!("Blätter {} kopiert → {}", kxewf::session::pages::compact_pages(&olds), kxewf::session::pages::compact_pages(&news)),
    ))
}

pub(super) fn delete_pages(ctx: &mut ToolCtx, a: args::DeletePages) -> ToolResult {
    ctx.ensure_proposal()?;
    let mut list = a.pages;
    list.sort();
    list.dedup();
    let s = ctx.schematic()?;
    let have: Vec<i64> = book_list(s).iter().map(|p| p.0).collect();
    if list.is_empty() {
        return Err("Parameter 'pages' fehlt (Liste von Blattnummern).".into());
    }
    if let Some(n) = list.iter().find(|n| !have.contains(n)) {
        return Err(format!("Blatt {n} gibt es nicht."));
    }
    if list.len() >= have.len() {
        return Err("Das letzte Blatt bleibt: ein Schema braucht mindestens ein Blatt.".into());
    }
    for n in list.iter().rev() {
        let sheet = s.open_sheet(*n).ok_or_else(|| format!("Blatt {n} gibt es nicht."))?;
        s.apply_sheet(&SheetEdit::Delete { sheet }).map_err(|e| format!("Blatt {n}: {}", String::from(e)))?;
    }
    let rest: Vec<i64> = book_list(s).iter().map(|p| p.0).collect();
    let at = rest.iter().copied().find(|n| *n > list[0]).or(rest.last().copied()).unwrap_or(1);
    if let Some(p) = ctx.proposal.as_mut().filter(|p| list.contains(&p.page)) {
        p.page = at;
    }
    if list.contains(&ctx.page) {
        ctx.page = at;
        ctx.switched_page = Some(at);
    }
    ctx.changed = true;
    Ok((json!({"deleted": list, "ok": true}), format!("Blätter gelöscht: {}", kxewf::session::pages::compact_pages(&list))))
}

pub(super) fn open_page(ctx: &mut ToolCtx, a: args::OpenPage) -> ToolResult {
    let num = a.page;
    let missing = || format!("Blatt {num} gibt es nicht (list_pages nennt die Blätter).");
    let h = ctx.sheet(num).map_err(|_| missing())?.header.clone();
    ctx.page = num;
    ctx.switched_page = Some(num);
    Ok((json!({"page": num, "paper": h.paper.map(r1), "frame": h.frame.map(r1), "note": format!("Alle weiteren Zeichenwerkzeuge arbeiten auf Blatt {num}.")}), format!("Auf Blatt {num}")))
}

pub(super) fn add_link(ctx: &mut ToolCtx, a: args::AddLink) -> ToolResult {
    ctx.ensure_proposal()?;
    let page = ctx.page;
    let (x, y) = (a.x, a.y);
    let url = filled(&a.url, "url")?.trim().to_string();
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.contains(char::is_whitespace) {
        return Err("'url' muss eine vollständige Adresse mit https:// sein".into());
    }
    let label = a.label.as_deref().map(str::trim).filter(|l| !l.is_empty());
    let size = a.size.unwrap_or(8.0).clamp(4.0, 24.0);
    ctx.within_paper(x, y)?;
    let text = match label {
        Some(l) => format!("{l}\n{url}"),
        None => url.clone(),
    };
    // the whole text inside the drawing frame (width estimated from the longest line)
    let chars = text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64;
    let right = x + chars * size * 0.55;
    let frame = ctx.sheet(page)?.header.frame;
    if right > frame[0] + frame[2] {
        return Err(format!(
            "Der Link ist etwa {} breit und ragt bei x={x} über den Zeichenrahmen (rechts bis {}). Weiter links setzen (x ≤ {}) oder kleinere Schrift.",
            r1(right - x),
            r1(frame[0] + frame[2]),
            r1((frame[0] + frame[2] - (right - x)).max(frame[0]))
        ));
    }
    let id = crate::ops::apply(ctx.schematic()?, page, |sheet| Edit::AddText { sheet, at: [x, y], text: text.clone(), size })?.new.first().copied().ok_or("Text konnte nicht gesetzt werden")?;
    let handle = kxewf::model::handle(id);
    ctx.changed = true;
    Ok((json!({"handle": handle, "text": text}), format!("Link {}", label.unwrap_or(&url))))
}
