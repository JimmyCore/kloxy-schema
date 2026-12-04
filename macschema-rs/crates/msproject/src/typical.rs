//! Typicals of principle diagrams (plan E4): a ready group of symbols, pipes with their media, flow
//! arrows and labels that is put on a sheet in one step and creates the aggregates in the plant model.
//!
//! A typical is data ([`Typical`]): parts (a company principle symbol at a place, optionally an
//! aggregate), pipes between ports or points, notes. [`place`] puts it on a sheet like a person
//! would: symbols, then the pipes (right angles, medium by colour, thickness and dash), arrows and
//! short texts on them, a text group at every aggregate and its data point marks. Nothing else is
//! stored: the aggregates go into the plant model, everything else is ordinary objects on the sheet
//! (so the network, the checks and the navigator see it like anything drawn by hand).

use crate::dpmarks;
use crate::linemode::LineMode;
use crate::media::{self, MediaTable};
use crate::pipearrow;
use crate::plant::PlantModel;
use crate::princlabel::{self, PrincipleTemplate, Side};
use mscatalog::Catalog;
use msformat::library::SymbolFile;
use msformat::session::Session;
use std::collections::{BTreeMap, HashMap};

/// A symbol of the company library at a place, with the aggregate it stands for (code, name).
pub struct Part {
    pub key: &'static str,
    /// symbol id in the company principle library (`FHP006`)
    pub symbol: &'static str,
    /// insertion point relative to the origin of the typical
    pub at: [f64; 2],
    /// AKS code and name of the aggregate this part is (none: a shut-off valve is no aggregate)
    pub aggregate: Option<(&'static str, &'static str)>,
    /// where the text group stands (none: the template decides, clear of the pipes)
    pub side: Option<Side>,
}

/// One end of a pipe: the port of a part (index of its connection point) or a free point.
#[derive(Clone, Copy)]
pub enum End {
    Port(&'static str, usize),
    At([f64; 2]),
}

pub struct Pipe {
    pub from: End,
    pub to: End,
    /// name in the media table (`Heizung Vorlauf`)
    pub medium: &'static str,
    /// put a flow arrow in the direction from → to
    pub arrow: bool,
    /// put the short code of the medium beside the pipe
    pub label: bool,
}

pub struct Note {
    pub at: [f64; 2],
    pub text: &'static str,
}

pub struct Typical {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub parts: Vec<Part>,
    pub pipes: Vec<Pipe>,
    pub notes: Vec<Note>,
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
    let p = |key, symbol, x, y, aggregate| Part { key, symbol, at: [x, y], aggregate, side: None };
    let pipe = |from, to, medium, arrow, label| Pipe { from, to, medium, arrow, label };
    Typical {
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
            pipe(End::At([20.0, 100.0]), End::Port("s1", 0), vl, true, true),
            pipe(End::Port("s1", 1), End::Port("v", 0), vl, false, false),
            // mixed flow: AB → pump → check valve → shut-off valve → consumer
            pipe(End::Port("v", 2), End::Port("p", 0), vl, false, false),
            pipe(End::Port("p", 1), End::Port("r", 0), vl, false, false),
            pipe(End::Port("r", 1), End::Port("s2", 0), vl, false, false),
            pipe(End::Port("s2", 1), End::At([450.0, 50.0]), vl, true, false),
            // return: consumer → shut-off valve → tee → shut-off valve → primary return
            pipe(End::At([450.0, -20.0]), End::Port("s3", 1), rl, true, true),
            pipe(End::Port("s3", 0), End::At([160.0, -20.0]), rl, false, false),
            pipe(End::At([160.0, -20.0]), End::Port("s4", 1), rl, false, false),
            pipe(End::Port("s4", 0), End::At([20.0, -20.0]), rl, true, false),
            // bypass: valve B ← tee in the return
            pipe(End::At([160.0, -20.0]), End::Port("v", 1), rl, true, false),
        ],
        notes: vec![
            Note { at: [0.0, 86.0], text: "Vorlauf Primär" },
            Note { at: [0.0, -36.0], text: "Rücklauf Primär" },
            Note { at: [410.0, 34.0], text: "Vorlauf Verbraucher" },
            Note { at: [410.0, -36.0], text: "Rücklauf Verbraucher" },
        ],
    }
}

