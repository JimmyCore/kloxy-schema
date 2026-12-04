//! Company library „Firma SPS“: PLC symbols generated from the manufacturer records (`msplc`), drawn like the
//! representation of distributed devices in IEC 61082-1: one **main representation** per device with the
//! cross-references to its parts, and **secondary representations** where the parts are used (docs/sps-plan.md,
//! Nachtrag 2026-11-29, rework after the user's review).
//!
//! - Group C, station: one symbol per CPU and module holder type ([`MAIN_KIND`]). A row per slot; every row is a
//!   contact slot of type [`msformat::session::xref::CARD_SLOT`] that points to the overview of the card in that
//!   slot and shows its tag, type and place („-A1.3 PCD3.W340  /31.2“).
//! - Group U, card overviews: one symbol per module type ([`MAIN_KIND`]), main representation of the card: header
//!   with tag, type, slot and address range; a row per terminal (terminal, channel, possible signals); a contact
//!   slot per channel whose text is the place where the channel is drawn; supply and common terminals that no
//!   channel uses are real connection points on the left edge.
//! - Group K, channel boxes: secondary representation of one channel in a dash-dot PLC box (IEC 60617-02-01-04,
//!   boundary of a functional unit). Kinds `LKon_S1` … : a box with the card's tag goes to the slot of its channel
//!   on the card overview (the native contact mirror of the format), takes the terminal numbers from there and
//!   shows the place of the overview (`sLge`).
//!
//! Fields of a box: `sKen` card tag, `sLge` place of the card overview, `sBez` channel, `sTx4` address, `sTx3`
//! signal and setting, `sTx1` data point, `sTx2` function text. Empty fields show a grey hint on the screen
//! ([`hint`]), never on paper.
//!
//! Symbol ids are stable: overviews and station symbols keep their number in `<library>/ids.json` (new types are
//! appended), so drawings that use a symbol never point to another module after an update.

use msformat::raw::{Line, Record};
use msformat::symwrite::{write_library, DrawText, FieldSpec, GroupSpec, PinSpec, SymbolSpec};
use msplc::model::{Channel, Kind, ModuleKind, ModuleType, Role};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const LIB_NAME: &str = "Firma SPS";
pub const SECTOR: (&str, &str) = ("SP", "SPS");
/// Bump when the drawing of the generated symbols changes: the library is written again.
pub const GENERATION: u32 = 11;

/// Channel boxes (group K).
pub const TILE_ONE: &str = "SPK001";
pub const TILE_TWO: &str = "SPK002";
pub const TILE_RELAY: &str = "SPK003";
pub const TILE_CHANGEOVER: &str = "SPK004";
/// DO und AO: gleiche Form wie DI und AI, eigenes Symbol (die Box sagt, was sie ist)
pub const TILE_DO: &str = "SPK005";
pub const TILE_AO: &str = "SPK006";
/// alle Kanal-Boxen
pub const TILES: [&str; 6] = [TILE_ONE, TILE_DO, TILE_TWO, TILE_AO, TILE_RELAY, TILE_CHANGEOVER];

/// Passt ein Kanal dieser Art zur Box? Eingänge auf DI/AI, Ausgänge auf DO/AO/Relais; die Form (Anschlusszahl) wird
/// beim Zuweisen getauscht, die Richtung nicht.
pub fn box_fits(tile: &str, kind: Kind) -> bool {
    match tile.trim() {
        TILE_ONE => matches!(kind, Kind::Di | Kind::Ui | Kind::Uio),
        TILE_TWO => matches!(kind, Kind::Ai | Kind::Ui),
        TILE_AO => matches!(kind, Kind::Ao),
        TILE_DO | TILE_RELAY | TILE_CHANGEOVER => matches!(kind, Kind::Do | Kind::Relay | Kind::Triac | Kind::Uio),
        _ => false,
    }
}

/// Kind of the main representations (station, card): a device with contact slots.
pub const MAIN_KIND: &str = "MKon_A";

/// Contact type of a box shape (kind `LKon_<type>`, slot `<type>_0` on the card overview).
pub fn slot_type(tile: &str) -> &'static str {
    match tile {
        TILE_TWO | TILE_AO => "S2",
        TILE_RELAY => "SR",
        TILE_CHANGEOVER => "SW",
        _ => "S1",
    }
}

/// Does a library id belong to this library?
pub fn is_plc_symbol(id: &str) -> bool {
    id.starts_with("SPK") || id.starts_with("SPU") || id.starts_with("SPC")
}

/// What a PLC symbol on a page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlcRole {
    Station,
    Card,
    Channel,
}

pub fn role_of(id: &str) -> Option<PlcRole> {
    match id.get(..3)? {
        "SPC" => Some(PlcRole::Station),
        "SPU" => Some(PlcRole::Card),
        "SPK" => Some(PlcRole::Channel),
        _ => None,
    }
}

/// Grey screen hint for an empty field of a PLC symbol (what belongs there).
pub fn hint(role: PlcRole, field: &kxmodel::Field) -> Option<&'static str> {
    use kxmodel::Field as F;
    Some(match (role, field) {
        (PlcRole::Channel, F::Tag) => "BMK Karte",
        (PlcRole::Channel, F::Location) => "/Karte",
        (PlcRole::Channel, F::Desc) => "Kanal",
        (PlcRole::Channel, F::Text(4)) => "Adresse",
        (PlcRole::Channel, F::Text(3)) => "Signal",
        (PlcRole::Channel, F::Text(1)) => "Datenpunkt",
        (PlcRole::Channel, F::Text(2)) => "Funktionstext",
        (PlcRole::Card, F::Tag) => "BMK Karte",
        (PlcRole::Card, F::Text(4)) => "Steckplatz, Adressen",
        (PlcRole::Card, F::Location) => "/Station",
        (PlcRole::Station, F::Tag) => "BMK Station",
        (PlcRole::Station, F::Desc) => "Bezeichnung",
        (PlcRole::Station, F::Text(4)) => "Busadresse",
        _ => return None,
    })
}

/// Channel box: width, height (pt).
const W: f64 = 120.0;
const H: f64 = 56.0;
/// Dash-dot line of the PLC box.
const DASH_DOT: &str = "lkind 10_3_2_3";

fn n(v: f64) -> String {
    msformat::num::fmt_num(v)
}

fn field(kind: &str, rect: [f64; 4], size: f64, just: i32) -> FieldSpec {
    FieldSpec { kind: kind.into(), rect, size, just, ..Default::default() }
}

fn text(rect: [f64; 4], size: f64, t: &str) -> DrawText {
    DrawText { rect, size, text: t.to_string() }
}

/// A raw object for `SymbolSpec::extra` (contact slots and their terminal numbers).
fn obj(head: &str, lines: &[String], payload: Option<&str>) -> Record {
    let mut r = Record::new(format!("Obj {head}"));
    for l in lines {
        r.lines.push(Line::new(l.as_str()));
    }
    if let Some(t) = payload {
        let b = msformat::text::display_to_payload(t).into_bytes();
        r.lines.push(Line { text: format!("text {}", b.len()).into_bytes(), payload: Some(b) });
    }
    r
}

/// Contact slot `<type>_0` with its text place.
fn slot(typ: &str, rect: [f64; 4], size: f64) -> Record {
    obj("sQue", &["tfont ArialNarrow".into(), format!("tsize {}", n(size)), "tjust 0".into(), format!("kind {typ}_0"), format!("rect {}", msformat::num::fmt_nums(&rect))], None)
}

