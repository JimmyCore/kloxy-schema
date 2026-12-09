//! Symbols drawn after IEC 61082-1: channel boxes, the supply, card overviews and station symbols.

use super::*;

/// Channel box: width, height (pt).
pub(super) const W: f64 = 120.0;
pub(super) const H: f64 = 56.0;
/// Dash-dot line of the PLC box.
pub(super) const DASH_DOT: &str = "lkind 10_3_2_3";

pub(super) fn n(v: f64) -> String {
    kxewf::num::fmt_num(v)
}

pub(super) fn field(kind: &str, rect: [f64; 4], size: f64, just: i32) -> FieldSpec {
    FieldSpec { kind: kind.into(), rect, size, just, ..Default::default() }
}

pub(super) fn text(rect: [f64; 4], size: f64, t: &str) -> DrawText {
    DrawText { rect, size, text: t.to_string() }
}

/// A raw object for `SymbolSpec::extra` (contact slots and their terminal numbers).
pub(super) fn obj(head: &str, lines: &[String], payload: Option<&str>) -> Record {
    let mut r = Record::new(format!("Obj {head}"));
    for l in lines {
        r.lines.push(Line::new(l.as_str()));
    }
    if let Some(t) = payload {
        let b = kxewf::text::display_to_payload(t).into_bytes();
        r.lines.push(Line { text: format!("text {}", b.len()).into_bytes(), payload: Some(b) });
    }
    r
}

/// Contact slot `<type>_0` with its text place.
pub(super) fn slot(typ: &str, rect: [f64; 4], size: f64) -> Record {
    obj("sQue", &["tfont ArialNarrow".into(), format!("tsize {}", n(size)), "tjust 0".into(), format!("kind {typ}_0"), format!("rect {}", kxewf::num::fmt_nums(&rect))], None)
}

/// Terminal number of a slot (drawn where the slot's terminal is listed).
pub(super) fn slot_pin(k: usize, rect: [f64; 4], name: &str) -> Record {
    obj("qPin", &["tsize 9".into(), format!("kind {k}"), format!("rect {}", kxewf::num::fmt_nums(&rect))], Some(name))
}

/// Box frame and the fields common to all shapes; `wide` = text width left of a relay contact.
pub(super) fn box_base(id: &str, name: &str, kind: &str, wide: f64) -> SymbolSpec {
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

pub(super) fn pin(name: &str, pt: [f64; 2], label: [f64; 4], just: i32) -> PinSpec {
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

/// PLC supply (group N): neutral power supply 230 V AC / 24 V DC. Inputs L, N, PE at the top, outputs − and + at the bottom
/// (+ on the right, so L+ runs above M without crossing).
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

pub(super) fn nearest_reference(m: &ModuleType, ch: &Channel, signal: &str) -> String {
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

/// Inverse of [`channel_slot`]: the channel in contact slot `i` of the card overview.
pub fn slot_channel(m: &ModuleType, i: usize) -> Option<&Channel> {
    let listed = |ch: &Channel| tile_for(m, ch).1.first().is_some_and(|t| m.terminals.iter().any(|x| &x.id == t));
    m.channels.iter().filter(|c| listed(c)).nth(i)
}

/// Card overview: width, header and column header height, row height.
pub(super) const OW: f64 = 480.0;
pub(super) const HEAD: f64 = 58.0;
pub(super) const ROW: f64 = 20.0;

pub(super) fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max - 1).collect::<String>())
    }
}

/// Header of a main representation: frame, tag, type, column titles. Returns the spec and the y of the first row.
pub(super) fn main_base(id: &str, m: &ModuleType, rows: usize, cols: &[(f64, &str)], width: f64, foot: bool) -> SymbolSpec {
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

pub(super) fn row_mid(k: usize) -> f64 {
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
        s.extra.push(slot(kxewf::session::xref::CARD_SLOT, [60.0, y - 5.0, width - 66.0, 10.0], 10.0));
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
