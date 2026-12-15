mod cables;
mod definitions;
mod library;
mod output;
mod project;
mod project_objects;
mod tables;
mod terminals;

use kxdocs::lists::{self as li, ListDef, Preview, Record, Sources};
use kxewf::session::Session;
use kxproject::fields::Subject;
use kxproject::ObjectKind;

/// The records a definition reads on a session: those of its subject, then the objects of the project file.
pub fn records(s: &mut Session, src: Sources, def: &ListDef) -> Result<Vec<Record>, String> {
    let subject = def.subject().map_err(|e| e.to_string())?;
    let recs = match subject {
        Subject::Object(ObjectKind::ProjectArticle) if src.project.is_none() => Vec::new(),
        Subject::Object(_) | Subject::IssuedDoc | Subject::OfferPosition => li::project_subject_records(src.project.ok_or(li::NO_PROJECT_FILE)?, subject, src.schematic)?,
        Subject::Device => {
            let places = kxsdk::cabinet::sheet_places(s);
            li::device_records(&s.devices(), &s.index(), &places, src)
        }
        // the sample has no controller with channel pins: the points are those of the project file
        Subject::DataPoint => li::data_point_records(&[], src.plant),
        Subject::Cable => li::cable_records(&s.devices(), &s.index(), src),
        Subject::Terminal => li::terminal_records(&*s, kxewf::session::listrows::TerminalOrder::Strip),
        other => return Err(format!("Listen über «{}» gibt es noch nicht.", other.label())),
    };
    Ok(li::with_project_objects(def, src, recs))
}

/// A definition run on a session while it is edited.
pub fn preview(s: &mut Session, src: Sources, def: &ListDef) -> Result<Preview, String> {
    let problems = li::preview_problems(def, src.project);
    if !li::preview_runs(def, &problems) {
        return Ok(Preview { problems, ..Default::default() });
    }
    Ok(li::preview_of(def, records(s, src, def)?, problems))
}
