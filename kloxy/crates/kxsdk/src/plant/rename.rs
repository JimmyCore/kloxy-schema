//! Renaming and renumbering an aggregate (`PU001 Pumpe` → `PU005 Umwälzpumpe`) in one go.
//!
//! [`plan_rename`] says what would change (model and every column title of the plant) and refuses
//! what would create a duplicate; it touches nothing. [`apply_rename`] carries the plan out. The
//! editor wraps the call in **one** undo step (it snapshots the session *and* the project file,
//! since the model lives in the latter).
//!
//! * A number once given is never given again: the old one is retired, and a retired number cannot be
//!   chosen as the new one.
//! * Only the column titles are rewritten. Device tags (`-K1`) and free texts are not touched.
//! * The code (`PU`) stays: a different code is a different aggregate type.

use crate::plant::aggregates::{parse_title, plant_pages, schema_tags, PlantModel};
use crate::plant::sheets;
use crate::sync::SyncStore;

#[derive(Clone, Debug, Default)]
pub struct RenameRequest {
    pub id: u32,
    /// new number (`5`, `005`); `None` = keep
    pub new_num: Option<String>,
    /// new name; `None` = keep the model's name and, in the schema, whatever stands behind the tag
    pub new_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RenameError {
    UnknownAggregate,
    /// not 1 to 4 digits
    BadNumber(String),
    /// the new tag belongs to another aggregate or stands in the schema already
    Taken {
        tag: String,
        by_model: bool,
    },
    /// the number was handed out before (and the aggregate removed since)
    Retired(String),
    NothingToDo,
}

impl std::fmt::Display for RenameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenameError::UnknownAggregate => write!(f, "Das Aggregat gibt es im Modell nicht (mehr)."),
            RenameError::BadNumber(n) => write!(f, "„{n}“ ist keine Nummer (1 bis 4 Ziffern)."),
            RenameError::Taken { tag, by_model: true } => write!(f, "{tag} gibt es in dieser Anlage schon."),
            RenameError::Taken { tag, by_model: false } => write!(f, "{tag} steht in dieser Anlage schon in einem Spaltentitel (noch nicht im Modell)."),
            RenameError::Retired(tag) => write!(f, "{tag} war früher vergeben und wird nicht noch einmal verwendet."),
            RenameError::NothingToDo => write!(f, "Nummer und Bezeichnung sind schon so."),
        }
    }
}

/// One column title to rewrite.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleEdit {
    pub page: i64,
    /// the title text on the page
    pub obj: kxmodel::ElementId,
    pub old: String,
    pub new: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenamePlan {
    pub id: u32,
    pub anl: String,
    pub code: String,
    pub old_num: String,
    pub new_num: String,
    pub old_name: String,
    pub new_name: String,
    pub edits: Vec<TitleEdit>,
}

impl RenamePlan {
    pub fn old_tag(&self) -> String {
        format!("{}{}", self.code, self.old_num)
    }
    pub fn new_tag(&self) -> String {
        format!("{}{}", self.code, self.new_num)
    }
    /// One line for the confirmation / status bar.
    pub fn summary(&self) -> String {
        let pages: Vec<i64> = {
            let mut p: Vec<i64> = self.edits.iter().map(|e| e.page).collect();
            p.dedup();
            p
        };
        let on = if self.edits.is_empty() {
            "im Schema steht es nirgends".to_string()
        } else {
            format!("{} Spaltentitel auf Blatt {}", self.edits.len(), pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", "))
        };
        format!("{} {} → {} {} ({on})", self.old_tag(), self.old_name, self.new_tag(), self.new_name).replace("  ", " ")
    }
}

/// `5` → `005`; `0012` stays. `None` when it is not 1 to 4 digits.
pub fn normalize_num(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() || t.len() > 4 || !t.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(if t.len() < 3 { format!("{t:0>3}") } else { t.to_string() })
}

