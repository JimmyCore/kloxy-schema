//! Renaming a unit (`pr.rename`): data for the window, preview and command.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::{current_page, out};
use crate::plant::principle::plant_edit;
use crate::workspace::Workspace;
use kxplant::principle::Touch;
use kxsdk::plant::aggregates::{parse_title, plant_key};
use kxsdk::plant::rename::{self, RenameRequest};
use kxsdk::plant::sheets;
use serde::Serialize;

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
    /// the unit whose column title is selected, else the first of the page's plant
    pub selected: Option<u32>,
    pub is_project: bool,
}

/// What the window "Aggregat umbenennen" needs.
pub fn rename_info(w: &Workspace) -> RenameInfo {
    let Some(plant) = w.doc.plant_model() else { return RenameInfo { rows: vec![], selected: None, is_project: w.doc.session.as_ref().map(|s| s.project().is_some()).unwrap_or(false) } };
    let mut rows: Vec<AggRow> = plant.aggregates.iter().map(|a| AggRow { id: a.id, anl: a.anl.clone(), tag: a.tag(), code: a.code.clone(), num: a.num.clone(), name: a.name.clone() }).collect();
    rows.sort_by(|a, b| (a.anl.as_str(), a.tag.as_str()).cmp(&(b.anl.as_str(), b.tag.as_str())));
    let page = current_page(w);
    let s = w.doc.store();
    let anl = s.and_then(|s| sheets::plant_and_place(s, page)).map(|p| plant_key(&p.0)).unwrap_or_default();
    let picked = if w.view.sel_page() > 0 && !w.view.selection().is_empty() {
        s.and_then(|s| {
            let a = plant_key(&sheets::plant_and_place(s, w.view.sel_page())?.0);
            sheets::page_functions(s, w.view.sel_page()).into_iter().filter(|f| w.view.selection().contains(&f.obj)).find_map(|f| {
                let (c, n, _) = parse_title(&f.title)?;
                plant.find_tag(&a, &format!("{c}{n}")).map(|x| x.id)
            })
        })
    } else {
        None
    };
    let selected = picked.or_else(|| plant.of_plant(&anl).next().map(|a| a.id)).or_else(|| rows.first().map(|r| r.id));
    RenameInfo { rows, selected, is_project: true }
}

#[derive(Serialize, Clone, Debug)]
pub struct RenameEdit {
    pub page: i64,
    pub old: String,
    pub new: String,
}

/// What the renaming would change (nothing is changed).
#[derive(Serialize, Clone, Debug)]
pub struct RenamePreview {
    pub ok: bool,
    /// with `ok == false` the reason
    pub message: String,
    pub old_tag: String,
    pub old_name: String,
    pub new_tag: String,
    pub new_name: String,
    pub edits: Vec<RenameEdit>,
    pub summary: String,
}

pub fn rename_preview(w: &Workspace, id: u32, num: Option<String>, name: Option<String>) -> RenamePreview {
    let blank = |msg: String| RenamePreview {
        ok: false,
        message: msg,
        old_tag: String::new(),
        old_name: String::new(),
        new_tag: String::new(),
        new_name: String::new(),
        edits: vec![],
        summary: String::new(),
    };
    let (Some(s), Some(plant)) = (w.doc.store(), w.doc.plant_model()) else { return blank("Umbenennen geht nur in einem Projekt.".into()) };
    let Some(a) = plant.get(id) else { return blank("Das Aggregat gibt es nicht (mehr).".into()) };
    // a name counts only if it differs: else the titles keep their names
    let new_name = name.filter(|n| n.split_whitespace().collect::<Vec<_>>().join(" ") != a.name);
    match rename::plan_rename(s, plant, &RenameRequest { id, new_num: num, new_name }) {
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

/// `pr.rename`: change number and name of a unit in the model and the column titles.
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

impl Workspace {
    /// What the window "Aggregat umbenennen" needs.
    pub fn rename_info(&self) -> RenameInfo {
        rename_info(self)
    }

    /// What a renaming would change (nothing is changed).
    pub fn rename_preview(&self, id: u32, num: Option<String>, name: Option<String>) -> RenamePreview {
        rename_preview(self, id, num, name)
    }
}
