//! Independent acceptance checks for the two public school drawings.
use super::{control::RunContact, Evidence, Status};
use crate::Workspace;
use kxproject::{ObjectId, PointFunction};
use kxsdk::api::tools::Endpoint;
use serde::Serialize;
use serde_json::Value;

const KEY: &str = "H01.PU001.R01";

fn contact(point: ObjectId, field: i64) -> RunContact {
    let pin = |tag: &str, name: &str| Endpoint { page: field, tag: tag.into(), pin: name.into() };
    RunContact {
        source: "school/heating/run".into(),
        point,
        key: KEY.into(),
        station: 1,
        slot: 1,
        channel: "E0".into(),
        command: pin("PU001", "S"),
        path: vec![pin("PU001", "R"), pin("X2", "1a"), pin("X2", "1b"), pin("-D1", "0")],
    }
}

fn check_list(data: &kxdocs::lists::ListData, point: ObjectId) -> bool {
    let mut matches = data.refs.iter().zip(&data.rows).filter(|(r, _)| r.objects.contains(&point));
    let Some((source, row)) = matches.next() else { return false };
    source.objects == [point]
        && matches.next().is_none()
        && data.refs.len() == data.rows.len()
        && [("Anlage", "H01"), ("Aggregat", "PU001"), ("Datenpunkt", "R01"), ("Kanal", "DI"), ("Steuergerät:Anschluss", "-D1 E0")].iter().all(|(name, value)| {
            let mut columns = data.headers.iter().enumerate().filter(|(_, h)| *h == name);
            columns.next().and_then(|(i, _)| row.get(i)).is_some_and(|v| v == value) && columns.next().is_none()
        })
}

#[derive(Serialize)]
pub struct FeedbackReview {
    pub verified: bool,
    pub revision: String,
    pub principle: i64,
    pub linked: bool,
    pub ports: bool,
    pub control: super::control::ControlFinding,
    pub list: bool,
    pub records: Value,
    pub gaps: std::collections::BTreeSet<String>,
    pub issued: bool,
}

/// Inspect the reopened example without creating an AI session or issuing a revision.
pub fn review(w: &mut Workspace, preset: &str) -> Result<FeedbackReview, String> {
    let page = match preset {
        "h01-ch" => 101,
        "h01-compact" => 501,
        _ => return Err("Unbekannte Vorlage.".into()),
    };
    let project = &w.doc.project.as_ref().ok_or("Projekt fehlt.")?.project;
    let objects = project.objects();
    let mut points = objects.data_points.iter().filter(|(_, p)| objects.plants.get(p.plant).is_some_and(|pl| p.key(&pl.code) == KEY));
    let (id, p) = points.next().ok_or("Rückmeldung fehlt.")?;
    if points.next().is_some() || p.function != PointFunction::Feedback {
        return Err("Rückmeldung nicht eindeutig.".into());
    }
    drop(points);
    let point = ObjectId::from(id);
    let trace = w.equipment_trace(point)?;
    let pump = project.planning().items().get("H01.PU001").and_then(|i| i.binding).ok_or("Pumpenzuordnung fehlt.")?;
    let linked = trace.candidates == [pump.code()]
        && ["S", "R"].iter().all(|pin| trace.facts.iter().filter(|f| matches!(f,Evidence::Pin{page:n,name,connected:true,..} if *n==page+2 && name==pin)).count() == 1);
    let ports =
        ["P1", "P2"].iter().all(|port| trace.facts.iter().filter(|f| matches!(f,Evidence::Port{page:n,name,connected:true,peers,..} if *n==page && name==port && !peers.is_empty())).count() == 1);
    let revision = format!("{}/{}", w.doc.project_revision(), w.doc.gen);
    let control = contact(point, page + 2).inspect(w, revision.clone(), true);
    let data = w.doc.table_data("datenpunkte")?;
    let list = check_list(&data, point);
    let records = kxdocs::revisions::issue::list_evidence(&revision, "datenpunkte", &data)?;
    let verified = linked && ports && list && control.status == Status::Verified;
    Ok(FeedbackReview { verified, revision, principle: page, linked, ports, control, list, records, gaps: trace.gaps, issued: false })
}
