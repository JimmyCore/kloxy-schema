//! SPS zeichnen in EWF eigener Darstellung (docs/sps-plan.md, Umbau Etappe 4):
//!
//! * Karte setzen = Kartenblatt: Kartenkörper `MMod_D` und je Kanal eine Kanalzeile `lMod_NNN` (`mod` = Karte, Adresse
//!   `AS<Station>.Slot<nn>.<DI|DO|AI|AO><nn>`, Klemmen), Bibliothek „Firma SPS“ (Gruppen M und Z);
//! * eine Box `LAbb_*` aus der Bibliothek wird über „Kanal ▸ Karte ▸ Kanal“ mit einer Kanalzeile verknüpft
//!   (`Session::plc_link`): Kennzeichen der Karte, Adresse, Texte, Klemmen und Verweise kommen mit.
//!
//! Die SPS-Daten folgen der Zeichnung (`plcnative::derive`).

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::plc::{plc_catalog, slot_arg};
use crate::plant::plcdraw::{ChannelChoice, PlcSelection};
use crate::plant::plcnative::{derive, Derived};
use crate::workspace::Workspace;
use msplc::layout::layout;
use msplc::{Catalog, Channel, ModuleKind, ModuleType};
use msproject::plcsymbols as ps;

/// Eine Einheit einer Station, wie sie gezeichnet wird: Typ, Symbol, Einfügepunkt, Steckplatz.
type PlacedUnit<'a> = (&'a ModuleType, i64, [f64; 2], u16);

/// Adresse eines Kanals: `AS1.Slot05.AI00` (Nummer innerhalb der Klasse des Kanals auf der Karte).
pub fn address(station: u32, slot: u16, m: &ModuleType, c: &Channel) -> String {
    let class = c.kind.main_class();
    let mut same: Vec<&Channel> = m.channels.iter().filter(|x| x.kind.serves(class)).collect();
    same.sort_by_key(|x| x.index);
    let n = same.iter().position(|x| x.name == c.name).unwrap_or(c.index as usize);
    format!("AS{station}.Slot{slot:02}.{}{n:02}", class.code())
}

/// Ob das Schema die SPS in EWF eigener Darstellung führt (mindestens ein Kartenblatt; lose Boxen allein
/// zählen nicht, die stehen auch in Beispielschemas).
pub fn is_native(w: &Workspace) -> bool {
    w.session.as_ref().is_some_and(|s| {
        let nat = s.native_plc();
        !nat.cards.is_empty() || super::plcnative::has_native_cpu(w, &nat)
    })
}

fn sym_kind(w: &Workspace, sym: i64) -> String {
    w.session.as_ref().and_then(|s| s.project()).and_then(|p| p.sym(sym)).and_then(|r| r.get_str("kind")).map(|k| k.trim().to_string()).unwrap_or_default()
}

/// Ob `sym` eine Box (`LAbb_*`) ist.
pub fn is_box(w: &Workspace, sym: i64) -> bool {
    sym_kind(w, sym).starts_with("LAbb_")
}

/// Gewählte Box oder Kanalzeile: (Blatt, Symbol). Auch Kanalzeilen in gesperrten Gruppen.
fn selected(w: &Workspace) -> Option<(i64, i64)> {
    let d = w.session.as_ref()?.doc(w.sel_page)?;
    let i = *w.selection.first()?;
    let (a, b) = d.all_groups().into_iter().find(|(s, e)| *s <= i && i <= *e)?;
    let sym = d.objects[a..=b].iter().find(|o| o.raw_kind() == "Symb")?.raw_int("sym")?;
    let k = sym_kind(w, sym);
    (k.starts_with("LAbb_") || k.starts_with("lMod_")).then_some((w.sel_page, sym))
}

/// Die gewählte Box: (Blatt, Symbol).
pub fn selected_box(w: &Workspace) -> Option<(i64, i64)> {
    selected(w).filter(|(_, s)| is_box(w, *s))
}

/// Station aus `station=1`, `station=AS1` oder dem Kennzeichen; ohne Angabe die einzige (oder AS1, wenn noch keine).
fn station_arg(d: Option<&Derived>, args: &[(String, String)]) -> Result<u32, String> {
    let stations: Vec<u32> = d.map(|d| d.proj.stations.iter().map(|s| s.id).collect()).unwrap_or_default();
    match get(args, &["station", "as"]).map(str::trim).filter(|s| !s.is_empty()) {
        None => match stations.len() {
            0 => Ok(1),
            1 => Ok(stations[0]),
            _ => Err("Station angeben (station=AS1).".into()),
        },
        Some(s) => {
            let up = s.to_ascii_uppercase();
            if let Ok(n) = up.trim_start_matches("AS").parse::<u32>() {
                return Ok(n);
            }
            d.and_then(|d| d.proj.station_by_tag(s)).map(|st| st.id).ok_or_else(|| format!("Station {s} gibt es nicht."))
        }
    }
}

