//! PLC in the schematic, drawn in EWF's own representation (`super::plcnatdraw`): the commands that hang PLC symbols
//! on the pointer, select and refresh them, and keep the library "Firma SPS" up to date.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::plc::{derived, plc_catalog, slot_arg, station_id};
use crate::plant::plcnatdraw as nat;
use crate::workspace::Workspace;
use kxmodel::ElementId;
use kxplant::plc::plug::PlcBind;
use kxplant::plc::view::PlcSelection;
use kxsdk::library::plc as ps;

/// On opening a project (app): bring the library "Firma SPS" up to date. Errors stay silent (the PLC commands report
/// them then).
pub fn ensure_symbols_now(w: &mut Workspace) {
    if w.doc.is_open() {
        let _ = ensure_symbols(w);
    }
}

/// On opening: the library is up to date and boxes of an earlier library are the I/O box.
pub fn on_open(w: &mut Workspace) {
    ensure_symbols_now(w);
    let n = nat::convert_old_boxes(w);
    if n > 0 {
        w.set_message(format!("{n} SPS-Boxen auf die SPS-E/A-Box umgestellt (gespiegelt, Drähte und Verweise bleiben)."));
    }
}

/// Creates or renews the library "Firma SPS" and reloads the symbols if needed.
pub(crate) fn ensure_symbols(w: &mut Workspace) -> Result<(), String> {
    let cat = plc_catalog();
    let (_, written) = ps::ensure_library(&crate::base::settings::company_dir(), &cat).map_err(|e| format!("SPS-Symbole konnten nicht angelegt werden: {e}"))?;
    if written || w.doc.book.find(ps::BOX_ONE).is_none() {
        w.doc.reload_libraries(&crate::base::symbols::library_paths());
    }
    Ok(())
}

/// After saving: if it renumbered the symbols, the jumpers and settings kept in the project file point to their
/// symbol again.
pub(crate) fn follow_renumbering(w: &mut Workspace) {
    let Some(map) = w.doc.session.as_mut().and_then(|s| s.sym_renumbered.take()) else { return };
    let Some(kp) = w.doc.kp.as_mut() else { return };
    if kxplant::plc::follow::renumber(&mut kp.plc, &map) {
        let _ = crate::plant::io::save_kp(w);
    }
}

/// `plc.card`: an I/O card gets its card page, a CPU or holder hangs on the pointer.
pub fn card(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    nat::card_or_cpu(w, arg)
}

/// `plc.sheet`: card page of a card (`typ=…`, `station=…`, `steckplatz=…`).
pub fn sheet(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    nat::card_sheet(w, arg)
}

/// The selected PLC box with the channels it can show.
pub fn selection(w: &Workspace) -> Option<PlcSelection> {
    nat::selection(w)
}

/// `plc.link`: link the selected box with a channel (`station=1;steckplatz=5;kanal=AI0`).
pub fn link(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    nat::link(w, arg)
}

/// `plc.unlink`: unlink the selected box or channel row from its channel.
pub fn unlink_selected(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    nat::unlink(w)
}

