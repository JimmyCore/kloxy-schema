//! Typical einfügen, Aggregat umbenennen und der Ordnerbaum der Blätter als Kernbefehle (Paket E). Die Fachlogik liegt in
//! `msproject::{typical, rename, folders}`; hier stehen Auswahl der Daten für die Fenster, Argumente und die Rückgängig-Regeln.
//!
//! * `pr.typical`: `typ=<Kennung>;anlage=H12;blatt=24` und die Stelle: `x=..;y=..` (Ursprung unten links) oder `mitte=x,y`
//!   (der Zeiger ist die Mitte). Ohne Stelle sitzt es unten links bei (90, 260). Ein Rückgängig-Schritt für Blatt und Modell,
//!   danach ist das Typical gewählt (verschiebbar). Nur auf Prinzip-Blättern.
//! * `pr.rename`: `id=<Aggregat>;nummer=5;name=Umwälzpumpe`. Ein Rückgängig-Schritt für Spaltentitel und Modell; die alte
//!   Nummer wird nicht noch einmal vergeben.
//! * `proj.folders`: Ordner der Blätter (`<Name>.schemagpt/ordner.json`, nicht im Schema, nicht im Rückgängig-Verlauf),
//!   `aktion=neu|intelligent|umbenennen|loeschen|verschieben|blatt_dazu|blatt_weg|blatt_umlegen|regel|standard|abgleich`.

use crate::out::{current_page, out};
use crate::commands::CommandOut;
use crate::base::args::{get, parse_args, yes};
use crate::plant::principle::{plant_edit, Touch};
use crate::workspace::Workspace;
use mscatalog::Catalog;
use msproject::folders::{folders_path, Folders, PageInfo, Rule, DEFAULT_TREE};
use msproject::media::MediaTable;
use msproject::plant::{parse_title, plant_key};
use msproject::rename::{self, RenameRequest};
use msproject::typical;
use serde::Serialize;

// ================================================================== Typical

#[derive(Serialize, Clone, Debug)]
pub struct TypicalInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Aggregate, die entstehen: „PU Pumpe“
    pub aggregates: Vec<String>,
    pub pipes: usize,
    /// Breite und Höhe des Typicals in Punkten
    pub size: [f64; 2],
}

#[derive(Serialize, Clone, Debug)]
pub struct TypicalList {
    pub typicals: Vec<TypicalInfo>,
    /// Anlagen, die das Projekt kennt
    pub plants: Vec<String>,
    /// Vorschlag für die Anlage: die des gezeigten Blatts
    pub default_plant: String,
    /// das gezeigte Blatt
    pub page: i64,
    pub page_is_principle: bool,
    pub is_project: bool,
}

/// Was das Fenster „Typical einfügen“ braucht.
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
    let s = w.session.as_ref();
    let mut plants: Vec<String> = w.kp.as_ref().map(|k| k.plant.aggregates.iter().map(|a| a.anl.clone()).chain(k.anlagen.keys().cloned()).collect()).unwrap_or_default();
    plants.sort();
    plants.dedup();
    let page_anl = s.and_then(|s| s.page_settings(page)).map(|p| plant_key(&p.anl)).unwrap_or_default();
    let default_plant = if !page_anl.is_empty() { page_anl } else { plants.first().cloned().unwrap_or_default() };
    TypicalList { typicals, plants, default_plant, page, page_is_principle: s.map(|s| s.is_principle_sheet(page)).unwrap_or(false), is_project: s.map(|s| s.project().is_some()).unwrap_or(false) }
}

fn point(v: &str) -> Option<[f64; 2]> {
    let p: Vec<f64> = v.split(',').filter_map(crate::base::num::parse_f64).collect();
    (p.len() == 2 && v.split(',').count() == 2).then(|| [p[0], p[1]])
}

pub(crate) fn princ_templates() -> Vec<msproject::princlabel::PrincipleTemplate> {
    msproject::firma::CompanyProfile::load(&crate::base::settings::company_dir()).and_then(|c| c.princ_templates).filter(|t| !t.is_empty()).unwrap_or_else(msproject::princlabel::starter_templates)
}

