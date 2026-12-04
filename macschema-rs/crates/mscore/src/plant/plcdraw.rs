//! SPS im Schema, dargestellt wie verteilte Geräte nach IEC 61082-1 (Überarbeitung 2026-11-29, docs/sps-plan.md):
//!
//! - **Station** (`SPC…`): Hauptdarstellung der CPU mit einer Zeile je Steckplatz. Jede Zeile zeigt auf die
//!   Kartenübersicht der gesteckten Karte („-A1.3 PCD3.W340  /31.2“).
//! - **Kartenübersicht** (`SPU…`): Hauptdarstellung einer Karte mit allen Klemmen. Je Kanal ein Kontaktplatz, dessen
//!   Text der Ort ist, an dem der Kanal gezeichnet ist („/12.3“).
//! - **Kanal-Box** (`SPK…`): Nebendarstellung eines Kanals dort, wo das Feldgerät angeschlossen ist. Gleiches
//!   Kennzeichen wie die Karte (mit Anlage und Ort der Karte, IEC 81346): die Box kommt in den Platz ihres Kanals,
//!   bekommt die Klemmennummern von dort und zeigt den Ort der Übersicht.
//!
//! Die Zeichnung gilt (2026-12-01): SPS und Karte sind an ihr Symbol gebunden (`Station::sym`, `Placed::sym`), ihr
//! Kennzeichen kommt aus dem Blatt (auch nach Pfad), ihr Typ aus dem Symbol (Tauschen im Schema). Ein gelöschtes
//! Symbol nimmt seine Karte mit; ein neues (gesetzt, eingefügt, Rückgängig) wird übernommen ([`follow_drawing`] nach
//! jeder Änderung, [`on_open`] beim Öffnen). Eine Karte steckt von selbst nur in der einzigen passenden SPS; nie
//! entsteht eine SPS ohne ihr Symbol. Kanal-Boxen hängen über den Kontaktplatz der Kartenübersicht an ihrer Karte.
//!
//! Die Verknüpfung steht im Schema selbst (Kennzeichen, Kontaktplätze, Felder): EWF-kompatibel. [`sync`] führt
//! alle SPS-Symbole nach den SPS-Daten nach (nach jeder Änderung der Hardware, mit `plc.refresh` von Hand).

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::plc::{plc_catalog, slot_arg, station_id};
use crate::workspace::Workspace;
use msformat::project::rec_index;
use msformat::session::xref::que_slots;
use msplc::layout::layout;
use msplc::{Catalog, ModuleType, PlcProject, Station};
use msproject::plcsymbols::{self as ps, PlcRole};
use serde::Serialize;
use std::collections::HashMap;

/// Was das nächste gesetzte SPS-Symbol darstellt: die Station (`slot` leer), eine Karte (`channel` leer) oder einen Kanal.
#[derive(Clone, Debug, PartialEq)]
pub struct PlcBind {
    pub station: u32,
    pub slot: Option<u16>,
    pub channel: Option<String>,
    /// Karte oder CPU setzen (`plc.card`): erst beim Klick stecken bzw. die SPS anlegen
    pub plug: Option<Plug>,
}

/// Eine Karte, die beim Setzen ihrer Übersicht gesteckt wird.
#[derive(Clone, Debug, PartialEq)]
pub struct Plug {
    pub typ: String,
    pub station: Option<u32>,
}

/// Nimmt die Station diese Karte? Gleiche Familie oder eine, deren E/A-Module die Familie nimmt (PCD1 nimmt PCD2).
fn takes(st: &Station, m: &ModuleType) -> bool {
    st.family == m.family || msplc::catalog::family(&st.family).is_some_and(|f| f.io_from.contains(&m.family.as_str()))
}

/// Wohin eine Karte beim Setzen kommt: die gewählte oder erste passende SPS (E-Line: eine eigene Station, `None`).
/// Prüft auf einer Kopie, ob ein passender Steckplatz frei ist (mit Modulträger). Ohne passende SPS ein Fehler.
fn plan_plug(cat: &Catalog, proj: &PlcProject, typ: &str, want: Option<u32>) -> Result<(Option<u32>, String), String> {
    let m = cat.get(typ).ok_or_else(|| format!("{typ} ist im Katalog nicht bekannt."))?;
    match m.kind {
        msplc::ModuleKind::Rio => return Ok((None, format!("{} wird eine eigene Station {}", m.typ, proj.next_tag()))),
        msplc::ModuleKind::Io | msplc::ModuleKind::Comm | msplc::ModuleKind::Memory => {}
        _ => return Err(format!("{} ist keine E/A-Karte. Karten (E/A, Kommunikation, Speicher) und E-Line-Module lassen sich setzen.", m.typ)),
    }
    let fits = |st: &&Station| takes(st, m) && !layout(cat, st).rio;
    // die gewählte Station, wenn die Karte hineinpasst, sonst die erste passende
    let target = want.and_then(|id| proj.station(id)).filter(fits).or_else(|| proj.stations.iter().find(fits));
    match target {
        Some(st) => {
            let mut p = proj.clone();
            let (slot, holder) = plug_auto(cat, &mut p, st.id, &m.typ)?;
            let extra = holder.map(|h| format!(", dafür kommt ein Modulträger {h} dazu")).unwrap_or_default();
            Ok((Some(st.id), format!("{} kommt in {} Steckplatz {slot}{extra}", m.typ, st.module_tag(slot))))
        }
        // nie eine SPS von selbst: erst die SPS setzen (Suche nach der CPU oder Symbol aus der Bibliothek)
        None => Err(format!("Keine passende SPS für {}.", m.typ)),
    }
}

/// Steckt eine Karte in den ersten passenden freien Steckplatz; ist keiner frei, kommt der übliche Modulträger der
/// Familie dazu (erster im Katalog). Gibt Steckplatz und den angefügten Träger zurück.
fn plug_auto(cat: &Catalog, proj: &mut PlcProject, id: u32, typ: &str) -> Result<(u16, Option<String>), String> {
    let first = match crate::plant::plc::plug(cat, &mut proj.clone(), id, typ, None, "", false) {
        Ok(_) => return crate::plant::plc::plug(cat, proj, id, typ, None, "", false).map(|(s, _)| (s, None)),
        Err(e) => e,
    };
    let family = proj.station(id).map(|s| s.family.clone()).unwrap_or_default();
    for h in cat.holders(&family) {
        let mut p = proj.clone();
        p.station_mut(id).expect("Station geprüft").holders.push(h.typ.clone());
        if let Ok((slot, _)) = crate::plant::plc::plug(cat, &mut p, id, typ, None, "", false) {
            *proj = p;
            return Ok((slot, Some(h.typ.clone())));
        }
    }
    Err(first)
}

/// Beim Klick ins Blatt: eine CPU wird eine neue SPS, ein E-Line-Modul eine eigene Station, eine Karte kommt in den
/// ersten passenden Steckplatz der geplanten SPS. Gibt die Bindung an das neue Symbol zurück.
fn do_plug(w: &mut Workspace, p: &Plug) -> Result<PlcBind, String> {
    let cat = plc_catalog();
    if !crate::plant::io::ensure_kp(w) {
        return Err("Keine Projektdatei.".into());
    }
    w.mark_side();
    let mut proj = w.kp.as_ref().expect("ensure_kp").plc.clone();
    let m = cat.get(&p.typ).ok_or_else(|| format!("{} ist im Katalog nicht bekannt.", p.typ))?.clone();
    if m.kind == msplc::ModuleKind::Cpu {
        let id = proj.next_id();
        proj.stations.push(Station { id, tag: proj.next_tag(), family: m.family.clone(), head: m.typ.clone(), ..Default::default() });
        w.kp.as_mut().expect("ensure_kp").plc = proj;
        crate::plant::io::save_kp(w)?;
        return Ok(PlcBind { station: id, slot: None, channel: None, plug: None });
    }
    let (station, slot) = if m.kind == msplc::ModuleKind::Rio {
        let id = proj.next_id();
        proj.stations.push(Station { id, tag: proj.next_tag(), family: m.family.clone(), head: m.typ.clone(), ..Default::default() });
        (id, 0)
    } else {
        let id = p.station.filter(|id| proj.station(*id).is_some()).ok_or_else(|| format!("Keine passende SPS für {}.", m.typ))?;
        (id, plug_auto(&cat, &mut proj, id, &m.typ)?.0)
    };
    w.kp.as_mut().expect("ensure_kp").plc = proj;
    crate::plant::io::save_kp(w)?;
    Ok(PlcBind { station, slot: Some(slot), channel: None, plug: None })
}

/// `plc.card`: CPU oder Karte aus dem Katalog an den Zeiger (`typ=PCD3.E110`, wahlweise `station=-A1`). Erst der
/// Klick ins Blatt legt die SPS an bzw. steckt die Karte; Esc lässt nichts zurück. Ohne passende SPS ein Fehler.
pub fn card(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if super::plcnatdraw::is_native(w) {
        return super::plcnatdraw::card_or_cpu(w, arg);
    }
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if let Err(e) = ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let Some(typ) = get(&args, &["typ", "modul", "karte"]).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string) else {
        return out(w, false, "Karte angeben (typ=PCD3.E110).", vec![]);
    };
    let Some(m) = cat.get(&typ).cloned() else { return out(w, false, format!("{typ} ist im Katalog nicht bekannt."), vec![]) };
    let want = match get(&args, &["station"]).map(str::trim).filter(|s| !s.is_empty()) {
        Some(_) => match station_id(&proj, &args) {
            Ok(id) => Some(id),
            Err(e) => return out(w, false, e, vec![]),
        },
        None => None,
    };
    // wohin die Karte kommt (eine CPU wird selbst eine SPS): gleich prüfen, gesteckt wird erst beim Klick ins Blatt,
    // Esc lässt nichts zurück
    let (target, note) = if m.kind == msplc::ModuleKind::Cpu {
        (None, format!("SPS {} {}", proj.next_tag(), m.typ))
    } else {
        match plan_plug(&cat, &proj, &m.typ, want) {
            Ok(x) => x,
            Err(e) => return out(w, false, e, vec![]),
        }
    };
    let Some(sym) = ps::overview_id(&crate::base::settings::company_dir(), &m.typ) else { return out(w, false, format!("Für {} gibt es kein Symbol.", m.typ), vec![]) };
    let mut o = crate::commands::exec_arg(w, "tool.place", Some(&sym));
    if o.ok {
        w.tool.plc_bind = Some(PlcBind { station: target.unwrap_or(0), slot: None, channel: None, plug: Some(Plug { typ: m.typ.clone(), station: target }) });
        o.message = format!("{note}: Klick ins Blatt setzt sie.");
    }
    o
}

/// Beim Öffnen eines Projekts (Programm): Bibliothek „Firma SPS“ auf den Stand bringen. Fehler bleiben still (die
/// SPS-Befehle melden sie dann selbst).
pub fn ensure_symbols_now(w: &mut Workspace) {
    if w.is_open() {
        let _ = ensure_symbols(w);
    }
}

