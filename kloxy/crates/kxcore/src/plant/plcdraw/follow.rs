//! Following the drawing: dropping deleted cards, adopting new symbols, renumbering, syncing the texts.

use super::*;

/// Module type per symbol id of the company library (read once per pass).
pub(super) fn symbol_types() -> HashMap<String, String> {
    ps::symbol_types(&crate::base::settings::company_dir())
}

/// After every change in the schematic (place, paste, delete, move, undo; in the step of the change): the
/// PLC data follows the drawing. Deleted symbols take their card along, new PLC and card symbols are
/// adopted, tags (by path) and channel boxes follow. Returns the number of changes.
pub(crate) fn follow_drawing(w: &mut Workspace) -> usize {
    let has_data = w.doc.kp.as_ref().is_some_and(|k| !k.plc.stations.is_empty());
    if !has_data && drawn(w).iter().all(|d| d.role == PlcRole::Channel) {
        return 0;
    }
    follow_with(w, false)
}

pub(super) fn follow_with(w: &mut Workspace, strict: bool) -> usize {
    let mut n = drop_deleted(w, strict) + bind_identity(w);
    n += adopt(w).len();
    n + boxes_follow_cards(w)
}

/// On opening (without undo): library up to date, then as after a change. Data whose symbol is not (or no longer)
/// in the schematic (the drawing was not saved) is dropped; unbound data gets bound.
pub fn on_open(w: &mut Workspace) {
    if !w.doc.is_open() {
        return;
    }
    let _ = ensure_symbols(w);
    let any = w.doc.kp.as_ref().is_some_and(|k| !k.plc.stations.is_empty()) || drawn(w).iter().any(|d| d.role != PlcRole::Channel);
    if any && follow_with(w, true) > 0 {
        w.doc.touch_all();
    }
}

/// New PLC data into the sidecar (part of the current undo step).
pub(super) fn set_plc(w: &mut Workspace, proj: PlcProject) {
    w.doc.mark_side();
    if let Some(kp) = w.doc.kp.as_mut() {
        kp.plc = proj;
    }
    let _ = crate::plant::io::save_kp(w);
}

/// Cards and PLCs whose symbol is gone are dropped (`kxplant::plc::follow::drop_deleted`).
pub(super) fn drop_deleted(w: &mut Workspace, strict: bool) -> usize {
    let (Some(s), Some(kp)) = (w.doc.session.as_ref(), w.doc.kp.as_ref()) else { return 0 };
    let Some(proj) = pf::drop_deleted(s, &kp.plc, &plc_catalog(), &symbol_types(), strict) else { return 0 };
    set_plc(w, proj);
    1
}

/// Stations and cards stay bound to their symbol (`kxplant::plc::follow::bind_identity`). Returns the number of changes.
pub(super) fn bind_identity(w: &mut Workspace) -> usize {
    let (Some(s), Some(kp)) = (w.doc.session.as_ref(), w.doc.kp.as_ref()) else { return 0 };
    let Some((proj, unfix)) = pf::bind_identity(s, &kp.plc, &kp.fixed_tags, &plc_catalog(), &symbol_types()) else { return 0 };
    if let Some(kp) = w.doc.kp.as_mut() {
        kp.fixed_tags.retain(|f| !unfix.contains(f));
    }
    set_plc(w, proj);
    1
}

/// After saving: if it renumbered the symbols (after deleting), stations and cards point to
/// their symbol again. The project file is written too.
pub(crate) fn follow_renumbering(w: &mut Workspace) {
    let Some(map) = w.doc.session.as_mut().and_then(|s| s.sym_renumbered.take()) else { return };
    let Some(kp) = w.doc.kp.as_mut() else { return };
    if pf::renumber(&mut kp.plc, &map) {
        let _ = crate::plant::io::save_kp(w);
    }
}

/// Channel boxes follow their card through the contact slot (`kxplant::plc::follow::boxes_follow_cards`).
pub(super) fn boxes_follow_cards(w: &mut Workspace) -> usize {
    let Some(proj) = w.doc.kp.as_ref().map(|k| k.plc.clone()) else { return 0 };
    let Some(s) = w.doc.session.as_mut() else { return 0 };
    let pages = pf::boxes_follow_cards(s, &proj, &plc_catalog());
    for p in &pages {
        w.doc.touch(*p);
    }
    pages.len()
}

/// Updates all PLC symbols to the PLC data: first the bindings and the boxes, then the texts, slots and rows
/// (`kxplant::plc::follow::sync`). Returns the number of changes. Without an undo step of its own (runs in the
/// caller's step).
pub fn sync(w: &mut Workspace) -> usize {
    let mut n = bind_identity(w);
    n += boxes_follow_cards(w);
    let Some(proj) = w.doc.kp.as_ref().map(|k| k.plc.clone()) else { return n };
    let Some(s) = w.doc.session.as_mut() else { return n };
    let (m, all) = pf::sync(s, &proj, &plc_catalog());
    if all {
        w.doc.touch_all();
    }
    n + m
}