/// `pr.typical`: ein Typical aufs Blatt setzen (siehe Modulkopf).
pub fn typical_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let id = get(&args, &["typ", "typical", "id"]).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).or_else(|| crate::base::args::bare(&args).map(str::to_string)).unwrap_or_default();
    let Some(t) = typical::all().into_iter().find(|t| t.id == id) else {
        return out(w, false, format!("Das Typical „{id}“ gibt es nicht. Angeboten: {}.", typical::all().iter().map(|t| t.id).collect::<Vec<_>>().join(", ")), vec![]);
    };
    let page = match get(&args, &["blatt", "seite", "page"]).map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => match s.parse::<i64>() {
            Ok(n) if w.session.as_ref().and_then(|x| x.doc(n)).is_some() => n,
            _ => return out(w, false, format!("Blatt „{s}“ gibt es nicht."), vec![]),
        },
        None => current_page(w),
    };
    if !w.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false) {
        return out(w, false, format!("Blatt {page} ist kein Prinzipschema: Typicals gehören auf ein Prinzip-Blatt (Blattart im Fenster Blatt-Eigenschaften)."), vec![]);
    }
    let anlage = get(&args, &["anlage", "anl"]).map(plant_key).filter(|a| !a.is_empty()).unwrap_or_else(|| typical_list(w).default_plant);
    if anlage.is_empty() {
        return out(w, false, "Welche Anlage? Die Aggregate bekommen ihre Nummern in einer Anlage (anlage=H12).", vec![]);
    }
    // die Stelle: Ursprung oder Mitte, auf das Raster gelegt
    let (grid, zero) = w.grid_of(page);
    // eine angegebene, aber unlesbare Stelle (Text, nan, inf) wird abgelehnt, nicht durch die Vorgabe ersetzt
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
    let mut placed: Option<std::ops::Range<usize>> = None;
    let r = plant_edit(w, |s, m| {
        let p = typical::place(s, page, origin, &t, &anlage, m, &cat, &table, &tpl).map_err(crate::plant::principle::dirty)?;
        let msg = format!("{name} eingefügt: {} Rohre, Aggregate {}.", p.pipes, p.aggregates.join(", "));
        placed = Some(p.objects);
        Ok((msg, Touch::Pages(vec![page])))
    });
    if r.ok {
        if let Some(range) = placed {
            w.selection = range.collect();
            w.sel_page = page;
        }
        return out(w, true, r.message, r.changed);
    }
    r
}

/// Stelle (Ursprung) des Typicals, wenn seine Mitte bei `m` liegt, aufs Raster gelegt.
fn typical_origin(w: &Workspace, page: i64, t: &typical::Typical, m: [f64; 2]) -> [f64; 2] {
    let (grid, zero) = w.grid_of(page);
    let b = typical::preview(t).bounds;
    let mid = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
    crate::base::geometry::snap_grid([m[0] - mid[0], m[1] - mid[1]], zero, grid)
}

/// `tool.typical`: das Typical-Werkzeug einschalten. Argument: Kennung (`typ=…` oder bare) und auf Wunsch `anlage=…`.
/// Die Vorschau hängt am Zeiger, ein Klick setzt das Typical (wie `pr.typical` mit `mitte=`), Esc beendet.
pub fn tool_typical(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let id = get(&args, &["typ", "typical", "id"]).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).or_else(|| crate::base::args::bare(&args).map(str::to_string)).unwrap_or_default();
    let Some(t) = typical::all().into_iter().find(|t| t.id == id) else {
        return out(w, false, format!("Das Typical „{id}“ gibt es nicht. Angeboten: {}.", typical::all().iter().map(|t| t.id).collect::<Vec<_>>().join(", ")), vec![]);
    };
    let anlage = get(&args, &["anlage", "anl"]).map(str::trim).filter(|a| !a.is_empty()).map(str::to_string);
    w.set_tool(crate::draw::tools::Tool::Typical);
    w.tool.typical = Some(match anlage {
        Some(a) => format!("{id};anlage={a}"),
        None => id,
    });
    out(w, true, format!("{}: Vorschau am Zeiger, klicken setzt das Typical, weiter klicken setzt das nächste, Esc beendet.", t.name), vec![])
}