/// Terminal number of a slot (drawn where the slot's terminal is listed).
fn slot_pin(k: usize, rect: [f64; 4], name: &str) -> Record {
    obj("qPin", &["tsize 9".into(), format!("kind {k}"), format!("rect {}", msformat::num::fmt_nums(&rect))], Some(name))
}

/// Box frame and the fields common to all shapes; `wide` = text width left of a relay contact.
fn box_base(id: &str, name: &str, kind: &str, wide: f64) -> SymbolSpec {
    SymbolSpec {
        id: id.into(),
        name: name.into(),
        kind: format!("LKon_{kind}"),
        frame: [-2.0, -90.0, W + 4.0, 92.0],
        stream: vec!["lsize 0.5".into(), DASH_DOT.into(), format!("Rect 0-{} {} {}", n(H), n(W), n(H)), "lkind 0".into(), "lsize 0.25".into(), "Line 0-16 120-16".into(), "lsize 1".into()],
        fields: vec![
            field("sKen", [4.0, -13.0, 34.0, 11.0], 11.0, 0),
            field("sLge", [W - 34.0, -13.0, 30.0, 10.0], 10.0, 2),
            field("sBez", [4.0, -37.0, 50.0, 18.0], 16.0, 0),
            field("sTx4", [wide - 60.0, -32.0, 56.0, 11.0], 11.0, 2),
            field("sTx3", [4.0, -51.0, wide - 8.0, 10.0], 10.0, 0),
            field("sTx1", [0.0, -70.0, W, 11.0], 10.0, 0),
            field("sTx2", [0.0, -84.0, W, 11.0], 10.0, 0),
        ],
        ..Default::default()
    }
}

fn pin(name: &str, pt: [f64; 2], label: [f64; 4], just: i32) -> PinSpec {
    PinSpec { name: name.into(), pt, rect: label, size: 10.0, just, ..Default::default() }
}

/// The four box shapes. Pins on the top edge (field wiring from above), relay outputs also at the bottom.
pub fn tiles() -> Vec<(String, SymbolSpec)> {
    let mut one = box_base(TILE_ONE, "DI", "S1", W);
    one.pins = vec![pin("S", [60.0, 0.0], [63.0, -13.0, 20.0, 10.0], 0)];
    let mut dout = box_base(TILE_DO, "DO", "S1", W);
    dout.pins = one.pins.clone();
    let mut two = box_base(TILE_TWO, "AI", "S2", W);
    two.pins = vec![pin("S", [40.0, 0.0], [43.0, -13.0, 16.0, 10.0], 0), pin("B", [60.0, 0.0], [63.0, -13.0, 20.0, 10.0], 0)];
    let mut aout = box_base(TILE_AO, "AO", "S2", W);
    aout.pins = two.pins.clone();
    // relay: contact at x 100, texts left of it; the tag line stops before the contact
    let relay_stream = |extra: &[&str]| {
        let mut v = vec!["lsize 0.5".to_string(), DASH_DOT.into(), format!("Rect 0-{} {} {}", n(H), n(W), n(H)), "lkind 0".into(), "lsize 0.25".into(), "Line 0-16 84-16".into(), "lsize 1".into()];
        v.extend(extra.iter().map(|s| s.to_string()));
        v
    };
    let mut relay = box_base(TILE_RELAY, "Relais Schliesser", "SR", 84.0);
    relay.stream = relay_stream(&["Line 100 0 100-18", "Line 100-38 92-19", "Line 100-38 100-56"]);
    relay.fields.retain(|f| f.kind != "sLge");
    relay.fields.push(field("sLge", [44.0, -13.0, 36.0, 10.0], 10.0, 2));
    relay.pins = vec![pin("co", [100.0, 0.0], [103.0, -13.0, 16.0, 10.0], 0), pin("no", [100.0, -H], [103.0, -53.0, 16.0, 10.0], 0)];
    let mut co = box_base(TILE_CHANGEOVER, "Relais Wechsler", "SW", 76.0);
    co.stream = relay_stream(&["Line 100 0 100-18", "Line 100-18 93-38", "Line 100-40 100-56", "Line 84-56 84-38", "Line 84-38 92-38"]);
    co.fields.retain(|f| f.kind != "sLge");
    co.fields.push(field("sLge", [40.0, -13.0, 36.0, 10.0], 10.0, 2));
    co.pins = vec![pin("co", [100.0, 0.0], [103.0, -13.0, 16.0, 10.0], 0), pin("no", [100.0, -H], [103.0, -53.0, 16.0, 10.0], 0), pin("nc", [84.0, -H], [66.0, -53.0, 16.0, 10.0], 2)];
    vec![("001".into(), one), ("002".into(), two), ("003".into(), relay), ("004".into(), co), ("005".into(), dout), ("006".into(), aout)]
}

/// Speisung der SPS (Gruppe N): neutrales Netzgerät 230 V AC / 24 V DC. Eingänge L, N, PE oben, Ausgänge − und + unten
/// (+ rechts, damit L+ über M läuft, ohne Kreuzung).
pub const SUPPLY: &str = "SPN001";

pub fn supply() -> SymbolSpec {
    SymbolSpec {
        id: SUPPLY.into(),
        name: "Netzgerät 230 V AC / 24 V DC".into(),
        kind: "MGer_T".into(),
        frame: [-2.0, -82.0, 104.0, 84.0],
        stream: vec!["lsize 1".into(), "Rect 0-80 100 80".into(), "lsize 0.5".into(), "Line 0-80 100 0".into()],
        texts: vec![text([4.0, -34.0, 46.0, 11.0], 10.0, "230 V AC"), text([52.0, -66.0, 46.0, 11.0], 10.0, "24 V DC")],
        fields: vec![field("sKen", [-50.0, -14.0, 46.0, 12.0], 12.0, 2)],
        pins: vec![
            pin("L", [20.0, 0.0], [22.0, -12.0, 14.0, 10.0], 0),
            pin("N", [40.0, 0.0], [42.0, -12.0, 14.0, 10.0], 0),
            pin("PE", [80.0, 0.0], [82.0, -12.0, 18.0, 10.0], 0),
            pin("-", [20.0, -80.0], [22.0, -78.0, 10.0, 10.0], 0),
            pin("+", [40.0, -80.0], [42.0, -78.0, 10.0, 10.0], 0),
        ],
        ..Default::default()
    }
}

