//! What a project holds besides its sheets that the twin carries between the stores: the logo and the attributes. The
//! logo is a drawing stream in the main file of the EWF project (or a picture on its pages); the attributes besides the
//! three project texts live in the sidecar `<name>.kx.json`.

use kxewf::session::{canonical_png, Logo, Session, TextLogo};
use kxkxp::file::{AttributeRec, FieldRec, LogoRec};
use kxkxp::store::Project;
use kxmodel::edit::EditError;
use kxsdk::project::sidecar::{default_attributes, schema_path, sidecar_path, Attribute, KProject, Target};
use kxsdk::sync::Refusal;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A logo as the kloxy file keeps it.
pub fn logo_rec(l: &Logo) -> LogoRec {
    match l {
        Logo::Text(t) => LogoRec::Text { lines: t.lines.clone(), size_pt: t.size, bold: t.bold },
        Logo::Picture(png) => LogoRec::Picture { png: LogoRec::text_of(png) },
        Logo::Drawing(r) => LogoRec::Drawing { ewf: LogoRec::text_of(&r.to_bytes()) },
    }
}

/// The logo a kept record stands for; `None` for a picture or drawing that cannot be read.
pub fn logo_of(r: &LogoRec) -> Option<Logo> {
    Some(match r {
        LogoRec::Text { lines, size_pt, bold } => Logo::Text(TextLogo { lines: lines.clone(), size: *size_pt, bold: *bold }),
        LogoRec::Picture { png } => Logo::Picture(canonical_png(&LogoRec::bytes_of(png)).ok()?),
        LogoRec::Drawing { ewf } => Logo::Drawing(kxewf::raw::Record::from_bytes(&LogoRec::bytes_of(ewf))?),
    })
}

/// The attributes of the sidecar that are not one of the three project texts.
pub(crate) fn attributes_rec(kp: &KProject) -> Vec<AttributeRec> {
    kp.attributes
        .iter()
        .filter(|a| !matches!(a.target, Target::Header(_)))
        .map(|a| AttributeRec {
            label: a.label.clone(),
            value: a.value.clone(),
            field: match &a.target {
                Target::Field { rect, label } => Some(FieldRec { rect: *rect, label: label.clone() }),
                _ => None,
            },
        })
        .collect()
}

/// The sidecar of the EWF project of `s`, with its path.
fn sidecar_of(s: &Session) -> Option<(PathBuf, Option<KProject>)> {
    let path = sidecar_path(&schema_path(s)?);
    let kp = KProject::load(&path);
    Some((path, kp))
}

/// The attributes the EWF project keeps in its sidecar; `None` while it has none.
pub(crate) fn ewf_attributes(s: &Session) -> Option<Vec<AttributeRec>> {
    sidecar_of(s)?.1.as_ref().map(attributes_rec)
}

/// What the stores held of the two things at the last sync, as short hashes; empty for a link that knew nothing of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidePrints {
    #[serde(default)]
    pub attributes: String,
    #[serde(default)]
    pub logo: String,
}

fn print_of(bytes: &[u8]) -> String {
    super::twin::hash(bytes)
}

/// The print of attributes.
pub(crate) fn attributes_print(a: Option<&[AttributeRec]>) -> String {
    print_of(serde_json::to_string(&a).unwrap_or_default().as_bytes())
}

/// The print of a logo: what it draws, not the numbers EWF gave its stream.
pub(crate) fn logo_print(l: Option<&Logo>) -> String {
    print_of(l.map(Logo::bare).unwrap_or_default().as_slice())
}

impl WidePrints {
    /// The prints of what `project` holds now.
    pub fn of(project: &Project) -> WidePrints {
        WidePrints { attributes: attributes_print(project.attributes()), logo: logo_print(project.logo().and_then(logo_of).as_ref()) }
    }
}

/// Makes the EWF project show the logo of the twin when the twin has one.
pub(crate) fn logo_into(project: &Project, s: &mut Session) -> Option<Refusal> {
    let logo = project.logo().and_then(logo_of)?;
    s.set_logo(&logo).err().map(|e| Refusal { sheet: None, edit: "logo".into(), error: EditError::Refused(e.to_string()) })
}

