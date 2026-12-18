//! Typicals of principle diagrams (plan E4): a ready group of symbols, pipes with their media, flow
//! arrows and labels that is put on a sheet in one step and creates the aggregates in the plant model.
//!
//! A typical is data ([`Typical`]): parts (a company principle symbol at a place, optionally an
//! aggregate), pipes between ports or points, notes. [`place`] puts it on a sheet like a person
//! would: symbols, then the pipes (right angles, medium by colour, thickness and dash), arrows and
//! short texts on them, a text group at every aggregate and its data point marks. Nothing else is
//! stored: the aggregates go into the plant model, everything else is ordinary objects on the sheet
//! (so the network, the checks and the navigator see it like anything drawn by hand).

use crate::plant::aggregates::PlantModel;
use crate::principle::arrows;
use crate::principle::label::{self, PrincipleTemplate, Side};
use crate::principle::marks;
use crate::principle::media::{self, MediaTable};
use crate::principle::view;
use crate::sync::SyncStore;
use crate::wiring::linemode::LineMode;
use kxcatalog::repository::AggregateTypes;
use kxmodel::edit::Edit;
use kxmodel::symbol::SymbolDefinition;
use std::collections::{BTreeMap, HashMap};

pub use kxcatalog::Typical;
use kxcatalog::{Note, PartKind, Pipe, PipeEnd, TypicalPart};

/// A part of a principle typical: a company symbol at a place, optionally an aggregate.
struct SymbolPart<'a> {
    key: &'a str,
    /// symbol id in the company principle library (`FHP006`)
    symbol: &'a str,
    /// insertion point relative to the origin of the typical
    at: [f64; 2],
    /// AKS code and name of the aggregate this part is (none: a shut-off valve is no aggregate)
    aggregate: Option<(&'a str, &'a str)>,
    /// where the text group stands (none: the template decides, clear of the pipes)
    side: Option<Side>,
}

/// The symbol parts of a typical, in order.
fn symbol_parts(t: &Typical) -> impl Iterator<Item = SymbolPart<'_>> {
    t.parts.iter().filter_map(|p| match &p.what {
        PartKind::Symbol { symbol, at, aggregate_code, aggregate_name, side } => Some(SymbolPart {
            key: &p.key,
            symbol,
            at: *at,
            aggregate: (!aggregate_code.is_empty()).then_some((aggregate_code.as_str(), aggregate_name.as_str())),
            side: Side::ALL.iter().find(|(_, name)| name == side).map(|(s, _)| *s),
        }),
        _ => None,
    })
}

/// Where the symbols of a principle typical stand, relative to its origin.
pub fn symbol_places(t: &Typical) -> Vec<[f64; 2]> {
    symbol_parts(t).map(|p| p.at).collect()
}

/// The aggregates a principle typical makes: AKS code and name, in the order of the parts.
pub fn aggregates_of(t: &Typical) -> Vec<(String, String)> {
    symbol_parts(t).filter_map(|p| p.aggregate).map(|(c, n)| (c.to_string(), n.to_string())).collect()
}

fn part(key: &str, symbol: &str, x: f64, y: f64, aggregate: Option<(&str, &str)>, side: Option<Side>) -> TypicalPart {
    TypicalPart {
        key: key.into(),
        what: PartKind::Symbol {
            symbol: symbol.into(),
            at: [x, y],
            aggregate_code: aggregate.map(|a| a.0.to_string()).unwrap_or_default(),
            aggregate_name: aggregate.map(|a| a.1.to_string()).unwrap_or_default(),
            side: side.and_then(|s| Side::ALL.iter().find(|(x, _)| *x == s)).map(|(_, name)| name.to_string()).unwrap_or_default(),
        },
        when: None,
        texts: BTreeMap::new(),
        article: String::new(),
        channel: None,
        signal: String::new(),
    }
}

fn pipe(from: PipeEnd, to: PipeEnd, medium: &str, arrow: bool, label: bool) -> Pipe {
    Pipe { from, to, medium: medium.into(), arrow, label }
}

fn at(p: [f64; 2]) -> PipeEnd {
    PipeEnd::At { at: p }
}

fn port(part: &str, k: usize) -> PipeEnd {
    PipeEnd::Port { part: part.into(), port: k }
}

