//! Builds a list of typicals (packages under the rails and field feeders) side by side on one sheet, through the
//! operations of the model, so that it lands the same on every store.
//!
//! The caller says where the terminal line and the protection lie and where the row starts and ends, and hands over the
//! library symbols; what does not fit any more is left over and named.

use super::feeder::{self, Bands, FieldSyms, Placed};
use super::kits::{self, BreakSyms, KitSyms, KITS, RAIL_STEP};
use crate::geom::P;
use kxmodel::edit::{Schematic, Store};

/// Space of a field feeder around its left core: 40 to the left of it, 170 to the right, plus air.
pub const FEEDER_LEFT: f64 = 40.0;
pub const FEEDER_WIDTH: f64 = 230.0;

/// Width of a package: its cores in the rail grid and air up to the next.
pub fn kit_width(k: usize) -> f64 {
    RAIL_STEP * (KITS[k].phases.len() + KITS[k].extras.len()) as f64 + 40.0
}

/// One part of a typical.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// a package under the rails, by its place in [`KITS`]
    Kit(usize),
    /// a field feeder, by the name of the field device
    Feeder(String),
}

impl Part {
    /// Width the part takes in the row.
    pub fn width(&self) -> f64 {
        match self {
            Part::Kit(k) => kit_width(*k),
            Part::Feeder(_) => FEEDER_WIDTH,
        }
    }
}

/// A named list of parts, drawn together.
#[derive(Clone, Debug, PartialEq)]
pub struct Typical {
    pub name: String,
    pub parts: Vec<Part>,
}

/// Where the row goes on the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// height of the terminal line
    pub line: f64,
    /// distances of cable and field device below the terminal line
    pub bands: Bands,
    /// height of the protection (its insertion point); `None`: 60 pt below the rails
    pub protect: Option<f64>,
    /// x of the first part, on the grid of the sheet
    pub x: f64,
    /// the row must end left of this
    pub right: f64,
}

/// The library symbols the parts need; the error says what is missing.
pub trait Symbols {
    fn kit(&mut self, k: usize, g: &kits::KitGeometry) -> Result<KitSyms, String>;
    /// the pins of a field device (name, position from its insertion point) and its symbols
    fn feeder(&mut self, device: &str) -> Result<(Vec<(String, P)>, FieldSyms), String>;
    /// the break points of rails, when the sheet has to get rails first
    fn breaks(&mut self) -> Result<BreakSyms, String>;
    /// the rail sets of the company, in the order its list has them
    fn rail_sets(&mut self) -> Vec<kits::RailSet> {
        kits::default_rail_sets()
    }
}

/// What drawing a row did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupPlaced {
    /// per typical that was drawn: its name and what each part reported
    pub placed: Vec<(String, Vec<Placed>)>,
    /// typicals that did not fit the row any more
    pub no_room: Vec<String>,
    /// what failed, one line each
    pub errors: Vec<String>,
    /// where the next part would go
    pub next_x: f64,
}

/// Draws `typicals` in a row from `layout.x` on sheet `page`. A sheet without rails gets them first when a package
/// needs them. The caller makes the undo step.
pub fn build_group<S: Schematic + ?Sized>(s: &mut S, page: i64, layout: &Layout, typicals: &[Typical], y: &mut dyn Symbols) -> Result<GroupPlaced, String> {
    let sheet = s.open_sheet(page).ok_or("Blatt gibt es nicht.")?;
    let first_kit = typicals.iter().flat_map(|t| &t.parts).find_map(|p| if let Part::Kit(k) = p { Some(*k) } else { None });
    if let Some(k) = first_kit {
        if s.sheet(sheet).map(|m| kits::rails_of(&m).is_empty()).unwrap_or(true) {
            let sets = y.rail_sets();
            let set = sets.get(KITS[k].rail_set_for(0)).or(sets.first()).ok_or("Keine Schienensätze.")?;
            let missing = kits::missing_rails(s, page, set);
            kits::put_rails(s, page, &missing, &y.breaks()?)?;
        }
    }
    let rails = s.sheet(sheet).map(|m| kits::rails_of(&m)).unwrap_or_default();
    let mut result = None;
    if let Some(batch) = s.batch_placements(sheet, &mut |batch| {
        result = Some(draw_row(batch, sheet, &rails, layout, typicals, y));
    }) {
        batch.map_err(|e| e.to_string())?;
        return result.ok_or_else(|| "Die Platzierung wurde nicht ausgeführt.".into());
    }
    Ok(draw_row(s, sheet, &rails, layout, typicals, y))
}

fn draw_row<S: Store + ?Sized>(s: &mut S, sheet: kxmodel::SheetId, rails: &[kits::Rail], layout: &Layout, typicals: &[Typical], y: &mut dyn Symbols) -> GroupPlaced {
    let mut out = GroupPlaced { next_x: layout.x, ..Default::default() };
    let mut x = layout.x;
    for t in typicals {
        let need: f64 = t.parts.iter().map(Part::width).sum();
        if x + need > layout.right {
            out.no_room.push(t.name.clone());
            continue;
        }
        let mut done = Vec::new();
        for part in &t.parts {
            match part {
                Part::Kit(k) => match kit(s, sheet, rails, layout, *k, x, y) {
                    Ok(p) => done.push(p),
                    Err(e) => out.errors.push(format!("{}: {e}", t.name)),
                },
                Part::Feeder(device) => match feeder_at(s, sheet, layout, device, x + FEEDER_LEFT, y) {
                    Ok(p) => done.push(p),
                    Err(e) => out.errors.push(format!("{}: {e}", t.name)),
                },
            }
            x += part.width();
        }
        out.placed.push((t.name.clone(), done));
    }
    out.next_x = x;
    out
}

fn kit<S: Store + ?Sized>(s: &mut S, sheet: kxmodel::SheetId, rails: &[kits::Rail], l: &Layout, k: usize, x: f64, y: &mut dyn Symbols) -> Result<Placed, String> {
    let g = kits::kit_geometry_at(k, rails, x, Some((l.line, l.bands.device)), l.protect)?;
    let syms = y.kit(k, &g)?;
    Ok(kits::place_kit(s, sheet, &g, &syms))
}

/// A field feeder with its left core at `lx`, its wires starting at the terminals (no open end).
fn feeder_at<S: Store + ?Sized>(s: &mut S, sheet: kxmodel::SheetId, l: &Layout, device: &str, lx: f64, y: &mut dyn Symbols) -> Result<Placed, String> {
    let (pins, syms) = y.feeder(device)?;
    let minx = pins.iter().map(|p| p.1[0]).fold(f64::MAX, f64::min);
    let mut pl = feeder::plan(&pins, lx - minx, l.line, &l.bands)?;
    for w in pl.wires.iter_mut() {
        w.0[1] = l.line;
    }
    let names: Vec<String> = pl.xs.iter().map(|px| pins.iter().find(|p| ((pl.device[0] + p.1[0]) - px).abs() < 0.01).map(|p| p.0.trim().to_string()).unwrap_or_default()).collect();
    Ok(feeder::place(s, sheet, &pl, &names, &syms, true, false))
}