/// Legt die Bibliothek „Firma SPS“ an oder erneuert sie und lädt die Symbole neu, wenn nötig.
pub(crate) fn ensure_symbols(w: &mut Workspace) -> Result<(), String> {
    let cat = plc_catalog();
    let (_, written) = ps::ensure_library(&crate::base::settings::company_dir(), &cat).map_err(|e| format!("SPS-Symbole konnten nicht angelegt werden: {e}"))?;
    if written || w.book.find(ps::TILE_ONE).is_none() {
        w.book = crate::base::symbols::SymbolBook::load(&crate::base::symbols::library_paths());
        // die Sitzung sucht Symbole (Kontaktplätze, Klemmen der Übersicht) in denselben Bibliotheken
        let libs: Vec<msformat::library::Library> = w.book.libraries().to_vec();
        if let Some(s) = w.session.as_mut() {
            s.symbol_lookup = Some(Box::new(move |id: &str| libs.iter().find_map(|l| l.find(id)).and_then(|p| msformat::library::SymbolFile::load(&p).ok())));
        }
    }
    Ok(())
}

fn core(tag: &str) -> String {
    tag.trim().trim_start_matches(['-', '=', '+']).to_uppercase()
}

/// Symbol-Id und Text für Station, Karte oder Kanal.
fn symbol_for(cat: &Catalog, st: &Station, b: &PlcBind) -> Result<(String, String), String> {
    let dir = crate::base::settings::company_dir();
    let Some(slot) = b.slot else {
        return ps::overview_id(&dir, &st.head).map(|id| (id, format!("Station {} ({})", st.tag, st.head))).ok_or_else(|| format!("Für {} gibt es kein Stationssymbol.", st.head));
    };
    let l = layout(cat, st);
    let m = msplc::assign::module_type(cat, st, &l, slot).ok_or_else(|| format!("In Steckplatz {slot} von {} steckt kein Modul.", st.tag))?;
    match &b.channel {
        Some(c) => {
            let ch = m.channel(c).ok_or_else(|| format!("{} hat keinen Kanal {c}.", m.typ))?;
            Ok((ps::tile_for(m, ch).0.to_string(), format!("{} {}", st.module_tag(slot), ch.name)))
        }
        None => ps::overview_id(&dir, &m.typ).map(|id| (id, format!("Kartenübersicht {} ({})", st.module_tag(slot), m.typ))).ok_or_else(|| format!("Für {} gibt es keine Kartenübersicht.", m.typ)),
    }
}

fn bind_args(proj: &PlcProject, cat: &Catalog, args: &[(String, String)]) -> Result<PlcBind, String> {
    let id = station_id(proj, args)?;
    let st = proj.station(id).expect("station_id prüft");
    let slot = slot_arg(args, &["steckplatz", "slot"])?;
    let channel = get(args, &["kanal", "channel"]).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    if channel.is_some() && slot.is_none() {
        return Err("Zum Kanal den Steckplatz angeben (steckplatz=2).".into());
    }
    let channel = match (&channel, slot) {
        (Some(c), Some(s)) => {
            let m = msplc::assign::module_type(cat, st, &layout(cat, st), s).ok_or_else(|| format!("In Steckplatz {s} steckt kein Modul."))?;
            Some(m.channel(c).map(|c| c.name.clone()).ok_or_else(|| format!("{} hat keinen Kanal {c}.", m.typ))?)
        }
        _ => None,
    };
    Ok(PlcBind { station: id, slot, channel, plug: None })
}

/// `plc.place`: Symbol an den Zeiger hängen: `station=-A1` die Station, mit `steckplatz=2` die Kartenübersicht, mit
/// `kanal=E3` die Kanal-Box. Der Klick setzt es; Kennzeichen, Klemmen, Texte und Verweise trägt [`apply_bind`] ein.
pub fn place(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if let Err(e) = ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let r = bind_args(&proj, &cat, &args).and_then(|b| {
        let st = proj.station(b.station).expect("bind_args prüft");
        if let Some(l) = already(w, st, &b, None) {
            return Err(already_msg(st, &b, &l));
        }
        symbol_for(&cat, st, &b).map(|(sym, what)| (sym, what, b))
    });
    match r {
        Err(e) => out(w, false, e, vec![]),
        Ok((sym, what, bind)) => {
            let mut o = crate::commands::exec_arg(w, "tool.place", Some(&sym));
            if o.ok {
                w.tool.plc_bind = Some(bind);
                o.message = format!("{what} am Zeiger: Klick ins Blatt setzt es, Esc bricht ab.");
            }
            o
        }
    }
}

// ------------------------------------------------------------------ Lesen: was steht im Schema

/// Ein SPS-Symbol im Schema.
#[derive(Clone, Debug)]
struct Drawn {
    sym: i64,
    page: i64,
    role: PlcRole,
    /// Kennzeichen ohne Vorzeichen, gross („A1.3“), Anlage und Ort
    txt: String,
    anl: String,
    ort: String,
    lage: String,
    /// Symbol-Id („SPU003“)
    sign: String,
}

/// Alle SPS-Symbole des Projekts (aus der Projektdatei, ohne Blätter zu laden).
fn drawn(w: &Workspace) -> Vec<Drawn> {
    let Some(s) = w.session.as_ref() else { return vec![] };
    let Some(p) = s.project() else { return vec![] };
    let pages: HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
    p.symbols()
        .filter_map(|r| {
            let sign = r.get_str("sign")?.trim().to_string();
            let role = ps::role_of(&sign).filter(|_| ps::is_plc_symbol(&sign))?;
            let page = *pages.get(&r.get_str("pge")?.trim().parse::<i64>().ok()?)?;
            let ken = r.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).and_then(|k| p.ken(k));
            let g = |k: &str| ken.and_then(|x| x.get_str(k)).map(|v| v.trim().to_string()).unwrap_or_default();
            Some(Drawn { sym: rec_index(r), page, role, txt: g("txt").to_uppercase(), anl: g("anl"), ort: g("ort"), lage: r.get_str("lage").unwrap_or_default().trim().to_string(), sign })
        })
        .collect()
}

/// Wo was gezeichnet ist (Lage „12.3“): Stationen und Karten nach Kennzeichen, Kanäle nach (Kennzeichen, Kanal).
#[derive(Default)]
pub(crate) struct DrawnIndex {
    /// Lage je Symbolnummer (Station und Karte sind an ihr Symbol gebunden)
    pub by_sym: HashMap<i64, String>,
    pub stations: HashMap<String, String>,
    pub cards: HashMap<String, String>,
    pub channels: HashMap<(String, String), String>,
}

impl DrawnIndex {
    pub fn card(&self, tag: &str) -> String {
        self.cards.get(&core(tag)).cloned().unwrap_or_default()
    }
    /// Lage über die Bindung, sonst über das Kennzeichen
    pub fn bound(&self, sym: Option<i64>, tag: &str, card: bool) -> String {
        sym.and_then(|s| self.by_sym.get(&s).cloned()).unwrap_or_else(|| if card { self.card(tag) } else { self.stations.get(&core(tag)).cloned().unwrap_or_default() })
    }
    pub fn channel(&self, tag: &str, ch: &str) -> String {
        self.channels.get(&(core(tag), ch.trim().to_uppercase())).cloned().unwrap_or_default()
    }
}

/// Alle gezeichneten SPS-Symbole mit Lage. Kanal-Boxen nur von geladenen Blättern (der Kanal steht im Feld).
pub(crate) fn drawn_index(w: &Workspace) -> DrawnIndex {
    let mut x = DrawnIndex::default();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    for d in drawn(w) {
        x.by_sym.insert(d.sym, d.lage.clone());
        // ein an Daten gebundenes Symbol gehört genau dieser Station oder Karte (über `by_sym`), nicht einer anderen
        // mit zufällig gleichem Kennzeichen
        if d.role != PlcRole::Channel && is_bound(&proj, d.sym) {
            continue;
        }
        match d.role {
            PlcRole::Station => {
                x.stations.insert(d.txt, d.lage);
            }
            PlcRole::Card => {
                x.cards.insert(d.txt, d.lage);
            }
            PlcRole::Channel => {
                let ch = parts(w, d.page, d.sym).0.get("sBez").map(|i| text_of(w, d.page, *i)).unwrap_or_default();
                if !ch.trim().is_empty() {
                    x.channels.insert((d.txt, ch.trim().to_uppercase()), d.lage);
                }
            }
        }
    }
    x
}

/// Kennzeichen mit Anlage und Ort für die Eingabe („=H01+SGK-A1.3“).
fn full_tag(anl: &str, ort: &str, txt: &str) -> String {
    let mut s = String::new();
    if !anl.is_empty() {
        s.push_str(&format!("={anl}"));
    }
    if !ort.is_empty() {
        s.push_str(&format!("+{ort}"));
    }
    s.push_str(&format!("-{txt}"));
    s
}

/// Wo die Station zu Hause ist (Anlage, Ort): wo ihr Stationssymbol oder eine ihrer Kartenübersichten gezeichnet ist.
fn home(all: &[Drawn], st: &Station, slots: &[String]) -> Option<(String, String)> {
    let t = core(&st.tag);
    all.iter().find(|d| d.role == PlcRole::Station && d.txt == t).or_else(|| all.iter().find(|d| d.role == PlcRole::Card && slots.contains(&d.txt))).map(|d| (d.anl.clone(), d.ort.clone()))
}

/// Objekte eines gesetzten Symbols auf seinem Blatt: Index je Feldart, Anschlüsse in Reihenfolge.
fn parts(w: &Workspace, page: i64, sym: i64) -> (HashMap<String, usize>, Vec<usize>) {
    let mut f = HashMap::new();
    let mut pins = Vec::new();
    if let Some(d) = w.session.as_ref().and_then(|s| s.doc(page)) {
        for (i, o) in d.objects.iter().enumerate() {
            if o.raw_int("sym") != Some(sym) {
                continue;
            }
            let k = o.raw_kind();
            if k == "sAns" {
                pins.push(i);
            } else {
                f.entry(k).or_insert(i);
            }
        }
    }
    (f, pins)
}

fn text_of(w: &Workspace, page: i64, i: usize) -> String {
    w.session.as_ref().and_then(|s| s.doc(page)).and_then(|d| d.objects.get(i)).and_then(|o| o.text()).unwrap_or_default()
}

/// Setzt einen Text nur, wenn er anders ist. Gibt zurück, ob sich etwas geändert hat.
fn put(w: &mut Workspace, page: i64, i: Option<usize>, t: &str) -> bool {
    let Some(i) = i else { return false };
    if text_of(w, page, i) == t {
        return false;
    }
    if let Some(s) = w.session.as_mut() {
        s.set_object_text(page, i, t);
    }
    w.touch(page);
    true
}