fn note(at: [f64; 2], text: &str) -> Note {
    Note { at, text: text.into() }
}

/// What a built-in typical is made of; becomes a catalog entry.
struct Spec {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    parts: Vec<TypicalPart>,
    pipes: Vec<Pipe>,
    notes: Vec<Note>,
}

impl From<Spec> for Typical {
    fn from(s: Spec) -> Typical {
        Typical {
            meta: kxcatalog::Meta::new(s.id),
            name: s.name.into(),
            aliases: Vec::new(),
            description: s.description.into(),
            binds: Vec::new(),
            options: Vec::new(),
            parts: s.parts,
            pipes: s.pipes,
            notes: s.notes,
            note: String::new(),
        }
    }
}

/// All typicals the program brings.
pub fn all() -> Vec<Typical> {
    vec![heating_group_mixed(), air_handling_unit(), boiler_with_buffer()]
}

/// Heating group with a three-way mixing valve (Beimischschaltung): primary flow through a shut-off
/// valve to the valve, the mixed flow through pump, check valve and shut-off valve to the consumer;
/// the return passes a shut-off valve to the primary return, and from a tee a bypass leads back to
/// the third port of the valve. Flow at the top, return at the bottom.
pub fn heating_group_mixed() -> Typical {
    let vl = "Heizung Vorlauf";
    let rl = "Heizung Rücklauf";
    let p = |key, symbol, x, y, aggregate| part(key, symbol, x, y, aggregate, None);
    Spec {
        id: "heizgruppe-gemischt",
        name: "Heizgruppe gemischt",
        description: "Dreiwegmischer in Beimischschaltung mit Pumpe, Rückschlagventil, Absperrungen und Bypass",
        parts: vec![
            p("s1", "FHP002", 70.0, 100.0, None),
            p("v", "FHP006", 140.0, 100.0, Some(("RV", "Mischventil"))),
            p("p", "FHP001", 200.0, 50.0, Some(("PU", "Heizgruppenpumpe"))),
            p("r", "FHP003", 340.0, 50.0, None),
            p("s2", "FHP002", 390.0, 50.0, None),
            p("s3", "FHP002", 390.0, -20.0, None),
            p("s4", "FHP002", 70.0, -20.0, None),
        ],
        pipes: vec![
            // primary flow → shut-off valve → mixing valve A
            pipe(at([20.0, 100.0]), port("s1", 0), vl, true, true),
            pipe(port("s1", 1), port("v", 0), vl, false, false),
            // mixed flow: AB → pump → check valve → shut-off valve → consumer
            pipe(port("v", 2), port("p", 0), vl, false, false),
            pipe(port("p", 1), port("r", 0), vl, false, false),
            pipe(port("r", 1), port("s2", 0), vl, false, false),
            pipe(port("s2", 1), at([450.0, 50.0]), vl, true, false),
            // return: consumer → shut-off valve → tee → shut-off valve → primary return
            pipe(at([450.0, -20.0]), port("s3", 1), rl, true, true),
            pipe(port("s3", 0), at([160.0, -20.0]), rl, false, false),
            pipe(at([160.0, -20.0]), port("s4", 1), rl, false, false),
            pipe(port("s4", 0), at([20.0, -20.0]), rl, true, false),
            // bypass: valve B ← tee in the return
            pipe(at([160.0, -20.0]), port("v", 1), rl, true, false),
        ],
        notes: vec![note([0.0, 86.0], "Vorlauf Primär"), note([0.0, -36.0], "Rücklauf Primär"), note([410.0, 34.0], "Vorlauf Verbraucher"), note([410.0, -36.0], "Rücklauf Verbraucher")],
    }
    .into()
}

