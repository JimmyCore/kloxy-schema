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

pub(super) fn query(file: &str, base: &str, input: impl std::io::Read) -> Response {
    let request = super::read_json(input)?;
    let _settings = kxcore::settings::SettingsHere::enter();
    let draft = ProjectDraft::open(Path::new(file)).map_err(|_| (2, "invalidProject"))?;
    let job = draft.session(base).map_err(|_| (4, "draftChanged"))?;
    job.query(request).map_err(|_| (2, "invalidQuery"))
}

pub(super) fn native_info(file: &str) -> Response {
    let draft = ProjectDraft::open(Path::new(file)).map_err(|_| (2, "invalidProject"))?;
    let base = draft.revision();
    Ok(draft.session(&base).map_err(|_| (4, "draftChanged"))?.info())
}

pub(super) fn native(file: &str, base: &str, attachment: Option<&str>, archive: bool, publish: Option<(&str, &str)>, input: impl std::io::Read) -> Response {
    use kxcore::ai::worker::native;
    let _settings = kxcore::settings::SettingsHere::enter();
    let body: String = super::read_json(input)?;
    if !super::sample::isolated() {
        return Err((3, "workerIsolationUnavailable"));
    }
    let draft = ProjectDraft::open(Path::new(file)).map_err(|_| (2, "invalidProject"))?;
    let job = draft.session(base).map_err(|_| (4, "draftChanged"))?;
    let job = if let Some(source) = attachment { job.with_attachment(Path::new(source)) } else { job };
    let allowed = || kxcore::users::may(kxcore::users::Role::Draw);
    let mut preview = native::stage(job, &body, Default::default(), &allowed).map_err(|_| (5, "previewFailed"))?;
    let mut result = json!({"project":preview.info(),"value":preview.value,"published":false});
    if archive {
        result["archive"] = json!({"includesSource": true, "retained": preview.review_archive().map_err(|_| (4, "invalidHistory"))?});
    }
    use sha2::{Digest, Sha256};
    let bytes = serde_json::to_vec(&(base, &body, &result, preview.staged_text())).map_err(|_| (5, "invalidPreview"))?;
    let token = format!("{:x}", Sha256::digest(bytes));
    result["previewId"] = json!(token);
    if let Some((target, expected)) = publish {
        if expected != token {
            return Err((4, "previewChanged"));
        }

        if target.is_empty() {
            return Err((2, "invalidTarget"));
        }
        let target = std::path::absolute(target).map_err(|_| (2, "invalidTarget"))?;
        if target.try_exists().map_err(|_| (2, "invalidTarget"))? {
            return Err((4, "targetExists"));
        }
        let copy = preview.publish(&target, archive).map_err(|_| (4, "publicationFailed"))?;
        result["published"] = true.into();
        result["file"] = json!(copy);
    }
    Ok(result)
}

pub(super) fn restore(file: &str, id: &str, target: &str) -> Response {
    let target = std::path::absolute(target).map_err(|_| (2, "invalidTarget"))?;
    let path = ProjectDraft::restore(Path::new(file), id, &target).map_err(|_| (4, "restoreFailed"))?;
    Ok(json!({"file":path}))
}
