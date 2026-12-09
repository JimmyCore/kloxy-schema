//! Right click: plugging a card into a station slot, unlinking a channel box.

use super::*;

/// A PLC the selected card would go into: slot (with module holder), else why not.
pub(crate) struct PlugTarget {
    pub station: u32,
    pub label: String,
    pub slot: Option<u16>,
    pub holder: Option<String>,
    pub why: &'static str,
}

/// Type of the card of a card symbol.
pub(super) fn card_type(w: &Workspace, sym: kxmodel::PlacementId) -> Option<ModuleType> {
    let sign = w.doc.session.as_ref()?.devices().placement(sym)?.symbol.clone();
    let t = symbol_types().get(&sign).cloned()?;
    plc_catalog().get(&t).cloned()
}

pub(crate) fn plug_targets(w: &Workspace, sym: kxmodel::PlacementId) -> Vec<PlugTarget> {
    let cat = plc_catalog();
    let Some(m) = card_type(w, sym) else { return vec![] };
    let proj = w.doc.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    proj.stations
        .iter()
        .filter(|st| !layout(&cat, st).rio)
        .map(|st| {
            let label = format!("{} {}", st.tag, st.head);
            if !takes(st, &m) {
                return PlugTarget { station: st.id, label, slot: None, holder: None, why: "passt nicht" };
            }
            let mut p = proj.clone();
            match plug_auto(&cat, &mut p, st.id, &m.typ) {
                Ok((slot, holder)) => PlugTarget { station: st.id, label, slot: Some(slot), holder, why: "" },
                Err(_) => PlugTarget { station: st.id, label, slot: None, holder: None, why: "voll" },
            }
        })
        .collect()
}

/// Free slots a plugged card can move to.
pub(crate) fn free_slots(w: &Workspace, station: u32, slot: u16) -> Vec<u16> {
    let cat = plc_catalog();
    let proj = w.doc.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let Some(st) = proj.station(station) else { return vec![] };
    let Some(typ) = st.module_at(slot).map(|p| p.typ.clone()) else { return vec![] };
    layout(&cat, st)
        .slots
        .iter()
        .map(|s| s.slot)
        .filter(|s| *s != slot && st.module_at(*s).is_none())
        .filter(|s| {
            let mut p = proj.clone();
            p.station_mut(station).expect("Station da").modules.retain(|x| x.slot != slot);
            plug(&cat, &mut p, station, &typ, Some(*s), "", false).is_ok()
        })
        .collect()
}

/// `plc.plug`: plug the selected card overview into a PLC (`station=…`, optionally `steckplatz=…`). The symbol
/// stays the card; its tag rules.
pub fn plug_selected(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let cat = plc_catalog();
    let Some((page, sym)) = selected_sym(w) else { return out(w, false, "Keine Karte gewählt.", vec![]) };
    let Some(d) = drawn(w).into_iter().find(|d| d.sym == sym && d.role == PlcRole::Card) else { return out(w, false, "Keine Karte gewählt.", vec![]) };
    let Some(m) = card_type(w, sym) else { return out(w, false, "Kartentyp unbekannt.", vec![]) };
    let mut proj = w.doc.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    // already plugged (other PLC): take it out, settings and assignment move along
    let mut moved: Option<(kxplc::project::Placed, Vec<kxplc::project::ChannelUse>)> = None;
    for st in proj.stations.iter_mut() {
        if let Some(i) = st.modules.iter().position(|p| p.sym == Some(sym)) {
            let p = st.modules.remove(i);
            let uses: Vec<_> = st.uses.iter().filter(|u| u.slot == p.slot).cloned().collect();
            st.uses.retain(|u| u.slot != p.slot);
            moved = Some((p, uses));
        }
    }
    let id = match station_id(&proj, &args) {
        Ok(id) => id,
        Err(e) => return out(w, false, e, vec![]),
    };
    let slot = match slot_arg(&args, &["steckplatz", "slot"]) {
        Ok(s) => s,
        Err(e) => return out(w, false, e, vec![]),
    };
    if !proj.station(id).is_some_and(|st| takes(st, &m)) {
        return out(w, false, format!("{} passt nicht in diese SPS.", m.typ), vec![]);
    }
    let r = match slot {
        Some(s) => plug(&cat, &mut proj, id, &m.typ, Some(s), "", false).map(|(s, _)| s),
        None => plug_auto(&cat, &mut proj, id, &m.typ).map(|(s, _)| s),
    };
    let slot = match r {
        Ok(s) => s,
        Err(e) => return out(w, false, e, vec![]),
    };
    if !crate::plant::io::ensure_kp(w) {
        return out(w, false, "Keine Projektdatei.", vec![]);
    }
    w.doc.checkpoint();
    w.doc.mark_side();
    let st = proj.station_mut(id).expect("eben gesteckt");
    if let Some(p) = st.module_at_mut(slot) {
        p.sym = Some(sym);
        if !d.txt.is_empty() {
            p.tag = format!("-{}", d.txt);
        }
        if let Some((old, _)) = &moved {
            p.config = old.config.clone();
            p.settings = old.settings.clone();
        }
    }
    if let Some((_, uses)) = moved {
        st.uses.extend(uses.into_iter().map(|mut u| {
            u.slot = slot;
            u
        }));
    }
    let tag = st.module_tag(slot);
    let stag = st.tag.clone();
    w.doc.kp.as_mut().expect("ensure_kp").plc = proj;
    let _ = crate::plant::io::save_kp(w);
    if d.txt.is_empty() {
        let (f, _) = parts(w, page, sym);
        put(w, page, f.get(&Field::Tag).copied(), &full_tag(&d.anl, &d.ort, &plain_tag(&tag)));
    }
    sync(w);
    crate::plant::io::invalidate(w);
    out(w, true, format!("{tag} {} in {stag} Steckplatz {slot}.", m.typ), vec![page])
}

/// `plc.unlink`: unlink the selected channel box from its channel (tag, channel and texts empty).
pub fn unlink_selected(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    if crate::plant::plcnatdraw::is_native(w) && w.doc.session.as_ref().is_some() {
        let o = crate::plant::plcnatdraw::unlink(w);
        if o.ok || crate::plant::plcnatdraw::selected_box(w).is_some() {
            return o;
        }
    }
    let Some((page, sym)) = selected_sym(w) else { return out(w, false, "Keine Kanal-Box gewählt.", vec![]) };
    if !drawn(w).iter().any(|d| d.sym == sym && d.role == PlcRole::Channel) {
        return out(w, false, "Keine Kanal-Box gewählt.", vec![]);
    }
    w.doc.checkpoint();
    let (f, _) = parts(w, page, sym);
    let mut n = 0;
    for k in [Field::Desc, Field::Text(1), Field::Text(2), Field::Text(3), Field::Text(4), Field::Tag] {
        n += put(w, page, f.get(&k).copied(), "") as usize;
    }
    if n == 0 {
        w.doc.drop_checkpoint();
        return out(w, true, "Die Box hat keinen Kanal.", vec![]);
    }
    if let Some(s) = w.doc.session.as_mut() {
        let _ = s.refresh_contact_mirror();
    }
    w.doc.touch_all();
    out(w, true, "Kanal gelöst.", vec![page])
}