/// Air handling unit with a plate heat exchanger: outside air through damper and filter into the
/// exchanger, heated by a coil, supply fan to the rooms; extract air through filter and extract fan
/// into the exchanger, exhaust through a damper. Supply on top flowing right, extract below flowing left.
pub fn air_handling_unit() -> Typical {
    let p = |key, symbol, x, y, aggregate| part(key, symbol, x, y, aggregate, None);
    // sensors: the text above the head, clear of the pipe the stem stands on
    let sensor = |key, x, y, name| part(key, "FHP039", x, y, Some(("TF", name)), Some(Side::Above));
    let (aul, zul, abl, fol, hv) = ("Aussenluft", "Zuluft", "Abluft", "Fortluft", "Heizung Vorlauf");
    // supply row on top, extract row below, the exchanger between them
    let (top, bottom) = (140.0, 0.0);
    Spec {
        id: "lueftungsgeraet-wrg",
        name: "Lüftungsgerät Zu-/Abluft mit WRG",
        description: "Zu- und Abluft mit Klappen, Filtern, Plattenwärmetauscher, Lufterhitzer und Ventilatoren",
        parts: vec![
            p("k1", "FHP008", 60.0, top, Some(("KL", "Aussenluftklappe"))),
            p("k2", "FHP008", 200.0, bottom, Some(("KL", "Fortluftklappe"))),
            p("v1", "FHP031", 490.0, top, Some(("VE", "Zuluftventilator"))),
            p("v2", "FHP031", 490.0, bottom, Some(("VE", "Abluftventilator"))),
            sensor("t1", 600.0, top, "Zulufttemperatur"),
            sensor("t2", 200.0, top, "Aussenlufttemperatur"),
            p("f1", "FHP034", 130.0, top, None),
            p("f2", "FHP034", 560.0, bottom, None),
            p("w", "FHP013", 300.0, 70.0, None),
            p("h", "FHP032", 400.0, top, None),
        ],
        pipes: vec![
            // outside air: damper, filter, to the exchanger
            pipe(at([20.0, top]), port("k1", 0), aul, true, true),
            pipe(port("k1", 1), port("f1", 0), aul, false, false),
            pipe(port("f1", 1), at([250.0, top]), aul, true, false),
            pipe(at([250.0, top]), at([250.0, 78.0]), aul, false, false),
            pipe(at([250.0, 78.0]), port("w", 0), aul, false, false),
            // supply air: exchanger, coil, fan, to the rooms
            pipe(port("w", 1), at([350.0, 78.0]), zul, false, false),
            pipe(at([350.0, 78.0]), at([350.0, top]), zul, false, false),
            pipe(at([350.0, top]), port("h", 0), zul, true, true),
            pipe(port("h", 1), port("v1", 0), zul, false, false),
            pipe(port("v1", 1), at([660.0, top]), zul, true, false),
            // the coil's water
            pipe(port("h", 2), at([400.0, top + 60.0]), hv, true, false),
            pipe(port("h", 3), at([400.0, top - 52.0]), "Heizung Rücklauf", true, false),
            // extract air: filter, fan, to the exchanger
            pipe(at([610.0, bottom]), port("f2", 1), abl, true, true),
            pipe(port("f2", 0), port("v2", 1), abl, false, false),
            pipe(port("v2", 0), at([350.0, bottom]), abl, true, false),
            pipe(at([350.0, bottom]), at([350.0, 62.0]), abl, false, false),
            pipe(at([350.0, 62.0]), port("w", 2), abl, false, false),
            // exhaust air: through the exchanger and the damper out
            pipe(port("w", 3), at([250.0, 62.0]), fol, false, false),
            pipe(at([250.0, 62.0]), at([250.0, bottom]), fol, false, false),
            pipe(at([250.0, bottom]), port("k2", 1), fol, true, true),
            pipe(port("k2", 0), at([20.0, bottom]), fol, true, false),
        ],
        notes: vec![
            note([0.0, top - 20.0], "Aussenluft"),
            note([635.0, top - 20.0], "Zuluft"),
            note([585.0, bottom - 22.0], "Abluft"),
            note([0.0, bottom - 22.0], "Fortluft"),
            note([372.0, top + 68.0], "Heizung VL"),
            note([372.0, top - 62.0], "Heizung RL"),
        ],
    }
    .into()
}

