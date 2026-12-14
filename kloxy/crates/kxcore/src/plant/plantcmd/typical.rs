//! Typical: list for the window, `pr.typical`, `tool.typical` and the typical tool.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::{current_page, out};
use crate::plant::principle::plant_edit;
use crate::workspace::Workspace;
use kxcatalog::Catalog;
use kxplant::principle::Touch;
use kxsdk::plant::aggregates::plant_key;
use kxsdk::plant::sheets;
use kxsdk::principle::media::MediaTable;
use kxsdk::principle::typical;
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct TypicalInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    /// units that come about: "PU Pumpe"
    pub aggregates: Vec<String>,
    pub pipes: usize,
    /// width and height of the typical in points
    pub size: [f64; 2],
}

#[derive(Serialize, Clone, Debug)]
pub struct TypicalList {
    pub typicals: Vec<TypicalInfo>,
    /// plants the project knows
    pub plants: Vec<String>,
    /// proposal for the plant: the one of the shown page
    pub default_plant: String,
    /// the shown page
    pub page: i64,
    pub page_is_principle: bool,
    pub is_project: bool,
}

/// What the window "Typical einfügen" needs.
pub fn typical_list(w: &Workspace) -> TypicalList {
    let typicals = typical::all()
        .iter()
        .map(|t| {
            let b = typical::preview(t).bounds;
            TypicalInfo {
                id: t.id.to_string(),
                name: t.name.to_string(),
                description: t.description.to_string(),
                aggregates: t.parts.iter().filter_map(|p| p.aggregate.map(|(c, n)| format!("{c} {n}"))).collect(),
                pipes: t.pipes.len(),
                size: [(b[2] - b[0]).max(0.0), (b[3] - b[1]).max(0.0)],
            }
        })
        .collect();
    let page = current_page(w);
    let s = w.doc.store();
    let named = w.doc.kp.as_ref().map(|k| k.anlagen.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
    let mut plants: Vec<String> = w.doc.plant_model().map(|p| p.aggregates.iter().map(|a| a.anl.clone()).chain(named).collect()).unwrap_or_default();
    plants.sort();
    plants.dedup();
    let page_anl = s.and_then(|s| sheets::plant_and_place(s, page)).map(|p| plant_key(&p.0)).unwrap_or_default();
    let default_plant = if !page_anl.is_empty() { page_anl } else { plants.first().cloned().unwrap_or_default() };
    TypicalList {
        typicals,
        plants,
        default_plant,
        page,
        page_is_principle: s.is_some_and(|s| s.is_principle(page)),
        is_project: w.doc.kloxy.is_some() || w.doc.session.as_ref().is_some_and(|s| s.project().is_some()),
    }
}

fn point(v: &str) -> Option<[f64; 2]> {
    let p: Vec<f64> = v.split(',').filter_map(crate::base::num::parse_f64).collect();
    (p.len() == 2 && v.split(',').count() == 2).then(|| [p[0], p[1]])
}

pub(crate) fn princ_templates() -> Vec<kxsdk::principle::label::PrincipleTemplate> {
    kxsdk::standard::company::CompanyProfile::load(&crate::base::settings::company_dir())
        .and_then(|c| c.princ_templates)
        .filter(|t| !t.is_empty())
        .unwrap_or_else(kxsdk::principle::label::starter_templates)
}

/// `pr.typical`: place a typical on the page (see the module head).
pub fn typical_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let id = get(&args, &["typ", "typical", "id"]).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).or_else(|| crate::base::args::bare(&args).map(str::to_string)).unwrap_or_default();
    let Some(t) = typical::all().into_iter().find(|t| t.id == id) else {
        return out(w, false, format!("Das Typical „{id}“ gibt es nicht. Angeboten: {}.", typical::all().iter().map(|t| t.id).collect::<Vec<_>>().join(", ")), vec![]);
    };
    let page = match get(&args, &["blatt", "seite", "page"]).map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => match s.parse::<i64>() {
            Ok(n) if w.doc.model(n).is_some() => n,
            _ => return out(w, false, format!("Blatt „{s}“ gibt es nicht."), vec![]),
        },
        None => current_page(w),
    };
    if !w.doc.is_principle_sheet(page) {
        return out(w, false, format!("Blatt {page} ist kein Prinzipschema: Typicals gehören auf ein Prinzip-Blatt (Blattart im Fenster Blatt-Eigenschaften)."), vec![]);
    }
    let anlage = get(&args, &["anlage", "anl"]).map(plant_key).filter(|a| !a.is_empty()).unwrap_or_else(|| typical_list(w).default_plant);
    if anlage.is_empty() {
        return out(w, false, "Welche Anlage? Die Aggregate bekommen ihre Nummern in einer Anlage (anlage=H12).", vec![]);
    }
    // the spot: origin or middle, put on the grid
    let (grid, zero) = w.doc.grid_of(page);
    // a given but unreadable spot (text, nan, inf) is rejected, not replaced by the default
    for k in ["x", "y"] {
        if let Some(v) = get(&args, &[k]).map(str::trim).filter(|v| !v.is_empty()) {
            if let Err(e) = crate::base::num::parse_f64_for(&format!("Stelle {k}"), v) {
                return out(w, false, e, vec![]);
            }
        }
    }
    if let Some(v) = get(&args, &["mitte", "center"]).map(str::trim).filter(|v| !v.is_empty()) {
        if point(v).is_none() {
            return out(w, false, format!("Mitte „{v}“ verstehe ich nicht (erwartet: x,y in Punkten, endliche Zahlen)."), vec![]);
        }
    }
    let origin = if let Some(m) = get(&args, &["mitte", "center"]).and_then(point) {
        let b = typical::preview(&t).bounds;
        let mid = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
        crate::base::geometry::snap_grid([m[0] - mid[0], m[1] - mid[1]], zero, grid)
    } else {
        match (get(&args, &["x"]).and_then(crate::base::num::parse_f64), get(&args, &["y"]).and_then(crate::base::num::parse_f64)) {
            (Some(x), Some(y)) => [x, y],
            _ => [90.0, 260.0],
        }
    };
    let cat = Catalog::open(&crate::base::settings::catalog_dir());
    let table = MediaTable::load(&crate::base::settings::media_dir());
    let tpl = princ_templates().into_iter().next().unwrap_or_else(typical::default_template);
    let name = t.name;
    let mut placed: Option<Vec<kxmodel::ElementId>> = None;
    let r = plant_edit(w, |s, m| {
        let p = typical::place(s, page, origin, &t, &anlage, m, &cat, &table, &tpl).map_err(kxplant::principle::dirty)?;
        let msg = format!("{name} eingefügt: {} Rohre, Aggregate {}.", p.pipes, p.aggregates.join(", "));
        placed = Some(p.objects);
        Ok((msg, Touch::Pages(vec![page])))
    });
    if r.ok {
        if let Some(ids) = placed {
            w.select_ids(page, ids);
        }
        return out(w, true, r.message, r.changed);
    }
    r
}

