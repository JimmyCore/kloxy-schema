//! Explicit native project selection. Only a new project directory may be published.
use super::Response;
use kxcore::jobs::ProjectDraft;
use serde_json::json;
use std::path::Path;

pub(super) fn inspect(file: &str) -> Response {
    let draft = ProjectDraft::open(Path::new(file)).map_err(|_| (2, "invalidProject"))?;
    let drawings = draft.project().objects().schematics.iter().map(|(id, d)| json!({"id":id.as_u32(),"label":d.name,"path":d.file()})).collect::<Vec<_>>();
    Ok(json!({"version":1,"drawings":drawings}))
}

pub(super) fn copy(file: &str, target: &str, rename: Option<(&str, &str)>) -> Response {
    let mut draft = ProjectDraft::open(Path::new(file)).map_err(|_| (2, "invalidProject"))?;
    if let Some((raw, label)) = rename {
        let number = raw.parse::<u32>().map_err(|_| (2, "invalidDrawing"))?;
        let id = draft.project().objects().schematics.iter().find(|(id, _)| id.as_u32() == number).map(|(id, _)| id).ok_or((2, "invalidDrawing"))?;
        draft.rename(id, label).map_err(|_| (2, "invalidLabel"))?;
    }
    if target.is_empty() {
        return Err((2, "invalidTarget"));
    }
    let dir = std::path::absolute(target).map_err(|_| (2, "invalidTarget"))?;
    if dir.try_exists().map_err(|_| (2, "invalidTarget"))? {
        return Err((4, "targetExists"));
    }
    let published = draft.publish(&dir).map_err(|_| (4, "publicationFailed"))?;
    Ok(json!({"version":1,"project":published}))
}