/// Boiler with a buffer tank: flow through shut-off valve and pump into the tank, return back through
/// a shut-off valve; expansion vessel, safety valve and two temperature sensors at the boiler; the
/// consumer side leaves through a heat meter and a shut-off valve.
pub fn boiler_with_buffer() -> Typical {
    let p = |key, symbol, x, y, aggregate| part(key, symbol, x, y, aggregate, None);
    let sensor = |key, x, y, name| part(key, "FHP039", x, y, Some(("TF", name)), Some(Side::Above));
    let (vl, rl) = ("Heizung Vorlauf", "Heizung Rücklauf");
    Spec {
        id: "kessel-puffer",
        name: "Kessel mit Pufferspeicher",
        description: "Heizkessel, Kesselpumpe, Pufferspeicher, Ausdehnungsgefäss, Sicherheitsventil, Wärmezähler",
        parts: vec![
            p("pu", "FHP001", 160.0, 130.0, Some(("PU", "Kesselpumpe"))),
            sensor("t1", 215.0, 130.0, "Kesselvorlauf"),
            sensor("t2", 140.0, 0.0, "Kesselrücklauf"),
            p("wz", "FHP027", 400.0, 85.0, Some(("WZ", "Wärmezähler Verbraucher"))),
            p("k", "FHP016", 60.0, 65.0, None),
            p("b", "FHP018", 330.0, 65.0, None),
            p("s1", "FHP002", 100.0, 130.0, None),
            p("s3", "FHP002", 200.0, 0.0, None),
            p("s4", "FHP002", 400.0, 45.0, None),
            p("mag", "FHP007", 100.0, 8.0, None),
            p("sv", "FHP010", 60.0, 150.0, None),
        ],
        pipes: vec![
            // boiler flow up, shut-off valve, pump, into the tank
            pipe(port("k", 0), at([60.0, 130.0]), vl, true, true),
            pipe(at([60.0, 130.0]), port("s1", 0), vl, false, false),
            pipe(port("s1", 1), port("pu", 0), vl, false, false),
            pipe(port("pu", 1), at([300.0, 130.0]), vl, true, false),
            pipe(at([300.0, 130.0]), port("b", 0), vl, false, false),
            // safety valve discharge
            pipe(port("sv", 1), at([110.0, 150.0]), vl, false, false),
            // return: tank, valve, expansion vessel on the way, into the boiler from below
            pipe(port("b", 1), at([260.0, 45.0]), rl, false, false),
            pipe(at([260.0, 45.0]), at([260.0, 0.0]), rl, true, true),
            pipe(at([260.0, 0.0]), port("s3", 1), rl, false, false),
            pipe(port("s3", 0), at([60.0, 0.0]), rl, true, false),
            pipe(at([60.0, 0.0]), port("k", 1), rl, false, false),
            // consumer side: flow through the heat meter, return through the valve
            pipe(port("b", 2), port("wz", 0), vl, false, false),
            pipe(port("wz", 1), at([480.0, 85.0]), vl, true, false),
            pipe(at([480.0, 45.0]), port("s4", 1), rl, true, false),
            pipe(port("s4", 0), port("b", 3), rl, false, false),
        ],
        notes: vec![note([440.0, 93.0], "Vorlauf Verbraucher"), note([440.0, 25.0], "Rücklauf Verbraucher")],
    }
    .into()
}

/// What a typical looks like before it is placed: its symbols and pipes relative to its origin, for
/// a ghost that follows the pointer.
pub struct Preview {
    pub symbols: Vec<(SymbolDefinition, [f64; 2])>,
    /// straight pieces of the pipes (right angles like the real ones)
    pub lines: Vec<([f64; 2], [f64; 2])>,
    /// `[x0, y0, x1, y1]` around everything, relative to the origin
    pub bounds: [f64; 4],
}

