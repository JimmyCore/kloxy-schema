//! PLC pages: a card page with its channel boxes, or the hardware overview of a station.

use super::*;

pub(super) fn form_arg(args: &[(String, String)]) -> Result<String, String> {
    get(args, &["formular", "vorlage"])
        .map(str::to_string)
        .filter(|f| !f.is_empty())
        .or_else(|| crate::plant::pages::forms().first().map(|f| f.path.clone()))
        .ok_or_else(|| "Kein Formular gefunden (Ordner „Formulare“ neben den Symbolbibliotheken).".to_string())
}

/// Places symbols (id, point, binding) on the page. Returns the count.
pub(super) fn put_symbols(w: &mut Workspace, num: i64, jobs: Vec<(String, [f64; 2], PlcBind)>) -> usize {
    let mut placed = 0;
    for (sym, at, b) in jobs {
        let Some(info) = w.doc.book.find(&sym) else { continue };
        let Some(file) = w.doc.book.symbol(&info.path) else { continue };
        let range = w.doc.session.as_mut().and_then(|s| kxsdk::ops::place(s, num, &file, at, None).ok());
        if let Some(r) = range {
            apply_bind(w, num, &r, &b);
            placed += 1;
        }
    }
    placed
}

/// `plc.sheet`: new page for a card (`station=-A1;steckplatz=2`): the card overview on the left, all
/// channels as boxes on the right with room for terminals and field devices above. `art=station`: hardware overview of the station
/// (station symbol and all card overviews). `blatt=31;titel=…;formular=…` optional.
pub fn sheet(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    // schematic in EWF representation (or a card with type asked for): card page with channel rows
    let whole = get(&args, &["art"]).is_some_and(|a| a.trim().eq_ignore_ascii_case("station"));
    if !whole && (crate::plant::plcnatdraw::is_native(w) || get(&args, &["typ"]).is_some()) {
        return crate::plant::plcnatdraw::card_sheet(w, arg);
    }
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if let Err(e) = ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let cat = plc_catalog();
    let proj = w.doc.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let id = match station_id(&proj, &args) {
        Ok(i) => i,
        Err(e) => return out(w, false, e, vec![]),
    };
    let st = proj.station(id).expect("station_id prüft").clone();
    let l = layout(&cat, &st);
    let whole = get(&args, &["art"]).is_some_and(|a| a.trim().eq_ignore_ascii_case("station"));
    let slot = match slot_arg(&args, &["steckplatz", "slot"]) {
        Ok(s) => s.unwrap_or(0),
        Err(e) => return out(w, false, e, vec![]),
    };
    let m = if whole { None } else { kxplc::assign::module_type(&cat, &st, &l, slot).cloned() };
    if !whole {
        match &m {
            None => return out(w, false, format!("In Steckplatz {slot} steckt kein Modul."), vec![]),
            Some(m) if m.channels.is_empty() => return out(w, false, format!("{} hat keine Kanäle (Kommunikations- oder Speichermodul): Kartenübersicht mit „Setzen“ einzeln setzen.", m.typ), vec![]),
            _ => {}
        }
    }
    let num = get(&args, &["blatt", "nummer"]).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or_else(|| w.doc.next_page_num());
    let title = get(&args, &["titel"]).map(str::to_string).unwrap_or_else(|| match &m {
        Some(m) => format!("SPS-Karte {} {}", st.module_tag(slot), m.typ),
        None => format!("SPS-Station {} {}", st.tag, st.head),
    });
    let form = match form_arg(&args) {
        Ok(f) => f,
        Err(e) => return out(w, false, e, vec![]),
    };
    if let Err(e) = w.page_new(num, &title, &form) {
        return out(w, false, e, vec![]);
    }
    w.doc.mark_side();
    let Some(h) = w.doc.session.as_ref().and_then(|s| s.doc(num)).map(|d| d.header()) else { return out(w, false, "Blatt nicht geladen.", vec![]) };
    let [fx, fy, fw, fh] = h.frame;
    let (left, top) = (fx + 40.0, fy + fh - 60.0);
    let dir = crate::base::settings::company_dir();
    let mut jobs: Vec<(String, [f64; 2], PlcBind)> = Vec::new();
    match &m {
        Some(m) => {
            let card = PlcBind { station: id, slot: Some(slot), channel: None, plug: None };
            // overview on the left; if it is already elsewhere (hardware overview), the boxes start on the left
            let here = already(w, &st, &card, None).is_none();
            if let (true, Some(ov)) = (here, ps::overview_id(&dir, &m.typ)) {
                jobs.push((ov, [left, top], card));
            }
            // boxes right of the overview, 220 pt above for terminals and field device
            let (x0, step_x, step_y) = (if here { left + 540.0 } else { left + 40.0 }, 140.0, 340.0);
            let per_row = (((fx + fw - 40.0) - x0 - 120.0) / step_x).floor().max(0.0) as usize + 1;
            for (k, ch) in m.channels.iter().enumerate() {
                let (sym, _) = ps::tile_for(m, ch);
                let at = [x0 + step_x * (k % per_row) as f64, top - 220.0 - step_y * (k / per_row) as f64];
                jobs.push((sym.to_string(), at, PlcBind { station: id, slot: Some(slot), channel: Some(ch.name.clone()), plug: None }));
            }
        }
        None => {
            if let Some(cpu) = ps::overview_id(&dir, &st.head) {
                jobs.push((cpu, [left, top], PlcBind { station: id, slot: None, channel: None, plug: None }));
            }
            // card overviews in slot order to the right, in columns from top to bottom
            let (mut x, mut y) = (left + 400.0, top);
            for s in &l.slots {
                let Some(mt) = kxplc::assign::module_type(&cat, &st, &l, s.slot) else { continue };
                let Some(ov) = ps::overview_id(&dir, &mt.typ) else { continue };
                let hgt = 58.0 + 20.0 * mt.terminals.len().max(1) as f64 + 18.0;
                if y - hgt < fy + 120.0 && y < top {
                    x += 520.0;
                    y = top;
                }
                if x + 480.0 > fx + fw {
                    break;
                }
                jobs.push((ov, [x, y], PlcBind { station: id, slot: Some(s.slot), channel: None, plug: None }));
                y -= hgt + 40.0;
            }
        }
    }
    let before = jobs.len();
    let jobs: Vec<_> = jobs.into_iter().filter(|(_, _, b)| already(w, &st, b, None).is_none()).collect();
    let skipped = before - jobs.len();
    let placed = put_symbols(w, num, jobs);
    w.doc.touch(num);
    w.view.set_page(num);
    let note = match skipped {
        0 => String::new(),
        1 => " 1 Symbol war schon gezeichnet und ist verknüpft.".to_string(),
        n => format!(" {n} Symbole waren schon gezeichnet und sind verknüpft."),
    };
    let mut o = out(w, true, format!("Blatt {num} „{title}“ mit {placed} SPS-Symbolen erstellt.{note}"), vec![num]);
    o.changed = vec![num];
    o
}