/// Air handling unit with a plate heat exchanger: outside air through damper and filter into the
/// exchanger, heated by a coil, supply fan to the rooms; extract air through filter and extract fan
/// into the exchanger, exhaust through a damper. Supply on top flowing right, extract below flowing left.
pub fn air_handling_unit() -> Typical {
    let p = |key, symbol, x, y, aggregate| Part { key, symbol, at: [x, y], aggregate, side: None };
    // sensors: the text above the head, clear of the pipe the stem stands on
    let sensor = |key, x, y, name| Part { key, symbol: "FHP039", at: [x, y], aggregate: Some(("TF", name)), side: Some(Side::Above) };
    let pipe = |from, to, medium, arrow, label| Pipe { from, to, medium, arrow, label };
    let at = End::At;
    let port = End::Port;
    let (aul, zul, abl, fol, hv) = ("Aussenluft", "Zuluft", "Abluft", "Fortluft", "Heizung Vorlauf");
    // supply row on top, extract row below, the exchanger between them
    let (top, bottom) = (140.0, 0.0);
    Typical {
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
            Note { at: [0.0, top - 20.0], text: "Aussenluft" },
            Note { at: [635.0, top - 20.0], text: "Zuluft" },
            Note { at: [585.0, bottom - 22.0], text: "Abluft" },
            Note { at: [0.0, bottom - 22.0], text: "Fortluft" },
            Note { at: [372.0, top + 68.0], text: "Heizung VL" },
            Note { at: [372.0, top - 62.0], text: "Heizung RL" },
        ],
    }
}

/// Boiler with a buffer tank: flow through shut-off valve and pump into the tank, return back through
/// a shut-off valve; expansion vessel, safety valve and two temperature sensors at the boiler; the
/// consumer side leaves through a heat meter and a shut-off valve.
pub fn boiler_with_buffer() -> Typical {
    let p = |key, symbol, x, y, aggregate| Part { key, symbol, at: [x, y], aggregate, side: None };
    let sensor = |key, x, y, name| Part { key, symbol: "FHP039", at: [x, y], aggregate: Some(("TF", name)), side: Some(Side::Above) };
    let pipe = |from, to, medium, arrow, label| Pipe { from, to, medium, arrow, label };
    let at = End::At;
    let port = End::Port;
    let (vl, rl) = ("Heizung Vorlauf", "Heizung Rücklauf");
    Typical {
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
        notes: vec![Note { at: [440.0, 93.0], text: "Vorlauf Verbraucher" }, Note { at: [440.0, 25.0], text: "Rücklauf Verbraucher" }],
    }
}

/// What a typical looks like before it is placed: its symbols and pipes relative to its origin, for
/// a ghost that follows the pointer.
pub struct Preview {
    pub symbols: Vec<(SymbolFile, [f64; 2])>,
    /// straight pieces of the pipes (right angles like the real ones)
    pub lines: Vec<([f64; 2], [f64; 2])>,
    /// `[x0, y0, x1, y1]` around everything, relative to the origin
    pub bounds: [f64; 4],
}

