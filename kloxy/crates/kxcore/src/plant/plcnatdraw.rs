//! The PLC commands that draw (`kxplant::plc::draw`): card page, linking a box with a channel, data changes written
//! into the drawing. The PLC data follows the drawing (`kxplant::plc::native::derive`).

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::plc::{derived, plc_catalog, slot_arg};
use crate::workspace::Workspace;
use kxplant::plc::draw;
use kxplant::plc::ewf as ew;
use kxplant::plc::native::Derived;
use kxplant::plc::view::PlcSelection;
use kxplc::{Catalog, ModuleKind};
use kxsdk::library::plc as ps;

/// Whether `sym` is a box (`LAbb_*`).
pub fn is_box(w: &Workspace, sym: kxmodel::PlacementId) -> bool {
    w.doc.session.as_ref().and_then(|s| s.devices().placement(sym).map(draw::is_linked_box)).unwrap_or(false)
}

/// Selected box or channel row: (page, symbol). Also channel rows in locked groups.
fn selected(w: &Workspace) -> Option<(i64, kxmodel::PlacementId)> {
    let s = w.doc.session.as_ref()?;
    let m = s.model(w.view.sel_page())?;
    let sym = m.group_of(*w.view.selection().first()?)?.placement?;
    let devs = s.devices();
    let p = devs.placement(sym)?;
    (draw::is_linked_box(p) || draw::is_row(p)).then_some((w.view.sel_page(), sym))
}

/// The selected box: (page, symbol).
pub fn selected_box(w: &Workspace) -> Option<(i64, kxmodel::PlacementId)> {
    selected(w).filter(|(_, s)| is_box(w, *s))
}

/// Station from `station=1`, `station=AS1` or the tag; without a value the only one (or AS1 if there is none yet).
fn station_arg(d: Option<&Derived>, args: &[(String, String)]) -> Result<u32, String> {
    draw::station_of(d, get(args, &["station", "as"]))
}

// ------------------------------------------------------------------ Card page

/// Place a card: new card page with card body and all channel rows (`typ=PCD2.E110`, optionally `station=AS1`,
/// `steckplatz=6`, `blatt=…`, `titel=…`, `formular=…`). Without a slot the next free one of the station. One
/// undo step.
pub fn card_sheet(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if let Err(e) = crate::plant::plcdraw::ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let cat = plc_catalog();
    let Some(typ) = get(&args, &["typ", "modul", "karte"]).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string) else {
        return out(w, false, "Karte angeben (typ=PCD2.E110).", vec![]);
    };
    let Some(m) = cat.get(&typ).cloned() else { return out(w, false, format!("{typ} ist im Katalog nicht bekannt."), vec![]) };
    if matches!(m.kind, ModuleKind::Cpu | ModuleKind::Holder | ModuleKind::Rio) || m.channels.is_empty() {
        return out(w, false, format!("{} hat keine Kanäle: nur E/A-Karten bekommen ein Kartenblatt.", m.typ), vec![]);
    }
    let d = derived(w, &cat);
    let station = match station_arg(d.as_ref(), &args) {
        Ok(s) => s,
        Err(e) => return out(w, false, e, vec![]),
    };
    let slot = match slot_arg(&args, &["steckplatz", "slot", "platz"]) {
        Ok(Some(s)) => s,
        Ok(None) => draw::next_slot(&cat, d.as_ref(), station),
        Err(e) => return out(w, false, e, vec![]),
    };
    if let Some(at) = d.as_ref().and_then(|d| d.cards.get(&(station, slot))) {
        return out(w, false, format!("Steckplatz {slot} von AS{station} ist belegt (Kartenblatt /{at})."), vec![]);
    }
    let dir = crate::base::settings::company_dir();
    let Some(card_id) = ps::native_id(&dir, &m.typ) else { return out(w, false, format!("Für {} gibt es kein Kartensymbol.", m.typ), vec![]) };
    let num = get(&args, &["blatt", "nummer"]).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or_else(|| w.doc.next_page_num());
    let title = get(&args, &["titel"]).map(str::to_string).unwrap_or_else(|| format!("SPS AS{station} Steckplatz {slot} {}", m.typ));
    let form = match get(&args, &["formular", "vorlage"]).map(str::to_string).filter(|f| !f.is_empty()).or_else(|| crate::plant::pages::forms().first().map(|f| f.path.clone())) {
        Some(f) => f,
        None => return out(w, false, "Kein Formular gefunden (Ordner „Formulare“ neben den Symbolbibliotheken).", vec![]),
    };
    if let Err(e) = w.page_new(num, &title, &form) {
        return out(w, false, e, vec![]);
    }
    w.doc.mark_side();
    let Some(file) = w.doc.book.find(&card_id).map(|e| e.path.clone()).and_then(|p| w.doc.book.symbol(&p)) else {
        return out(w, false, format!("Symbol {card_id} nicht gefunden."), vec![num]);
    };
    let breaks = w.doc.break_symbols();
    let drawn = match w.doc.session.as_mut() {
        Some(s) => draw::card_page(s, num, &file, &m, station, slot, breaks.as_ref().map(|(a, b)| (&**a, &**b))),
        None => Err("Kein Schema geöffnet.".into()),
    };
    let draw::CardPage { tag, rows, .. } = match drawn {
        Ok(c) => c,
        Err(e) => return out(w, false, e, vec![num]),
    };
    sync_slot_refs(w);
    crate::plant::plc::sync_seats(w, &cat, None);
    w.doc.touch_all();
    w.view.set_page(num);
    let shown = if tag.is_empty() { m.typ.clone() } else { format!("-{} {}", tag.trim_start_matches(['-', '=', '+']), m.typ) };
    let mut o = out(w, true, format!("Blatt {num}: Karte {shown} in AS{station} Steckplatz {slot}, {rows} Kanalzeilen."), vec![num]);
    o.changed = vec![num];
    o
}