/// Which tile a channel gets and the terminal ids for its pins, in pin order.
pub fn tile_for(m: &ModuleType, ch: &Channel) -> (&'static str, Vec<String>) {
    let by_role = |r: Role| ch.terminals.iter().find(|t| t.role == r).map(|t| t.terminal.clone());
    if ch.kind == Kind::Relay {
        let co = by_role(Role::Common);
        let no = by_role(Role::Make);
        let nc = by_role(Role::Break);
        return match (co, no, nc) {
            (Some(c), Some(o), Some(b)) => (TILE_CHANGEOVER, vec![c, o, b]),
            (Some(c), Some(o), None) => (TILE_RELAY, vec![c, o]),
            // contact without roles (two terminals of one make contact)
            _ => (TILE_RELAY, ch.terminals.iter().take(2).map(|t| t.terminal.clone()).chain(ch.reference.first().cloned()).take(2).collect()),
        };
    }
    let output = matches!(ch.kind, Kind::Do | Kind::Ao | Kind::Triac);
    if let (Some(p), Some(q)) = (by_role(Role::Plus), by_role(Role::Minus)) {
        return (if output { TILE_AO } else { TILE_TWO }, vec![p, q]);
    }
    let signal = ch.terminals.first().map(|t| t.terminal.clone()).unwrap_or_default();
    let analogue = matches!(ch.kind, Kind::Ai | Kind::Ao | Kind::Ui);
    match (analogue, ch.reference.first()) {
        // the reference terminal nearest to the signal (W305: E3 has its own GND next to it)
        (true, Some(_)) => (if output { TILE_AO } else { TILE_TWO }, vec![signal.clone(), nearest_reference(m, ch, &signal)]),
        _ => (if output { TILE_DO } else { TILE_ONE }, vec![signal]),
    }
}

fn nearest_reference(m: &ModuleType, ch: &Channel, signal: &str) -> String {
    let pos = |id: &str| m.terminals.iter().position(|t| t.id == id).unwrap_or(0) as i64;
    let s = pos(signal);
    ch.reference.iter().min_by_key(|r| (pos(r) - s).abs() + if pos(r) < s { 1000 } else { 0 }).cloned().unwrap_or_default()
}

/// Index of a channel's slot on the card overview (channels whose terminals are not listed have none).
pub fn channel_slot(m: &ModuleType, channel: &str) -> Option<usize> {
    let listed = |ch: &Channel| tile_for(m, ch).1.first().is_some_and(|t| m.terminals.iter().any(|x| &x.id == t));
    let i = m.channels.iter().position(|c| c.name.eq_ignore_ascii_case(channel))?;
    listed(&m.channels[i]).then(|| m.channels[..i].iter().filter(|c| listed(c)).count())
}

/// Rückrichtung zu [`channel_slot`]: der Kanal im Kontaktplatz `i` der Kartenübersicht.
pub fn slot_channel(m: &ModuleType, i: usize) -> Option<&Channel> {
    let listed = |ch: &Channel| tile_for(m, ch).1.first().is_some_and(|t| m.terminals.iter().any(|x| &x.id == t));
    m.channels.iter().filter(|c| listed(c)).nth(i)
}

/// Card overview: width, header and column header height, row height.
const OW: f64 = 480.0;
const HEAD: f64 = 58.0;
const ROW: f64 = 20.0;

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max - 1).collect::<String>())
    }
}

/// Header of a main representation: frame, tag, type, column titles. Returns the spec and the y of the first row.
fn main_base(id: &str, m: &ModuleType, rows: usize, cols: &[(f64, &str)], width: f64, foot: bool) -> SymbolSpec {
    let h = HEAD + ROW * rows.max(1) as f64 + if foot { 18.0 } else { 0.0 };
    let mut stream = vec![
        "lsize 1".into(),
        format!("Rect 0-{} {} {}", n(h), n(width), n(h)),
        "lsize 0.5".into(),
        format!("Line 0-42 {}-42", n(width)),
        "lsize 0.25".into(),
        format!("Line 0-{} {}-{}", n(HEAD), n(width), n(HEAD)),
    ];
    for k in 1..rows {
        let y = HEAD + ROW * k as f64;
        stream.push(format!("Line 0-{} {}-{}", n(y), n(width), n(y)));
    }
    if foot {
        stream.push(format!("Line 0-{} {}-{}", n(h - 18.0), n(width), n(h - 18.0)));
    }
    stream.push("lsize 1".into());
    let mut texts = vec![text([130.0, -17.0, 190.0, 13.0], 12.0, &m.typ), text([6.0, -36.0, width - 12.0, 10.0], 9.0, &clip(&m.title, 90))];
    texts.extend(cols.iter().map(|(x, t)| text([*x, -54.0, 90.0, 9.0], 8.0, t)));
    SymbolSpec {
        id: id.into(),
        name: format!("{}: {}", m.typ, m.title),
        kind: MAIN_KIND.into(),
        frame: [-4.0, -h - 4.0, width + 8.0, h + 8.0],
        stream,
        texts,
        fields: vec![field("sKen", [6.0, -19.0, 120.0, 16.0], 15.0, 0), field("sTx4", [width - 154.0, -17.0, 148.0, 11.0], 10.0, 2)],
        ..Default::default()
    }
}

fn row_mid(k: usize) -> f64 {
    -HEAD - ROW * k as f64 - ROW / 2.0
}

