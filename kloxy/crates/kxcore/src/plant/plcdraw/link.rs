//! Linking channel boxes and the PLC selection.

use super::*;

pub(super) fn selected_sym(w: &Workspace) -> Option<(i64, kxmodel::PlacementId)> {
    let m = w.doc.session.as_ref()?.model(w.view.sel_page())?;
    let sym = m.device_of(*w.view.selection().first()?)?.placement?;
    Some((w.view.sel_page(), sym))
}

/// Box of an EWF channel row (`LAbb_*`): linked representation of a reference or channel.
pub(crate) fn native_box(p: &kxmodel::PlacementInfo) -> bool {
    p.role == kxmodel::Role::Linked && matches!(p.class, kxmodel::Class::PlcChannel | kxmodel::Class::Break)
}

/// Double click: if a channel box is under the pointer it is selected and `true` returned (the UI
/// then opens the channel choice).
pub(crate) fn pick_box_at(w: &mut Workspace, ev: &crate::draw::tools::InputEv) -> bool {
    let items = w.doc.page_items(ev.page);
    let found = {
        let Some(s) = w.doc.session.as_ref() else { return false };
        let Some(m) = s.model(ev.page) else { return false };
        let devs = s.devices();
        // on a line or text of the box, else anywhere in its frame (one clicks into the middle)
        let inside = || {
            items.iter().find_map(|it| match (&it.prim, it.obj) {
                (kxewf::draw::Prim::Path { pts, closed: true, .. }, Some(o)) if pts.len() >= 3 => {
                    let (x0, x1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
                    let (y0, y1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
                    let on = (x0..=x1).contains(&ev.x) && (y0..=y1).contains(&ev.y);
                    let plc = m
                        .device_of(o)
                        .filter(|d| d.symbol == o)
                        .and_then(|d| d.placement)
                        .and_then(|sym| devs.placement(sym))
                        .is_some_and(|p| (ps::role_of(&p.symbol) == Some(PlcRole::Channel) && ps::is_plc_symbol(&p.symbol)) || native_box(p));
                    (on && plc).then_some(o)
                }
                _ => None,
            })
        };
        let as_box = |o: ElementId| {
            let d = m.device_of(o)?;
            let p = devs.placement(d.placement?)?;
            let sign = p.symbol.as_str();
            let native = native_box(p);
            ((ps::is_plc_symbol(sign) && ps::role_of(sign) == Some(PlcRole::Channel)) || native).then(|| d.members.clone())
        };
        crate::base::geometry::hit(&items, [ev.x, ev.y], ev.tol * 1.5, |o| m.has(o)).and_then(as_box).or_else(|| inside().and_then(as_box))
    };
    match found {
        Some(ids) => {
            w.select_ids(ev.page, ids);
            true
        }
        None => false,
    }
}

/// The selected PLC symbol: a channel row box of the EWF representation or a drawn PLC symbol.
pub fn selection(w: &Workspace) -> Option<PlcSelection> {
    if crate::plant::plcnatdraw::selected_box(w).is_some() {
        return crate::plant::plcnatdraw::selection(w);
    }
    let (page, sym) = selected_sym(w)?;
    let proj = w.doc.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    pv::symbol_selection(w.doc.session.as_ref()?, &plc_catalog(), &proj, page, sym)
}

/// `plc.link`: link the selected PLC symbol with station, card or channel (`station=-A1;steckplatz=0;kanal=E3`).
/// If the shape of the box does not fit the channel (two pins needed, relay), it is swapped.
pub fn link(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if crate::plant::plcnatdraw::selected_box(w).is_some() {
        return crate::plant::plcnatdraw::link(w, arg);
    }
    let Some(sel) = selection(w) else { return out(w, false, "Erst ein SPS-Symbol im Blatt wählen (Kanal-Box, Kartenübersicht oder Station).", vec![]) };
    let cat = plc_catalog();
    let proj = w.doc.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let b = match bind_args(&proj, &cat, &args) {
        Ok(b) => b,
        Err(e) => return out(w, false, e, vec![]),
    };
    let want = matches!((sel.role.as_str(), &b.slot, &b.channel), ("kanal", Some(_), Some(_)) | ("karte", Some(_), None) | ("station", None, None));
    if !want {
        return out(
            w,
            false,
            match sel.role.as_str() {
                "kanal" => "Eine Kanal-Box braucht Steckplatz und Kanal.",
                "karte" => "Eine Kartenübersicht braucht den Steckplatz (ohne Kanal).",
                _ => "Ein Stationssymbol braucht nur die Station.",
            },
            vec![],
        );
    }
    let st = proj.station(b.station).expect("bind_args prüft").clone();
    if let Some(l) = already(w, &st, &b, selected_sym(w).map(|x| x.1)) {
        return out(w, false, already_msg(&st, &b, &l), vec![]);
    }
    let (sym_id, _) = match symbol_for(&crate::base::settings::company_dir(), &cat, &st, &b) {
        Ok(x) => x,
        Err(e) => return out(w, false, e, vec![]),
    };
    let sign = selected_sym(w).and_then(|(_, s)| Some(w.doc.session.as_ref()?.devices().placement(s)?.symbol.clone())).unwrap_or_default();
    // the direction must fit (DI box only on inputs, DO box only on outputs); the shape is swapped
    if let (Some(slot), Some(c)) = (b.slot, &b.channel) {
        let kind = kxplc::assign::module_type(&cat, &st, &layout(&cat, &st), slot).and_then(|m| m.channel(c)).map(|ch| ch.kind);
        if let Some(k) = kind {
            if !ps::box_fits(sign.trim(), k) {
                let name = w.doc.book.find(sign.trim()).map(|e| e.name.clone()).unwrap_or_else(|| sign.trim().to_string());
                return out(w, false, format!("{name}-Box passt nicht auf {c} ({}).", k.code()), vec![]);
            }
        }
    }
    w.doc.checkpoint();
    w.doc.mark_side();
    // wrong shape (or another card): swap the symbol, the location stays
    if sign.trim() != sym_id {
        let o = crate::draw::insert::swap(w, Some(&sym_id));
        if !o.ok {
            w.rollback();
            return out(w, false, format!("Symbol konnte nicht getauscht werden: {}", o.message), vec![]);
        }
        // the swap is a step of its own: fold it into this one (one undo step for linking)
        w.doc.fold_last_step();
    }
    let Some((page, sym)) = selected_sym(w) else {
        w.rollback();
        return out(w, false, "Auswahl ist verloren gegangen.", vec![]);
    };
    let range = w.doc.session.as_ref().and_then(|s| s.model(page)).and_then(|m| m.placement(sym).map(|d| d.members.clone()));
    let Some(range) = range else {
        w.rollback();
        return out(w, false, "Symbol nicht gefunden.", vec![]);
    };
    let msg = apply_bind(w, page, &range, &b);
    out(w, true, msg.replace(" gesetzt", " verknüpft"), vec![page])
}
