//! Compare two explicitly selected private snapshots without replaying scripts.
use crate::Response;
use kxcore::jobs::HeatingJob;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, path::Path};

pub(super) fn compare(path: &str, head: &str, prior: &str, base: &str) -> Response {
    let _settings = kxcore::settings::SettingsHere::enter();
    let open = |path: &str| HeatingJob::open(Path::new(path), true).map_err(|_| (2, "invalidJob"));
    let mut before = open(prior)?;
    let mut after = open(path)?;
    let old = before.snapshot_pages(base).map_err(|_| (4, "draftChanged"))?;
    let new = after.snapshot_pages(head).map_err(|_| (4, "draftChanged"))?;
    if before.project().head().number != after.project().head().number {
        return Err((2, "differentProjects"));
    }
    let a = before.project().planning();
    let b = after.project().planning();
    let ids = a.items().keys().chain(b.items().keys()).collect::<BTreeSet<_>>();
    if ids.len() > 4096 || old.len() + new.len() > 256 {
        return Err((6, "comparisonLimit"));
    }
    let mut changes = Vec::new();
    for id in ids {
        let left = a.items().get(id);
        let right = b.items().get(id);
        let item = left.or(right).expect("union of planning keys");
        let fields = item.kind.keys().iter().filter(|key| a.effective(id, **key) != b.effective(id, **key)).collect::<Vec<_>>();
        if left == right && fields.is_empty() {
            continue;
        }
        let kind = if left.is_none() {
            "added"
        } else if right.is_none() {
            "removed"
        } else {
            "changed"
        };
        let links = |p: &HeatingJob| p.project().planning().items().get(id).map(|i| json!({"parent":i.parent,"servedBy":i.served_by,"zones":i.zones,"binding":i.binding}));
        let origin = |p: &HeatingJob| p.project().planning().items().get(id).map(|i| json!(i.origin));
        changes.push(json!({"id":id,"change":kind,"properties":fields,"dependencies":{"before":links(&before),"after":links(&after)},"origin":{"before":origin(&before),"after":origin(&after)}}));
    }
    let assets = |job: &mut HeatingJob, revision: &str| {
        let mut map = std::collections::BTreeMap::new();
        job.visit_sheets(revision, |page, svg| {
            map.insert(page, json!({"bytes":svg.len(),"sha256":format!("{:x}",Sha256::digest(svg.as_bytes()))}));
        })
        .map_err(|e| match e {
            kxsdk::api::tools::engineering::JobError::StaleRevision {} => (4, "draftChanged"),
            _ => (2, "renderFailed"),
        })?;
        Ok(map)
    };
    let left = assets(&mut before, base)?;
    let right = assets(&mut after, head)?;
    let mut sheets = Vec::new();
    for page in old.union(&new) {
        if left.get(page) != right.get(page) {
            sheets.push(json!({"page":page,"before":left.get(page),"after":right.get(page)}));
        }
    }
    before.snapshot_pages(base).map_err(|_| (4, "draftChanged"))?;
    after.snapshot_pages(head).map_err(|_| (4, "draftChanged"))?;
    Ok(json!({"version":1,"operation":"diff","status":"completed","verdict":"incomplete","base":base,"revision":head,
        "objects":changes,"sheets":sheets,"omitted":["nonVisualDrawingMetadata","engineeringRelease","externalSources"]}))
}