impl Workspace {
    /// Typical-Werkzeug: Vorschau (Umrisse der Aggregate und die Rohre) am Zeiger, Klick setzt, Esc beendet.
    pub(crate) fn input_typical(&mut self, ev: &crate::draw::tools::InputEv, out: &mut crate::draw::tools::InputOut) {
        let Some(spec) = self.tool.typical.clone() else { return };
        let id = spec.split(';').next().unwrap_or("").to_string();
        let Some(t) = typical::all().into_iter().find(|t| t.id == id) else { return };
        let on_principle = self.session.as_ref().map(|s| s.is_principle_sheet(ev.page)).unwrap_or(false);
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
                    out.committed = Some(self.gen);
                }
                self.set_message(r.message);
            }
            "cancel" => {
                self.tool.cancel();
                self.tool.tool = crate::draw::tools::Tool::Select;
                self.tool.typical = None;
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }
}

// ================================================================== Aggregat umbenennen

#[derive(Serialize, Clone, Debug)]
pub struct AggRow {
    pub id: u32,
    pub anl: String,
    pub tag: String,
    pub code: String,
    pub num: String,
    pub name: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct RenameInfo {
    pub rows: Vec<AggRow>,
    /// das Aggregat, dessen Spaltentitel gewählt ist, sonst das erste der Anlage des Blatts
    pub selected: Option<u32>,
    pub is_project: bool,
}

/// Was das Fenster „Aggregat umbenennen“ braucht.
pub fn rename_info(w: &Workspace) -> RenameInfo {
    let Some(kp) = w.kp.as_ref() else { return RenameInfo { rows: vec![], selected: None, is_project: w.session.as_ref().map(|s| s.project().is_some()).unwrap_or(false) } };
    let mut rows: Vec<AggRow> = kp.plant.aggregates.iter().map(|a| AggRow { id: a.id, anl: a.anl.clone(), tag: a.tag(), code: a.code.clone(), num: a.num.clone(), name: a.name.clone() }).collect();
    rows.sort_by(|a, b| (a.anl.as_str(), a.tag.as_str()).cmp(&(b.anl.as_str(), b.tag.as_str())));
    let page = current_page(w);
    let s = w.session.as_ref();
    let anl = s.and_then(|s| s.page_settings(page)).map(|p| plant_key(&p.anl)).unwrap_or_default();
    let picked = if w.sel_page > 0 && !w.selection.is_empty() {
        s.and_then(|s| {
            let a = plant_key(&s.page_settings(w.sel_page)?.anl);
            s.page_functions(w.sel_page).into_iter().filter(|f| w.selection.contains(&f.obj)).find_map(|f| {
                let (c, n, _) = parse_title(&f.title)?;
                kp.plant.find_tag(&a, &format!("{c}{n}")).map(|x| x.id)
            })
        })
    } else {
        None
    };
    let selected = picked.or_else(|| kp.plant.of_plant(&anl).next().map(|a| a.id)).or_else(|| rows.first().map(|r| r.id));
    RenameInfo { rows, selected, is_project: true }
}

#[derive(Serialize, Clone, Debug)]
pub struct RenameEdit {
    pub page: i64,
    pub old: String,
    pub new: String,
}

/// Was die Umbenennung ändern würde (nichts wird verändert).
#[derive(Serialize, Clone, Debug)]
pub struct RenamePreview {
    pub ok: bool,
    /// bei `ok == false` der Grund
    pub message: String,
    pub old_tag: String,
    pub old_name: String,
    pub new_tag: String,
    pub new_name: String,
    pub edits: Vec<RenameEdit>,
    pub summary: String,
}

pub fn rename_preview(w: &Workspace, id: u32, num: Option<String>, name: Option<String>) -> RenamePreview {
    let blank = |msg: String| RenamePreview { ok: false, message: msg, old_tag: String::new(), old_name: String::new(), new_tag: String::new(), new_name: String::new(), edits: vec![], summary: String::new() };
    let (Some(s), Some(kp)) = (w.session.as_ref(), w.kp.as_ref()) else { return blank("Umbenennen geht nur in einem Projekt.".into()) };
    let Some(a) = kp.plant.get(id) else { return blank("Das Aggregat gibt es nicht (mehr).".into()) };
    // ein Name zählt nur, wenn er sich unterscheidet: sonst behalten die Titel ihre Namen
    let new_name = name.filter(|n| n.split_whitespace().collect::<Vec<_>>().join(" ") != a.name);
    match rename::plan_rename(s, &kp.plant, &RenameRequest { id, new_num: num, new_name }) {
        Ok(p) => RenamePreview {
            ok: true,
            message: String::new(),
            old_tag: p.old_tag(),
            old_name: p.old_name.clone(),
            new_tag: p.new_tag(),
            new_name: p.new_name.clone(),
            edits: p.edits.iter().map(|e| RenameEdit { page: e.page, old: e.old.clone(), new: e.new.clone() }).collect(),
            summary: p.summary(),
        },
        Err(e) => {
            let mut b = blank(e.to_string());
            b.old_tag = a.tag();
            b.old_name = a.name.clone();
            b
        }
    }
}

/// `pr.rename`: Nummer und Bezeichnung eines Aggregats in Modell und Spaltentiteln ändern.
pub fn rename_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let Some(id) = get(&args, &["id", "aggregat"]).and_then(|v| v.trim().parse::<u32>().ok()) else { return out(w, false, "Kein Aggregat angegeben (id=…).", vec![]) };
    let num = get(&args, &["nummer", "num", "nr"]).map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
    let name = get(&args, &["name", "bezeichnung"]).map(str::to_string);
    plant_edit(w, move |s, m| {
        let a = m.get(id).ok_or("Das Aggregat gibt es nicht (mehr).")?;
        let name = name.filter(|n| n.split_whitespace().collect::<Vec<_>>().join(" ") != a.name);
        let plan = rename::plan_rename(s, m, &RenameRequest { id, new_num: num, new_name: name }).map_err(|e| e.to_string())?;
        let summary = plan.summary();
        rename::apply_rename(s, m, &plan);
        let mut pages: Vec<i64> = plan.edits.iter().map(|e| e.page).collect();
        pages.sort();
        pages.dedup();
        Ok((format!("Umbenannt: {summary}"), if pages.is_empty() { Touch::Nothing } else { Touch::Pages(pages) }))
    })
}