/// Card overview (main representation of a card). A row per terminal; the first terminal of a channel carries the
/// channel's slot (its text is the place where the channel is drawn, its pins the channel's terminals); terminals
/// no channel box shows (supply, common) are connection points on the left edge.
pub fn overview(id: &str, m: &ModuleType) -> SymbolSpec {
    let rows = m.terminals.len();
    let mut s = main_base(id, m, rows, &[(6.0, "Kl."), (44.0, "Kanal"), (96.0, "Signal"), (300.0, "Bezug, weitere Kl."), (392.0, "Verweis")], OW, true);
    s.fields.push(field("sLge", [OW - 154.0, -36.0, 148.0, 10.0], 9.0, 2));
    s.fields.push(field("sBem", [6.0, -HEAD - ROW * rows.max(1) as f64 - 14.0, OW - 12.0, 10.0], 9.0, 0));
    let shown: Vec<(usize, &'static str, Vec<String>)> = m
        .channels
        .iter()
        .enumerate()
        .map(|(i, ch)| {
            let (tile, terms) = tile_for(m, ch);
            (i, tile, terms)
        })
        .collect();
    let row_of = |id: &str| m.terminals.iter().position(|t| t.id == id);
    let mut extra: Vec<(usize, Vec<Record>)> = Vec::new();
    for (i, tile, terms) in &shown {
        let ch = &m.channels[*i];
        let Some(first) = terms.first().and_then(|t| row_of(t)) else { continue };
        let y = row_mid(first);
        let mut recs = vec![slot(slot_type(tile), [392.0, y - 5.0, OW - 396.0, 10.0], 9.0)];
        for (k, t) in terms.iter().enumerate() {
            let rect = if k == 0 { [6.0, y - 5.0, 30.0, 10.0] } else { [300.0 + 26.0 * (k - 1) as f64, y - 5.0, 24.0, 10.0] };
            recs.push(slot_pin(k, rect, t));
        }
        s.texts.push(text([44.0, y - 5.0, 50.0, 10.0], 10.0, &ch.name));
        let sig = ch.signals.iter().map(|x| x.label()).collect::<Vec<_>>().join(", ");
        s.texts.push(text([96.0, y - 5.0, 200.0, 9.0], 8.0, &clip(&sig, 48)));
        extra.push((first, recs));
    }
    // channel slots in the order of the channels (slot index = channel index)
    s.extra = extra.into_iter().flat_map(|(_, r)| r).collect();
    let used: Vec<&String> = shown.iter().flat_map(|(_, _, t)| t.iter()).collect();
    let firsts: Vec<usize> = shown.iter().filter_map(|(_, _, t)| t.first().and_then(|x| row_of(x))).collect();
    for (k, t) in m.terminals.iter().enumerate() {
        let y = row_mid(k);
        if !firsts.contains(&k) {
            s.texts.push(text([44.0, y - 5.0, 240.0, 10.0], 10.0, &t.label));
        }
        if !used.contains(&&t.id) {
            s.pins.push(pin(&t.id, [0.0, y], [6.0, y - 5.0, 30.0, 10.0], 0));
        } else if !firsts.contains(&k) {
            s.texts.push(text([6.0, y - 5.0, 30.0, 10.0], 10.0, &t.id));
        }
    }
    s
}

/// Station symbol of a CPU or module holder: a row per slot, each a card slot that lists the card in it; the CPU's
/// own terminals (supply, if recorded) as connection points, its ports as text rows.
pub fn station_symbol(id: &str, m: &ModuleType) -> SymbolSpec {
    let slots = m.slots as usize;
    let rows = slots + m.terminals.len() + m.ports.len();
    let width = 360.0;
    let mut s = main_base(id, m, rows, &[(6.0, if m.kind == ModuleKind::Holder { "Platz" } else { "Stpl." }), (60.0, "Karte und Verweis")], width, false);
    s.fields.push(field("sBez", [6.0, -36.0, 220.0, 10.0], 9.0, 0));
    s.fields.push(field("sLge", [width - 154.0, -36.0, 148.0, 10.0], 9.0, 2));
    s.texts.retain(|t| t.rect[1] != -36.0);
    for k in 0..slots {
        let y = row_mid(k);
        s.texts.push(text([6.0, y - 5.0, 40.0, 10.0], 10.0, &k.to_string()));
        s.extra.push(slot(msformat::session::xref::CARD_SLOT, [60.0, y - 5.0, width - 66.0, 10.0], 10.0));
    }
    for (k, t) in m.terminals.iter().enumerate() {
        let y = row_mid(slots + k);
        s.pins.push(pin(&t.id, [0.0, y], [6.0, y - 5.0, 30.0, 10.0], 0));
        s.texts.push(text([60.0, y - 5.0, 200.0, 10.0], 10.0, &t.label));
    }
    for (k, p) in m.ports.iter().enumerate() {
        let y = row_mid(slots + m.terminals.len() + k);
        s.texts.push(text([6.0, y - 5.0, width - 12.0, 10.0], 10.0, &format!("{}  {}", p.name, p.protocol)));
    }
    s
}

// ------------------------------------------------------------------ Darstellung wie EWF eigene SPS-Arten
// (Umbau 2026-12-01, docs/sps-plan.md): Masse aus einem echten Anwenderschema, eigene Zeichnungen.
// Box `LAbb_inp`, Kanalzeile `lMod_000`, Karte `MMod_D`, Kartenverweis `LGer`, CPU/Träger `MMod_K`/`MGer_K`.
// Koordinaten wie dort: y nach oben, Ursprung der Box = Klemme unten Mitte, der Kanalzeile = linke obere Ecke.

/// Boxen (Gruppe B): unten/oben, 1 oder 2 Klemmen.
pub const BOX_DOWN: &str = "SPB001";
pub const BOX_DOWN_TWO: &str = "SPB002";
pub const BOX_UP: &str = "SPB003";
pub const BOX_UP_TWO: &str = "SPB004";
/// Kanalzeilen (Gruppe Z): 1 oder 2 Klemmen.
pub const ROW_ONE: &str = "SPZ001";
pub const ROW_TWO: &str = "SPZ002";
/// Kartenverweis im Steckplatz (Gruppe V).
pub const SLOT_REF: &str = "SPV001";
/// Masse der Box und der Kanalzeile.
pub const BOX_W: f64 = 136.0;
pub const BOX_H: f64 = 100.0;
pub const ROW_W: f64 = 720.0;
pub const ROW_H: f64 = 20.0;

/// Textstil der neuen SPS-Symbole: Helvetica wie im Anwenderschema.
fn helv() -> Option<msformat::style::Style> {
    let mut st = msformat::style::Style::initial();
    st.set(msformat::style::Attr::Tfont, "Helvetica");
    Some(st)
}

fn hfield(kind: &str, rect: [f64; 4], size: f64, just: i32) -> FieldSpec {
    FieldSpec { kind: kind.into(), rect, size, just, style: helv(), ..Default::default() }
}

fn hpin(name: &str, pt: [f64; 2], label: [f64; 4], size: f64) -> PinSpec {
    PinSpec { name: name.into(), pt, rect: label, size, just: 1, style: helv() }
}

/// Feld `sTyp` mit anderer Unterart (`her` Hersteller, `bem` Bemerkung) als freies Objekt mit festem Text.
fn typ_field(sub: &str, rect: [f64; 4], size: f64, just: i32, text: &str) -> Record {
    obj(
        "sTyp",
        &["tfont Helvetica".into(), format!("tsize {}", n(size)), format!("tjust {just}"), "tface 2".into(), format!("kind {sub}"), format!("rect {}", msformat::num::fmt_nums(&rect))],
        (!text.is_empty()).then_some(text),
    )
}

/// Box im Feldschema (`LAbb_inp`, auch für Ausgänge). `up`: Klemmen oben (Leitungen nach oben), sonst unten;
/// `two`: zwei Klemmen nebeneinander. Zeilen von der Klemme weg: Klemme, Adresse, Verweis + BMK der Karte,
/// Datenpunkt, Anlage, Beschreibung.
pub fn native_box(id: &str, name: &str, up: bool, two: bool) -> SymbolSpec {
    // y von der Klemmenseite aus gemessen; oben gespiegelt
    let y = |v: f64| if up { -v } else { v };
    let r = |x: f64, y0: f64, w: f64, h: f64| if up { [x, -y0 - h, w, h] } else { [x, y0, w, h] };
    let (hw, top) = (BOX_W / 2.0, BOX_H);
    let mut stream = vec!["lcaps 2".into(), "ljoin 1".into(), "lsize 1".into()];
    stream.push(format!("Rect {} {} {} {}", n(-hw), n(if up { -top } else { 0.0 }), n(BOX_W), n(top)));
    let cells: Vec<f64> = if two { vec![-20.0, 0.0] } else { vec![-10.0] };
    for x in &cells {
        stream.push(format!("Rect {} {} 20 20", n(*x), n(if up { -20.0 } else { 0.0 })));
    }
    stream.push("lsize 0.5".into());
    for v in [20.0, 40.0, 60.0, 75.0] {
        stream.push(format!("Line {} {} {} {}", n(-hw), n(y(v)), n(hw), n(y(v))));
    }
    let pins = if two {
        vec![hpin("0", [-10.0, 0.0], r(-17.5, 4.0, 15.0, 11.0), 11.0), hpin("1", [10.0, 0.0], r(2.5, 4.0, 15.0, 11.0), 11.0)]
    } else {
        vec![hpin("0", [0.0, 0.0], r(-7.5, 4.0, 15.0, 11.0), 11.0)]
    };
    let klemme_x = if two { -64.0 } else { -55.0 };
    SymbolSpec {
        id: id.into(),
        name: name.into(),
        kind: "LAbb_inp".into(),
        frame: if up { [-hw - 2.0, -top - 2.0, BOX_W + 4.0, top + 4.0] } else { [-hw - 2.0, -2.0, BOX_W + 4.0, top + 4.0] },
        stream,
        texts: vec![text(r(klemme_x, 4.0, 42.0, 11.0), 11.0, "Klemme")],
        fields: vec![
            hfield("sKen", r(-20.0, 44.0, 60.0, 11.0), 11.0, 0),
            hfield("sLge", r(-64.0, 45.0, 40.0, 9.0), 9.0, 2),
            hfield("sBez", r(-hw, 24.0, BOX_W, 11.0), 11.0, 1),
            hfield("sTx1", r(-hw, 64.0, BOX_W, 9.0), 9.0, 1),
            hfield("sTx2", r(-hw, 76.0, BOX_W, 9.0), 9.0, 1),
            hfield("sTx3", r(-hw, 86.0, BOX_W, 9.0), 9.0, 1),
        ],
        pins,
        ..Default::default()
    }
}

/// Kanalzeile auf dem Kartenblatt (`lMod_000`; die Nummer setzt das Zeichnen je Kanal). Spalten: Verweis auf die Box,
/// Adresse, Datenpunkt, Klemme (Anschlusspunkt links in der Klemmenspalte), Anlage, Beschreibung.
pub fn native_row(id: &str, name: &str, two: bool) -> SymbolSpec {
    let mut stream: Vec<String> = vec!["lcaps 2".into(), "ljoin 1".into(), "lsize 0.25".into()];
    for x in [40.0, 120.0, 300.0, 320.0] {
        stream.push(format!("Line {} 0 {}-{}", n(x), n(x), n(ROW_H)));
    }
    stream.extend([
        "Line 0 0 320 0".into(),
        format!("Line 0-{} 320-{}", n(ROW_H), n(ROW_H)),
        "lsize 0.0625".into(),
        format!("Line 320 0 {} 0", n(ROW_W)),
        format!("Line 320-{} {}-{}", n(ROW_H), n(ROW_W), n(ROW_H)),
    ]);
    let pins = if two {
        vec![hpin("0", [300.0, -6.0], [302.0, -10.0, 17.0, 8.0], 7.0), hpin("1", [300.0, -15.0], [302.0, -19.0, 17.0, 8.0], 7.0)]
    } else {
        vec![hpin("0", [300.0, -10.0], [302.0, -15.0, 17.0, 9.0], 9.0)]
    };
    SymbolSpec {
        id: id.into(),
        name: name.into(),
        kind: "lMod_000".into(),
        frame: [-1.0, -ROW_H - 1.0, ROW_W + 2.0, ROW_H + 2.0],
        stream,
        fields: vec![
            hfield("sLge", [4.0, -15.0, 34.0, 9.0], 9.0, 2),
            hfield("sBez", [43.0, -15.0, 75.0, 9.0], 9.0, 0),
            hfield("sTx1", [123.0, -15.0, 175.0, 9.0], 9.0, 0),
            hfield("sTx2", [324.0, -15.0, 196.0, 9.0], 9.0, 0),
            hfield("sTx3", [522.0, -15.0, 196.0, 9.0], 9.0, 0),
        ],
        pins,
        ..Default::default()
    }
}

/// „Modul (16DI)“, „Modul (04AI/02AO)“: Kanäle je Klasse, wie im Anwenderschema angeschrieben.
fn module_label(m: &ModuleType) -> String {
    let parts: Vec<String> = msplc::IoClass::ALL
        .iter()
        .filter_map(|c| match m.capacity(*c) {
            0 => None,
            k => Some(format!("{k:02}{}", serde_json::to_value(c).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default())),
        })
        .collect();
    format!("Modul ({})", parts.join("/"))
}

/// Karte (`MMod_D`, Hauptsymbol mit BMK und Typ): Block 40 breit links, Rahmen 320 breit um die Kanalzeilen (je 20
/// hoch, ab dem Ursprung nach unten, um 40 eingerückt), darunter die Klemmen, die kein Kanal zeigt (Speisung, Bezug)
/// als Anschlüsse mit ihrer Beschriftung.
pub fn native_card(id: &str, m: &ModuleType) -> SymbolSpec {
    let rows = m.channels.len().max(1) as f64;
    let body = ROW_H * rows;
    let free = foot_terminals(m);
    let foot = if free.is_empty() { 0.0 } else { 40.0 };
    let h = body + foot;
    let mut stream: Vec<String> = vec!["lcaps 2".into(), "ljoin 1".into(), "lsize 1".into(), format!("Rect 0-{} 40 {}", n(h), n(h)), format!("Rect 40-{} 320 {}", n(h), n(h))];
    let mut texts = Vec::new();
    let mut pins = Vec::new();
    if !free.is_empty() {
        stream.push("lsize 0.5".into());
        stream.push(format!("Line 40-{} 360-{}", n(h - 15.0), n(h - 15.0)));
        stream.push("lsize 1".into());
        for (k, t) in free.iter().enumerate() {
            let x = 110.0 + 20.0 * k as f64;
            stream.push(format!("Rect {}-{} 20 15", n(x), n(h)));
            texts.push(text([x, -h + 20.0, 20.0, 9.0], 9.0, &t.label));
            pins.push(hpin(&t.id, [x + 10.0, -h], [x + 2.0, -h + 3.0, 16.0, 9.0], 9.0));
        }
    }
    SymbolSpec {
        id: id.into(),
        name: format!("{}: {}", m.typ, module_label(m)),
        kind: "MMod_D".into(),
        frame: [-112.0, -h - 2.0, 474.0, h + 4.0],
        stream,
        texts,
        typ: m.typ.clone(),
        fields: vec![hfield("sKen", [-110.0, -12.0, 106.0, 11.0], 11.0, 2), FieldSpec { sample: m.typ.clone(), ..hfield("sTyp", [-110.0, -22.0, 106.0, 9.0], 9.0, 2) }],
        extra: vec![typ_field("her", [-110.0, -31.0, 106.0, 9.0], 9.0, 2, &short_maker(m)), typ_field("bem", [-110.0, -40.0, 106.0, 9.0], 9.0, 2, &module_label(m))],
        pins,
        ..Default::default()
    }
}

/// Hersteller kurz, wie auf dem Gerät („SAIA“ statt „Saia-Burgess Controls (Honeywell)“).
fn short_maker(m: &ModuleType) -> String {
    m.maker.split(|c: char| c.is_whitespace() || c == '-').next().unwrap_or("").to_uppercase()
}

/// Klemmen einer Kanalzeile: die Klemmen des Kanals, dazu sein eigener Bezug. Nennt der Katalog den Bezug als
/// Beschriftung („GND“, mehrere Klemmen), ist es die Bezugsklemme direkt nach der Signalklemme (W380: X0.0 CH0,
/// X0.1 GND, im Anwenderschema „0/0 0/1“); ein Bezug, den nur dieser Kanal nennt, ebenso.
pub fn row_terminals(m: &ModuleType, c: &Channel) -> Vec<String> {
    let mut out: Vec<String> = c.terminals.iter().map(|t| t.terminal.clone()).collect();
    let shared = |r: &str| m.channels.iter().filter(|o| o.reference.iter().any(|x| x == r)).count() > 1;
    for r in &c.reference {
        if m.terminals.iter().any(|t| &t.id == r) && !shared(r) && !out.contains(r) {
            out.push(r.clone());
        }
    }
    // nur wenn das Muster für jeden Kanal der Karte gilt (sonst läge beim E165 die Speiseklemme 16 „L“ hinter E15)
    let next_ref = |c: &Channel| -> Option<String> {
        let first = c.terminals.first()?;
        let i = m.terminals.iter().position(|t| t.id == first.terminal)?;
        let next = m.terminals.get(i + 1)?;
        (c.terminals.len() == 1 && c.reference.iter().any(|r| *r == next.label || *r == next.id)).then(|| next.id.clone())
    };
    if m.channels.iter().all(|o| next_ref(o).is_some()) {
        if let Some(id) = next_ref(c).filter(|id| !out.contains(id)) {
            out.push(id);
        }
    }
    out
}

/// Klemmen der Karte, die keine Kanalzeile zeigt: Speisung und gemeinsame Bezüge.
pub fn foot_terminals(m: &ModuleType) -> Vec<&msplc::model::Terminal> {
    let in_row: Vec<String> = m.channels.iter().flat_map(|c| row_terminals(m, c)).collect();
    m.terminals.iter().filter(|t| !in_row.contains(&t.id)).collect()
}

/// Kartenverweis im Steckplatz einer CPU oder eines Trägers (`LGer`, verweist auf die Karte): BMK, Verweis, Typ.
pub fn slot_ref() -> SymbolSpec {
    SymbolSpec {
        id: SLOT_REF.into(),
        name: "E/A Kartenverweis".into(),
        kind: "LGer".into(),
        frame: [-1.0, -1.0, 122.0, 34.0],
        stream: vec!["lsize 0.5".into(), "Line 0 32 120 32".into()],
        fields: vec![hfield("sKen", [4.0, 14.0, 60.0, 12.0], 11.0, 0), hfield("sLge", [4.0, 4.0, 40.0, 9.0], 9.0, 0), hfield("sTyp", [56.0, 17.0, 62.0, 9.0], 9.0, 2)],
        ..Default::default()
    }
}

/// Höhe des CPU-/Trägersymbols (Steckplatzreihen und Klemmen links).
fn station_height(m: &ModuleType) -> f64 {
    (220.0f64).max(16.0 * m.terminals.len() as f64 + 120.0)
}

/// Linke untere Ecke des Kartenverweis-Felds für Steckplatz `k` im CPU-/Trägersymbol, relativ zum Einfügepunkt (dort
/// sitzt der Kartenverweis [`SLOT_REF`]). `None` für einen Steckplatz, den das Gerät nicht hat.
pub fn station_slot_ref_at(m: &ModuleType, k: usize) -> Option<[f64; 2]> {
    let slots = m.slots.max(1) as usize;
    if k >= slots {
        return None;
    }
    let per_row = slots.div_ceil(2).max(1);
    let (row, col) = (k / per_row, k % per_row);
    let col = if row == 0 { col } else { per_row - 1 - col };
    let h = station_height(m);
    Some([60.0 + 120.0 * col as f64, if row == 0 { -92.0 } else { -h + 60.0 }])
}

/// CPU oder Träger als Gerät (`MMod_K` bzw. `MGer_K`): Gehäuse mit den Steckplätzen in zwei Reihen (oben 0 … von links,
/// unten weiter von rechts, wie auf dem Gerät), je Steckplatz ein Feld für den Kartenverweis; Klemmen links.
pub fn native_station(id: &str, m: &ModuleType) -> SymbolSpec {
    let slots = m.slots.max(1) as usize;
    let per_row = slots.div_ceil(2).max(1);
    let (sw, left) = (120.0, 60.0);
    let w = left + sw * per_row as f64 + 20.0;
    let h = station_height(m);
    let mut stream: Vec<String> = vec!["lcaps 2".into(), "ljoin 1".into(), "lsize 1".into(), format!("Rect 0-{} {} {}", n(h), n(w), n(h)), "lsize 0.5".into()];
    let mut texts = Vec::new();
    for k in 0..slots {
        let (row, col) = (k / per_row, k % per_row);
        // untere Reihe von rechts nach links (wie die Steckplätze am Gerät umlaufen)
        let col = if row == 0 { col } else { per_row - 1 - col };
        let [x, ref_y] = station_slot_ref_at(m, k).unwrap_or([left + sw * col as f64, -92.0]);
        let cell_y = if row == 0 { -60.0 } else { -h };
        stream.push(format!("Rect {} {} {} 60", n(x), n(cell_y), n(sw)));
        stream.push(format!("Rect {} {} {} 32", n(x), n(ref_y), n(sw)));
        let label_y = if row == 0 { -14.0 } else { -h + 4.0 };
        let num_y = if row == 0 { -40.0 } else { -h + 18.0 };
        texts.push(text([x, label_y, sw, 10.0], 10.0, "E/A Steckplatz"));
        texts.push(text([x, num_y, sw, 22.0], 22.0, &k.to_string()));
    }
    let mut pins = Vec::new();
    for (k, t) in m.terminals.iter().enumerate() {
        let y = -110.0 - 16.0 * k as f64;
        stream.push(format!("Rect 0 {} 18 16", n(y - 8.0)));
        pins.push(hpin(&t.id, [0.0, y], [2.0, y - 5.0, 14.0, 9.0], 9.0));
        texts.push(text([20.0, y - 5.0, 36.0, 9.0], 9.0, &t.label));
    }
    let mid = -h / 2.0;
    SymbolSpec {
        id: id.into(),
        name: format!("{}: {}", m.typ, if m.kind == ModuleKind::Holder { "Modulträger" } else { "CPU" }),
        kind: if m.kind == ModuleKind::Holder { "MGer_K".into() } else { "MMod_K".into() },
        frame: [-2.0, -h - 2.0, w + 4.0, h + 4.0],
        stream,
        texts,
        typ: m.typ.clone(),
        fields: vec![hfield("sKen", [-64.0, -12.0, 60.0, 12.0], 12.0, 2), FieldSpec { sample: m.typ.clone(), ..hfield("sTyp", [left + 10.0, mid - 2.0, 200.0, 18.0], 18.0, 0) }],
        extra: vec![typ_field("her", [left + 10.0, mid - 14.0, 120.0, 9.0], 9.0, 0, &short_maker(m))],
        pins,
        ..Default::default()
    }
}

/// Symbole einer Gruppe: (Pfad in der Bibliothek, Symbol).
pub type SymbolSet = Vec<(String, SymbolSpec)>;

/// Die festen neuen Symbole (Boxen, Kanalzeilen, Kartenverweis).
pub fn native_fixed() -> (SymbolSet, SymbolSet, SymbolSet) {
    (
        vec![
            ("001".into(), native_box(BOX_DOWN, "SPS unten", false, false)),
            ("002".into(), native_box(BOX_DOWN_TWO, "SPS unten, 2 Klemmen", false, true)),
            ("003".into(), native_box(BOX_UP, "SPS oben", true, false)),
            ("004".into(), native_box(BOX_UP_TWO, "SPS oben, 2 Klemmen", true, true)),
        ],
        vec![("001".into(), native_row(ROW_ONE, "Kanalzeile", false)), ("002".into(), native_row(ROW_TWO, "Kanalzeile, 2 Klemmen", true))],
        vec![("001".into(), slot_ref())],
    )
}

/// Ids der Kartensymbole (`SPM…`) und CPU-/Trägersymbole (`SPR…`) je Typ, in `<root>/ids_native.json` (stabil).
fn native_ids(root: &Path, mods: &[&ModuleType]) -> BTreeMap<String, String> {
    let file = root.join("ids_native.json");
    let mut ids: BTreeMap<String, String> = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for (pre, station) in [("SPM", false), ("SPR", true)] {
        let mut next = ids.values().filter_map(|v| v.strip_prefix(pre).and_then(|x| x.parse::<u32>().ok())).max().unwrap_or(0) + 1;
        for m in mods.iter().filter(|m| (prefix_of(m) == "SPC") == station) {
            let key = format!("{pre}:{}", m.typ);
            if let std::collections::btree_map::Entry::Vacant(e) = ids.entry(key) {
                e.insert(format!("{pre}{next:03}"));
                next += 1;
            }
        }
    }
    ids
}

/// Symbol-Id der Karte (`SPM…`) oder CPU/des Trägers (`SPR…`) in der neuen Darstellung (nach [`ensure_library`]).
pub fn native_id(company_dir: &Path, typ: &str) -> Option<String> {
    let t = std::fs::read_to_string(library_root(company_dir).join("ids_native.json")).ok()?;
    let ids: BTreeMap<String, String> = serde_json::from_str(&t).ok()?;
    ids.get(&format!("SPM:{typ}")).or_else(|| ids.get(&format!("SPR:{typ}"))).cloned()
}

/// Ids of overviews (`SPU001` …) and station symbols (`SPC001` …), kept in `<root>/ids.json`.
fn symbol_ids(root: &Path, mods: &[&ModuleType]) -> BTreeMap<String, String> {
    let file = root.join("ids.json");
    let mut ids: BTreeMap<String, String> = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for pre in ["SPU", "SPC"] {
        let mut next = ids.values().filter_map(|v| v.strip_prefix(pre).and_then(|x| x.parse::<u32>().ok())).max().unwrap_or(0) + 1;
        for m in mods.iter().filter(|m| prefix_of(m) == pre) {
            if !ids.contains_key(&m.typ) {
                ids.insert(m.typ.clone(), format!("{pre}{next:03}"));
                next += 1;
            }
        }
    }
    ids
}

fn prefix_of(m: &ModuleType) -> &'static str {
    if matches!(m.kind, ModuleKind::Cpu | ModuleKind::Holder) {
        "SPC"
    } else {
        "SPU"
    }
}