/// Ist das Symbol schon gezeichnet? Jede Station, Karte und jeder Kanal hat genau eine Darstellung dieser Art
/// (Hauptdarstellung einmal, Kanal einmal). Gibt den Ort zurück.
fn already(w: &Workspace, st: &Station, b: &PlcBind, skip: Option<i64>) -> Option<String> {
    let txt = match b.slot {
        None => core(&st.tag),
        Some(s) => core(&st.module_tag(s)),
    };
    let role = match (&b.slot, &b.channel) {
        (None, _) => PlcRole::Station,
        (Some(_), None) => PlcRole::Card,
        (Some(_), Some(_)) => PlcRole::Channel,
    };
    drawn(w)
        .into_iter()
        .filter(|d| Some(d.sym) != skip && d.role == role && d.txt == txt)
        .find(|d| match &b.channel {
            None => true,
            Some(c) => parts(w, d.page, d.sym).0.get("sBez").is_some_and(|i| text_of(w, d.page, *i).trim().eq_ignore_ascii_case(c)),
        })
        .map(|d| d.lage)
}

fn already_msg(st: &Station, b: &PlcBind, lage: &str) -> String {
    match (&b.slot, &b.channel) {
        (None, _) => format!("Die Station {} ist schon gezeichnet (/{lage}).", st.tag),
        (Some(s), None) => format!("Die Kartenübersicht {} ist schon gezeichnet (/{lage}). Sie steht nur einmal im Schema.", st.module_tag(*s)),
        (Some(s), Some(c)) => format!("{c} von {} ist schon gezeichnet (/{lage}). Jeder Kanal steht nur einmal im Schema.", st.module_tag(*s)),
    }
}

// ------------------------------------------------------------------ Texte aus den Daten

/// Texte eines Kanals: Signal und Stellung (mit Angabe am Modul), Adresse, Datenpunkt, Funktionstext.
fn channel_texts(cat: &Catalog, st: &Station, slot: u16, ch: &msplc::Channel) -> [String; 4] {
    let l = layout(cat, st);
    let u = st.uses_of(slot, &ch.name).into_iter().next();
    let setting = st.config_of(slot, &ch.name, l.rio).map(str::to_string);
    let mut sig = match (u.and_then(|u| u.signal), &setting) {
        (Some(s), _) => s.label().to_string(),
        (None, Some(k)) => ch.option(k).map(|o| o.signals.iter().map(|x| x.label()).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
        (None, None) if ch.signals.len() == 1 => ch.signals[0].label().to_string(),
        _ => String::new(),
    };
    if let Some(k) = &setting {
        let how = match ch.config {
            msplc::ConfigKind::Jumper => format!("Brücke {k}"),
            msplc::ConfigKind::Dip => ch.option(k).map(|o| o.detail.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| format!("DIP {k}")),
            _ => k.clone(),
        };
        sig = if sig.is_empty() { how } else { format!("{sig}, {how}") };
    }
    let addr = msplc::layout::address(&l, slot, ch.index).map(|a| format!("Adr {a}")).unwrap_or_default();
    [sig, addr, u.map(|u| u.dp.clone()).unwrap_or_default(), u.map(|u| u.text.clone()).unwrap_or_default()]
}

/// Kopfzeile einer Karte: Steckplatz und Adressbereich (RIO: Busadresse); Fusszeile: Brücken und Einstellungen.
fn card_texts(cat: &Catalog, st: &Station, slot: u16, m: &ModuleType) -> (String, String) {
    let l = layout(cat, st);
    let head = if l.rio {
        st.bus_addr.map(|a| format!("Bus {a}")).unwrap_or_default()
    } else {
        let lo = m.channels.iter().filter_map(|c| msplc::layout::address(&l, slot, c.index)).min();
        let hi = m.channels.iter().filter_map(|c| msplc::layout::address(&l, slot, c.index)).max();
        match (lo, hi) {
            (Some(a), Some(b)) => format!("Stpl. {slot}, Adr {a}–{b}"),
            _ => format!("Stpl. {slot}"),
        }
    };
    let mut parts: Vec<String> = Vec::new();
    let set: Vec<String> = m.channels.iter().filter_map(|c| st.config_of(slot, &c.name, l.rio).map(|k| format!("{} {k}", c.name))).collect();
    if !set.is_empty() {
        parts.push(format!("Stellungen: {}", set.join(", ")));
    }
    if let Some(map) = st.settings_of(slot, l.rio) {
        for (k, v) in map {
            let label = m.settings.iter().find(|s| &s.key == k).map(|s| s.label.clone()).unwrap_or_else(|| k.clone());
            parts.push(format!("{label}: {v}"));
        }
    }
    (head, parts.join("; "))
}

// ------------------------------------------------------------------ Nachführen

/// Modultyp je Symbol-Id der Firmenbibliothek (einmal je Durchgang lesen).
fn symbol_types() -> HashMap<String, String> {
    ps::symbol_types(&crate::base::settings::company_dir())
}

/// Nach jeder Änderung im Schema (Setzen, Einfügen, Löschen, Verschieben, Rückgängig; im Schritt der Änderung): die
/// SPS-Daten folgen der Zeichnung. Gelöschte Symbole nehmen ihre Karte mit, neue SPS- und Kartensymbole werden
/// übernommen, Kennzeichen (nach Pfad) und Kanal-Boxen folgen. Gibt die Zahl der Änderungen zurück.
pub(crate) fn follow_drawing(w: &mut Workspace) -> usize {
    let has_data = w.kp.as_ref().is_some_and(|k| !k.plc.stations.is_empty());
    if !has_data && drawn(w).iter().all(|d| d.role == PlcRole::Channel) {
        return 0;
    }
    follow_with(w, false)
}

fn follow_with(w: &mut Workspace, strict: bool) -> usize {
    let mut n = drop_deleted(w, strict) + bind_identity(w);
    n += adopt(w).len();
    n + boxes_follow_cards(w)
}

/// Beim Öffnen (ohne Rückgängig): Bibliothek auf Stand, dann wie nach einer Änderung. Daten, deren Symbol nicht (mehr)
/// im Schema steht (die Zeichnung wurde nicht gespeichert), fallen weg; ungebundene werden gebunden.
pub fn on_open(w: &mut Workspace) {
    if !w.is_open() {
        return;
    }
    let _ = ensure_symbols(w);
    let any = w.kp.as_ref().is_some_and(|k| !k.plc.stations.is_empty()) || drawn(w).iter().any(|d| d.role != PlcRole::Channel);
    if any && follow_with(w, true) > 0 {
        w.touch_all();
    }
}

/// Karte oder SPS, deren Symbol nicht mehr im Schema steht: die Karte fällt weg (mit ihrer Belegung). Eine SPS fällt
/// weg, wenn keine ihrer Karten mehr gezeichnet ist; sonst bleibt sie ohne Symbol (wieder setzen bindet sie). Nie
/// gezeichnete Daten (KI, Tabelle) bleiben. Zeigt das Symbol einen anderen Typ (im Schema getauscht), folgt der Typ;
/// `strict` (beim Öffnen): dann gehört die Nummer einem anderen Symbol (Zeichnung nicht gespeichert), also weg.
fn drop_deleted(w: &mut Workspace, strict: bool) -> usize {
    let Some(before) = w.kp.as_ref().map(|k| k.plc.clone()) else { return 0 };
    let types = symbol_types();
    let cat = plc_catalog();
    let here: HashMap<i64, (PlcRole, String)> = drawn(w).into_iter().map(|d| (d.sym, (d.role, types.get(&d.sign).cloned().unwrap_or_default()))).collect();
    let valid = |sym: i64, role: PlcRole, typ: &str| here.get(&sym).is_some_and(|(r, t)| *r == role && (!strict || t.is_empty() || t == typ));
    let mut proj = before.clone();
    // im Schema getauscht: der Typ folgt dem Symbol
    if !strict {
        for st in proj.stations.iter_mut() {
            if let Some((_, t)) = st.sym.and_then(|s| here.get(&s)).filter(|(_, t)| !t.is_empty() && cat.get(t).is_some()) {
                st.head = t.clone();
            }
            for p in st.modules.iter_mut() {
                if let Some((PlcRole::Card, t)) = p.sym.and_then(|s| here.get(&s)).filter(|(_, t)| !t.is_empty() && cat.get(t).is_some()) {
                    p.typ = t.clone();
                }
            }
        }
    }
    // SPS, die (auch) über gezeichnete Karten im Schema steht: fällt mit der letzten weg, wenn sie kein Symbol hat
    let drawn_cards: std::collections::HashSet<u32> = proj.stations.iter().filter(|st| st.modules.iter().any(|p| p.sym.is_some())).map(|st| st.id).collect();
    for st in proj.stations.iter_mut() {
        let lost: Vec<u16> = st.modules.iter().filter(|p| p.sym.is_some_and(|s| !valid(s, PlcRole::Card, &p.typ))).map(|p| p.slot).collect();
        st.modules.retain(|p| !lost.contains(&p.slot));
        st.uses.retain(|u| !lost.contains(&u.slot));
    }
    proj.stations.retain_mut(|st| {
        let role = if layout(&cat, st).rio { PlcRole::Card } else { PlcRole::Station };
        let still = st.modules.iter().any(|p| p.sym.is_some());
        match st.sym {
            Some(s) if !valid(s, role, &st.head) => {
                st.sym = None;
                // eine RIO-Station ist ihr Symbol; eine SPS bleibt, solange Karten von ihr gezeichnet sind
                role == PlcRole::Station && still
            }
            None if drawn_cards.contains(&st.id) && !still => false,
            _ => true,
        }
    });
    if proj == before {
        return 0;
    }
    w.mark_side();
    if let Some(kp) = w.kp.as_mut() {
        kp.plc = proj;
    }
    let _ = crate::plant::io::save_kp(w);
    1
}

/// Station und Karte sind an ihr Symbol gebunden (`sym`): das Kennzeichen im Blatt (von Hand, nach Pfad) gilt, die
/// Daten folgen. Gelöschte Symbole lösen die Bindung (die Daten bleiben). Ungebundene werden über das Kennzeichen
/// gebunden (ältere Projekte). Kennzeichen von SPS-Symbolen sind nicht fest (die Pfadregel darf sie ändern).
/// Gibt die Zahl der Änderungen zurück.
fn bind_identity(w: &mut Workspace) -> usize {
    let Some(before) = w.kp.as_ref().map(|k| k.plc.clone()) else { return 0 };
    let cat = plc_catalog();
    let all = drawn(w);
    let mut proj = before.clone();
    let role_of_station = |st: &Station| if layout(&cat, st).rio { PlcRole::Card } else { PlcRole::Station };
    // 1. gebundene: Kennzeichen aus dem Blatt
    for st in proj.stations.iter_mut() {
        let role = role_of_station(st);
        if let Some(s) = st.sym {
            match all.iter().find(|d| d.sym == s && d.role == role) {
                Some(d) if !d.txt.is_empty() && core(&st.tag) != d.txt => st.tag = format!("-{}", d.txt),
                Some(_) => {}
                None => st.sym = None,
            }
        }
        for p in st.modules.iter_mut() {
            if let Some(s) = p.sym {
                match all.iter().find(|d| d.sym == s && d.role == PlcRole::Card) {
                    Some(d) if !d.txt.is_empty() && core(&p.tag) != d.txt => p.tag = format!("-{}", d.txt),
                    Some(_) => {}
                    None => p.sym = None,
                }
            }
        }
    }
    // 2. ungebundene über das Kennzeichen (vor und nach Schritt 1), nur bei gleichem Typ: ein eingesetztes „-A1“ ist
    //    nicht die alte SPS „-A1“ eines anderen Typs
    let types = symbol_types();
    let same_typ = |d: &Drawn, typ: &str| types.get(&d.sign).is_none_or(|t| t == typ);
    let mut bound: std::collections::HashSet<i64> = proj.stations.iter().flat_map(|st| st.sym.into_iter().chain(st.modules.iter().filter_map(|p| p.sym))).collect();
    for (k, st) in proj.stations.iter_mut().enumerate() {
        let role = role_of_station(st);
        let old = before.stations.get(k).filter(|o| o.id == st.id);
        if st.sym.is_none() {
            let names: Vec<String> = [Some(core(&st.tag)), old.map(|o| core(&o.tag))].into_iter().flatten().collect();
            if let Some(d) = all.iter().find(|d| d.role == role && !bound.contains(&d.sym) && names.contains(&d.txt) && same_typ(d, &st.head)) {
                st.sym = Some(d.sym);
                bound.insert(d.sym);
            }
        }
        let tags: Vec<(usize, Vec<String>)> = st
            .modules
            .iter()
            .enumerate()
            .filter(|(_, p)| p.sym.is_none())
            .map(|(i, p)| (i, [Some(core(&st.module_tag(p.slot))), old.map(|o| core(&o.module_tag(p.slot)))].into_iter().flatten().collect()))
            .collect();
        for (i, names) in tags {
            let typ = st.modules[i].typ.clone();
            if let Some(d) = all.iter().find(|d| d.role == PlcRole::Card && !bound.contains(&d.sym) && names.contains(&d.txt) && same_typ(d, &typ)) {
                st.modules[i].sym = Some(d.sym);
                if st.modules[i].tag.is_empty() {
                    st.modules[i].tag = format!("-{}", d.txt);
                }
                bound.insert(d.sym);
            }
        }
    }
    // 3. Kennzeichen, die frühere Fassungen fest gemacht haben (-A1, -A1.2): wieder frei für die Pfadregel
    let plc_kens: Vec<i64> = {
        let s = w.session.as_ref();
        all.iter().filter(|d| d.role != PlcRole::Channel && auto_tag(&d.txt)).filter_map(|d| s.and_then(|s| msproject::xrefs::ken_of_sym(s, d.sym))).collect()
    };
    let unfix = w.kp.as_ref().is_some_and(|k| k.fixed_tags.iter().any(|f| plc_kens.contains(f)));
    if proj == before && !unfix {
        return 0;
    }
    w.mark_side();
    if let Some(kp) = w.kp.as_mut() {
        kp.plc = proj;
        kp.fixed_tags.retain(|f| !plc_kens.contains(f));
    }
    let _ = crate::plant::io::save_kp(w);
    1
}

/// Nach dem Speichern: hat es die Symbole neu nummeriert (nach dem Löschen), zeigen Stationen und Karten wieder auf
/// ihr Symbol. Die Projektdatei wird mitgeschrieben.
pub(crate) fn follow_renumbering(w: &mut Workspace) {
    let Some(map) = w.session.as_mut().and_then(|s| s.sym_renumbered.take()) else { return };
    let Some(kp) = w.kp.as_mut() else { return };
    let mut changed = false;
    let mut remap = |v: &mut Option<i64>| {
        if let Some(old) = *v {
            let new = map.get(&old).copied();
            if new != Some(old) {
                *v = new;
                changed = true;
            }
        }
    };
    for st in kp.plc.stations.iter_mut() {
        remap(&mut st.sym);
        for p in st.modules.iter_mut() {
            remap(&mut p.sym);
        }
    }
    if changed {
        let _ = crate::plant::io::save_kp(w);
    }
}

/// „A1“ oder „A1.2“: so hat eine frühere Fassung Station und Karte benannt und das Kennzeichen fest gemacht.
fn auto_tag(txt: &str) -> bool {
    let Some(rest) = txt.strip_prefix('A') else { return false };
    let mut parts = rest.split('.');
    let num = |x: Option<&str>| x.is_some_and(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()));
    let (a, b, c) = (parts.next(), parts.next(), parts.next());
    num(a) && (b.is_none() || num(b)) && c.is_none()
}