// ================================================================== Ordner der Blätter

#[derive(Serialize, Clone, Debug)]
pub struct FolderPage {
    pub num: i64,
    pub title: String,
    /// das Blatt gibt es nicht mehr
    pub missing: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct FolderNode {
    pub id: u64,
    pub name: String,
    /// intelligenter Ordner (Regel statt Blätter)
    pub smart: bool,
    pub rule: Option<Rule>,
    pub rule_text: String,
    pub pages: Vec<FolderPage>,
    pub children: Vec<FolderNode>,
}

#[derive(Serialize, Clone, Debug)]
pub struct FolderTree {
    /// Ordner gibt es nur in Projekten
    pub available: bool,
    pub roots: Vec<FolderNode>,
    /// Blätter, die in keinem gewöhnlichen Ordner liegen
    pub unsorted: Vec<FolderPage>,
    /// alle Blätter (zum Hinzufügen)
    pub pages: Vec<FolderPage>,
    pub missing: usize,
}

impl Workspace {
    /// Was das Fenster „Typical einfügen“ braucht.
    pub fn typical_list(&self) -> TypicalList {
        typical_list(self)
    }

    /// Was das Fenster „Aggregat umbenennen“ braucht.
    pub fn rename_info(&self) -> RenameInfo {
        rename_info(self)
    }

    /// Was eine Umbenennung ändern würde (nichts wird verändert).
    pub fn rename_preview(&self, id: u32, num: Option<String>, name: Option<String>) -> RenamePreview {
        rename_preview(self, id, num, name)
    }

    fn folders_file(&self) -> Option<std::path::PathBuf> {
        let s = self.session.as_ref()?;
        s.project()?;
        msproject::kproject::schema_path(s).map(|p| folders_path(&p))
    }

    fn folder_pages(&self) -> Vec<PageInfo> {
        let nums: Vec<i64> = self.session.as_ref().map(|s| s.page_list().into_iter().map(|p| p.0).collect()).unwrap_or_default();
        nums.into_iter().filter_map(|n| self.page_props(n)).map(|p| PageInfo { num: p.num, title: p.title, anl: p.anl, ort: p.ort }).collect()
    }

