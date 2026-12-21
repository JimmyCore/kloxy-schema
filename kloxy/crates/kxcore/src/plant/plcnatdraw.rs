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
use kxplc::ModuleKind;
use kxsdk::api::library::plc as ps;

/// Whether `sym` is a box (`LAbb_*`).
pub fn is_box(w: &Workspace, sym: kxmodel::PlacementId) -> bool {
    w.doc.devices().placement(sym).map(draw::is_linked_box).unwrap_or(false)
}

/// Selected box or channel row: (page, symbol). Also channel rows in locked groups.
fn selected(w: &Workspace) -> Option<(i64, kxmodel::PlacementId)> {
    let m = w.doc.model(w.view.sel_page())?;
    let sym = m.group_of(*w.view.selection().first()?)?.placement?;
    let devs = w.doc.devices();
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
    let form =
        match get(&args, &["formular", "vorlage"]).map(str::to_string).filter(|f| !f.is_empty()).or_else(|| w.doc.form_for(kxmodel::form::SheetType::PlcOverview).map(|f| f.display().to_string())) {
            Some(f) => f,
            None => return out(w, false, "Kein Formular gefunden (Ordner „Formulare“ neben den Symbolbibliotheken).", vec![]),
        };
    let form = match kxadapter::ewf::form_def(std::path::Path::new(&form)) {
        Ok(f) => f,
        Err(e) => return out(w, false, e, vec![]),
    };
    let Some(file) = w.doc.book.named_definition(&card_id) else {
        return out(w, false, format!("Symbol {card_id} nicht gefunden."), vec![]);
    };
    let breaks = w.doc.break_definitions();
    let plan = crate::plant::plc::plan(w, &d.clone().unwrap_or_default(), None, &[]);
    let slot_ref = w.doc.book.named_definition(ps::SLOT_REF);
    let drawn = crate::plant::plc::run(w, num, &plan, &[], |s, plan| {
        s.apply_sheet(&kxmodel::edit::SheetEdit::Add { number: num, title: title.clone(), form }).map_err(String::from)?;
        let page = draw::card_page(s, num, &file, &m, (station, slot), breaks.as_ref().map(|(a, b)| (&**a, &**b)), &|n| Some(ps::row_symbol(n)))?;
        let now = plan.derive(s);
        ew::sync_slot_refs(s, &plan.cat, &now, slot_ref.as_deref());
        Ok(page)
    });
    let draw::CardPage { tag, rows, .. } = match drawn {
        Ok(c) => c,
        Err(e) => return out(w, false, e, vec![]),
    };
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
    draw::selection(&w.doc.devices(), &cat, d.as_ref(), page, sym)
}

/// Older callers operate on the live selection. A menu or picker binds its own snapshot.
fn changed_target(args: &[(String, String)], page: i64, placement: kxmodel::PlacementId) -> bool {
    get(args, &["ziel"]).is_some_and(|expected| expected != draw::box_target(page, placement))
}

/// `plc.link` for a box: link with the channel row `station=1;steckplatz=5;kanal=AI0`. If the channel needs another
/// terminal count, a box of the own library is swapped for the fitting one (top/bottom stays).
pub fn link(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let Some((page, bx)) = selected_box(w) else { return out(w, false, "Erst eine SPS-Box im Blatt wählen.", vec![]) };
    if changed_target(&args, page, bx) {
        return out(w, false, "Auswahl geändert. Bitte die SPS-Box erneut wählen.", vec![]);
    }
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
    let devs = w.doc.devices();
    if let Some(at) = d.boxes.get(&(station, slot, channel.clone())) {
        if devs.placement(bx).and_then(|p| p.master) == Some(row) {
            return out(w, true, format!("{channel} ist schon mit dieser Box verknüpft."), vec![]);
        }
        return out(w, false, format!("{channel} ist schon gezeichnet (/{at}). Dort lösen oder die Box dort verwenden."), vec![]);
    }
    let want = devs.placement(row).map(|r| r.pins.len()).unwrap_or(1);
    let swap_to = devs.placement(bx).and_then(|r| draw::swap_for(&r.symbol, want));
    let file = match swap_to {
        Some(id) => match w.doc.book.named_definition(id) {
            Some(f) => Some(f),
            None => return out(w, false, format!("Symbol {id} fehlt in den Bibliotheken."), vec![]),
        },
        None => None,
    };
    let plan = crate::plant::plc::plan(w, &d, None, &[]);
    let done = crate::plant::plc::run(w, page, &plan, &[], |s, _| draw::relink(s, bx, Some(row), file.as_deref()).map(|_| ()));
    if let Err(e) = done {
        return out(w, false, e, vec![]);
    }
    let tag = d.proj.station(station).and_then(|st| st.modules.iter().find(|m| m.slot == slot)).map(|m| m.tag.clone()).unwrap_or_default();
    out(w, true, format!("Box verknüpft: {tag} {channel}."), vec![])
}

/// Boxes of an earlier library with the terminals at the top become the I/O box, mirrored: same look, same wires,
/// same link. Returns how many.
pub(crate) fn convert_old_boxes(w: &mut Workspace) -> usize {
    let old = draw::old_boxes(&w.doc.devices());
    if old.is_empty() {
        return 0;
    }
    let books = &mut w.doc.book;
    let files: Vec<Option<std::rc::Rc<kxmodel::symbol::SymbolDefinition>>> = old.iter().map(|(_, to, _)| books.find(to).map(|e| e.path.clone()).and_then(|p| books.symbol(&p))).collect();
    let d = derived(w, &plc_catalog()).unwrap_or_default();
    let plan = crate::plant::plc::plan(w, &d, None, &[]);
    let page = w.doc.page_nums().first().copied().unwrap_or(1);
    let done = crate::plant::plc::run(w, page, &plan, &[], |s, _| {
        let mut n = 0;
        for ((bx, _, row), file) in old.iter().zip(&files) {
            let Some(file) = file else { continue };
            if draw::relink(s, *bx, *row, Some(file)).is_ok() {
                n += 1;
            }
        }
        Ok(n)
    });
    done.unwrap_or(0)
}

/// `plc.unlink` for a box or channel row: unlink both sides.
pub fn unlink(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let Some((page, sym)) = selected(w) else { return out(w, false, "Erst eine SPS-Box oder Kanalzeile wählen.", vec![]) };
    if changed_target(&parse_args(arg), page, sym) {
        return out(w, false, "Auswahl geändert. Bitte die SPS-Box erneut wählen.", vec![]);
    }
    if w.doc.devices().placement(sym).and_then(|p| p.master).is_none() {
        return out(w, false, "Nicht verknüpft.", vec![]);
    }
    let d = derived(w, &plc_catalog()).unwrap_or_default();
    let plan = crate::plant::plc::plan(w, &d, None, &[]);
    match crate::plant::plc::run(w, page, &plan, &[], |s, _| draw::unlink(s, sym)) {
        Ok(_) => out(w, true, "Kanal gelöst.", vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// Extends the selection by the channel rows of selected card bodies (`kxplant::plc::ewf::with_rows`).
pub fn with_rows(w: &Workspace, page: i64, sel: Vec<kxmodel::ElementId>) -> Vec<kxmodel::ElementId> {
    match w.doc.model(page) {
        Some(m) => ew::with_rows(&m, &w.doc.devices(), sel),
        None => sel,
    }
}