/// Modules that get a symbol: everything with terminals that sits in a slot or is a RIO module (overview), every CPU
/// and module holder with slots (station symbol).
fn drawn(cat: &msplc::Catalog) -> Vec<&ModuleType> {
    let mut v: Vec<&ModuleType> =
        cat.all().iter().filter(|m| ((m.kind.slotted() || m.kind == ModuleKind::Rio) && !m.terminals.is_empty()) || (matches!(m.kind, ModuleKind::Cpu | ModuleKind::Holder) && m.slots > 0)).collect();
    v.sort_by(|a, b| a.typ.cmp(&b.typ));
    v
}

/// Library folder of the generated PLC symbols.
pub fn library_root(company_dir: &Path) -> PathBuf {
    company_dir.join("Symbole").join(format!("{LIB_NAME}.ewl"))
}

/// Writes the library when it is missing, older than [`GENERATION`] or when the catalog has new module types.
/// Returns the library folder and whether it was written.
pub fn ensure_library(company_dir: &Path, cat: &msplc::Catalog) -> std::io::Result<(PathBuf, bool)> {
    let root = library_root(company_dir);
    let mods = drawn(cat);
    let stamp = format!("{GENERATION} {}", mods.len());
    let current = std::fs::read_to_string(root.join("generation.txt")).unwrap_or_default();
    if root.join("_index.txt").is_file() && current.trim() == stamp {
        return Ok((root, false));
    }
    std::fs::create_dir_all(&root)?;
    let ids = symbol_ids(&root, &mods);
    let (mut cards, mut stations) = (Vec::new(), Vec::new());
    for m in &mods {
        let id = ids[&m.typ].clone();
        match prefix_of(m) {
            "SPC" => stations.push((id[3..].to_string(), station_symbol(&id, m))),
            _ => cards.push((id[3..].to_string(), overview(&id, m))),
        }
    }
    let nids = native_ids(&root, &mods);
    let (mut ncards, mut nstations) = (Vec::new(), Vec::new());
    for m in &mods {
        if prefix_of(m) == "SPC" {
            let id = nids[&format!("SPR:{}", m.typ)].clone();
            nstations.push((id[3..].to_string(), native_station(&id, m)));
        } else if m.kind.slotted() && !m.channels.is_empty() {
            let id = nids[&format!("SPM:{}", m.typ)].clone();
            ncards.push((id[3..].to_string(), native_card(&id, m)));
        }
    }
    let (boxes, rows, refs) = native_fixed();
    let groups = vec![
        GroupSpec { code: "B".into(), name: "SPS-Boxen".into(), symbols: boxes },
        GroupSpec { code: "Z".into(), name: "SPS-Kanalzeilen".into(), symbols: rows },
        GroupSpec { code: "M".into(), name: "SPS-Karten".into(), symbols: ncards },
        GroupSpec { code: "R".into(), name: "SPS-CPU und Träger".into(), symbols: nstations },
        GroupSpec { code: "V".into(), name: "SPS-Kartenverweis".into(), symbols: refs },
        GroupSpec { code: "C".into(), name: "SPS-Station".into(), symbols: stations },
        GroupSpec { code: "U".into(), name: "SPS-Kartenübersicht".into(), symbols: cards },
        GroupSpec { code: "K".into(), name: "SPS-Kanäle".into(), symbols: tiles() },
        GroupSpec { code: "N".into(), name: "Speisung".into(), symbols: vec![("001".into(), supply())] },
    ];
    let root = write_library(&company_dir.join("Symbole"), LIB_NAME, SECTOR, &groups)?;
    std::fs::write(root.join("ids.json"), serde_json::to_string_pretty(&ids).map_err(std::io::Error::other)?)?;
    std::fs::write(root.join("ids_native.json"), serde_json::to_string_pretty(&nids).map_err(std::io::Error::other)?)?;
    std::fs::write(root.join("generation.txt"), stamp)?;
    Ok((root, true))
}

