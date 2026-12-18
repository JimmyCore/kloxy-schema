//! Kits (sets of parts below the rails): plan, preview and placing with the pointer.

use super::P;
use crate::commands::CommandOut;
use crate::out::{no, ok};
use crate::workspace::Workspace;
use kxmodel::edit::EditError;
use kxsdk::api::wiring::kits::{place_kit, rail_geometry, KitGeometry, KitSyms, KITS};
use serde::Serialize;

/// What a kit draws at a place (for the shadow image and for placing).
#[derive(Serialize, Clone, Debug, Default)]
pub struct KitPlan {
    pub kit: usize,
    pub wires: Vec<(P, P)>,
    /// devices: symbol id, insertion point
    pub syms: Vec<(String, P)>,
    /// terminals in order: conductor, point
    pub terms: Vec<(String, P)>,
    /// cable cores to the consumer in the field, left to right (the first carries the cable); empty without a cable
    pub cores: Vec<P>,
    /// rail set that is inserted first (the sheet has no rails yet)
    pub new_rails: Option<kxsdk::api::wiring::kits::RailSet>,
    /// rails that come into being: name, height, left, right
    pub rails_preview: Vec<(String, f64, f64, f64)>,
    /// what is placed
    #[serde(skip)]
    pub geometry: KitGeometry,
}

/// Kits for the selection: (name, hint).
pub fn kits() -> Vec<(&'static str, &'static str)> {
    KITS.iter().map(|k| (k.name, k.tip)).collect()
}

/// Number of a kit from a number or a name.
pub fn kit_index(arg: &str) -> Option<usize> {
    let a = arg.trim();
    if let Ok(i) = a.parse::<usize>() {
        return (i < KITS.len()).then_some(i);
    }
    KITS.iter().position(|k| k.name.eq_ignore_ascii_case(a))
}

/// x value of the first wire of the kit, rounded to the grid.
pub fn snap_kit_x(w: &Workspace, page: i64, x: f64) -> f64 {
    let (g, _) = w.doc.grid_of(page);
    let g = g.max(1.0);
    (x / g).round() * g
}

/// Plan of kit `k` with the first wire at `x0`; the error says why it does not work there.
pub fn kit_plan(w: &mut Workspace, page: i64, k: usize, x0: f64) -> Result<KitPlan, String> {
    w.doc.rails_allowed(page)?;
    let kit = KITS.get(k).ok_or("Paket gibt es nicht.")?;
    let mut plan = KitPlan { kit: k, ..Default::default() };
    let mut rails = w.doc.page_rails(page);
    if rails.is_empty() {
        let sets = crate::base::settings::ELECTRICAL_RAIL_SETS.value_in(&w.doc);
        let set = sets.get(kit.rail_set_for(0)).or(sets.first()).ok_or("Keine Schienensätze in den Einstellungen.")?.clone();
        let g = rail_geometry(w.doc.kloxy.as_mut().ok_or("Kein Schema offen.")?, page);
        rails = kxsdk::api::wiring::kits::plan_rails(&set, g);
        plan.new_rails = Some(set);
        plan.rails_preview = rails.iter().map(|r| (r.name.clone(), r.y, r.x0, r.x1)).collect();
    }
    // by the sheet layout of the project: terminals on the terminal line, the consumer below (field at the bottom of the sheet),
    // the protection at its height
    let line = w.terminal_line(page);
    let protect = w.protect_line(page);
    let g = kxsdk::api::wiring::kits::kit_geometry_at(k, &rails, x0, line, protect)?;
    plan.wires = g.wires.clone();
    plan.terms = g.terms.clone();
    plan.cores = g.cores.clone();
    plan.geometry = g.clone();
    let (pname, pkind, pat) = g.protect;
    let p = w.doc.lib_info(pname, pkind).ok_or_else(|| format!("Symbol „{pname}“ nicht in der Bibliothek."))?;
    plan.syms.push((p.0, pat));
    let (lname, lkind, lat) = g.load;
    let l = w.doc.lib_info(lname, lkind).ok_or_else(|| format!("Symbol „{lname}“ nicht in der Bibliothek."))?;
    plan.syms.push((l.0, lat));
    Ok(plan)
}