/// The ghost of a typical.
pub fn preview(t: &Typical) -> Preview {
    let mut symbols = Vec::new();
    let mut points: Vec<[f64; 2]> = Vec::new();
    for part in symbol_parts(t) {
        if let Some(f) = company_symbol(part.symbol) {
            symbols.push((f, part.at));
        }
        points.push([part.at[0] - 25.0, part.at[1] - 25.0]);
        points.push([part.at[0] + 25.0, part.at[1] + 25.0]);
    }
    let point = |end: &PipeEnd| -> Option<[f64; 2]> {
        match end {
            PipeEnd::At { at: p } => Some(*p),
            PipeEnd::Port { part: key, port: k } => {
                let part = symbol_parts(t).find(|p| p.key == key.as_str())?;
                let port = ports_of(part.symbol).get(*k).copied()?;
                Some([part.at[0] + port[0], part.at[1] + port[1]])
            }
        }
    };
    let mut lines = Vec::new();
    for pipe in &t.pipes {
        let (Some(a), Some(b)) = (point(&pipe.from), point(&pipe.to)) else { continue };
        let path = crate::wiring::linemode::route(LineMode::Ortho, false, a, b, &[], 10.0);
        for w in path.windows(2) {
            if w[0] != w[1] {
                lines.push((w[0], w[1]));
            }
        }
        points.push(a);
        points.push(b);
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in &points {
        x0 = x0.min(p[0]);
        y0 = y0.min(p[1]);
        x1 = x1.max(p[0]);
        y1 = y1.max(p[1]);
    }
    Preview { symbols, lines, bounds: if points.is_empty() { [0.0; 4] } else { [x0, y0, x1, y1] } }
}

/// What [`place`] made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placed {
    /// AKS of the aggregates made, in the order of the parts
    pub aggregates: Vec<String>,
    /// objects added to the sheet, in drawing order: to select them
    pub objects: Vec<kxmodel::ElementId>,
    pub pipes: usize,
}

/// The library symbol of a company principle symbol by its id.
pub fn company_symbol(id: &str) -> Option<SymbolDefinition> {
    crate::library::principle::symbols().into_iter().find(|(_, def)| def.id == id).map(|(_, def)| def)
}

/// The connection points of a company principle symbol (symbol coordinates).
fn ports_of(id: &str) -> Vec<[f64; 2]> {
    company_symbol(id).map(|def| def.ports.iter().map(|p| p.at).collect()).unwrap_or_default()
}