/// Symbol id of the card overview of a module type (after [`ensure_library`]).
pub fn overview_id(company_dir: &Path, typ: &str) -> Option<String> {
    let t = std::fs::read_to_string(library_root(company_dir).join("ids.json")).ok()?;
    let ids: BTreeMap<String, String> = serde_json::from_str(&t).ok()?;
    ids.get(typ).cloned()
}

/// Alle Symbol-Ids mit ihrem Modultyp (Kartenübersichten und Stationen), aus `ids.json`: einmal lesen, oft fragen.
pub fn symbol_types(company_dir: &Path) -> std::collections::HashMap<String, String> {
    std::fs::read_to_string(library_root(company_dir).join("ids.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<BTreeMap<String, String>>(&t).ok())
        .map(|ids| ids.into_iter().map(|(typ, id)| (id, typ)).collect())
        .unwrap_or_default()
}

/// Rückrichtung: welcher Modultyp zu einer Symbol-Id gehört (Kartenübersicht oder Station), aus `ids.json`.
pub fn typ_of_symbol(company_dir: &Path, id: &str) -> Option<String> {
    let t = std::fs::read_to_string(library_root(company_dir).join("ids.json")).ok()?;
    let ids: BTreeMap<String, String> = serde_json::from_str(&t).ok()?;
    ids.into_iter().find(|(_, v)| v == id.trim()).map(|(k, _)| k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use msformat::library::{Library, SymbolFile};
    use msformat::session::xref::{library_slots, CARD_SLOT};

    #[test]
    fn library_is_written_readable_and_stable() {
        let dir = std::env::temp_dir().join(format!("msproject-plcsym-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cat = msplc::Catalog::bundled();
        let (root, written) = ensure_library(&dir, cat).unwrap();
        assert!(written);
        let lib = Library::open(&root);
        for id in TILES {
            let p = lib.find(id).unwrap_or_else(|| panic!("{id} fehlt"));
            let s = SymbolFile::load(&p).unwrap();
            assert_eq!(s.raw.to_bytes(), std::fs::read(&p).unwrap(), "round trip {id}");
            assert!(s.kind().starts_with("LKon_S"), "{id}: {}", s.kind());
        }
        // card overview: one slot per channel with the channel's terminals, common terminals not as pins
        let w340 = overview_id(&dir, "PCD3.W340").unwrap();
        let s = SymbolFile::load(&lib.find(&w340).unwrap()).unwrap();
        assert_eq!(s.kind(), MAIN_KIND);
        let slots = library_slots(&s);
        assert_eq!(slots.len(), 8);
        assert_eq!(slots[3], ("S2_0".to_string(), vec!["3".to_string(), "8".to_string()]));
        let pins: Vec<String> = s.pins().into_iter().map(|(n, _)| n).collect();
        assert!(!pins.iter().any(|p| p == "3" || p == "8"), "{pins:?}");
        // DO card: supply terminals are connection points
        let a400 = SymbolFile::load(&lib.find(&overview_id(&dir, "PCD3.A400").unwrap()).unwrap()).unwrap();
        let pins: Vec<String> = a400.pins().into_iter().map(|(n, _)| n).collect();
        assert_eq!(pins, ["8", "9"]);
        // station symbol: a card slot per slot
        let cpu = SymbolFile::load(&lib.find(&overview_id(&dir, "PCD3.M5540").unwrap()).unwrap()).unwrap();
        let cs = library_slots(&cpu);
        assert_eq!(cs.len(), 4);
        assert!(cs.iter().all(|(k, _)| k == &format!("{CARD_SLOT}_0")));
        // second call: nothing to do, ids unchanged
        let (_, again) = ensure_library(&dir, cat).unwrap();
        assert!(!again);
        assert_eq!(overview_id(&dir, "PCD3.W340").unwrap(), w340);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Darstellung wie im Anwenderschema: Arten, Anschlüsse, Klemmen der Kanalzeilen und unten an der Karte.
    #[test]
    fn native_symbols_have_the_kinds_and_terminals_of_the_user_schema() {
        let dir = std::env::temp_dir().join(format!("msproject-plcnative-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cat = msplc::Catalog::bundled();
        let (root, _) = ensure_library(&dir, cat).unwrap();
        let lib = Library::open(&root);
        let load = |id: &str| {
            let p = lib.find(id).unwrap_or_else(|| panic!("{id} fehlt"));
            let s = SymbolFile::load(&p).unwrap();
            assert_eq!(s.raw.to_bytes(), std::fs::read(&p).unwrap(), "round trip {id}");
            s
        };
        for (id, pins) in [(BOX_DOWN, 1), (BOX_DOWN_TWO, 2), (BOX_UP, 1), (BOX_UP_TWO, 2)] {
            let b = load(id);
            assert_eq!(b.kind(), "LAbb_inp");
            assert_eq!(b.pins().len(), pins, "{id}");
        }
        assert_eq!(load(BOX_DOWN).pins()[0].1, [0.0, 0.0], "Box unten: Klemme im Ursprung");
        assert_eq!(load(ROW_ONE).kind(), "lMod_000");
        assert_eq!(load(ROW_TWO).pins().len(), 2);
        assert_eq!(load(SLOT_REF).kind(), "LGer");
        // Karte W380: Kanalzeile mit Signal und eigener GND, unten die vier gemeinsamen GND
        let w380 = cat.get("PCD2.W380").unwrap();
        assert_eq!(row_terminals(w380, &w380.channels[0]), vec!["X0.0".to_string(), "X0.1".to_string()]);
        let card = load(&native_id(&dir, "PCD2.W380").unwrap());
        assert_eq!(card.kind(), "MMod_D");
        let pins: Vec<String> = card.pins().into_iter().map(|(n, _)| n).collect();
        assert_eq!(pins, ["X0.8", "X0.9", "X1.8", "X1.9"]);
        // E165: 16 Kanäle mit einer Klemme, unten L L - -
        let e165 = cat.get("PCD2.E165").unwrap();
        assert!(e165.channels.iter().all(|c| row_terminals(e165, c).len() == 1));
        assert_eq!(load(&native_id(&dir, "PCD2.E165").unwrap()).pins().len(), 4);
        // CPU und Träger
        assert_eq!(load(&native_id(&dir, "PCD2.M5560").unwrap()).kind(), "MMod_K");
        assert_eq!(load(&native_id(&dir, "PCD2.C2000").unwrap()).kind(), "MGer_K");
        // Ids bleiben beim nächsten Schreiben
        let before = native_id(&dir, "PCD2.W380");
        std::fs::remove_file(root.join("generation.txt")).unwrap();
        ensure_library(&dir, cat).unwrap();
        assert_eq!(native_id(&dir, "PCD2.W380"), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn channel_slots_follow_the_channel_order() {
        let cat = msplc::Catalog::bundled();
        let w340 = cat.get("PCD3.W340").unwrap();
        assert_eq!(channel_slot(w340, "E0"), Some(0));
        assert_eq!(channel_slot(w340, "e7"), Some(7));
        assert_eq!(channel_slot(w340, "E9"), None);
        assert_eq!(role_of("SPK002"), Some(PlcRole::Channel));
        assert_eq!(hint(PlcRole::Channel, &kxmodel::Field::Text(2)), Some("Funktionstext"));
        assert_eq!(hint(PlcRole::Channel, &msformat::model::field_from_kind("sTx4").unwrap()), Some("Adresse"));
    }

    #[test]
    fn tiles_follow_the_channel() {
        let cat = msplc::Catalog::bundled();
        let w340 = cat.get("PCD3.W340").unwrap();
        assert_eq!(tile_for(w340, w340.channel("E3").unwrap()), (TILE_TWO, vec!["3".to_string(), "8".to_string()]));
        let w305 = cat.get("PCD3.W305").unwrap();
        assert_eq!(tile_for(w305, w305.channel("E3").unwrap()).1, vec!["6".to_string(), "7".to_string()]);
        let e110 = cat.get("PCD3.E110").unwrap();
        assert_eq!(tile_for(e110, e110.channel("E0").unwrap()), (TILE_ONE, vec!["0".to_string()]));
        let a251 = cat.get("PCD3.A251").unwrap();
        assert_eq!(tile_for(a251, a251.channel("A1").unwrap()), (TILE_CHANGEOVER, vec!["5".to_string(), "4".to_string(), "3".to_string()]));
        let a200 = cat.get("PCD3.A200").unwrap();
        assert_eq!(tile_for(a200, a200.channel("A1").unwrap()), (TILE_RELAY, vec!["2".to_string(), "3".to_string()]));
        let w525 = cat.get("PCD3.W525").unwrap();
        assert_eq!(tile_for(w525, w525.channel("A1").unwrap()), (TILE_AO, vec!["10".to_string(), "11".to_string()]));
    }
}