/// After placing a PLC symbol: tag (with plant and place where the station is drawn), then
/// [`sync`] for texts, slot and references. Returns the message.
pub(crate) fn apply_bind(w: &mut Workspace, page: i64, range: &[ElementId], b: &PlcBind) -> String {
    let cat = plc_catalog();
    // placing a card: plug it only now (Esc before leaves the data untouched)
    let plugged;
    let b = match &b.plug {
        Some(p) => match do_plug(w, p) {
            Ok(x) => {
                plugged = x;
                &plugged
            }
            Err(e) => return format!("Karte nicht gesteckt: {e}"),
        },
        None => b,
    };
    let Some(st) = w.doc.kp.as_ref().and_then(|k| k.plc.station(b.station)).cloned() else { return "Station gibt es nicht mehr.".into() };
    let l = layout(&cat, &st);
    let Some(sym) = w.doc.session.as_ref().and_then(|s| s.model(page)).and_then(|m| m.placement_of(range.iter().copied())) else {
        return String::new();
    };
    let all = drawn(w);
    let slots: Vec<String> = l.slots.iter().map(|s| plain_tag(&st.module_tag(s.slot))).collect();
    let (txt, what) = match b.slot {
        None => (plain_tag(&st.tag), format!("Station {}", st.tag)),
        Some(s) => (
            plain_tag(&st.module_tag(s)),
            match &b.channel {
                Some(c) => format!("{} {c}", st.module_tag(s)),
                None => format!("Kartenübersicht {}", st.module_tag(s)),
            },
        ),
    };
    let (f, _) = parts(w, page, sym);
    let tag = match home(&all.iter().filter(|d| d.sym != sym).cloned().collect::<Vec<_>>(), &st, &slots) {
        Some((anl, ort)) => full_tag(&anl, &ort, &txt),
        None => format!("-{txt}"),
    };
    put(w, page, f.get(&Field::Tag).copied(), &tag);
    if let Some(ch) = &b.channel {
        put(w, page, f.get(&Field::Desc).copied(), ch);
    }
    // bind station and card to their symbol (the tag may change afterwards, the data follows)
    if b.channel.is_none() {
        w.doc.mark_side();
        if let Some(stm) = w.doc.kp.as_mut().and_then(|k| k.plc.station_mut(b.station)) {
            match b.slot {
                None => stm.sym = Some(sym),
                Some(_) if l.rio => stm.sym = Some(sym),
                Some(s) => {
                    if let Some(p) = stm.module_at_mut(s) {
                        p.sym = Some(sym);
                    }
                }
            }
        }
        let _ = crate::plant::io::save_kp(w);
    }
    sync(w);
    let linked = match b.slot {
        Some(_) if b.channel.is_some() => {
            if drawn(w).iter().any(|d| d.role == PlcRole::Card && d.txt == txt) {
                ", mit der Kartenübersicht verknüpft"
            } else {
                ", Kartenübersicht noch nicht gezeichnet"
            }
        }
        _ => "",
    };
    w.doc.touch(page);
    format!("{what} gesetzt{linked}.")
}

/// `plc.refresh`: update all PLC symbols to the PLC data (one undo step).
pub fn refresh(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    // schematic with card pages: channel rows and boxes with an old text on the page show the `Sym` record again
    if let Some(d) = crate::plant::plc::derived(w, &plc_catalog()) {
        w.doc.checkpoint();
        let refs = crate::plant::plcnatdraw::sync_slot_refs(w);
        if d.mismatches.is_empty() && refs == 0 {
            w.doc.drop_checkpoint();
            return out(w, true, "SPS aktuell.", vec![]);
        }
        let n: usize = w.doc.session.as_mut().map(|s| d.mismatches.iter().map(|m| s.plc_show_sym_texts(m.sym)).sum()).unwrap_or(0);
        w.doc.touch_all();
        // Only displays brought up to the data: what becomes visible (e.g. a double data point that an
        // old page text hid) is a finding, not a result of a change. The channel text repair must not
        // renumber it.
        w.follow_reset();
        let msg = match (n, refs) {
            (n, 0) => format!("{n} Texte nachgeführt."),
            (0, r) => format!("{r} Kartenverweise nachgeführt."),
            (n, r) => format!("{n} Texte und {r} Kartenverweise nachgeführt."),
        };
        return out(w, true, msg, vec![]);
    }
    w.doc.checkpoint();
    w.doc.mark_side();
    let mut took = adopt(w);
    // a PLC without symbol, cards and assignment: nothing is lost, it only confuses
    if let Some(kp) = w.doc.kp.as_mut() {
        let empty: Vec<String> =
            kp.plc.stations.iter().filter(|s| s.sym.is_none() && s.modules.is_empty() && s.uses.is_empty() && s.holders.is_empty()).map(|s| format!("{} {} entfernt", s.tag, s.head)).collect();
        if !empty.is_empty() {
            kp.plc.stations.retain(|s| !(s.sym.is_none() && s.modules.is_empty() && s.uses.is_empty() && s.holders.is_empty()));
            let _ = crate::plant::io::save_kp(w);
            took.extend(empty);
        }
    }
    let n = sync(w) + took.len();
    // say what does not work: cards without a PLC
    let open: Vec<String> = loose(w).into_iter().filter(|b| b.card).map(|b| format!("{} {}: {}", b.tag, b.typ, b.why)).collect();
    let open = if open.is_empty() { String::new() } else { format!(" Nicht gesteckt: {}.", open.join(", ")) };
    if n == 0 {
        w.doc.drop_checkpoint();
        return out(w, true, format!("SPS-Symbole sind aktuell.{open}"), vec![]);
    }
    let mut msg = format!("SPS-Symbole nachgeführt ({n} Änderungen).{open}");
    if !took.is_empty() {
        msg = format!("{}. {msg}", took.join(", "));
    }
    out(w, true, msg, vec![])
}