/// `plc.card` in a schematic with card pages: I/O card = card page; CPU or holder on the pointer (device with
/// slots, `MMod_K`/`MGer_K`; the n-th CPU in the schematic is station `AS<n>`).
pub fn card_or_cpu(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let typ = get(&args, &["typ", "modul", "karte"]).map(str::trim).unwrap_or("").to_string();
    let kind = plc_catalog().get(&typ).map(|m| m.kind);
    if !matches!(kind, Some(ModuleKind::Cpu | ModuleKind::Holder)) {
        return card_sheet(w, arg);
    }
    if let Err(e) = crate::plant::plcdraw::ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let Some(id) = ps::native_id(&crate::base::settings::company_dir(), &typ) else { return out(w, false, format!("Für {typ} gibt es kein Symbol."), vec![]) };
    let mut o = crate::commands::exec_arg(w, "tool.place", Some(&id));
    if o.ok {
        o.message = format!("{typ}: Klick ins Blatt setzt das Gerät.");
    }
    o
}

// ------------------------------------------------------------------ Linking a box

/// Choice for the context menu and channel choice when a box is selected: all channels of all drawn cards.
pub fn selection(w: &Workspace) -> Option<PlcSelection> {
    let (page, sym) = selected_box(w)?;
    let cat = plc_catalog();
    let d = derived(w, &cat);
    draw::selection(&w.doc.session.as_ref()?.devices(), &cat, d.as_ref(), page, sym)
}

/// `plc.link` for a box: link with the channel row `station=1;steckplatz=5;kanal=AI0`. If the channel needs another
/// terminal count, a box of the own library is swapped for the fitting one (top/bottom stays).
pub fn link(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let Some((_, bx)) = selected_box(w) else { return out(w, false, "Erst eine SPS-Box im Blatt wählen.", vec![]) };
    let cat = plc_catalog();
    let Some(d) = derived(w, &cat) else { return out(w, false, "Im Schema ist noch keine SPS-Karte gezeichnet (Karte setzen erzeugt das Kartenblatt).", vec![]) };
    let station = match station_arg(Some(&d), &args) {
        Ok(s) => s,
        Err(e) => return out(w, false, e, vec![]),
    };
    let slot = match slot_arg(&args, &["steckplatz", "slot", "platz"]) {
        Ok(Some(s)) => s,
        Ok(None) => return out(w, false, "Steckplatz angeben (steckplatz=5).", vec![]),
        Err(e) => return out(w, false, e, vec![]),
    };
    let channel = get(&args, &["kanal", "channel"]).map(str::trim).unwrap_or("").to_ascii_uppercase();
    let Some(&row) = d.rows.get(&(station, slot, channel.clone())) else {
        return out(w, false, format!("AS{station} Steckplatz {slot} hat keine Kanalzeile {channel}."), vec![]);
    };
    if let Some(at) = d.boxes.get(&(station, slot, channel.clone())) {
        let mine = w.doc.session.as_ref().and_then(|s| s.devices().placement(bx)?.master) == Some(row);
        if mine {
            return out(w, true, format!("{channel} ist schon mit dieser Box verknüpft."), vec![]);
        }
        return out(w, false, format!("{channel} ist schon gezeichnet (/{at}). Dort lösen oder die Box dort verwenden."), vec![]);
    }
    let devs = w.doc.session.as_ref().map(|s| s.devices()).unwrap_or_default();
    let want = devs.placement(row).map(|r| r.pins.len()).unwrap_or(1);
    let swap_to = devs.placement(bx).and_then(|r| draw::swap_for(&r.symbol, want));
    let file = match swap_to {
        Some(id) => match w.doc.book.find(id).map(|e| e.path.clone()).and_then(|p| w.doc.book.symbol(&p)) {
            Some(f) => Some(f),
            None => return out(w, false, format!("Symbol {id} fehlt in den Bibliotheken."), vec![]),
        },
        None => None,
    };
    w.doc.checkpoint();
    w.doc.mark_side();
    let res = w.doc.session.as_mut().map(|s| draw::relink(s, bx, Some(row), file.as_deref())).unwrap_or(Err("Kein Schema.".into()));
    if let Err(e) = res {
        w.rollback();
        return out(w, false, e, vec![]);
    }
    w.doc.touch_all();
    w.follow_reset();
    let tag = d.proj.station(station).and_then(|st| st.modules.iter().find(|m| m.slot == slot)).map(|m| m.tag.clone()).unwrap_or_default();
    out(w, true, format!("Box verknüpft: {tag} {channel}."), vec![])
}