// ------------------------------------------------------------------ Kartenblatt

/// Karte setzen: neues Kartenblatt mit Kartenkörper und allen Kanalzeilen (`typ=PCD2.E110`, wahlweise `station=AS1`,
/// `steckplatz=6`, `blatt=…`, `titel=…`, `formular=…`). Ohne Steckplatz der nächste freie der Station. Ein
/// Rückgängig-Schritt.
pub fn card_sheet(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if !w.is_open() {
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
    let d = derive(w, &cat);
    let station = match station_arg(d.as_ref(), &args) {
        Ok(s) => s,
        Err(e) => return out(w, false, e, vec![]),
    };
    let slot = match slot_arg(&args, &["steckplatz", "slot", "platz"]) {
        Ok(Some(s)) => s,
        Ok(None) => next_slot(&cat, d.as_ref(), station),
        Err(e) => return out(w, false, e, vec![]),
    };
    if let Some(at) = d.as_ref().and_then(|d| d.cards.get(&(station, slot))) {
        return out(w, false, format!("Steckplatz {slot} von AS{station} ist belegt (Kartenblatt /{at})."), vec![]);
    }
    let dir = crate::base::settings::company_dir();
    let Some(card_id) = ps::native_id(&dir, &m.typ) else { return out(w, false, format!("Für {} gibt es kein Kartensymbol.", m.typ), vec![]) };
    let num = get(&args, &["blatt", "nummer"]).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or_else(|| w.next_page_num());
    let title = get(&args, &["titel"]).map(str::to_string).unwrap_or_else(|| format!("SPS AS{station} Steckplatz {slot} {}", m.typ));
    let form = match get(&args, &["formular", "vorlage"]).map(str::to_string).filter(|f| !f.is_empty()).or_else(|| w.forms().first().map(|f| f.path.clone())) {
        Some(f) => f,
        None => return out(w, false, "Kein Formular gefunden (Ordner „Formulare“ neben den Symbolbibliotheken).", vec![]),
    };
    if let Err(e) = w.page_new(num, &title, &form) {
        return out(w, false, e, vec![]);
    }
    w.mark_side();
    let Some(h) = w.session.as_ref().and_then(|s| s.doc(num)).map(|d| d.header()) else { return out(w, false, "Blatt nicht geladen.", vec![]) };
    let [fx, fy, _, fh] = h.frame;
    // Kartenkörper links (BMK und Typ stehen links davon), Zeilen von oben nach unten
    let at = [fx + 160.0, fy + fh - 80.0];
    fn load(w: &mut Workspace, id: &str) -> Option<std::rc::Rc<msformat::library::SymbolFile>> {
        let path = w.book.find(id)?.path.clone();
        w.book.symbol(&path)
    }
    let Some(file) = load(w, &card_id) else { return out(w, false, format!("Symbol {card_id} nicht gefunden."), vec![num]) };
    let Some(range) = w.session.as_mut().and_then(|s| s.place_symbol(num, &file, at, None)) else { return out(w, false, "Karte konnte nicht gesetzt werden.", vec![num]) };
    let card = w.session.as_ref().and_then(|s| s.doc(num)).and_then(|d| d.objects[range].iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")));
    let Some(card) = card else { return out(w, false, "Karte ohne Symbolnummer (kein Projekt?).", vec![num]) };
    let tag = w
        .session
        .as_ref()
        .and_then(|s| s.project())
        .and_then(|p| p.sym(card))
        .and_then(|r| r.get_str("ken"))
        .and_then(|k| k.trim().parse::<i64>().ok())
        .and_then(|k| w.session.as_ref()?.project()?.ken(k)?.get_str("txt"))
        .map(|t| t.trim().to_string())
        .unwrap_or_default();
    if let Some(s) = w.session.as_mut() {
        s.plc_setup_card(card, &m.typ);
    }
    let mut rows = 0;
    let mut chans: Vec<&Channel> = m.channels.iter().collect();
    chans.sort_by_key(|c| c.index);
    for (k, c) in chans.iter().enumerate() {
        let ans = ps::row_terminals(&m, c);
        let id = if ans.len() >= 2 { ps::ROW_TWO } else { ps::ROW_ONE };
        let Some(file) = load(w, id) else { continue };
        let pt = [at[0] + 40.0, at[1] - ps::ROW_H * k as f64];
        let bmk = (!tag.is_empty()).then_some(tag.as_str());
        let Some(r) = w.session.as_mut().and_then(|s| s.place_symbol(num, &file, pt, bmk)) else { continue };
        let row = w.session.as_ref().and_then(|s| s.doc(num)).and_then(|d| d.objects[r].iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")));
        if let (Some(row), Some(s)) = (row, w.session.as_mut()) {
            s.plc_setup_row(row, card, k as u16, &address(station, slot, &m, c), &ans);
            rows += 1;
        }
    }
    supply(w, num, card, &m, h.frame);
    sync_slot_refs(w);
    w.touch_all();
    w.view_page = num;
    let shown = if tag.is_empty() { m.typ.clone() } else { format!("-{} {}", tag.trim_start_matches(['-', '=', '+']), m.typ) };
    let mut o = out(w, true, format!("Blatt {num}: Karte {shown} in AS{station} Steckplatz {slot}, {rows} Kanalzeilen."), vec![num]);
    o.changed = vec![num];
    o
}

/// `plc.card` im Schema mit Kartenblättern: E/A-Karte = Kartenblatt; CPU oder Träger an den Zeiger (Gerät mit
/// Steckplätzen, `MMod_K`/`MGer_K`; die n-te CPU im Schema ist die Station `AS<n>`).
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

/// Nächster freier Steckplatz der Station (nach CPU und Trägern, sonst nach der höchsten belegten Nummer).
fn next_slot(cat: &Catalog, d: Option<&Derived>, station: u32) -> u16 {
    let used: Vec<u16> = d.map(|d| d.cards.keys().filter(|(s, _)| *s == station).map(|(_, x)| *x).collect()).unwrap_or_default();
    if let Some(st) = d.and_then(|d| d.proj.station(station)) {
        let l = layout(cat, st);
        if let Some(s) = l.slots.iter().map(|s| s.slot).find(|s| !used.contains(s)) {
            return s;
        }
    }
    used.iter().max().map(|m| m + 1).unwrap_or(0)
}

// ------------------------------------------------------------------ Box verknüpfen

/// Auswahl für Kontextmenü und Kanalauswahl, wenn eine Box gewählt ist: alle Kanäle aller gezeichneten Karten.
pub fn selection(w: &Workspace) -> Option<PlcSelection> {
    let (page, sym) = selected_box(w)?;
    let cat = plc_catalog();
    let d = derive(w, &cat);
    let r = w.session.as_ref()?.project()?.sym(sym)?.clone();
    let row_of_box = r.get_str("sym").and_then(|v| v.trim().parse::<i64>().ok()).filter(|v| *v > 0);
    let here = r.get_str("lage").unwrap_or_default().trim().to_string();
    let mut choices = Vec::new();
    let (mut tag, mut channel, mut station, mut slot) = (String::new(), String::new(), None, None);
    if let Some(d) = &d {
        let p = w.session.as_ref()?.project()?;
        for st in &d.proj.stations {
            for pm in &st.modules {
                let Some(m) = cat.get(&pm.typ) else { continue };
                let mut chans: Vec<&Channel> = m.channels.iter().collect();
                chans.sort_by_key(|c| c.index);
                for c in chans {
                    let key = (st.id, pm.slot, c.name.to_ascii_uppercase());
                    let Some(&row) = d.rows.get(&key) else { continue };
                    let rr = p.sym(row);
                    let current = row_of_box == Some(row);
                    if current {
                        (tag, channel, station, slot) = (pm.tag.clone(), c.name.clone(), Some(st.id), Some(pm.slot));
                    }
                    let drawn = d.boxes.get(&key).cloned().unwrap_or_default();
                    choices.push(ChannelChoice {
                        station: st.id,
                        slot: pm.slot,
                        card: pm.tag.clone(),
                        typ: pm.typ.clone(),
                        channel: c.name.clone(),
                        kind: c.kind.code().into(),
                        terminals: rr.map(|x| x.get_all("ans").map(|l| l.value_str().trim().to_string()).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
                        address: None,
                        dp: rr.and_then(|x| x.get_str("tx1")).map(|v| v.trim().to_string()).unwrap_or_default(),
                        drawn: if current && drawn == here { String::new() } else { drawn },
                        fits: true,
                        current,
                    });
                }
            }
        }
    }
    Some(PlcSelection { role: "kanal".into(), page, tag, channel, station, slot, linked: row_of_box.is_some(), shape: String::new(), choices })
}

/// `plc.link` für eine Box: mit der Kanalzeile `station=1;steckplatz=5;kanal=AI0` verknüpfen. Braucht der Kanal eine
/// andere Klemmenzahl, wird eine Box der eigenen Bibliothek gegen die passende getauscht (oben/unten bleibt).
pub fn link(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let Some((_, bx)) = selected_box(w) else { return out(w, false, "Erst eine SPS-Box im Blatt wählen.", vec![]) };
    let cat = plc_catalog();
    let Some(d) = derive(w, &cat) else { return out(w, false, "Im Schema ist noch keine SPS-Karte gezeichnet (Karte setzen erzeugt das Kartenblatt).", vec![]) };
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
        let mine = w.session.as_ref().and_then(|s| s.project()).and_then(|p| p.sym(bx)).and_then(|r| r.get_str("sym")).and_then(|v| v.trim().parse::<i64>().ok()) == Some(row);
        if mine {
            return out(w, true, format!("{channel} ist schon mit dieser Box verknüpft."), vec![]);
        }
        return out(w, false, format!("{channel} ist schon gezeichnet (/{at}). Dort lösen oder die Box dort verwenden."), vec![]);
    }
    let want = w.session.as_ref().and_then(|s| s.project()).and_then(|p| p.sym(row)).map(|r| r.get_all("ans").count()).unwrap_or(1);
    let sign = w.session.as_ref().and_then(|s| s.project()).and_then(|p| p.sym(bx)).and_then(|r| r.get_str("sign")).map(|s| s.trim().to_string()).unwrap_or_default();
    let swap_to = match (sign.as_str(), want >= 2) {
        (ps::BOX_DOWN, true) => Some(ps::BOX_DOWN_TWO),
        (ps::BOX_DOWN_TWO, false) => Some(ps::BOX_DOWN),
        (ps::BOX_UP, true) => Some(ps::BOX_UP_TWO),
        (ps::BOX_UP_TWO, false) => Some(ps::BOX_UP),
        _ => None,
    };
    // eigene Texte der Box (z.B. „Betrieb“ aus einer Vorlage) überstehen den Tausch
    let own: Vec<(&str, String)> = w
        .session
        .as_ref()
        .and_then(|s| s.project())
        .and_then(|p| p.sym(bx))
        .map(|r| ["tx1", "tx2", "tx3"].into_iter().filter_map(|k| r.get_str(k).map(|v| (k, v.trim().to_string())).filter(|(_, v)| !v.is_empty())).collect())
        .unwrap_or_default();
    w.checkpoint();
    w.mark_side();
    let mut bx = bx;
    if let Some(id) = swap_to {
        let o = crate::draw::insert::swap(w, Some(id));
        if !o.ok {
            w.rollback();
            return out(w, false, format!("Box konnte nicht getauscht werden: {}", o.message), vec![]);
        }
        w.fold_last_step();
        match selected_box(w) {
            Some((_, s)) => bx = s,
            None => {
                w.rollback();
                return out(w, false, "Auswahl ist verloren gegangen.", vec![]);
            }
        }
        if let Some(s) = w.session.as_mut() {
            for (k, v) in &own {
                s.plc_set_text(bx, k, v);
            }
        }
    }
    let res = w.session.as_mut().map(|s| s.plc_link(bx, row)).unwrap_or(Err("Kein Schema.".into()));
    if let Err(e) = res {
        w.rollback();
        return out(w, false, e, vec![]);
    }
    w.touch_all();
    w.follow_reset();
    let tag = d.proj.station(station).and_then(|st| st.modules.iter().find(|m| m.slot == slot)).map(|m| m.tag.clone()).unwrap_or_default();
    out(w, true, format!("Box verknüpft: {tag} {channel}."), vec![])
}

/// `plc.unlink` für Box oder Kanalzeile: beide Seiten lösen.
pub fn unlink(w: &mut Workspace) -> CommandOut {
    let Some((_, sym)) = selected(w) else { return out(w, false, "Erst eine SPS-Box oder Kanalzeile wählen.", vec![]) };
    w.checkpoint();
    w.mark_side();
    let n = w.session.as_mut().map(|s| s.plc_unlink(sym)).unwrap_or(0);
    if n == 0 {
        w.drop_checkpoint();
        return out(w, false, "Nicht verknüpft.", vec![]);
    }
    w.touch_all();
    w.follow_reset();
    out(w, true, "Kanal gelöst.", vec![])
}

// ------------------------------------------------------------------ Daten → Zeichnung

/// Änderung der SPS-Daten eines Schemas mit Kartenblättern in die Zeichnung schreiben (die Zeichnung bleibt die
/// Wahrheit, die SPS-Befehle arbeiten auf ihrem Abbild `d.proj`):
///
/// * Belegung: Datenpunkt → `tx1`, Funktionstext → `tx3` der Kanalzeile (die Box zieht mit), gelöst = leer;
/// * Karte umgesteckt: Adressen aller Kanalzeilen (und Boxen) auf den neuen Steckplatz;
/// * Karte entfernt: Boxen lösen, Kartenkörper und Kanalzeilen löschen.
///
/// CPU, Träger, Kartentyp, Brücken und Einstellungen stehen nicht so im Schema: abgelehnt. Gibt die Zahl der
/// Änderungen zurück. Der Aufrufer setzt Rückgängig-Punkt und nimmt bei Fehler zurück.
pub fn apply(w: &mut Workspace, cat: &Catalog, d: &Derived, after: &msplc::PlcProject) -> Result<usize, String> {
    use std::collections::HashMap;
    let before = &d.proj;
    let mut n = 0usize;
    let mut drawable = false;
    for b in &before.stations {
        let Some(a) = after.station(b.id) else { return Err("Eine Station entsteht mit ihrer CPU im Schema (CPU zeichnen oder löschen).".into()) };
        if a.head != b.head || a.holders != b.holders {
            return Err("CPU und Träger stehen im Schema: dort das Gerät setzen oder tauschen.".into());
        }
    }
    if after.stations.len() != before.stations.len() {
        return Err("Eine Station entsteht mit ihrer CPU im Schema (CPU zeichnen oder löschen).".into());
    }
    for b in &before.stations {
        let a = after.station(b.id).expect("oben geprüft");
        // Karte je Symbol: Steckplatz vorher → nachher
        let mut moved: HashMap<u16, u16> = HashMap::new();
        let mut removed: Vec<&msplc::Placed> = Vec::new();
        for pb in &b.modules {
            match a.modules.iter().find(|pa| pa.sym.is_some() && pa.sym == pb.sym) {
                None => removed.push(pb),
                Some(pa) => {
                    if pa.typ != pb.typ {
                        return Err("Kartentyp tauschen: Kartenblatt der neuen Karte zeichnen und das alte löschen.".into());
                    }
                    moved.insert(pb.slot, pa.slot);
                }
            }
        }
        if a.modules.iter().any(|pa| pa.sym.is_none() || !b.modules.iter().any(|pb| pb.sym == pa.sym)) {
            return Err("Eine Karte entsteht mit ihrem Kartenblatt (Stecken zeichnet es).".into());
        }
        // Belegung: vorher/nachher je Kanalzeile
        let row = |slot_before: u16, ch: &str| d.rows.get(&(b.id, slot_before, ch.to_ascii_uppercase())).copied();
        let back: HashMap<u16, u16> = moved.iter().map(|(x, y)| (*y, *x)).collect();
        let mut want: HashMap<i64, (String, String)> = HashMap::new();
        for u in &a.uses {
            let Some(sb) = back.get(&u.slot) else { continue };
            if let Some(r) = row(*sb, &u.channel) {
                want.insert(r, (u.dp.clone(), u.text.clone()));
            }
        }
        let mut had: HashMap<i64, (String, String)> = HashMap::new();
        for u in &b.uses {
            if let Some(r) = row(u.slot, &u.channel) {
                had.insert(r, (u.dp.clone(), u.text.clone()));
            }
        }
        let mut rows: Vec<i64> = want.keys().chain(had.keys()).copied().collect();
        rows.sort();
        rows.dedup();
        for r in rows {
            let (dp, text) = want.get(&r).cloned().unwrap_or_default();
            let old = had.get(&r).cloned().unwrap_or_default();
            if (dp.clone(), text.clone()) == old {
                continue;
            }
            drawable = true;
            if let Some(s) = w.session.as_mut() {
                if dp != old.0 {
                    s.plc_set_text(r, "tx1", &dp);
                    n += 1;
                }
                if text != old.1 {
                    s.plc_set_text(r, "tx3", &text);
                    n += 1;
                }
            }
        }
        // umgesteckt: neue Adressen
        for (from, to) in moved.iter().filter(|(x, y)| x != y) {
            drawable = true;
            let Some(pm) = b.modules.iter().find(|p| p.slot == *from) else { continue };
            let Some(m) = cat.get(&pm.typ) else { continue };
            for c in &m.channels {
                if let Some(r) = row(*from, &c.name) {
                    let addr = address(b.id, *to, m, c);
                    if let Some(s) = w.session.as_mut() {
                        s.plc_set_text(r, "txt", &addr);
                        n += 1;
                    }
                }
            }
        }
        // entfernt: Boxen lösen, Karte und Zeilen löschen
        for pm in removed {
            drawable = true;
            let Some(card) = pm.sym else { continue };
            let rows: Vec<i64> = d.rows.iter().filter(|((st, sl, _), _)| *st == b.id && *sl == pm.slot).map(|(_, r)| *r).collect();
            let Some(s) = w.session.as_mut() else { continue };
            for r in &rows {
                s.plc_unlink(*r);
            }
            for sym in std::iter::once(card).chain(rows) {
                if let Some((pg, objs)) = s.sym_objects(sym) {
                    if let Some(i) = objs.into_iter().find(|i| s.doc(pg).is_some_and(|dd| dd.objects[*i].raw_kind() == "Symb")) {
                        let grp = s.doc(pg).and_then(|dd| dd.all_groups().into_iter().find(|(a, e)| *a <= i && i <= *e)).map(|(a, e)| (a..=e).collect::<Vec<_>>()).unwrap_or_else(|| vec![i]);
                        s.delete_objects(pg, &grp);
                        n += 1;
                    }
                }
            }
        }
    }
    if !drawable {
        return Err("Brücken, Einstellungen, Gerät und Signal stehen nicht im Schema; dort nur Datenpunkt und Beschreibung.".into());
    }
    sync_slot_refs(w);
    Ok(n)
}

/// Auswahl um die Kanalzeilen gewählter Kartenkörper (`MMod_D`) auf demselben Blatt erweitern: sie wandern mit der Karte,
/// wie im Anwenderschema (dort als gesperrte Gruppen). Eine Zeile allein bleibt einzeln wählbar.
pub fn with_rows(w: &Workspace, page: i64, mut sel: Vec<usize>) -> Vec<usize> {
    let Some(s) = w.session.as_ref() else { return sel };
    let (Some(d), Some(p)) = (s.doc(page), s.project()) else { return sel };
    let kind_of = |o: &msformat::doc::Obj| o.raw_get("kind").map(|k| k.trim().to_string()).unwrap_or_default();
    let cards: Vec<i64> = sel.iter().filter_map(|i| d.objects.get(*i)).filter(|o| o.raw_kind() == "Symb" && kind_of(o) == "MMod_D").filter_map(|o| o.raw_int("sym")).collect();
    if cards.is_empty() {
        return sel;
    }
    let groups = d.all_groups();
    for (i, o) in d.objects.iter().enumerate() {
        if o.raw_kind() != "Symb" || !kind_of(o).starts_with("lMod_") || sel.contains(&i) {
            continue;
        }
        let card = o.raw_int("sym").and_then(|r| p.sym(r)).and_then(|r| r.get_str("mod")).and_then(|m| m.trim().parse::<i64>().ok());
        if !card.is_some_and(|c| cards.contains(&c)) {
            continue;
        }
        match groups.iter().find(|(a, b)| *a <= i && i <= *b) {
            Some((a, b)) => sel.extend(*a..=*b),
            None => sel.push(i),
        }
    }
    sel.sort_unstable();
    sel.dedup();
    sel
}

/// Symbolgruppe (oder das Objekt allein) um das `Symb` des Symbols `sym`: Blatt und Indizes.
fn sym_group(s: &mut msformat::session::Session, sym: i64) -> Option<(i64, Vec<usize>)> {
    let (pg, objs) = s.sym_objects(sym)?;
    let d = s.doc(pg)?;
    let i = objs.into_iter().find(|i| d.objects[*i].raw_kind() == "Symb")?;
    let grp = d.all_groups().into_iter().find(|(a, e)| *a <= i && i <= *e).map(|(a, e)| (a..=e).collect()).unwrap_or_else(|| vec![i]);
    Some((pg, grp))
}

/// Einfügepunkt des Symbols `sym` auf seinem Blatt.
fn sym_pt(s: &mut msformat::session::Session, sym: i64) -> Option<(i64, [f64; 2])> {
    let (pg, objs) = s.sym_objects(sym)?;
    let d = s.doc(pg)?;
    objs.into_iter().find(|i| d.objects[*i].raw_kind() == "Symb").and_then(|i| d.objects[i].raw_nums("pt")).filter(|v| v.len() >= 2).map(|v| (pg, [v[0], v[1]]))
}

/// Kartenverweise (`SPV001`, Teilsymbol der Karte) in die Steckplätze der gezeichneten CPUs der neuen Bibliothek setzen:
/// je gesteckte Karte einer, im Feld ihres Steckplatzes; ein Verweis an falscher Stelle (umgesteckt) oder ohne Karte
/// (entfernt) fällt weg. Teil der laufenden Änderung. Gibt die Zahl gesetzter und entfernter Verweise zurück.
pub fn sync_slot_refs(w: &mut Workspace) -> usize {
    let cat = plc_catalog();
    let Some(d) = derive(w, &cat) else { return 0 };
    let Some(s) = w.session.as_mut() else { return 0 };
    // gewünscht: Karte → (Blatt, Punkt)
    let mut want: std::collections::BTreeMap<i64, (i64, [f64; 2])> = std::collections::BTreeMap::new();
    // alle Steckplatzfelder: ein Verweis darin ohne Karte ist übrig (Karte gelöscht)
    let mut cells: Vec<(i64, [f64; 2])> = Vec::new();
    for st in &d.proj.stations {
        // Einheiten mit Steckplätzen: CPU, dann die Träger; Feld je Steckplatz im Bild der Einheit
        let l = layout(&cat, st);
        let syms: Vec<Option<i64>> = std::iter::once(st.sym).chain(d.holder_syms.get(&st.id).into_iter().flatten().map(|h| Some(*h))).collect();
        let mut units: Vec<Option<PlacedUnit>> = Vec::new();
        for (u, unit) in l.units.iter().enumerate() {
            let place = syms.get(u).copied().flatten().and_then(|sym| {
                let native = s.project().and_then(|p| p.sym(sym)).and_then(|r| r.get_str("sign")).is_some_and(|g| g.trim().starts_with("SPR"));
                let m = cat.get(&unit.typ).filter(|_| native)?;
                let (pg, at) = sym_pt(s, sym)?;
                Some((m, pg, at, unit.first_slot))
            });
            if let Some((m, pg, at, _)) = place {
                cells.extend((0..m.slots as usize).filter_map(|k| ps::station_slot_ref_at(m, k)).map(|r| (pg, [at[0] + r[0], at[1] + r[1]])));
            }
            units.push(place);
        }
        for md in &st.modules {
            let Some(card) = md.sym else { continue };
            let Some(info) = l.slots.iter().find(|x| x.slot == md.slot) else { continue };
            let Some(Some((m, pg, at, first))) = units.get(info.unit) else { continue };
            let Some(rel) = ps::station_slot_ref_at(m, md.slot.saturating_sub(*first) as usize) else { continue };
            want.insert(card, (*pg, [at[0] + rel[0], at[1] + rel[1]]));
        }
    }
    // vorhanden: Verweis → Karte
    let have: Vec<(i64, Option<i64>)> = match s.project() {
        Some(p) => p
            .symbols()
            .filter(|r| r.get_str("sign").is_some_and(|g| g.trim() == ps::SLOT_REF))
            .map(|r| (msformat::project::rec_index(r), r.get_str("sym").and_then(|v| v.trim().parse::<i64>().ok()).filter(|v| *v > 0)))
            .collect(),
        None => return 0,
    };
    let mut n = 0;
    let mut placed: Vec<i64> = Vec::new();
    for (rf, card) in have {
        let here = sym_pt(s, rf);
        let keep = match (card.and_then(|c| want.get(&c)), here) {
            (Some((pg, at)), Some((hp, h))) => *pg == hp && (at[0] - h[0]).abs() < 0.5 && (at[1] - h[1]).abs() < 0.5 && !placed.contains(&card.unwrap_or(0)),
            _ => false,
        };
        if keep {
            placed.push(card.unwrap_or(0));
            continue;
        }
        // nur Verweise, die an einer Karte hingen oder in einem Steckplatzfeld sitzen, verschwinden; freie bleiben
        let in_cell = here.is_some_and(|(hp, h)| cells.iter().any(|(pg, c)| *pg == hp && (c[0] - h[0]).abs() < 0.5 && (c[1] - h[1]).abs() < 0.5));
        if card.is_none() && !in_cell {
            continue;
        }
        if card.is_some() {
            let _ = s.unlink_sub(rf);
        }
        if let Some((pg, grp)) = sym_group(s, rf) {
            s.delete_objects(pg, &grp);
            n += 1;
        }
    }
    let Some(path) = w.book.find(ps::SLOT_REF).map(|e| e.path.clone()) else { return n };
    let Some(file) = w.book.symbol(&path) else { return n };
    let Some(s) = w.session.as_mut() else { return n };
    for (card, (pg, at)) in want {
        if placed.contains(&card) {
            continue;
        }
        let Some(range) = s.place_symbol(pg, &file, at, None) else { continue };
        let Some(rf) = s.doc(pg).and_then(|d| d.objects[range].iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym"))) else { continue };
        if s.link_sub(rf, card, None).is_ok() {
            n += 1;
        }
    }
    n
}

/// Speisung der Karte wie im Anwenderschema: unter der Karte die Schienen L+ und M über das Blatt (Unterbrechungsstellen
/// an beiden Enden), je Gruppe eine Leitung hinunter: „+“ auf L+, „−“ auf M, „L“ (Eingänge) zu „−“. Andere Klemmen
/// (COM, GND, Uin) bleiben offen. Gibt die Zahl der Leitungen zurück.
fn supply(w: &mut Workspace, page: i64, card: i64, m: &ModuleType, frame: [f64; 4]) -> usize {
    let label = |id: &str| m.terminals.iter().find(|t| t.id == id).map(|t| t.label.trim().to_string()).unwrap_or_default();
    let pins: Vec<(String, [f64; 2])> = {
        let Some(s) = w.session.as_mut() else { return 0 };
        let Some((pg, grp)) = sym_group(s, card) else { return 0 };
        let Some(d) = s.doc(pg) else { return 0 };
        grp.iter()
            .map(|i| &d.objects[*i])
            .filter(|o| o.raw_kind() == "sAns")
            .filter_map(|o| Some((label(o.text()?.trim()), o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]])?)))
            .collect()
    };
    let of = |want: &[&str]| -> Vec<[f64; 2]> {
        let mut v: Vec<[f64; 2]> = pins.iter().filter(|(l, _)| want.contains(&l.as_str())).map(|p| p.1).collect();
        v.sort_by(|a, b| a[0].total_cmp(&b[0]));
        v
    };
    let (plus, minus, l) = (of(&["+"]), of(&["-", "−"]), of(&["L"]));
    if plus.is_empty() && minus.is_empty() {
        return 0;
    }
    let bottom = pins.iter().map(|p| p.1[1]).fold(f64::INFINITY, f64::min);
    let (y_plus, y_minus) = (bottom - 80.0, bottom - 200.0);
    let (x0, x1) = (frame[0] + 40.0, frame[0] + frame[2] - 40.0);
    let breaks = w.break_symbols();
    let Some(s) = w.session.as_mut() else { return 0 };
    let st = msformat::session::default_line_style();
    for (name, y) in [("L+", y_plus), ("M", y_minus)] {
        s.add_line(page, [x0, y], [x1, y], &st);
        if let Some((sp, sn)) = &breaks {
            for (sym, x, next) in [(sn, x1, true), (sp, x0, false)] {
                let tag = s.break_tag_for(page, name, next);
                if let Some(range) = s.place_symbol(page, sym, [x, y], tag.as_deref()) {
                    let pin = s.doc(page).and_then(|d| range.clone().find(|i| d.objects[*i].raw_kind() == "sAns" || d.objects[*i].raw_kind() == "Text"));
                    if let Some(i) = pin {
                        s.set_object_text(page, i, name);
                    }
                }
            }
        }
    }
    let mut n = 0;
    // „+“: die Klemme, die der Gruppe „−“ am nächsten liegt (die anderen sind auf der Karte gebrückt)
    if let Some(p) = plus.last() {
        s.add_wire(page, *p, [p[0], y_plus], &st);
        n += 1;
    }
    if let Some(p) = minus.first() {
        s.add_wire(page, *p, [p[0], y_minus], &st);
        n += 1;
        if let Some(q) = l.last() {
            let y = p[1] - 30.0;
            s.add_wire(page, *q, [q[0], y], &st);
            s.add_wire(page, [q[0], y], [p[0], y], &st);
            n += 2;
        }
    }
    let _ = s.reassign_breaks();
    let _ = s.refresh_cross_refs();
    n
}