fn same_number(a: &str, b: &str) -> bool {
    match (a.parse::<u32>(), b.parse::<u32>()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

pub fn plan_rename<S: SyncStore + ?Sized>(s: &S, model: &PlantModel, req: &RenameRequest) -> Result<RenamePlan, RenameError> {
    let a = model.get(req.id).ok_or(RenameError::UnknownAggregate)?;
    let new_num = match &req.new_num {
        Some(n) => normalize_num(n).ok_or_else(|| RenameError::BadNumber(n.clone()))?,
        None => a.num.clone(),
    };
    let new_name = req.new_name.as_deref().map(|n| n.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_else(|| a.name.clone());
    let num_changes = !same_number(&new_num, &a.num) || new_num != a.num;
    let name_changes = new_name != a.name;
    if !num_changes && !name_changes {
        return Err(RenameError::NothingToDo);
    }
    let new_tag = format!("{}{}", a.code, new_num);
    let tag_changes = new_tag != a.tag();
    if tag_changes {
        if model.of_plant(&a.anl).any(|o| o.id != a.id && o.tag() == new_tag) {
            return Err(RenameError::Taken { tag: new_tag, by_model: true });
        }
        if model.retired.iter().any(|r| r.strip_prefix(&format!("{}/{}/", a.anl, a.code)).is_some_and(|n| same_number(n, &new_num))) {
            return Err(RenameError::Retired(new_tag));
        }
        // somebody typed this tag into the schema (not in the model yet)
        if schema_tags(s, &a.anl).contains(&new_tag) {
            return Err(RenameError::Taken { tag: new_tag, by_model: false });
        }
    }

    let old_tag = a.tag();
    let mut edits = Vec::new();
    for page in plant_pages(s, &a.anl) {
        for f in sheets::page_functions(s, page) {
            let Some((c, n, behind)) = parse_title(&f.title) else { continue };
            if format!("{c}{n}") != old_tag {
                continue;
            }
            // the name behind the tag is the model's new name only when one was given; else the title keeps its own
            let name = if req.new_name.is_some() { new_name.clone() } else { behind };
            let new = format!("{new_tag} {name}").trim().to_string();
            if new != f.title {
                edits.push(TitleEdit { page, obj: f.obj, old: f.title.clone(), new });
            }
        }
    }
    Ok(RenamePlan { id: a.id, anl: a.anl.clone(), code: a.code.clone(), old_num: a.num.clone(), new_num, old_name: a.name.clone(), new_name, edits })
}

/// "Schema zurücksetzen": every column title of the aggregate whose name differs from the model's
/// gets the model's name again (`PU001 Anderer Name` → `PU001 Pumpe`). Carried out with [`apply_rename`];
/// the model stays as it is.
pub fn plan_reset_titles<S: SyncStore + ?Sized>(s: &S, model: &PlantModel, id: u32) -> Result<RenamePlan, RenameError> {
    let a = model.get(id).ok_or(RenameError::UnknownAggregate)?;
    let tag = a.tag();
    let want = format!("{tag} {}", a.name).trim().to_string();
    let mut edits = Vec::new();
    for page in plant_pages(s, &a.anl) {
        for f in sheets::page_functions(s, page) {
            let Some((c, n, _)) = parse_title(&f.title) else { continue };
            if format!("{c}{n}") == tag && f.title.trim() != want {
                edits.push(TitleEdit { page, obj: f.obj, old: f.title.clone(), new: want.clone() });
            }
        }
    }
    if edits.is_empty() {
        return Err(RenameError::NothingToDo);
    }
    Ok(RenamePlan { id, anl: a.anl.clone(), code: a.code.clone(), old_num: a.num.clone(), new_num: a.num.clone(), old_name: a.name.clone(), new_name: a.name.clone(), edits })
}

/// "Ins Modell übernehmen": the model follows what stands in the schema (e.g. after a colleague
/// renumbered `PU001` to `PU005` in EWF). Only the model changes; the old number is retired.
/// `num = None` keeps the number (name only). Refuses a tag that another aggregate of the plant has.
pub fn follow_schema(model: &mut PlantModel, id: u32, num: Option<&str>, name: &str) -> Result<(), RenameError> {
    let a = model.get(id).ok_or(RenameError::UnknownAggregate)?;
    // the number exactly as it stands in the schema (`PU5` stays `5`): it must match the title
    let new_num = match num {
        Some(n) if normalize_num(n).is_some() => n.trim().to_string(),
        Some(n) => return Err(RenameError::BadNumber(n.to_string())),
        None => a.num.clone(),
    };
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let new_tag = format!("{}{}", a.code, new_num);
    if new_num == a.num && name == a.name {
        return Err(RenameError::NothingToDo);
    }
    if new_tag != a.tag() && model.of_plant(&a.anl).any(|o| o.id != id && o.tag() == new_tag) {
        return Err(RenameError::Taken { tag: new_tag, by_model: true });
    }
    let a = model.get_mut(id).expect("checked above");
    let old = (a.num != new_num).then(|| format!("{}/{}/{}", a.anl, a.code, a.num));
    a.num = new_num;
    a.name = name;
    if let Some(old) = old {
        if !model.retired.contains(&old) {
            model.retired.push(old);
        }
    }
    Ok(())
}

/// Carries a plan out. The schema is changed first, then the model; returns how many titles were rewritten.
pub fn apply_rename<S: SyncStore + ?Sized>(s: &mut S, model: &mut PlantModel, plan: &RenamePlan) -> usize {
    let mut n = 0;
    for e in &plan.edits {
        if crate::ops::set_text(s, e.page, e.obj, &e.new).is_ok() {
            n += 1;
        }
    }
    let Some(a) = model.get_mut(plan.id) else { return n };
    let old = (a.num != plan.new_num).then(|| format!("{}/{}/{}", a.anl, a.code, a.num));
    a.num = plan.new_num.clone();
    a.name = plan.new_name.clone();
    if let Some(old) = old {
        if !model.retired.contains(&old) {
            model.retired.push(old);
        }
    }
    n
}

#[cfg(test)]
#[path = "rename_tests.rs"]
mod tests;