/// The ghost of a typical.
pub fn preview(t: &Typical) -> Preview {
    let mut symbols = Vec::new();
    let mut points: Vec<[f64; 2]> = Vec::new();
    for part in &t.parts {
        if let Some(f) = company_symbol(part.symbol) {
            symbols.push((f, part.at));
        }
        points.push([part.at[0] - 25.0, part.at[1] - 25.0]);
        points.push([part.at[0] + 25.0, part.at[1] + 25.0]);
    }
    let point = |end: &End| -> Option<[f64; 2]> {
        match end {
            End::At(p) => Some(*p),
            End::Port(key, k) => {
                let part = t.parts.iter().find(|p| p.key == *key)?;
                let port = ports_of(part.symbol).get(*k).copied()?;
                Some([part.at[0] + port[0], part.at[1] + port[1]])
            }
        }
    };
    let mut lines = Vec::new();
    for pipe in &t.pipes {
        let (Some(a), Some(b)) = (point(&pipe.from), point(&pipe.to)) else { continue };
        let path = crate::linemode::route(LineMode::Ortho, false, a, b, &[], 10.0);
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
    /// objects added to the sheet (first index, count): to select them
    pub objects: std::ops::Range<usize>,
    pub pipes: usize,
}

/// The library symbol of a company principle symbol by its id.
fn company_symbol(id: &str) -> Option<SymbolFile> {
    let (_, spec) = crate::principle::symbols().into_iter().find(|(_, sp)| sp.id == id)?;
    SymbolFile::parse(&msformat::symwrite::symbol_bytes(&spec)).ok()
}

/// The connection points of a company principle symbol (symbol coordinates).
fn ports_of(id: &str) -> Vec<[f64; 2]> {
    crate::principle::symbols().into_iter().find(|(_, sp)| sp.id == id).map(|(_, sp)| sp.ports).unwrap_or_default()
}

/// Puts the typical on `page` with its origin (bottom left) at `origin`. The aggregates are made in
/// `plant` for the plant `anlage` (next free numbers) with their catalog type, a text group (template
/// `tpl`) and data point marks. On an error nothing in `plant` changes; the sheet may hold what was
/// drawn until then (the caller takes the undo point before and takes it back on an error).
// Mehrere Argumente: öffentliche Schnittstelle (mscore ruft sie so auf); jedes ist ein eigener Kontext (Blatt, Anlage, Katalog ...).
#[allow(clippy::too_many_arguments)]
pub fn place(
    s: &mut Session,
    page: i64,
    origin: [f64; 2],
    t: &Typical,
    anlage: &str,
    plant: &mut PlantModel,
    cat: &Catalog,
    media_table: &MediaTable,
    tpl: &PrincipleTemplate,
) -> Result<Placed, String> {
    if anlage.trim().is_empty() {
        return Err("Ohne Anlage lassen sich die Aggregate nicht anlegen.".into());
    }
    s.ensure_loaded(page).map_err(|e| e.to_string())?;
    let first = s.doc(page).map(|d| d.objects.len()).ok_or("Das Blatt ist nicht geladen.")?;
    let at = |rel: [f64; 2]| [origin[0] + rel[0], origin[1] + rel[1]];
    let mut staged = plant.clone();
    let mut out = Placed::default();

    // symbols
    let mut syms: HashMap<&str, (i64, [f64; 2])> = HashMap::new();
    let mut made: Vec<(i64, String, Option<Side>)> = Vec::new();
    for part in &t.parts {
        let file = company_symbol(part.symbol).ok_or_else(|| format!("Das Firmensymbol {} gibt es nicht.", part.symbol))?;
        let range = s.place_symbol(page, &file, at(part.at), None).ok_or_else(|| format!("{} konnte nicht gesetzt werden.", part.symbol))?;
        let sym = s.doc(page).and_then(|d| range.clone().find_map(|i| (d.objects[i].raw_kind() == "Symb").then(|| d.objects[i].raw_int("sym")).flatten())).ok_or("Symbol ohne Eintrag im Projekt.")?;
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
    let point = |end: &End| -> Result<[f64; 2], String> {
        match end {
            End::At(p) => Ok(at(*p)),
            End::Port(key, k) => {
                let (_, origin) = syms.get(key).ok_or_else(|| format!("Teil {key} fehlt."))?;
                let part = t.parts.iter().find(|p| p.key == *key).ok_or("Teil fehlt.")?;
                let port = ports_of(part.symbol).get(*k).copied().ok_or_else(|| format!("{} hat keinen Anschluss {k}.", part.symbol))?;
                Ok([origin[0] + port[0], origin[1] + port[1]])
            }
        }
    };
    for pipe in &t.pipes {
        let m = media_table.media.iter().find(|m| m.name == pipe.medium).ok_or_else(|| format!("Das Medium „{}“ fehlt in der Medientabelle.", pipe.medium))?;
        let (a, b) = (point(&pipe.from)?, point(&pipe.to)?);
        let new = pipearrow::route_pipe(s, page, a, b, &media::style(m), LineMode::Ortho, &[], 10.0);
        if new.is_empty() {
            return Err("Ein Rohr konnte nicht gezeichnet werden.".into());
        }
        out.pipes += 1;
        // the longest leg carries the arrow and the short code
        let geom = |i: usize| s.doc(page).and_then(|d| d.objects.get(i)).and_then(|o| o.raw_nums("line")).filter(|v| v.len() >= 4).map(|v| ([v[0], v[1]], [v[2], v[3]]));
        let leg = new.iter().filter_map(|i| geom(*i)).max_by(|x, y| len(x).total_cmp(&len(y)));
        if let Some((p, q)) = leg {
            let mid = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            if pipe.arrow {
                // the direction of the pipe: from the start of the route towards its end
                let along = (q[0] - p[0]) * (b[0] - a[0]) + (q[1] - p[1]) * (b[1] - a[1]) >= 0.0 || (b[0] - a[0]).abs() + (b[1] - a[1]).abs() < 1e-9;
                pipearrow::place_arrow(s, page, m, p, q, mid, along);
            }
            if pipe.label {
                pipearrow::place_label(s, page, m, p, q, [mid[0] - 15.0, mid[1]]);
            }
        }
    }
    for n in &t.notes {
        s.add_text(page, at(n.at), n.text, 8.0);
    }

    // text groups and data point marks at the aggregates
    for (sym, aks, side) in &made {
        let vals = values(&staged, aks);
        let mut asked = tpl.clone();
        if let Some(side) = side {
            asked.side = *side;
        }
        let tpl = princlabel::clear_of_pipes(s, page, *sym, &asked);
        let label = princlabel::create(s, page, *sym, aks, &tpl, &vals)?;
        staged.princ_labels.retain(|l| !(l.page == page && l.sym == *sym));
        staged.princ_labels.push(label);
        let want = dpmarks::wanted(&staged, cat, aks);
        if !want.is_empty() {
            if let Ok(mk) = dpmarks::create(s, page, *sym, aks, &want) {
                staged.dp_marks.push(mk);
            }
        }
        out.aggregates.push(aks.clone());
    }
    *plant = staged;
    out.objects = first..s.doc(page).map(|d| d.objects.len()).unwrap_or(first);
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
    if let Some(a) = princlabel::aggregate_for(plant, aks) {
        v.insert("aggregat".into(), a.title());
        v.insert("aggregat.code".into(), a.tag());
        v.insert("aggregat.name".into(), a.name.clone());
    }
    v
}

/// The template used when the company has none.
pub fn default_template() -> PrincipleTemplate {
    princlabel::starter_template()
}

#[cfg(test)]
#[path = "typical_tests.rs"]
mod tests;