/// Kanal-Boxen folgen ihrer Karte über den Kontaktplatz (nicht nur über den Text): steht eine Box im Platz eines
/// Kanals der Kartenübersicht, bekommt sie Kennzeichen (mit Anlage und Ort) der Karte und den Kanal des Platzes.
fn boxes_follow_cards(w: &mut Workspace) -> usize {
    let cat = plc_catalog();
    let Some(proj) = w.kp.as_ref().map(|k| k.plc.clone()) else { return 0 };
    let all = drawn(w);
    let mut jobs: Vec<(i64, i64, String, String)> = Vec::new();
    for c in all.iter().filter(|d| d.role == PlcRole::Card && !d.txt.is_empty()) {
        let Some((id, slot)) = card_of(&cat, &proj, &c.txt) else { continue };
        let st = proj.station(id).expect("card_of liefert Stationen des Projekts");
        let Some(m) = msplc::assign::module_type(&cat, st, &layout(&cat, st), slot) else { continue };
        let slots = w.session.as_ref().and_then(|s| s.project()).and_then(|p| p.sym(c.sym)).map(que_slots).unwrap_or_default();
        for (i, (_, b)) in slots.iter().enumerate() {
            let (Some(b), Some(ch)) = (b, ps::slot_channel(m, i)) else { continue };
            let Some(bd) = all.iter().find(|d| d.sym == *b && d.role == PlcRole::Channel) else { continue };
            if bd.txt != c.txt || bd.anl != c.anl || bd.ort != c.ort {
                jobs.push((bd.page, bd.sym, full_tag(&c.anl, &c.ort, &c.txt), ch.name.clone()));
            }
        }
    }
    let mut n = 0;
    for (page, sym, tag, ch) in jobs {
        let _ = w.session.as_mut().map(|s| s.ensure_loaded(page));
        let (f, _) = parts(w, page, sym);
        n += put(w, page, f.get("sBez").copied(), &ch) as usize;
        n += put(w, page, f.get("sKen").copied(), &tag) as usize;
    }
    n
}

/// Wo eine Karte steckt: (Station, Steckplatz) zum Kennzeichen.
fn card_of(cat: &Catalog, proj: &PlcProject, txt: &str) -> Option<(u32, u16)> {
    for st in &proj.stations {
        let l = layout(cat, st);
        for s in &l.slots {
            if msplc::assign::module_type(cat, st, &l, s.slot).is_some() && core(&st.module_tag(s.slot)) == txt {
                return Some((st.id, s.slot));
            }
        }
        if l.rio && (core(&st.tag) == txt || core(&st.module_tag(0)) == txt) {
            return Some((st.id, 0));
        }
    }
    None
}

/// Führt alle SPS-Symbole nach den SPS-Daten nach: Kennzeichen (Anlage und Ort der Karte), Platz des Kanals auf der
/// Kartenübersicht, Klemmen, Texte, Steckplatz-Zeilen der Station. Gibt die Zahl der Änderungen zurück. Ohne eigenen
/// Rückgängig-Schritt (läuft im Schritt des Aufrufers).
pub fn sync(w: &mut Workspace) -> usize {
    let cat = plc_catalog();
    // die Zeichnung ist massgebend: Kennzeichen von Station und Karte folgen ihrem Symbol, Boxen ihrer Karte
    let mut n = bind_identity(w);
    n += boxes_follow_cards(w);
    let Some(proj) = w.kp.as_ref().map(|k| k.plc.clone()) else { return n };
    let mut all = drawn(w);
    if all.is_empty() {
        return n;
    }
    for p in all.iter().map(|d| d.page).collect::<std::collections::BTreeSet<_>>() {
        let _ = w.session.as_mut().map(|s| s.ensure_loaded(p));
    }
    // 1. Kanal-Boxen: Kennzeichen wie die Kartenübersicht (Anlage, Ort), damit sie zusammengehören
    for d in all.clone().iter().filter(|d| d.role == PlcRole::Channel && !d.txt.is_empty()) {
        let card = all.iter().find(|c| c.role == PlcRole::Card && c.txt == d.txt).cloned();
        let want = match card {
            Some(c) => (c.anl, c.ort),
            None => match card_of(&cat, &proj, &d.txt).and_then(|(id, _)| proj.station(id)).and_then(|st| home(&all, st, &[])) {
                Some(h) => h,
                None => continue,
            },
        };
        if (d.anl.clone(), d.ort.clone()) != want {
            let (f, _) = parts(w, d.page, d.sym);
            if put(w, d.page, f.get("sKen").copied(), &full_tag(&want.0, &want.1, &d.txt)) {
                n += 1;
            }
        }
    }
    all = drawn(w);
    // 2. Inhalte
    for d in &all {
        let (f, pins) = parts(w, d.page, d.sym);
        match d.role {
            PlcRole::Channel => {
                let Some((id, slot)) = card_of(&cat, &proj, &d.txt) else { continue };
                let st = proj.station(id).expect("card_of liefert Stationen des Projekts");
                let l = layout(&cat, st);
                let Some(m) = msplc::assign::module_type(&cat, st, &l, slot) else { continue };
                let name = text_of(w, d.page, f.get("sBez").copied().unwrap_or(usize::MAX));
                let Some(ch) = m.channel(name.trim()) else { continue };
                let [sig, addr, dp, txt] = channel_texts(&cat, st, slot, ch);
                for (k, t) in [("sBez", ch.name.clone()), ("sTx4", addr), ("sTx3", sig), ("sTx1", dp), ("sTx2", txt)] {
                    n += put(w, d.page, f.get(k).copied(), &t) as usize;
                }
                // in den Platz des Kanals auf der Kartenübersicht (bringt Klemmen und Verweis mit)
                let card = all.iter().find(|c| c.role == PlcRole::Card && c.txt == d.txt && c.anl == d.anl && c.ort == d.ort);
                let want = ps::channel_slot(m, &ch.name);
                if let (Some(c), Some(i)) = (card, want) {
                    let here = w.session.as_ref().and_then(|s| s.project()).and_then(|p| p.sym(c.sym)).map(|r| que_slots(r).get(i).map(|x| x.1) == Some(Some(d.sym))).unwrap_or(false);
                    if !here {
                        let s = w.session.as_mut().expect("Schema offen");
                        if s.assign_contact_at(d.sym, i).is_some() {
                            n += 1;
                        }
                        w.touch_all();
                    }
                }
                // Klemmennummern aus den Daten (dieselben wie im Platz der Übersicht; auch ohne Übersicht)
                let (_, terms) = ps::tile_for(m, ch);
                for (p, t) in pins.iter().zip(&terms) {
                    n += put(w, d.page, Some(*p), t) as usize;
                }
            }
            PlcRole::Card => {
                let Some((id, slot)) = card_of(&cat, &proj, &d.txt) else { continue };
                let st = proj.station(id).expect("card_of liefert Stationen des Projekts");
                let l = layout(&cat, st);
                let Some(m) = msplc::assign::module_type(&cat, st, &l, slot) else { continue };
                let (head, foot) = card_texts(&cat, st, slot, m);
                let at = all.iter().find(|s| s.role == PlcRole::Station && s.txt == core(&st.tag)).map(|s| format!("Station /{}", s.lage)).unwrap_or_default();
                for (k, t) in [("sTx4", head), ("sBem", foot), ("sLge", at)] {
                    n += put(w, d.page, f.get(k).copied(), &t) as usize;
                }
            }
            PlcRole::Station => {
                let Some(st) = proj.stations.iter().find(|s| core(&s.tag) == d.txt) else { continue };
                let bus = st.bus_addr.map(|a| format!("Bus-Adr {a}")).unwrap_or_default();
                n += put(w, d.page, f.get("sBez").copied(), &st.name) as usize;
                n += put(w, d.page, f.get("sTx4").copied(), &bus) as usize;
                // Zeile k = Steckplatz k der CPU: zeigt auf die Übersicht der Karte dort
                let rows = w.session.as_ref().and_then(|s| s.project()).and_then(|p| p.sym(d.sym)).map(|r| que_slots(r).len()).unwrap_or(0);
                for k in 0..rows {
                    let tag = core(&st.module_tag(k as u16));
                    let filled = st.module_at(k as u16).is_some();
                    let target = all.iter().find(|c| filled && c.role == PlcRole::Card && c.txt == tag).map(|c| c.sym);
                    if w.session.as_mut().is_some_and(|s| s.set_que_link(d.sym, k, target)) {
                        n += 1;
                        w.touch_all();
                    }
                }
            }
        }
    }
    if n > 0 {
        if let Some(s) = w.session.as_mut() {
            let _ = s.refresh_contact_mirror();
        }
        w.touch_all();
    }
    n
}