/// `insert.kit`: choose a kit. Argument: name or number of the kit (`KITS`). Only checks whether the kit is possible on this sheet;
/// it is placed with the pointer through `apply_kit_at`. `Name@x` places the kit at once with the first wire at x
/// (for tests and the AI).
pub fn insert_kit(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let page = w.view.sel_page();
    if !w.doc.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    let a = arg.map(str::trim).unwrap_or("");
    if a.is_empty() {
        return no(w, format!("Kein Paket angegeben. Pakete: {}.", KITS.iter().map(|k| k.name).collect::<Vec<_>>().join(", ")));
    }
    let (name, at) = match a.rsplit_once('@') {
        Some((n, x)) => match crate::base::num::parse_f64(x) {
            Some(v) => (n.trim(), Some(v)),
            None => return no(w, format!("Stelle „{}“ ist keine endliche Zahl.", x.trim())),
        },
        None => (a, None),
    };
    let Some(k) = kit_index(name) else { return no(w, format!("Paket „{name}“ gibt es nicht. Pakete: {}.", KITS.iter().map(|k| k.name).collect::<Vec<_>>().join(", "))) };
    if let Err(e) = w.doc.rails_allowed(page) {
        return no(w, e);
    }
    match at {
        Some(x) => apply_kit_at(w, page, [x, 0.0], k),
        None => {
            w.set_tool(crate::draw::tools::Tool::Kit);
            w.tool.kit = Some(k);
            ok(w, format!("{}: unter die Schienen fahren und klicken, weiter klicken setzt den nächsten, Esc beendet.", KITS[k].name), vec![])
        }
    }
}

/// Do all wires of the plan (in any direction) already lie as wires on the sheet?
fn kit_already_there(w: &Workspace, page: i64, plan: &KitPlan) -> bool {
    if plan.wires.is_empty() {
        return false;
    }
    let Some(m) = w.doc.model(page) else { return false };
    let lines: Vec<[f64; 4]> = m.lines().into_iter().map(|(_, a, b)| [a[0], a[1], b[0], b[1]]).collect();
    let near = |a: P, b: P| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01;
    plan.wires.iter().all(|(a, b)| lines.iter().any(|l| (near(*a, [l[0], l[1]]) && near(*b, [l[2], l[3]])) || (near(*a, [l[2], l[3]]) && near(*b, [l[0], l[1]]))))
}

/// Places kit `k`; `pt[0]` is the first wire (rounded to the grid), `pt[1]` is not needed (the rails
/// determine the height). One undo step; missing rails are added.
pub fn apply_kit_at(w: &mut Workspace, page: i64, pt: P, k: usize) -> CommandOut {
    let x0 = snap_kit_x(w, page, pt[0]);
    let plan = match kit_plan(w, page, k, x0) {
        Ok(p) => p,
        Err(e) => return no(w, e),
    };
    // placing twice (two clicks at the same place): if all wires of the kit are already there, it is already placed
    if kit_already_there(w, page, &plan) {
        return no(w, format!("{} steht dort schon. Weiter nach rechts oder links klicken.", KITS[k].name));
    }
    // load the symbols first, so that nothing is drawn halfway
    let syms = match kit_syms(w, k, &plan) {
        Ok(y) => y,
        Err(e) => return no(w, e),
    };
    let breaks = match &plan.new_rails {
        Some(_) => match w.doc.rail_break_syms() {
            Ok(y) => Some(y),
            Err(e) => return no(w, e),
        },
        None => None,
    };
    let done = w.doc.edit_kloxy(page, false, |s| {
        if let (Some(set), Some(y)) = (&plan.new_rails, &breaks) {
            let missing = kxsdk::api::wiring::kits::missing_rails(s, page, set);
            kxsdk::api::wiring::kits::put_rails(s, page, &missing, y).map_err(EditError::Refused)?;
        }
        let sheet = kxmodel::edit::Book::open_sheet(s, page).ok_or_else(|| EditError::Refused(format!("Das Blatt {page} gibt es nicht.")))?;
        s.placement_batch(sheet, |batch| place_kit(batch, sheet, &plan.geometry, &syms))
    });
    match done {
        Ok(d) => {
            w.select_ids(page, d.value.objects);
            ok(w, format!("{} gesetzt. Weiter klicken setzt den nächsten, Esc beendet.", KITS[k].name), w.doc.page_nums())
        }
        Err(e) => no(w, e.to_string()),
    }
}