/// Boxes of an earlier library with the terminals at the top become the I/O box, mirrored: same look, same wires,
/// same link. Returns how many.
pub(crate) fn convert_old_boxes(w: &mut Workspace) -> usize {
    let old = w.doc.session.as_ref().map(|s| draw::old_boxes(&s.devices())).unwrap_or_default();
    let mut n = 0;
    for (bx, to, row) in old {
        let file = w.doc.book.find(to).map(|e| e.path.clone()).and_then(|p| w.doc.book.symbol(&p));
        let (Some(file), Some(s)) = (file, w.doc.session.as_mut()) else { continue };
        if draw::relink(s, bx, row, Some(&file)).is_ok() {
            n += 1;
        }
    }
    if n > 0 {
        w.doc.touch_all();
    }
    n
}

/// `plc.unlink` for a box or channel row: unlink both sides.
pub fn unlink(w: &mut Workspace) -> CommandOut {
    let Some((_, sym)) = selected(w) else { return out(w, false, "Erst eine SPS-Box oder Kanalzeile wählen.", vec![]) };
    w.doc.checkpoint();
    w.doc.mark_side();
    let n = w.doc.session.as_mut().map(|s| s.plc_unlink(sym)).unwrap_or(0);
    if n == 0 {
        w.doc.drop_checkpoint();
        return out(w, false, "Nicht verknüpft.", vec![]);
    }
    w.doc.touch_all();
    w.follow_reset();
    out(w, true, "Kanal gelöst.", vec![])
}

// ------------------------------------------------------------------ Data → drawing

/// Writes a change of the PLC data into the drawing (`kxplant::plc::ewf::apply`), then the card references.
pub fn apply(w: &mut Workspace, cat: &Catalog, d: &Derived, after: &kxplc::PlcProject) -> Result<usize, String> {
    let Some(s) = w.doc.session.as_mut() else { return Err("Kein Schema geöffnet.".into()) };
    let n = ew::apply(s, cat, d, after)?;
    sync_slot_refs(w);
    Ok(n)
}

/// Extends the selection by the channel rows of selected card bodies (`kxplant::plc::ewf::with_rows`).
pub fn with_rows(w: &Workspace, page: i64, sel: Vec<kxmodel::ElementId>) -> Vec<kxmodel::ElementId> {
    match w.doc.session.as_ref() {
        Some(s) => ew::with_rows(s, page, sel),
        None => sel,
    }
}

/// Places the card references into the slots of the drawn CPUs (`kxplant::plc::ewf::sync_slot_refs`).
pub fn sync_slot_refs(w: &mut Workspace) -> usize {
    let cat = plc_catalog();
    let Some(d) = derived(w, &cat) else { return 0 };
    let file = w.doc.book.find(ps::SLOT_REF).map(|e| e.path.clone()).and_then(|p| w.doc.book.symbol(&p));
    let Some(s) = w.doc.session.as_mut() else { return 0 };
    ew::sync_slot_refs(s, &cat, &d, file.as_deref())
}