/// Nach dem Setzen eines SPS-Symbols: Kennzeichen (mit Anlage und Ort, wo die Station gezeichnet ist), dann
/// [`sync`] für Texte, Platz und Verweise. Gibt die Meldung zurück.
pub(crate) fn apply_bind(w: &mut Workspace, page: i64, range: std::ops::Range<usize>, b: &PlcBind) -> String {
    let cat = plc_catalog();
    // Karte setzen: erst jetzt stecken (Esc vorher lässt die Daten unberührt)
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
    let Some(st) = w.kp.as_ref().and_then(|k| k.plc.station(b.station)).cloned() else { return "Station gibt es nicht mehr.".into() };
    let l = layout(&cat, &st);
    let Some(sym) = w.session.as_ref().and_then(|s| s.doc(page)).and_then(|d| range.clone().find(|i| d.objects[*i].raw_kind() == "Symb").and_then(|i| d.objects[i].raw_int("sym"))) else {
        return String::new();
    };
    let all = drawn(w);
    let slots: Vec<String> = l.slots.iter().map(|s| core(&st.module_tag(s.slot))).collect();
    let (txt, what) = match b.slot {
        None => (core(&st.tag), format!("Station {}", st.tag)),
        Some(s) => (
            core(&st.module_tag(s)),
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
    put(w, page, f.get("sKen").copied(), &tag);
    if let Some(ch) = &b.channel {
        put(w, page, f.get("sBez").copied(), ch);
    }
    // Station und Karte an ihr Symbol binden (das Kennzeichen darf sich danach ändern, die Daten folgen)
    if b.channel.is_none() {
        w.mark_side();
        if let Some(stm) = w.kp.as_mut().and_then(|k| k.plc.station_mut(b.station)) {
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
    w.touch(page);
    format!("{what} gesetzt{linked}.")
}

/// `plc.refresh`: alle SPS-Symbole nach den SPS-Daten nachführen (ein Rückgängig-Schritt).
pub fn refresh(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    // Schema mit Kartenblättern: Kanalzeilen und Boxen mit altem Text auf dem Blatt zeigen wieder den `Sym`-Satz
    if let Some(d) = super::plcnative::derive(w, &super::plc::plc_catalog()) {
        w.checkpoint();
        let refs = super::plcnatdraw::sync_slot_refs(w);
        if d.mismatches.is_empty() && refs == 0 {
            w.drop_checkpoint();
            return out(w, true, "SPS aktuell.", vec![]);
        }
        let n: usize = w.session.as_mut().map(|s| d.mismatches.iter().map(|m| s.plc_show_sym_texts(m.sym)).sum()).unwrap_or(0);
        w.touch_all();
        // Nur Anzeigen auf den Stand der Daten gebracht: was dabei sichtbar wird (z.B. ein doppelter Datenpunkt, den ein
        // alter Blatttext verdeckt hat), ist ein Befund, keine Folge einer Änderung. Die Kanaltext-Reparatur darf es nicht
        // umnummerieren.
        w.follow_reset();
        let msg = match (n, refs) {
            (n, 0) => format!("{n} Texte nachgeführt."),
            (0, r) => format!("{r} Kartenverweise nachgeführt."),
            (n, r) => format!("{n} Texte und {r} Kartenverweise nachgeführt."),
        };
        return out(w, true, msg, vec![]);
    }
    w.checkpoint();
    w.mark_side();
    let mut took = adopt(w);
    // SPS ohne Symbol, ohne Karten und ohne Belegung: nichts geht verloren, sie verwirrt nur
    if let Some(kp) = w.kp.as_mut() {
        let empty: Vec<String> =
            kp.plc.stations.iter().filter(|s| s.sym.is_none() && s.modules.is_empty() && s.uses.is_empty() && s.holders.is_empty()).map(|s| format!("{} {} entfernt", s.tag, s.head)).collect();
        if !empty.is_empty() {
            kp.plc.stations.retain(|s| !(s.sym.is_none() && s.modules.is_empty() && s.uses.is_empty() && s.holders.is_empty()));
            let _ = crate::plant::io::save_kp(w);
            took.extend(empty);
        }
    }
    let n = sync(w) + took.len();
    // was nicht geht, sagen: Karten ohne SPS
    let open: Vec<String> = loose(w).into_iter().filter(|b| b.card).map(|b| format!("{} {}: {}", b.tag, b.typ, b.why)).collect();
    let open = if open.is_empty() { String::new() } else { format!(" Nicht gesteckt: {}.", open.join(", ")) };
    if n == 0 {
        w.drop_checkpoint();
        return out(w, true, format!("SPS-Symbole sind aktuell.{open}"), vec![]);
    }
    let mut msg = format!("SPS-Symbole nachgeführt ({n} Änderungen).{open}");
    if !took.is_empty() {
        msg = format!("{}. {msg}", took.join(", "));
    }
    out(w, true, msg, vec![])
}

/// Gezeichnete SPS-Symbole, die (noch) keine SPS sind: übernimmt [`adopt`] beim nächsten Nachziehen.
pub(crate) fn orphans(w: &Workspace) -> usize {
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    drawn(w).iter().filter(|d| d.role == PlcRole::Station && !is_bound(&proj, d.sym) && !proj.stations.iter().any(|s| s.sym.is_none() && core(&s.tag) == d.txt)).count() + {
        let types = symbol_types();
        drawn(w).iter().filter(|d| d.role == PlcRole::Card && !is_bound(&proj, d.sym) && card_of(&cat, &proj, &d.txt).is_none() && rio_symbol(&types, d)).count()
    }
}

fn is_bound(proj: &PlcProject, sym: i64) -> bool {
    proj.stations.iter().any(|st| st.sym == Some(sym) || st.modules.iter().any(|p| p.sym == Some(sym)))
}

/// Übersicht eines E-Line-Moduls (selbst eine Station)?
fn rio_symbol(types: &HashMap<String, String>, d: &Drawn) -> bool {
    types.get(&d.sign).and_then(|t| plc_catalog().get(t).map(|m| m.kind == msplc::ModuleKind::Rio)).unwrap_or(false)
}

/// Nach dem Setzen eines SPS-Symbols aus der Bibliothek: übernehmen und nachführen. Meldung, wenn etwas übernommen wurde.
pub(crate) fn adopt_placed(w: &mut Workspace) -> Option<String> {
    let took = adopt(w);
    if took.is_empty() {
        return None;
    }
    sync(w);
    Some(format!("{} gesetzt.", took.join(", ")))
}

/// Prinzipblätter (nach Titel oder Wahl) laden, damit [`on_principle`] sie sieht. Lädt jedes nur einmal.
pub fn load_principle(w: &mut Workspace) {
    let Some(s) = w.session.as_mut() else { return };
    let want: Vec<i64> = s.page_list().iter().map(|p| p.0).filter(|n| s.doc(*n).is_none() && s.is_principle_sheet(*n)).collect();
    for n in want {
        let _ = s.ensure_loaded(n);
    }
}

/// Blätter, auf denen SPS-Symbole auf einem Prinzipschema liegen (nur geladene Blätter): dort sind sie keine Geräte.
pub(crate) fn on_principle(w: &Workspace) -> Vec<i64> {
    let Some(s) = w.session.as_ref() else { return vec![] };
    s.page_list()
        .iter()
        .map(|p| p.0)
        .filter(|n| s.is_principle_sheet(*n))
        .filter(|n| s.doc(*n).is_some_and(|d| d.objects.iter().any(|o| o.raw_kind() == "Symb" && o.raw_get("symbol").is_some_and(|x| ps::is_plc_symbol(x.trim())))))
        .collect()
}

/// Eine Kanal-Box im Schema ohne Kanal (aus den Symbolen gesetzt, kopiert, Karte entfernt).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LooseBox {
    pub sym: i64,
    pub page: i64,
    pub lage: String,
    /// Kartenübersicht, die in keiner SPS steckt (sonst: Kanal-Box ohne Kanal)
    pub card: bool,
    /// Karte: Kennzeichen, Typ und warum sie nicht steckt
    pub tag: String,
    pub typ: String,
    pub why: String,
}

/// Warum eine Karte in keiner SPS steckt (kurz, für Reiter, Menü und Meldung).
fn unplugged_why(cat: &Catalog, proj: &PlcProject, m: &ModuleType) -> String {
    let fit: Vec<&Station> = proj.stations.iter().filter(|s| takes(s, m) && !layout(cat, s).rio).collect();
    if proj.stations.iter().all(|s| layout(cat, s).rio) {
        return "keine SPS im Schema".into();
    }
    match fit.len() {
        0 => format!("passt in keine SPS ({})", m.family.trim_start_matches("saia.").to_uppercase()),
        1 => "SPS voll".into(),
        _ => "mehrere SPS: Rechtsklick".into(),
    }
}

pub(crate) fn loose(w: &Workspace) -> Vec<LooseBox> {
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let all = drawn(w);
    let types = symbol_types();
    let cards = all.iter().filter(|d| d.role == PlcRole::Card && !is_bound(&proj, d.sym) && card_of(&cat, &proj, &d.txt).is_none()).map(|d| {
        let m = types.get(&d.sign).and_then(|t| cat.get(t));
        LooseBox {
            sym: d.sym,
            page: d.page,
            lage: d.lage.clone(),
            card: true,
            tag: if d.txt.is_empty() { String::new() } else { format!("-{}", d.txt) },
            typ: m.map(|m| m.typ.clone()).unwrap_or_default(),
            why: m.map(|m| unplugged_why(&cat, &proj, m)).unwrap_or_default(),
        }
    });
    let boxes = all
        .iter()
        .filter(|d| d.role == PlcRole::Channel)
        .filter(|d| {
            if d.txt.is_empty() || card_of(&cat, &proj, &d.txt).is_none() {
                return true;
            }
            // Kanal leer (nur auf geladenen Blättern zu sehen)
            let (f, _) = parts(w, d.page, d.sym);
            f.get("sBez").is_some_and(|i| text_of(w, d.page, *i).trim().is_empty())
        })
        .map(|d| LooseBox { sym: d.sym, page: d.page, lage: d.lage.clone(), card: false, tag: String::new(), typ: String::new(), why: String::new() });
    cards.chain(boxes).collect()
}

/// `plc.select`: Kanal-Box (`sym=…`) wählen und hinspringen.
pub fn select(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let Some(sym) = get(&args, &["sym"]).and_then(|s| s.trim().parse::<i64>().ok()) else { return out(w, false, "sym fehlt.", vec![]) };
    let Some(d) = drawn(w).into_iter().find(|d| d.sym == sym) else { return out(w, false, "Symbol nicht gefunden.", vec![]) };
    let _ = w.session.as_mut().map(|s| s.ensure_loaded(d.page));
    let range: Vec<usize> =
        w.session.as_ref().and_then(|s| s.doc(d.page)).map(|doc| doc.objects.iter().enumerate().filter(|(_, o)| o.raw_int("sym") == Some(sym)).map(|(i, _)| i).collect()).unwrap_or_default();
    let Some(&first) = range.first() else { return out(w, false, "Symbol nicht gefunden.", vec![]) };
    let sel: Vec<usize> = w.session.as_ref().and_then(|s| s.doc(d.page)).and_then(|doc| doc.group_of(first)).map(|(a, b)| (a..=b).collect()).unwrap_or(range);
    let items = w.page_items(d.page);
    let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for it in items.iter().filter(|it| it.obj.is_some_and(|o| sel.contains(&o))) {
        if let msformat::draw::Prim::Path { pts, .. } = &it.prim {
            for p in pts {
                bb = [bb[0].min(p[0]), bb[1].min(p[1]), bb[2].max(p[0]), bb[3].max(p[1])];
            }
        }
    }
    w.selection = sel.clone();
    w.sel_page = d.page;
    let focus = (bb[0] < bb[2]).then(|| [(bb[0] + bb[2]) / 2.0, (bb[1] + bb[3]) / 2.0]);
    w.goto = Some(crate::draw::xlink::Goto { page: d.page, selection: sel, focus, flash: focus.map(|_| bb), scroll: true, ..Default::default() });
    out(w, true, format!("/{}", d.lage), vec![])
}

/// Gezeichnete SPS- und Kartensymbole ohne Daten übernehmen (aus der Bibliothek gesetzt, eingefügt, kopiert). SPS:
/// eine je Symbol (oder die SPS ohne Symbol gleichen Typs). Karte: eine bekannte ungebundene Karte gleichen Typs,
/// sonst der Steckplatz aus dem Kennzeichen („-A1.3“), sonst die einzige passende SPS; sonst bleibt sie ungesteckt.
/// Gibt die Übernommenen zurück. Ohne eigenen Rückgängig-Schritt.
pub(crate) fn adopt(w: &mut Workspace) -> Vec<String> {
    let cat = plc_catalog();
    let types = symbol_types();
    let mut took = Vec::new();
    if drawn(w).iter().all(|d| d.role == PlcRole::Channel) {
        return took;
    }
    if w.kp.is_none() && !crate::plant::io::ensure_kp(w) {
        return took;
    }
    bind_identity(w);
    let all = drawn(w);
    let mut proj = w.kp.as_ref().expect("ensure_kp").plc.clone();
    let bound: std::collections::HashSet<i64> = proj.stations.iter().flat_map(|st| st.sym.into_iter().chain(st.modules.iter().filter_map(|p| p.sym))).collect();
    let mut retag: Vec<(i64, i64, String, String, String)> = Vec::new();
    // 1. Stationssymbole: eine Station je Symbol, Kennzeichen aus dem Blatt
    for d in all.iter().filter(|d| d.role == PlcRole::Station && !bound.contains(&d.sym)) {
        let Some(m) = types.get(&d.sign).and_then(|t| cat.get(t)) else { continue };
        // eine SPS ohne Symbol gleichen Typs (Symbol gelöscht und wieder gesetzt, ausgeschnitten und eingefügt): binden
        let free: Vec<u32> = proj.stations.iter().filter(|s| s.sym.is_none() && s.head == m.typ).map(|s| s.id).collect();
        if let [id] = free[..] {
            let st = proj.station_mut(id).expect("eben gelesen");
            st.sym = Some(d.sym);
            if !d.txt.is_empty() {
                st.tag = format!("-{}", d.txt);
            }
            took.push(format!("{} {} verbunden", st.tag, m.typ));
            continue;
        }
        let taken = proj.stations.iter().any(|s| core(&s.tag) == d.txt);
        let tag = if d.txt.is_empty() || taken { proj.next_tag() } else { format!("-{}", d.txt) };
        let id = proj.next_id();
        proj.stations.push(Station { id, tag: tag.clone(), family: m.family.clone(), head: m.typ.clone(), sym: Some(d.sym), ..Default::default() });
        if core(&tag) != d.txt {
            retag.push((d.page, d.sym, d.anl.clone(), d.ort.clone(), core(&tag)));
        }
        took.push(format!("{tag} {}", m.typ));
    }
    // 2. Kartenübersichten: in die SPS aus dem Kennzeichen („-A1.3“) oder in die einzige passende; sonst ungesteckt
    //    (Rechtsklick: In SPS stecken). Nie eine SPS von selbst anlegen.
    for d in all.iter().filter(|d| d.role == PlcRole::Card && !bound.contains(&d.sym)) {
        let Some(m) = types.get(&d.sign).and_then(|t| cat.get(t)).cloned() else { continue };
        if m.kind == msplc::ModuleKind::Rio {
            // ein E-Line-Modul ist selbst die Station
            let taken = proj.stations.iter().any(|s| core(&s.tag) == d.txt);
            let tag = if d.txt.is_empty() || taken { proj.next_tag() } else { format!("-{}", d.txt) };
            let id = proj.next_id();
            proj.stations.push(Station { id, tag: tag.clone(), family: m.family.clone(), head: m.typ.clone(), sym: Some(d.sym), ..Default::default() });
            if core(&tag) != d.txt {
                retag.push((d.page, d.sym, d.anl.clone(), d.ort.clone(), core(&tag)));
            }
            took.push(format!("{tag} {}", m.typ));
            continue;
        }
        // die Daten kennen die Karte schon (gleicher Typ, an kein Symbol gebunden): binden statt neu stecken
        let known: Vec<(u32, u16)> = proj.stations.iter().flat_map(|st| st.modules.iter().filter(|p| p.sym.is_none() && p.typ == m.typ).map(move |p| (st.id, p.slot))).collect();
        if let [(id, slot)] = known[..] {
            let st = proj.station_mut(id).expect("eben gelesen");
            if let Some(p) = st.module_at_mut(slot) {
                p.sym = Some(d.sym);
                if !d.txt.is_empty() {
                    p.tag = format!("-{}", d.txt);
                }
            }
            let tag = st.module_tag(slot);
            if core(&tag) != d.txt {
                retag.push((d.page, d.sym, d.anl.clone(), d.ort.clone(), core(&tag)));
            }
            took.push(format!("{tag} {} verbunden", m.typ));
            continue;
        }
        let mut placed: Option<(u32, u16)> = None;
        let wish = d.txt.rsplit_once('.').and_then(|(st, sl)| Some((proj.stations.iter().find(|s| core(&s.tag) == st && takes(s, &m))?.id, sl.parse::<u16>().ok()?)));
        if let Some((id, slot)) = wish {
            let mut p = proj.clone();
            if crate::plant::plc::plug(&cat, &mut p, id, &m.typ, Some(slot), "", false).is_ok() {
                proj = p;
                placed = Some((id, slot));
            }
        }
        if placed.is_none() {
            let fit: Vec<u32> = proj.stations.iter().filter(|s| takes(s, &m) && !layout(&cat, s).rio).map(|s| s.id).collect();
            if let [id] = fit[..] {
                let mut p = proj.clone();
                if let Ok((slot, _)) = plug_auto(&cat, &mut p, id, &m.typ) {
                    proj = p;
                    placed = Some((id, slot));
                }
            }
        }
        let Some((id, slot)) = placed else { continue };
        // das Kennzeichen aus dem Blatt, ausser es gehört schon einer anderen Karte (eingesetzte Vorlage, Kopie) oder
        // ist ein „-A1.2“ einer anderen SPS: dann das der SPS („-A2.0“)
        let stag = core(&proj.station(id).expect("eben gesteckt").tag);
        let taken = proj.stations.iter().any(|s| s.modules.iter().any(|p| !(s.id == id && p.slot == slot) && core(&s.module_tag(p.slot)) == d.txt));
        let foreign = auto_tag(&d.txt) && !d.txt.starts_with(&format!("{stag}."));
        let own = !d.txt.is_empty() && !taken && !foreign;
        let st = proj.station_mut(id).expect("eben gesteckt");
        if let Some(p) = st.module_at_mut(slot) {
            p.sym = Some(d.sym);
            p.tag = if own { format!("-{}", d.txt) } else { String::new() };
        }
        let tag = st.module_tag(slot);
        if core(&tag) != d.txt {
            retag.push((d.page, d.sym, d.anl.clone(), d.ort.clone(), core(&tag)));
        }
        took.push(format!("{tag} {} in {}", m.typ, st.tag));
    }
    if took.is_empty() {
        return took;
    }
    w.mark_side();
    w.kp.as_mut().expect("ensure_kp").plc = proj;
    let _ = crate::plant::io::save_kp(w);
    for (page, sym, anl, ort, txt) in retag {
        let _ = w.session.as_mut().map(|s| s.ensure_loaded(page));
        let (f, _) = parts(w, page, sym);
        put(w, page, f.get("sKen").copied(), &full_tag(&anl, &ort, &txt));
    }
    took
}

// ------------------------------------------------------------------ Rechtsklick: Karte stecken, Box lösen

/// Eine SPS, in die die gewählte Karte käme: Steckplatz (mit Modulträger), sonst warum nicht.
pub(crate) struct PlugTarget {
    pub station: u32,
    pub label: String,
    pub slot: Option<u16>,
    pub holder: Option<String>,
    pub why: &'static str,
}

/// Typ der Karte eines Kartensymbols.
fn card_type(w: &Workspace, sym: i64) -> Option<ModuleType> {
    let sign = w.session.as_ref()?.project()?.sym(sym)?.get_str("sign")?.trim().to_string();
    let t = symbol_types().get(&sign).cloned()?;
    plc_catalog().get(&t).cloned()
}

pub(crate) fn plug_targets(w: &Workspace, sym: i64) -> Vec<PlugTarget> {
    let cat = plc_catalog();
    let Some(m) = card_type(w, sym) else { return vec![] };
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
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

/// Freie Steckplätze, in die eine gesteckte Karte umziehen kann.
pub(crate) fn free_slots(w: &Workspace, station: u32, slot: u16) -> Vec<u16> {
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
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
            crate::plant::plc::plug(&cat, &mut p, station, &typ, Some(*s), "", false).is_ok()
        })
        .collect()
}

/// `plc.plug`: die gewählte Kartenübersicht in eine SPS stecken (`station=…`, wahlweise `steckplatz=…`). Das Symbol
/// bleibt die Karte; sein Kennzeichen gilt.
pub fn plug_selected(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let cat = plc_catalog();
    let Some((page, sym)) = selected_sym(w) else { return out(w, false, "Keine Karte gewählt.", vec![]) };
    let Some(d) = drawn(w).into_iter().find(|d| d.sym == sym && d.role == PlcRole::Card) else { return out(w, false, "Keine Karte gewählt.", vec![]) };
    let Some(m) = card_type(w, sym) else { return out(w, false, "Kartentyp unbekannt.", vec![]) };
    let mut proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    // steckt sie schon (andere SPS): herausnehmen, Einstellungen und Belegung ziehen mit
    let mut moved: Option<(msplc::project::Placed, Vec<msplc::project::ChannelUse>)> = None;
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
        Some(s) => crate::plant::plc::plug(&cat, &mut proj, id, &m.typ, Some(s), "", false).map(|(s, _)| s),
        None => plug_auto(&cat, &mut proj, id, &m.typ).map(|(s, _)| s),
    };
    let slot = match r {
        Ok(s) => s,
        Err(e) => return out(w, false, e, vec![]),
    };
    if !crate::plant::io::ensure_kp(w) {
        return out(w, false, "Keine Projektdatei.", vec![]);
    }
    w.checkpoint();
    w.mark_side();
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
    w.kp.as_mut().expect("ensure_kp").plc = proj;
    let _ = crate::plant::io::save_kp(w);
    if d.txt.is_empty() {
        let (f, _) = parts(w, page, sym);
        put(w, page, f.get("sKen").copied(), &full_tag(&d.anl, &d.ort, &core(&tag)));
    }
    sync(w);
    crate::plant::io::invalidate(w);
    out(w, true, format!("{tag} {} in {stag} Steckplatz {slot}.", m.typ), vec![page])
}

/// `plc.unlink`: die gewählte Kanal-Box vom Kanal lösen (Kennzeichen, Kanal und Texte leer).
pub fn unlink_selected(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    if super::plcnatdraw::is_native(w) && w.session.as_ref().is_some() {
        let o = super::plcnatdraw::unlink(w);
        if o.ok || super::plcnatdraw::selected_box(w).is_some() {
            return o;
        }
    }
    let Some((page, sym)) = selected_sym(w) else { return out(w, false, "Keine Kanal-Box gewählt.", vec![]) };
    if !drawn(w).iter().any(|d| d.sym == sym && d.role == PlcRole::Channel) {
        return out(w, false, "Keine Kanal-Box gewählt.", vec![]);
    }
    w.checkpoint();
    let (f, _) = parts(w, page, sym);
    let mut n = 0;
    for k in ["sBez", "sTx1", "sTx2", "sTx3", "sTx4", "sKen"] {
        n += put(w, page, f.get(k).copied(), "") as usize;
    }
    if n == 0 {
        w.drop_checkpoint();
        return out(w, true, "Die Box hat keinen Kanal.", vec![]);
    }
    if let Some(s) = w.session.as_mut() {
        let _ = s.refresh_contact_mirror();
    }
    w.touch_all();
    out(w, true, "Kanal gelöst.", vec![page])
}

// ------------------------------------------------------------------ Verknüpfen und Auswahl

/// Das gewählte SPS-Symbol (für die Verknüpfen-Zeile im Reiter „Steuerung“).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PlcSelection {
    /// „station“, „karte“, „kanal“
    pub role: String,
    pub page: i64,
    pub tag: String,
    pub channel: String,
    /// Station und Steckplatz, wenn das Kennzeichen zu einer Karte (oder Station) der Daten passt
    pub station: Option<u32>,
    pub slot: Option<u16>,
    /// Kanal-Box: liegt im Platz ihres Kanals auf der Kartenübersicht
    pub linked: bool,
    /// Anschlusszahl der Box (1, 2 oder Relais)
    pub shape: String,
    /// Kanal-Box: alle Kanäle aller Karten zur Auswahl (Doppelklick auf die Box)
    pub choices: Vec<ChannelChoice>,
}