/// After placing a PLC symbol from the library: adopt and update. A message if something was adopted.
pub(crate) fn adopt_placed(w: &mut Workspace) -> Option<String> {
    let took = adopt(w);
    if took.is_empty() {
        return None;
    }
    sync(w);
    Some(format!("{} gesetzt.", took.join(", ")))
}

/// Loads principle pages (by title or choice) so that [`on_principle`] sees them. Loads each only once.
pub fn load_principle(w: &mut Workspace) {
    let Some(s) = w.doc.session.as_mut() else { return };
    let want: Vec<i64> = s.page_list().iter().map(|p| p.0).filter(|n| s.doc(*n).is_none() && s.is_principle_sheet(*n)).collect();
    for n in want {
        let _ = s.ensure_loaded(n);
    }
}

/// `plc.select`: select a channel box (`sym=…`) and jump to it.
pub fn select(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let Some(sym) = get(&args, &["sym"]).and_then(|s| s.parse::<kxmodel::PlacementId>().ok()) else { return out(w, false, "sym fehlt.", vec![]) };
    let Some(d) = drawn(w).into_iter().find(|d| d.sym == sym) else { return out(w, false, "Symbol nicht gefunden.", vec![]) };
    let _ = w.doc.session.as_mut().map(|s| s.ensure_loaded(d.page));
    let Some(m) = w.doc.session.as_ref().and_then(|s| s.model(d.page)) else { return out(w, false, "Symbol nicht gefunden.", vec![]) };
    let sel: Vec<ElementId> = match m.placement(sym) {
        Some(dev) => dev.members.clone(),
        None => m.texts_of(sym).map(|t| t.id).collect(),
    };
    if sel.is_empty() {
        return out(w, false, "Symbol nicht gefunden.", vec![]);
    }
    let items = w.doc.page_items(d.page);
    let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for it in items.iter().filter(|it| it.obj.is_some_and(|o| sel.contains(&o))) {
        if let kxewf::draw::Prim::Path { pts, .. } = &it.prim {
            for p in pts {
                bb = [bb[0].min(p[0]), bb[1].min(p[1]), bb[2].max(p[0]), bb[3].max(p[1])];
            }
        }
    }
    w.select_ids(d.page, sel.clone());
    let focus = (bb[0] < bb[2]).then(|| [(bb[0] + bb[2]) / 2.0, (bb[1] + bb[3]) / 2.0]);
    w.view.go_to(crate::draw::xlink::Goto { page: d.page, selection: sel, focus, flash: focus.map(|_| bb), scroll: true, ..Default::default() });
    out(w, true, format!("/{}", d.lage), vec![])
}

/// Adopts drawn PLC and card symbols without data (`kxplant::plc::follow::adopt`) and writes their tags. Returns the
/// adopted ones. Without an undo step of its own.
pub(crate) fn adopt(w: &mut Workspace) -> Vec<String> {
    if drawn(w).iter().all(|d| d.role == PlcRole::Channel) {
        return Vec::new();
    }
    if w.doc.kp.is_none() && !crate::plant::io::ensure_kp(w) {
        return Vec::new();
    }
    bind_identity(w);
    let (Some(s), Some(kp)) = (w.doc.session.as_ref(), w.doc.kp.as_ref()) else { return Vec::new() };
    let a = pf::adopt(s, &kp.plc, &plc_catalog(), &symbol_types());
    if a.took.is_empty() {
        return a.took;
    }
    set_plc(w, a.proj);
    for (page, sym, tag) in a.retag {
        let _ = w.doc.session.as_mut().map(|s| s.ensure_loaded(page));
        let (f, _) = parts(w, page, sym);
        put(w, page, f.get(&Field::Tag).copied(), &tag);
    }
    a.took
}