/// The sidecar the EWF project gets for the attributes of the twin, when it differs from the one it has: the rows of the
/// three project texts are kept, with the text of the twin where that changed, then the attributes of the twin. `s` still
/// has the project texts it had before the twin's were set.
pub(crate) fn sidecar_for(texts: &[String; 3], rows: Option<&[AttributeRec]>, s: &Session) -> Option<(PathBuf, KProject)> {
    let rows = rows?;
    let (path, kp) = sidecar_of(s)?;
    let existing = kp.as_ref().map(|k| k.attributes.clone()).unwrap_or_default();
    let before = s.project_header();
    let mut header: Vec<Attribute> = existing.iter().filter(|a| matches!(a.target, Target::Header(_))).cloned().collect();
    if header.is_empty() {
        header = default_attributes(&before, &[], true).into_iter().filter(|a| matches!(a.target, Target::Header(_))).collect();
    }
    for a in header.iter_mut() {
        if let Target::Header(i) = a.target {
            if texts[i] != before[i] {
                a.value = texts[i].clone();
            }
        }
    }
    let others =
        rows.iter().map(|r| Attribute { label: r.label.clone(), value: r.value.clone(), target: r.field.as_ref().map(|f| Target::Field { rect: f.rect, label: f.label.clone() }).unwrap_or_default() });
    let new: Vec<Attribute> = header.into_iter().chain(others).collect();
    if new == existing || (existing.is_empty() && rows.is_empty()) {
        return None;
    }
    let mut kp = kp.unwrap_or_else(|| KProject { version: 1, schema: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), ..Default::default() });
    kp.attributes = new;
    Some((path, kp))
}

/// Who changed a value since the last sync, by the prints of the EWF side `e`, the twin `k` and the sync `was`.
#[derive(Debug, PartialEq, Eq)]
enum Change {
    Nothing,
    /// only the EWF project did
    Ewf,
    /// both did, differently
    Both,
}

fn changed(e: &str, k: &str, was: &str) -> Change {
    if e == k || was.is_empty() || e == was {
        Change::Nothing
    } else if k == was {
        Change::Ewf
    } else {
        Change::Both
    }
}

/// What [`take_changes`] did: the things taken over, and one German line per thing both sides changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct WideTaken {
    pub taken: Vec<String>,
    pub left: Vec<String>,
}

/// What reading the EWF project again takes over of the two things: what the EWF project changed since the last sync
/// and the twin did not. The twin keeps its own where both changed.
pub(crate) fn take_changes(project: &mut Project, s: &mut Session, was: &WidePrints) -> WideTaken {
    let mut out = WideTaken::default();
    let rows = ewf_attributes(s);
    match changed(&attributes_print(rows.as_deref()), &attributes_print(project.attributes()), &was.attributes) {
        Change::Ewf => {
            if let Some(rows) = rows {
                project.set_attributes(rows);
                out.taken.push("Attribute".into());
            }
        }
        Change::Both => out.left.push("Die Attribute des Projekts wurden in beiden Projekten geändert: kloxy behält die eigenen.".into()),
        Change::Nothing => {}
    }
    let logo = s.logo();
    match changed(&logo_print(logo.as_ref()), &logo_print(project.logo().and_then(logo_of).as_ref()), &was.logo) {
        Change::Ewf => {
            project.set_logo(logo.as_ref().map(logo_rec));
            out.taken.push("Logo".into());
        }
        Change::Both => out.left.push("Das Logo wurde in beiden Projekten geändert: kloxy behält das eigene.".into()),
        Change::Nothing => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_taken_only_when_the_ewf_project_alone_changed_it() {
        assert_eq!(changed("b", "a", "a"), Change::Ewf);
        assert_eq!(changed("a", "b", "a"), Change::Nothing, "only the twin changed it");
        assert_eq!(changed("b", "c", "a"), Change::Both);
        assert_eq!(changed("a", "a", "x"), Change::Nothing, "the same on both sides");
        assert_eq!(changed("b", "a", ""), Change::Nothing, "a link that knew nothing of it");
    }

    #[test]
    fn logos_and_records_go_to_the_file_and_back() {
        let text = Logo::Text(TextLogo { lines: vec!["Muster AG".into()], size: 20.0, bold: true });
        assert!(logo_of(&logo_rec(&text)).is_some_and(|l| l.same(&text)));
        let mut r = kxewf::raw::Record::new("Ext 2");
        r.lines.push(kxewf::raw::Line::new("symbol A"));
        let drawing = Logo::Drawing(r);
        assert!(logo_of(&logo_rec(&drawing)).is_some_and(|l| l.same(&drawing)));
        assert!(logo_of(&LogoRec::Drawing { ewf: "kein Record".into() }).is_none());
        assert!(logo_of(&LogoRec::Picture { png: "kein PNG".into() }).is_none());
        assert_ne!(logo_print(Some(&text)), logo_print(Some(&drawing)));
        assert_ne!(logo_print(Some(&text)), logo_print(None));
    }
}