    /// Der Ordnerbaum, abgeglichen mit den Blättern (umnummerierte Blätter werden über den Titel wiedergefunden).
    pub fn folders_tree(&mut self) -> FolderTree {
        let pages = self.folder_pages();
        let pairs: Vec<(i64, String)> = pages.iter().map(|p| (p.num, p.title.clone())).collect();
        let Some(file) = self.folders_file() else { return FolderTree { available: false, roots: vec![], unsorted: vec![], pages: vec![], missing: 0 } };
        let mut f = Folders::load(&file);
        if f.reconcile(&pairs) {
            let _ = f.save(&file);
        }
        let nums: std::collections::HashSet<i64> = pairs.iter().map(|p| p.0).collect();
        fn node(f: &Folders, id: u64, pages: &[PageInfo], nums: &std::collections::HashSet<i64>) -> Option<FolderNode> {
            let fo = f.get(id)?;
            Some(FolderNode {
                id,
                name: fo.name.clone(),
                smart: fo.rule.is_some(),
                rule: fo.rule.clone(),
                rule_text: fo.rule.as_ref().map(|r| r.describe()).unwrap_or_default(),
                pages: f.pages_of(id, pages).into_iter().map(|p| FolderPage { missing: !nums.contains(&p.num), num: p.num, title: p.title }).collect(),
                children: f.children(Some(id)).iter().filter_map(|c| node(f, c.id, pages, nums)).collect(),
            })
        }
        let roots = f.children(None).iter().filter_map(|c| node(&f, c.id, &pages, &nums)).collect();
        let sorted = f.sorted_pages();
        FolderTree {
            available: true,
            roots,
            unsorted: pages.iter().filter(|p| !sorted.contains(&p.num)).map(|p| FolderPage { num: p.num, title: p.title.clone(), missing: false }).collect(),
            pages: pages.iter().map(|p| FolderPage { num: p.num, title: p.title.clone(), missing: false }).collect(),
            missing: f.missing(&pairs).len(),
        }
    }
}

fn rule_of(args: &[(String, String)]) -> Result<Rule, String> {
    let num = |keys: &[&str]| -> Result<Option<i64>, String> {
        match get(args, keys).map(str::trim).filter(|v| !v.is_empty()) {
            None => Ok(None),
            Some(v) => v.parse::<i64>().map(Some).map_err(|_| format!("„{v}“ ist keine Blattnummer.")),
        }
    };
    Ok(Rule { anl: get(args, &["anl", "anlage"]).unwrap_or("").trim().to_string(), ort: get(args, &["ort"]).unwrap_or("").trim().to_string(), from: num(&["von", "from"])?, to: num(&["bis", "to"])?, text: get(args, &["text", "wort"]).unwrap_or("").trim().to_string() })
}

/// `proj.folders`: Ordner der Blätter pflegen (siehe Modulkopf). Wirkt nur auf die Datei neben dem Schema.
pub fn folders_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let Some(file) = w.folders_file() else { return out(w, false, "Ordner für Blätter gibt es nur in Projekten (.ewf).", vec![]) };
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).or_else(|| crate::base::args::bare(&args)).unwrap_or("").to_lowercase();
    let id = get(&args, &["id", "ordner"]).and_then(|v| v.trim().parse::<u64>().ok());
    let parent = get(&args, &["eltern", "parent"]).and_then(|v| v.trim().parse::<u64>().ok());
    let name = get(&args, &["name"]).unwrap_or("").to_string();
    let page = get(&args, &["blatt", "seite", "page"]).and_then(|v| v.trim().parse::<i64>().ok());
    let pages = w.folder_pages();
    let pairs: Vec<(i64, String)> = pages.iter().map(|p| (p.num, p.title.clone())).collect();
    let title_of = |n: i64| pages.iter().find(|p| p.num == n).map(|p| p.title.clone());
    let mut f = Folders::load(&file);
    f.reconcile(&pairs);
    let msg: Result<String, String> = (|| -> Result<String, String> { match action.as_str() {
        "neu" => {
            let n = f.add(&name, parent, None);
            Ok(format!("Ordner „{}“ angelegt.", f.get(n).map(|x| x.name.clone()).unwrap_or_default()))
        }
        "intelligent" => {
            let rule = rule_of(&args)?;
            if rule.is_empty() {
                Err("Eine Regel braucht mindestens ein Merkmal (Anlage, Ort, Nummernbereich oder Wort).".to_string())
            } else {
                let label = rule.describe();
                let n = f.add(if name.trim().is_empty() { &label } else { &name }, parent, Some(rule));
                Ok(format!("Intelligenter Ordner „{}“ angelegt.", f.get(n).map(|x| x.name.clone()).unwrap_or_default()))
            }
        }
        "umbenennen" => match id {
            Some(i) if f.rename(i, &name) => Ok(format!("Ordner umbenannt in „{}“.", name.trim())),
            Some(_) => Err("Der Name ist leer, unverändert oder der Ordner fehlt.".to_string()),
            None => Err("Kein Ordner angegeben (id=…).".to_string()),
        },
        "loeschen" | "löschen" | "entfernen" => match id {
            Some(i) => match f.remove(i) {
                0 => Err("Den Ordner gibt es nicht.".to_string()),
                n => Ok(format!("{n} Ordner entfernt (die Blätter bleiben im Schema).")),
            },
            None => Err("Kein Ordner angegeben (id=…).".to_string()),
        },
        "verschieben" => {
            let before = get(&args, &["vor", "before"]).and_then(|v| v.trim().parse::<u64>().ok());
            match id {
                Some(i) if f.move_folder(i, parent, before) => Ok("Ordner verschoben.".to_string()),
                Some(_) => Err("So lässt sich der Ordner nicht verschieben (nicht in sich selbst).".to_string()),
                None => Err("Kein Ordner angegeben (id=…).".to_string()),
            }
        }
        "blatt_dazu" => match (id, page) {
            (Some(i), Some(n)) => match title_of(n) {
                None => Err(format!("Blatt {n} gibt es nicht.")),
                Some(t) => {
                    if f.add_page(i, n, &t, None) {
                        Ok(format!("Blatt {n} im Ordner abgelegt."))
                    } else {
                        Err("In einen intelligenten Ordner lassen sich keine Blätter legen.".to_string())
                    }
                }
            },
            _ => Err("Ordner und Blatt angeben (id=…;blatt=…).".to_string()),
        },
        "blatt_weg" => match (id, page) {
            (Some(i), Some(n)) if f.remove_page(i, n) => Ok(format!("Blatt {n} aus dem Ordner genommen.")),
            (Some(_), Some(_)) => Err("Das Blatt liegt nicht in diesem Ordner.".to_string()),
            _ => Err("Ordner und Blatt angeben (id=…;blatt=…).".to_string()),
        },
        "blatt_umlegen" => {
            let from = get(&args, &["von_ordner", "aus"]).and_then(|v| v.trim().parse::<u64>().ok());
            match (from, id, page) {
                (Some(a), Some(b), Some(n)) if f.move_page(a, b, n, None) => Ok(format!("Blatt {n} umgelegt.")),
                (Some(_), Some(_), Some(_)) => Err("Das Blatt liess sich nicht umlegen.".to_string()),
                _ => Err("Quelle, Ziel und Blatt angeben (von_ordner=…;id=…;blatt=…).".to_string()),
            }
        }
        "regel" => match id {
            Some(i) => {
                let rule = rule_of(&args)?;
                if rule.is_empty() {
                    Err("Eine Regel braucht mindestens ein Merkmal.".to_string())
                } else if f.set_rule(i, rule) {
                    Ok("Regel geändert.".to_string())
                } else {
                    Err("Die Regel ist unverändert oder der Ordner fehlt.".to_string())
                }
            }
            None => Err("Kein Ordner angegeben (id=…).".to_string()),
        },
        "standard" => {
            if !f.folders.is_empty() {
                Err("Es gibt schon Ordner. Der Standardbaum wird nur in eine leere Liste gelegt.".to_string())
            } else {
                for n in DEFAULT_TREE {
                    f.add(n, None, None);
                }
                Ok(format!("{} Ordner angelegt.", DEFAULT_TREE.len()))
            }
        }
        "abgleich" => {
            let n = if get(&args, &["fehlende"]).map(yes).unwrap_or(false) { f.drop_missing(&pairs) } else { 0 };
            Ok(if n > 0 { format!("{n} Einträge ohne Blatt entfernt.") } else { "Ordner stimmen mit den Blättern überein.".to_string() })
        }
        "" => Err("Keine Aktion angegeben (neu, intelligent, umbenennen, loeschen, verschieben, blatt_dazu, blatt_weg, blatt_umlegen, regel, standard, abgleich).".to_string()),
        other => Err(format!("Unbekannte Aktion „{other}“.")),
    } })();
    match msg {
        Ok(m) => match f.save(&file) {
            Ok(()) => out(w, true, m, vec![]),
            Err(e) => out(w, false, format!("{m} Gespeichert werden konnte nicht: {}: {e}", file.display()), vec![]),
        },
        Err(e) => out(w, false, e, vec![]),
    }
}