/// Spot (origin) of the typical if its middle is at `m`, put on the grid.
fn typical_origin(w: &Workspace, page: i64, t: &typical::Typical, m: [f64; 2]) -> [f64; 2] {
    let (grid, zero) = w.doc.grid_of(page);
    let b = typical::preview(t).bounds;
    let mid = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
    crate::base::geometry::snap_grid([m[0] - mid[0], m[1] - mid[1]], zero, grid)
}

/// `tool.typical`: switch on the typical tool. Argument: id (`typ=…` or bare) and optionally `anlage=…`.
/// The preview hangs on the pointer, a click places the typical (like `pr.typical` with `mitte=`), Esc ends.
pub fn tool_typical(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let id = get(&args, &["typ", "typical", "id"]).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).or_else(|| crate::base::args::bare(&args).map(str::to_string)).unwrap_or_default();
    let Some(t) = typical::all().into_iter().find(|t| t.id == id) else {
        return out(w, false, format!("Das Typical „{id}“ gibt es nicht. Angeboten: {}.", typical::all().iter().map(|t| t.id).collect::<Vec<_>>().join(", ")), vec![]);
    };
    let anlage = get(&args, &["anlage", "anl"]).map(str::trim).filter(|a| !a.is_empty()).map(str::to_string);
    w.set_tool(crate::draw::tools::Tool::Typical);
    w.tool.start_typical(match anlage {
        Some(a) => format!("{id};anlage={a}"),
        None => id,
    });
    out(w, true, format!("{}: Vorschau am Zeiger, klicken setzt das Typical, weiter klicken setzt das nächste, Esc beendet.", t.name), vec![])
}

impl Workspace {
    /// What the window "Typical einfügen" needs.
    pub fn typical_list(&self) -> TypicalList {
        typical_list(self)
    }
}

impl Workspace {
    /// Typical tool: preview (outlines of the units and the pipes) at the pointer, a click places, Esc ends.
    pub(crate) fn input_typical(&mut self, ev: &crate::draw::tools::InputEv, out: &mut crate::draw::tools::InputOut) {
        let Some(spec) = self.tool.typical().map(str::to_string) else { return };
        let id = spec.split(';').next().unwrap_or("").to_string();
        let Some(t) = typical::all().into_iter().find(|t| t.id == id) else { return };
        let on_principle = self.doc.is_principle_sheet(ev.page);
        match ev.kind.as_str() {
            "move" => {
                if !on_principle {
                    out.hint = Some("Typicals gehören auf ein Prinzip-Blatt.".into());
                    return;
                }
                let o = typical_origin(self, ev.page, &t, [ev.x, ev.y]);
                let p = typical::preview(&t);
                out.snap = Some([ev.x, ev.y]);
                let mut lines: Vec<[f64; 4]> = p.lines.iter().map(|(a, b)| [o[0] + a[0], o[1] + a[1], o[0] + b[0], o[1] + b[1]]).collect();
                for part in &t.parts {
                    let (x0, y0, x1, y1) = (o[0] + part.at[0] - 25.0, o[1] + part.at[1] - 25.0, o[0] + part.at[0] + 25.0, o[1] + part.at[1] + 25.0);
                    lines.extend([[x0, y0, x1, y0], [x1, y0, x1, y1], [x1, y1, x0, y1], [x0, y1, x0, y0]]);
                }
                out.preview = lines;
            }
            "down" => {
                if !on_principle {
                    self.set_message(format!("Blatt {} ist kein Prinzipschema: Typicals gehören auf ein Prinzip-Blatt.", ev.page));
                    return;
                }
                let mut arg = format!("typ={id};blatt={};mitte={},{}", ev.page, ev.x, ev.y);
                if let Some(a) = spec.split(';').find_map(|s| s.strip_prefix("anlage=")) {
                    arg.push_str(&format!(";anlage={a}"));
                }
                let r = typical_cmd(self, Some(&arg));
                if r.ok {
                    out.committed = Some(self.doc.gen);
                }
                self.set_message(r.message);
            }
            "cancel" => {
                self.tool.end_typical();
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }
}