/// Puts the typical on `page` with its origin (bottom left) at `origin`. The aggregates are made in
/// `plant` for the plant `anlage` (next free numbers) with their catalog type, a text group (template
/// `tpl`) and data point marks. On an error nothing in `plant` changes; the sheet may hold what was
/// drawn until then (the caller takes the undo point before and takes it back on an error).
// Many arguments: public interface (kxcore calls it this way); each is a context of its own (sheet, plant, catalog ...).
#[allow(clippy::too_many_arguments)]
pub fn place<S: SyncStore + ?Sized>(
    s: &mut S,
    page: i64,
    origin: [f64; 2],
    t: &Typical,
    anlage: &str,
    plant: &mut PlantModel,
    cat: &dyn AggregateTypes,
    media_table: &MediaTable,
    tpl: &PrincipleTemplate,
) -> Result<Placed, String> {
    if anlage.trim().is_empty() {
        return Err("Ohne Anlage lassen sich die Aggregate nicht anlegen.".into());
    }
    s.open_sheet(page).ok_or("Das Blatt gibt es nicht.")?;
    let before = view::ids(s, page);
    let at = |rel: [f64; 2]| [origin[0] + rel[0], origin[1] + rel[1]];
    let mut staged = plant.clone();
    let mut out = Placed::default();

    // symbols
    let mut syms: HashMap<&str, (kxmodel::PlacementId, [f64; 2])> = HashMap::new();
    let mut made: Vec<(kxmodel::PlacementId, String, Option<Side>)> = Vec::new();
    for part in symbol_parts(t) {
        let file = company_symbol(part.symbol).ok_or_else(|| format!("Das Firmensymbol {} gibt es nicht.", part.symbol))?;
        let range = crate::ops::place(s, page, &file, at(part.at), None).map_err(|e| format!("{} konnte nicht gesetzt werden: {e}", part.symbol))?;
        let sym = range.first().and_then(|i| view::placement_of(s, page, *i)).ok_or("Symbol ohne Eintrag im Projekt.")?;
        syms.insert(part.key, (sym, at(part.at)));
        if let Some((code, name)) = part.aggregate {
            let ty = cat.type_for_code(code);
            let num = staged.next_num(anlage, code, &[]);
            let type_id = ty.map(|t| t.meta.id.clone()).unwrap_or_default();
            let version = ty.map(|t| t.meta.version).unwrap_or(0);
            staged.add_numbered(anlage, code, &num, name, &type_id, version, BTreeMap::new()).ok_or_else(|| format!("{code}{num} gibt es schon."))?;
            let n: u32 = num.parse().unwrap_or(1);
            made.push((sym, format!("{}.{}{:02}", anlage.trim().trim_start_matches('='), code, n), part.side));
        }
    }

    // pipes
    let point = |end: &PipeEnd| -> Result<[f64; 2], String> {
        match end {
            PipeEnd::At { at: p } => Ok(at(*p)),
            PipeEnd::Port { part: key, port: k } => {
                let (_, origin) = syms.get(key.as_str()).ok_or_else(|| format!("Teil {key} fehlt."))?;
                let part = symbol_parts(t).find(|p| p.key == key.as_str()).ok_or("Teil fehlt.")?;
                let port = ports_of(part.symbol).get(*k).copied().ok_or_else(|| format!("{} hat keinen Anschluss {k}.", part.symbol))?;
                Ok([origin[0] + port[0], origin[1] + port[1]])
            }
        }
    };
    for pipe in &t.pipes {
        let m = media_table.media.iter().find(|m| m.name == pipe.medium).ok_or_else(|| format!("Das Medium „{}“ fehlt in der Medientabelle.", pipe.medium))?;
        let (a, b) = (point(&pipe.from)?, point(&pipe.to)?);
        let new = arrows::route_pipe(s, page, a, b, &media::style(m), LineMode::Ortho, &[], 10.0);
        if new.is_empty() {
            return Err("Ein Rohr konnte nicht gezeichnet werden.".into());
        }
        out.pipes += 1;
        // the longest leg carries the arrow and the short code
        let sheet = view::model(s, page);
        let leg = new.iter().filter_map(|i| sheet.as_ref().and_then(|m| m.line_ends(*i))).max_by(|x, y| len(x).total_cmp(&len(y)));
        if let Some((p, q)) = leg {
            let mid = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            if pipe.arrow {
                // the direction of the pipe: from the start of the route towards its end
                let along = (q[0] - p[0]) * (b[0] - a[0]) + (q[1] - p[1]) * (b[1] - a[1]) >= 0.0 || (b[0] - a[0]).abs() + (b[1] - a[1]).abs() < 1e-9;
                arrows::place_arrow(s, page, m, p, q, mid, along);
            }
            if pipe.label {
                arrows::place_label(s, page, m, p, q, [mid[0] - 15.0, mid[1]]);
            }
        }
    }
    for n in &t.notes {
        crate::ops::apply(s, page, |sheet| Edit::AddText { sheet, at: at(n.at), text: n.text.to_string(), size: 8.0 })?;
    }

    // text groups and data point marks at the aggregates
    for (sym, aks, side) in &made {
        let vals = values(&staged, aks);
        let mut asked = tpl.clone();
        if let Some(side) = side {
            asked.side = *side;
        }
        let tpl = label::clear_of_pipes(s, page, *sym, &asked);
        let label = label::create(s, page, *sym, aks, &tpl, &vals)?;
        staged.princ_labels.retain(|l| !(l.page == page && l.sym == *sym));
        staged.princ_labels.push(label);
        let want = marks::wanted(&staged, cat, aks);
        if !want.is_empty() {
            if let Ok(mk) = marks::create(s, page, *sym, aks, &want) {
                staged.dp_marks.push(mk);
            }
        }
        out.aggregates.push(aks.clone());
    }
    *plant = staged;
    out.objects = view::added_since(s, page, &before);
    Ok(out)
}

fn len(l: &([f64; 2], [f64; 2])) -> f64 {
    ((l.1[0] - l.0[0]).powi(2) + (l.1[1] - l.0[1]).powi(2)).sqrt()
}

/// The values for the lines of a new text group: only what the plant model knows (there is no device
/// and no article yet).
fn values(plant: &PlantModel, aks: &str) -> HashMap<String, String> {
    let mut v = HashMap::new();
    v.insert("aks".to_string(), aks.to_string());
    if let Some(a) = label::aggregate_for(plant, aks) {
        v.insert("aggregat".into(), a.title());
        v.insert("aggregat.code".into(), a.tag());
        v.insert("aggregat.name".into(), a.name.clone());
    }
    v
}

/// The template used when the company has none.
pub fn default_template() -> PrincipleTemplate {
    label::starter_template()
}

#[cfg(test)]
#[path = "typical_tests.rs"]
mod tests;