/// Double click: if a box is under the pointer it is selected and `true` returned (the UI then opens the channel
/// choice).
pub(crate) fn pick_box_at(w: &mut Workspace, ev: &crate::draw::tools::InputEv) -> bool {
    let items = w.doc.page_items(ev.page);
    let found = {
        let Some(m) = w.doc.model(ev.page) else { return false };
        let devs = w.doc.devices();
        let as_box = |o: ElementId| {
            let d = m.device_of(o)?;
            kxplant::plc::draw::is_linked_box(devs.placement(d.placement?)?).then(|| d.members.clone())
        };
        // on a line or text of the box, else anywhere in its frame (one clicks into the middle)
        let inside = || {
            items.iter().find_map(|it| match (&it.prim, it.obj) {
                (kxewf::draw::Prim::Path { pts, closed: true, .. }, Some(o)) if pts.len() >= 3 => {
                    let (x0, x1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
                    let (y0, y1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
                    let on = (x0..=x1).contains(&ev.x) && (y0..=y1).contains(&ev.y);
                    (on && m.device_of(o).is_some_and(|d| d.symbol == o)).then_some(o)
                }
                _ => None,
            })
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

/// `plc.place`: from the PLC tab. `station=…;steckplatz=…;kanal=…` hangs a box for that channel on the pointer (the
/// click places and links it); a card or station jumps to where it is drawn, or draws it.
pub fn place(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if let Err(e) = ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let cat = plc_catalog();
    let Some(d) = derived(w, &cat) else { return out(w, false, "Kein Schema geöffnet.", vec![]) };
    let station = match station_id(&d.proj, &args) {
        Ok(s) => s,
        Err(e) => return out(w, false, e, vec![]),
    };
    let slot = match slot_arg(&args, &["steckplatz", "slot"]) {
        Ok(s) => s,
        Err(e) => return out(w, false, e, vec![]),
    };
    let channel = get(&args, &["kanal", "channel"]).map(str::trim).filter(|c| !c.is_empty()).map(str::to_ascii_uppercase);
    let st = d.proj.station(station).cloned().unwrap_or_default();
    match (slot, channel) {
        (Some(slot), Some(ch)) => {
            let key = (station, slot, ch.clone());
            let Some(&row) = d.rows.get(&key) else { return out(w, false, format!("{} hat keine Kanalzeile {ch}: zuerst das Kartenblatt zeichnen.", st.module_tag(slot)), vec![]) };
            if let Some(at) = d.boxes.get(&key) {
                return out(w, false, format!("{ch} ist schon gezeichnet (/{at})."), vec![]);
            }
            let pins = w.doc.devices().placement(row).map(|r| r.pins.len()).unwrap_or(1);
            let mut o = crate::commands::exec_arg(w, "tool.place", Some(ps::box_for(pins)));
            if o.ok {
                w.tool.bind_plc(PlcBind { station, slot, channel: ch.clone() });
                o.message = format!("{} {ch} am Zeiger: Klick ins Blatt setzt die Box, Esc bricht ab.", st.module_tag(slot));
            }
            o
        }
        (Some(slot), None) => match st.modules.iter().find(|m| m.slot == slot).and_then(|m| m.sym) {
            Some(sym) => go_to(w, sym),
            None => out(w, false, format!("In Steckplatz {slot} steckt keine Karte."), vec![]),
        },
        (None, _) => match st.sym {
            Some(sym) => go_to(w, sym),
            None => out(w, false, "Die Station hat noch keine CPU im Schema: CPU aus dem Katalog setzen.", vec![]),
        },
    }
}

/// After the click of [`place`]: the new box is linked with its channel row. Returns the message.
pub(crate) fn box_placed(w: &mut Workspace, page: i64, range: &[ElementId], b: &PlcBind) -> String {
    let cat = plc_catalog();
    let (slot, ch) = (b.slot, b.channel.clone());
    let Some(d) = derived(w, &cat) else { return String::new() };
    let Some(&row) = d.rows.get(&(b.station, slot, ch.clone())) else { return format!("Kanalzeile {ch} gibt es nicht mehr.") };
    let Some(bx) = w.doc.model(page).and_then(|m| m.placement_of(range.iter().copied())) else { return String::new() };
    let plan = crate::plant::plc::plan(w, &d, None, &[]);
    // the click's own step is open: the link belongs to it
    let r = crate::plant::plc::run_nested(w, page, &plan, &[], |s, _| kxplant::plc::draw::relink(s, bx, Some(row), None));
    match r {
        Ok(_) => format!("Box mit {} {ch} verknüpft.", d.proj.station(b.station).map(|st| st.module_tag(slot)).unwrap_or_default()),
        Err(e) => format!("Box nicht verknüpft: {e}"),
    }
}

/// The click of [`place`] on a store that places through operations: `place` puts the box, which is linked with its
/// channel row in the same step. Gives the new elements and what to say.
pub(crate) fn place_box(
    w: &mut Workspace,
    page: i64,
    b: &PlcBind,
    place: impl FnOnce(&mut dyn kxmodel::edit::Schematic) -> Result<Vec<ElementId>, kxmodel::edit::EditError>,
) -> Result<(Vec<ElementId>, Option<String>), String> {
    let cat = plc_catalog();
    let d = derived(w, &cat).ok_or("Kein Schema geöffnet.")?;
    let row = d.rows.get(&(b.station, b.slot, b.channel.clone())).copied().ok_or_else(|| format!("Kanalzeile {} gibt es nicht mehr.", b.channel))?;
    let plan = crate::plant::plc::plan(w, &d, None, &[]);
    let ids = crate::plant::plc::run(w, page, &plan, &[], |s, _| {
        let ids = place(s).map_err(|e| e.to_string())?;
        let sheet = s.open_sheet(page).ok_or("Blatt nicht geladen.")?;
        let bx = s.sheet(sheet).and_then(|m| m.placement_of(ids.iter().copied())).ok_or("Box nicht gesetzt.")?;
        kxplant::plc::draw::relink(s, bx, Some(row), None)?;
        Ok(ids)
    })?;
    let tag = d.proj.station(b.station).map(|st| st.module_tag(b.slot)).unwrap_or_default();
    Ok((ids, Some(format!("Box mit {tag} {} verknüpft.", b.channel))))
}

/// Selects a placed symbol and jumps to it.
fn go_to(w: &mut Workspace, sym: kxmodel::PlacementId) -> CommandOut {
    let Some(page) = w.doc.devices().placement(sym).map(|p| p.page) else { return out(w, false, "Symbol nicht gefunden.", vec![]) };
    let _ = w.doc.session.as_mut().map(|s| s.ensure_loaded(page));
    let Some(m) = w.doc.model(page) else { return out(w, false, "Symbol nicht gefunden.", vec![]) };
    let Some(dev) = m.placement(sym) else { return out(w, false, "Symbol nicht gefunden.", vec![]) };
    let sel = dev.members.clone();
    let bb = sel.iter().filter_map(|i| m.extent(*i)).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, e| [a[0].min(e[0]), a[1].min(e[1]), a[2].max(e[2]), a[3].max(e[3])]);
    let lage = w.doc.devices().placement(sym).map(|p| p.location.clone()).unwrap_or_default();
    w.select_ids(page, sel.clone());
    let focus = (bb[0] < bb[2]).then(|| [(bb[0] + bb[2]) / 2.0, (bb[1] + bb[3]) / 2.0]);
    w.view.go_to(crate::draw::xlink::Goto { page, selection: sel, focus, flash: focus.map(|_| bb), scroll: true, ..Default::default() });
    out(w, true, format!("/{lage}"), vec![])
}

/// `plc.select`: select a PLC symbol (`sym=…`) and jump to it.
pub fn select(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let Some(sym) = get(&args, &["sym"]).and_then(|s| s.parse::<kxmodel::PlacementId>().ok()) else { return out(w, false, "sym fehlt.", vec![]) };
    go_to(w, sym)
}

/// `plc.refresh`: channel rows and boxes with an old text on the page show their `Sym` record again, card
/// references in the CPU slots follow. One undo step.
pub fn refresh(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let cat = plc_catalog();
    let Some(d) = derived(w, &cat) else { return out(w, false, "Kein Schema geöffnet.", vec![]) };
    let slot_ref = w.doc.book.find(ps::SLOT_REF).map(|e| e.path.clone()).and_then(|p| w.doc.book.symbol(&p));
    let plan = crate::plant::plc::plan(w, &d, None, &[]);
    let page = w.doc.page_nums().first().copied().unwrap_or(1);
    let done = crate::plant::plc::run(w, page, &plan, &[], |s, plan| {
        let now = plan.derive(s);
        let refs = kxplant::plc::ewf::sync_slot_refs(s, &plan.cat, &now, slot_ref.as_deref());
        // nothing to follow: the step goes again
        if refs == 0 && plan.stale.is_empty() {
            return Err(NOTHING.to_string());
        }
        Ok(refs)
    });
    let refs = match done {
        Ok(r) => r,
        Err(e) if e == NOTHING => return out(w, true, "SPS aktuell.", vec![]),
        Err(e) => return out(w, false, e, vec![]),
    };
    let n = plan.shown.get();
    let msg = match (n, refs) {
        (n, 0) => format!("{n} Texte nachgeführt."),
        (0, r) => format!("{r} Kartenverweise nachgeführt."),
        (n, r) => format!("{n} Texte und {r} Kartenverweise nachgeführt."),
    };
    out(w, true, msg, vec![])
}

/// What a step answers when it found nothing to do.
const NOTHING: &str = "nichts zu tun";

/// Loads principle pages (by title or choice) so that the principle follow-up sees them. Loads each only once.
pub fn load_principle(w: &mut Workspace) {
    let Some(s) = w.doc.session.as_mut() else { return };
    let want: Vec<i64> = s.page_list().iter().map(|p| p.0).filter(|n| s.doc(*n).is_none() && s.is_principle_sheet(*n)).collect();
    for n in want {
        let _ = s.ensure_loaded(n);
    }
}