/// Ein Kanal zur Auswahl für eine Kanal-Box.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ChannelChoice {
    pub station: u32,
    pub slot: u16,
    /// Kennzeichen der Karte („-A1.2“) und Typ
    pub card: String,
    pub typ: String,
    pub channel: String,
    /// DI, DO, AI, AO, UI …
    pub kind: String,
    pub terminals: String,
    pub address: Option<u32>,
    pub dp: String,
    /// wo der Kanal schon gezeichnet ist („12.3“), leer: frei
    pub drawn: String,
    /// die Box hat die passende Form (sonst wird sie beim Verknüpfen getauscht)
    pub fits: bool,
    /// mit dieser Box verknüpft
    pub current: bool,
}

/// Alle Kanäle aller Karten für die gewählte Box: Form, Belegung, wo gezeichnet.
fn choices(w: &Workspace, cat: &Catalog, proj: &PlcProject, sign: &str, sym: i64, tag: &str, channel: &str) -> Vec<ChannelChoice> {
    let idx = drawn_index(w);
    let here = w.session.as_ref().and_then(|s| s.project()).and_then(|p| p.sym(sym)).map(|r| r.get_str("lage").unwrap_or_default().trim().to_string()).unwrap_or_default();
    let mut v = Vec::new();
    for st in &proj.stations {
        let l = layout(cat, st);
        let slots: Vec<u16> = if l.rio { vec![0] } else { l.slots.iter().map(|s| s.slot).collect() };
        for slot in slots {
            let Some(m) = msplc::assign::module_type(cat, st, &l, slot) else { continue };
            let card = st.module_tag(slot);
            for ch in &m.channels {
                let (_, terms) = ps::tile_for(m, ch);
                let current = core(&card) == core(tag) && !tag.is_empty() && ch.name.eq_ignore_ascii_case(channel);
                let drawn = idx.channel(&card, &ch.name);
                v.push(ChannelChoice {
                    station: st.id,
                    slot,
                    card: card.clone(),
                    typ: m.typ.clone(),
                    channel: ch.name.clone(),
                    kind: ch.kind.code().into(),
                    terminals: terms.join(", "),
                    address: msplc::layout::address(&l, slot, ch.index),
                    dp: st.uses_of(slot, &ch.name).first().map(|u| u.dp.clone()).unwrap_or_default(),
                    drawn: if current && drawn == here { String::new() } else { drawn },
                    fits: ps::box_fits(sign, ch.kind),
                    current,
                });
            }
        }
    }
    v
}