/// The symbols kit `k` places, from the libraries and the roles of the company standard; the error names what is missing.
fn kit_syms(w: &mut Workspace, k: usize, plan: &KitPlan) -> Result<KitSyms, String> {
    let mut devices = Vec::new();
    for (id, _) in &plan.syms {
        let info = w.doc.book.find(id).ok_or_else(|| format!("Symbol „{id}“ nicht gefunden."))?;
        let sym = w.doc.book.symbol(&info.path).ok_or_else(|| format!("Symbol „{id}“ ist defekt."))?;
        devices.push(kxsdk::api::ops::symbol(&sym));
    }
    kit_syms_with(w, k, devices, !plan.cores.is_empty())
}

/// The symbols kit `k` places, found by the names of its table (for a sheet that does not exist yet).
pub(crate) fn kit_symbols(w: &mut Workspace, k: usize) -> Result<KitSyms, String> {
    let kit = KITS.get(k).ok_or("Paket gibt es nicht.")?;
    let mut devices = Vec::new();
    for (name, kind) in [(kit.protect.0, kit.protect.1), (kit.load.0, kit.load.1)] {
        let (_, path) = w.doc.lib_info(name, kind).ok_or_else(|| format!("Symbol „{name}“ nicht in der Bibliothek."))?;
        let sym = w.doc.book.symbol(&path).ok_or_else(|| format!("Symbol „{name}“ ist defekt."))?;
        devices.push(kxsdk::api::ops::symbol(&sym));
    }
    kit_syms_with(w, k, devices, kit.cable)
}

/// Protective device and load are `devices`; terminals and the cable come from the roles of the libraries.
fn kit_syms_with(w: &mut Workspace, k: usize, devices: Vec<kxmodel::edit::Symbol>, with_cable: bool) -> Result<KitSyms, String> {
    let [protect, load] = <[_; 2]>::try_from(devices).map_err(|_| format!("{}: Schutzgerät und Verbraucher fehlen.", KITS[k].name))?;
    let (first, next) = w.doc.terminal_syms().ok_or_else(|| format!("{}: keine Klemmen (Rollen «klemme.erste» und «klemme.folgende») in den Bibliotheken.", KITS[k].name))?;
    // the cable to the consumer in the field: the same cores as with the field feeder (roles of the company standard)
    let cable = if !with_cable {
        None
    } else {
        match (w.doc.role_symbol("leiter.erste"), w.doc.role_symbol("leiter.folgende")) {
            (Some(a), Some(b)) => Some((kxsdk::api::ops::symbol(&a), kxsdk::api::ops::symbol(&b))),
            _ => return Err(format!("{}: kein Kabelsymbol (Rollen «leiter.erste» und «leiter.folgende») in den Bibliotheken.", KITS[k].name)),
        }
    };
    Ok(KitSyms {
        protect,
        load,
        term_first: kxsdk::api::ops::symbol(&first),
        term_next: kxsdk::api::ops::symbol(&next),
        term_pe: w.doc.role_symbol("klemme.pe").map(|s| kxsdk::api::ops::symbol(&s)),
        term_n: w.doc.role_symbol("klemme.n").map(|s| kxsdk::api::ops::symbol(&s)),
        cable,
    })
}

impl Workspace {
    /// Kit tool: preview of the wires under the pointer, a click places the kit, Esc ends.
    pub(crate) fn input_kit(&mut self, ev: &crate::draw::tools::InputEv, out: &mut crate::draw::tools::InputOut) {
        let Some(k) = self.tool.kit else { return };
        let x = snap_kit_x(self, ev.page, ev.x);
        match ev.kind.as_str() {
            "move" => match kit_plan(self, ev.page, k, x) {
                Ok(plan) => {
                    out.snap = Some([x, ev.y]);
                    out.preview = plan.wires.iter().map(|(a, b)| [a[0], a[1], b[0], b[1]]).collect();
                }
                Err(e) => out.hint = Some(e),
            },
            "down" => {
                let r = apply_kit_at(self, ev.page, [ev.x, ev.y], k);
                if r.ok {
                    out.committed = Some(self.doc.gen);
                }
                self.set_message(r.message);
            }
            "cancel" => {
                self.tool.cancel();
                self.tool.tool = crate::draw::tools::Tool::Select;
                self.tool.kit = None;
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }
}