fn selected_sym(w: &Workspace) -> Option<(i64, i64)> {
    let d = w.session.as_ref()?.doc(w.sel_page)?;
    let i = *w.selection.first()?;
    let (a, b) = d.group_of(i)?;
    let sym = d.objects[a..=b].iter().find(|o| o.raw_kind() == "Symb")?.raw_int("sym")?;
    Some((w.sel_page, sym))
}

/// Doppelklick: liegt eine Kanal-Box unter dem Zeiger, wird sie gewählt und `true` zurückgegeben (die Oberfläche
/// öffnet dann die Kanalauswahl).
pub(crate) fn pick_box_at(w: &mut Workspace, ev: &crate::draw::tools::InputEv) -> bool {
    let items = w.page_items(ev.page);
    let found = {
        let Some(s) = w.session.as_ref() else { return false };
        let Some(doc) = s.doc(ev.page) else { return false };
        // auf eine Linie oder einen Text der Box, sonst irgendwo in ihren Rahmen (man klickt in die Mitte)
        let inside = || {
            items.iter().find_map(|it| match (&it.prim, it.obj) {
                (msformat::draw::Prim::Path { pts, closed: true, .. }, Some(o)) if pts.len() >= 3 => {
                    let (x0, x1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
                    let (y0, y1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
                    let on = (x0..=x1).contains(&ev.x) && (y0..=y1).contains(&ev.y);
                    let plc = doc.objects.get(o).filter(|x| x.raw_kind() == "Symb").and_then(|x| x.raw_int("sym")).and_then(|sym| s.project()?.sym(sym)).is_some_and(|r| {
                        let g = r.get_str("sign").unwrap_or_default();
                        (ps::role_of(g.trim()) == Some(PlcRole::Channel) && ps::is_plc_symbol(g.trim())) || r.get_str("kind").is_some_and(|k| k.trim().starts_with("LAbb_"))
                    });
                    (on && plc).then_some(o)
                }
                _ => None,
            })
        };
        let as_box = |o: usize| {
            let (a, b) = doc.group_of(o)?;
            let sym = doc.objects[a..=b].iter().find(|x| x.raw_kind() == "Symb").and_then(|x| x.raw_int("sym"))?;
            let rec = s.project().and_then(|p| p.sym(sym));
            let sign = rec.and_then(|r| r.get_str("sign")).unwrap_or_default();
            let sign = sign.trim();
            let native = rec.and_then(|r| r.get_str("kind")).is_some_and(|k| k.trim().starts_with("LAbb_"));
            ((ps::is_plc_symbol(sign) && ps::role_of(sign) == Some(PlcRole::Channel)) || native).then_some((a, b))
        };
        crate::base::geometry::hit(&items, [ev.x, ev.y], ev.tol * 1.5, |o| doc.objects.get(o).is_some()).and_then(as_box).or_else(|| inside().and_then(as_box))
    };
    match found {
        Some((a, b)) => {
            w.selection = (a..=b).collect();
            w.sel_page = ev.page;
            true
        }
        None => false,
    }
}

pub fn selection(w: &Workspace) -> Option<PlcSelection> {
    if super::plcnatdraw::selected_box(w).is_some() {
        return super::plcnatdraw::selection(w);
    }
    let (page, sym) = selected_sym(w)?;
    let d = drawn(w).into_iter().find(|d| d.sym == sym)?;
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let (f, _) = parts(w, page, sym);
    let channel = f.get("sBez").map(|i| text_of(w, page, *i)).unwrap_or_default().trim().to_string();
    let sign = w.session.as_ref()?.project()?.sym(sym)?.get_str("sign").unwrap_or_default().trim().to_string();
    let (station, slot) = match d.role {
        PlcRole::Station => (proj.stations.iter().find(|s| core(&s.tag) == d.txt).map(|s| s.id), None),
        // eine Karte über ihre Bindung ans Symbol, sonst (und Boxen) über das Kennzeichen
        _ => proj
            .stations
            .iter()
            .find_map(|st| {
                st.modules.iter().find(|p| p.sym == Some(sym)).map(|p| (Some(st.id), Some(p.slot))).or_else(|| (st.sym == Some(sym) && d.role == PlcRole::Card).then_some((Some(st.id), Some(0))))
            })
            .or_else(|| card_of(&cat, &proj, &d.txt).map(|(a, b)| (Some(a), Some(b))))
            .unwrap_or((None, None)),
    };
    let linked = d.role == PlcRole::Channel && w.session.as_ref().and_then(|s| s.project()).and_then(|p| p.sym(sym)).and_then(msformat::session::xref::master_of).is_some();
    let role = match d.role {
        PlcRole::Station => "station",
        PlcRole::Card => "karte",
        PlcRole::Channel => "kanal",
    };
    let shape = match sign.as_str() {
        ps::TILE_TWO => "2",
        ps::TILE_RELAY | ps::TILE_CHANGEOVER => "relais",
        ps::TILE_ONE => "1",
        _ => "",
    };
    let tag = if d.txt.is_empty() { String::new() } else { format!("-{}", d.txt) };
    let choices = if d.role == PlcRole::Channel { choices(w, &cat, &proj, sign.as_str(), sym, &tag, &channel) } else { vec![] };
    Some(PlcSelection { role: role.into(), page, tag, channel, station, slot, linked, shape: shape.into(), choices })
}

/// `plc.link`: das gewählte SPS-Symbol mit Station, Karte oder Kanal verknüpfen (`station=-A1;steckplatz=0;kanal=E3`).
/// Passt die Form der Box nicht zum Kanal (zwei Anschlüsse nötig, Relais), wird sie getauscht.
pub fn link(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if super::plcnatdraw::selected_box(w).is_some() {
        return super::plcnatdraw::link(w, arg);
    }
    let Some(sel) = selection(w) else { return out(w, false, "Erst ein SPS-Symbol im Blatt wählen (Kanal-Box, Kartenübersicht oder Station).", vec![]) };
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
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
    let (sym_id, _) = match symbol_for(&cat, &st, &b) {
        Ok(x) => x,
        Err(e) => return out(w, false, e, vec![]),
    };
    let sign = selected_sym(w).and_then(|(_, s)| w.session.as_ref()?.project()?.sym(s)?.get_str("sign")).unwrap_or_default();
    // die Richtung muss passen (DI-Box nur auf Eingänge, DO-Box nur auf Ausgänge); die Form wird getauscht
    if let (Some(slot), Some(c)) = (b.slot, &b.channel) {
        let kind = msplc::assign::module_type(&cat, &st, &layout(&cat, &st), slot).and_then(|m| m.channel(c)).map(|ch| ch.kind);
        if let Some(k) = kind {
            if !ps::box_fits(sign.trim(), k) {
                let name = w.book.find(sign.trim()).map(|e| e.name.clone()).unwrap_or_else(|| sign.trim().to_string());
                return out(w, false, format!("{name}-Box passt nicht auf {c} ({}).", k.code()), vec![]);
            }
        }
    }
    w.checkpoint();
    w.mark_side();
    // falsche Form (oder andere Karte): Symbol tauschen, Lage bleibt
    if sign.trim() != sym_id {
        let o = crate::draw::insert::swap(w, Some(&sym_id));
        if !o.ok {
            w.rollback();
            return out(w, false, format!("Symbol konnte nicht getauscht werden: {}", o.message), vec![]);
        }
        // der Tausch ist ein eigener Schritt: in diesen falten (ein Rückgängig-Schritt für das Verknüpfen)
        w.fold_last_step();
    }
    let Some((page, sym)) = selected_sym(w) else {
        w.rollback();
        return out(w, false, "Auswahl ist verloren gegangen.", vec![]);
    };
    let range = w.session.as_ref().and_then(|s| s.doc(page)).and_then(|d| {
        let i = d.objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(sym))?;
        d.group_of(i).map(|(a, b)| a..b + 1)
    });
    let Some(range) = range else {
        w.rollback();
        return out(w, false, "Symbol nicht gefunden.", vec![]);
    };
    let msg = apply_bind(w, page, range, &b);
    out(w, true, msg.replace(" gesetzt", " verknüpft"), vec![page])
}

// ------------------------------------------------------------------ Blätter

fn form_arg(w: &Workspace, args: &[(String, String)]) -> Result<String, String> {
    get(args, &["formular", "vorlage"])
        .map(str::to_string)
        .filter(|f| !f.is_empty())
        .or_else(|| w.forms().first().map(|f| f.path.clone()))
        .ok_or_else(|| "Kein Formular gefunden (Ordner „Formulare“ neben den Symbolbibliotheken).".to_string())
}

/// Setzt Symbole (Id, Punkt, Bindung) aufs Blatt. Gibt die Zahl zurück.
fn put_symbols(w: &mut Workspace, num: i64, jobs: Vec<(String, [f64; 2], PlcBind)>) -> usize {
    let mut placed = 0;
    for (sym, at, b) in jobs {
        let Some(info) = w.book.find(&sym) else { continue };
        let Some(file) = w.book.symbol(&info.path) else { continue };
        let range = w.session.as_mut().and_then(|s| s.place_symbol(num, &file, at, None));
        if let Some(r) = range {
            apply_bind(w, num, r, &b);
            placed += 1;
        }
    }
    placed
}

/// `plc.sheet`: neues Blatt für eine Karte (`station=-A1;steckplatz=2`): links die Kartenübersicht, rechts alle
/// Kanäle als Boxen mit Platz für Klemmen und Feldgeräte darüber. `art=station`: Hardware-Übersicht der Station
/// (Stationssymbol und alle Kartenübersichten). `blatt=31;titel=…;formular=…` wahlweise.
pub fn sheet(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    // Schema in EWF Darstellung (oder Karte mit Typ verlangt): Kartenblatt mit Kanalzeilen
    let whole = get(&args, &["art"]).is_some_and(|a| a.trim().eq_ignore_ascii_case("station"));
    if !whole && (super::plcnatdraw::is_native(w) || get(&args, &["typ"]).is_some()) {
        return super::plcnatdraw::card_sheet(w, arg);
    }
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if let Err(e) = ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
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
    let m = if whole { None } else { msplc::assign::module_type(&cat, &st, &l, slot).cloned() };
    if !whole {
        match &m {
            None => return out(w, false, format!("In Steckplatz {slot} steckt kein Modul."), vec![]),
            Some(m) if m.channels.is_empty() => return out(w, false, format!("{} hat keine Kanäle (Kommunikations- oder Speichermodul): Kartenübersicht mit „Setzen“ einzeln setzen.", m.typ), vec![]),
            _ => {}
        }
    }
    let num = get(&args, &["blatt", "nummer"]).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or_else(|| w.next_page_num());
    let title = get(&args, &["titel"]).map(str::to_string).unwrap_or_else(|| match &m {
        Some(m) => format!("SPS-Karte {} {}", st.module_tag(slot), m.typ),
        None => format!("SPS-Station {} {}", st.tag, st.head),
    });
    let form = match form_arg(w, &args) {
        Ok(f) => f,
        Err(e) => return out(w, false, e, vec![]),
    };
    if let Err(e) = w.page_new(num, &title, &form) {
        return out(w, false, e, vec![]);
    }
    w.mark_side();
    let Some(h) = w.session.as_ref().and_then(|s| s.doc(num)).map(|d| d.header()) else { return out(w, false, "Blatt nicht geladen.", vec![]) };
    let [fx, fy, fw, fh] = h.frame;
    let (left, top) = (fx + 40.0, fy + fh - 60.0);
    let dir = crate::base::settings::company_dir();
    let mut jobs: Vec<(String, [f64; 2], PlcBind)> = Vec::new();
    match &m {
        Some(m) => {
            let card = PlcBind { station: id, slot: Some(slot), channel: None, plug: None };
            // Übersicht links; steht sie schon anderswo (Hardware-Übersicht), beginnen die Boxen links
            let here = already(w, &st, &card, None).is_none();
            if let (true, Some(ov)) = (here, ps::overview_id(&dir, &m.typ)) {
                jobs.push((ov, [left, top], card));
            }
            // Boxen rechts der Übersicht, darüber 220 pt für Klemmen und Feldgerät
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
            // Kartenübersichten in Steckplatz-Reihenfolge rechts davon, in Spalten von oben nach unten
            let (mut x, mut y) = (left + 400.0, top);
            for s in &l.slots {
                let Some(mt) = msplc::assign::module_type(&cat, &st, &l, s.slot) else { continue };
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
    w.touch(num);
    w.view_page = num;
    let note = match skipped {
        0 => String::new(),
        1 => " 1 Symbol war schon gezeichnet und ist verknüpft.".to_string(),
        n => format!(" {n} Symbole waren schon gezeichnet und sind verknüpft."),
    };
    let mut o = out(w, true, format!("Blatt {num} „{title}“ mit {placed} SPS-Symbolen erstellt.{note}"), vec![num]);
    o.changed = vec![num];
    o
}

// ------------------------------------------------------------------ Bildschirm-Hinweise

/// Graue Hinweise in leeren Feldern der SPS-Symbole eines Blatts (nur Bildschirm).
pub fn hints(w: &Workspace, page: i64) -> Vec<msformat::draw::Item> {
    let Some(s) = w.session.as_ref() else { return vec![] };
    let (Some(d), Some(p)) = (s.doc(page), s.project()) else { return vec![] };
    let roles: HashMap<i64, PlcRole> = p.symbols().filter_map(|r| Some((rec_index(r), ps::role_of(r.get_str("sign")?.trim())?))).collect();
    if roles.is_empty() {
        return vec![];
    }
    let mut out = Vec::new();
    for (i, o) in d.objects.iter().enumerate() {
        let Some(role) = o.raw_int("sym").and_then(|x| roles.get(&x)) else { continue };
        let k = o.raw_kind();
        if !o.text().unwrap_or_default().trim().is_empty() {
            continue;
        }
        if let Some(label) = ps::hint(*role, &k) {
            if let Some(prim) = msformat::draw::hint_prim(o, label) {
                out.push(msformat::draw::Item { prim, obj: Some(i) });
            }
        }
    }
    out
}
