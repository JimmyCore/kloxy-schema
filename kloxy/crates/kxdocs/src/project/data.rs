//! Project data: the attributes of the sidecar and the dialog data „Projektdaten“.

use kxewf::session::Session;
use kxkxp::file::{AttributeRec, FieldRec};
use kxsdk::project::sidecar::{default_attributes, sidecar_path, Attribute, KProject, Target, HEADER_NAMES};
use serde::Serialize;
use std::path::Path;

/// A free form field of the sheet that an attribute can have as its target.
#[derive(Serialize, Clone, Debug)]
pub struct FieldChoice {
    pub rect: [f64; 4],
    pub label: String,
    pub text: String,
    /// label for the choice, e.g. „Feld neben „Bearb.“ (424/105)“
    pub describe: String,
}

/// What the dialog „Projektdaten“ needs.
#[derive(Serialize, Clone, Debug)]
pub struct ProjectData {
    /// project (.ewf) with a project header, otherwise a single sheet (then there are no targets „Projektkopf“)
    pub is_project: bool,
    /// path of the file `<name>.kx.json`
    pub sidecar: Option<String>,
    /// the file exists (otherwise these are the defaults, saved on the first apply)
    pub saved: bool,
    /// project header (Pro_0 … Pro_2) as in the schema
    pub header: [String; 3],
    pub header_names: Vec<String>,
    pub attributes: Vec<Attribute>,
    /// target per attribute as text
    pub target_texts: Vec<String>,
    /// free form fields of the current sheet (choice for „Ziel im Schema“)
    pub fields: Vec<FieldChoice>,
    /// notes, e.g. two attributes with the same field
    pub warnings: Vec<String>,
}

fn header_names() -> Vec<String> {
    HEADER_NAMES.iter().map(|s| s.to_string()).collect()
}

fn duplicate_targets(attrs: &[Attribute]) -> Vec<String> {
    let mut seen: Vec<[f64; 4]> = Vec::new();
    let mut out = Vec::new();
    for a in attrs {
        if let Target::Field { rect, .. } = &a.target {
            if seen.iter().any(|r| kxewf::session::same_rect(r, rect)) {
                out.push(format!("„{}“ hat dasselbe Feld wie ein anderes Attribut.", a.label));
            }
            seen.push(*rect);
        }
    }
    out
}

fn alias_label(key: &str) -> Option<&'static str> {
    Some(match key {
        "nummer" | "projektnr" | "projektnummer" => "projektnummer",
        "name" | "projekt" | "projektname" => "projektname",
        "zusatz" | "web" => "zusatz / web",
        "geprüft" | "geprueft" | "prüfer" | "pruefer" => "geprüft",
        _ => return None,
    })
}

/// The attribute named by `key`: its label (case ignored, a beginning is enough) or a short name (`nummer`, `name`, `web`).
pub fn find_attr(attrs: &[Attribute], key: &str) -> Option<usize> {
    let k = key.trim().to_lowercase();
    let want = alias_label(&k).unwrap_or(k.as_str()).to_string();
    attrs.iter().position(|a| a.label.trim().to_lowercase() == want).or_else(|| attrs.iter().position(|a| a.label.trim().to_lowercase().starts_with(&want)))
}

/// Attributes of the project: those of the sidecar, otherwise the defaults filled from the schema.
pub fn attributes(s: &Session, kp: Option<&KProject>) -> Vec<Attribute> {
    match kp {
        Some(k) => k.attributes.clone(),
        None => KProject::defaults(s, s.page_nums().first().copied().unwrap_or(0)).attributes,
    }
}

/// Project data for the dialog. `schema`: path of the open file; `page`: sheet for the free fields (0 = the first).
pub fn project_data(s: Option<&Session>, kp: Option<&KProject>, schema: Option<&Path>, page: i64) -> ProjectData {
    let Some(s) = s else {
        return ProjectData {
            is_project: false,
            sidecar: None,
            saved: false,
            header: Default::default(),
            header_names: header_names(),
            attributes: vec![],
            target_texts: vec![],
            fields: vec![],
            warnings: vec![],
        };
    };
    let sidecar = schema.map(sidecar_path);
    let attributes = attributes(s, kp);
    let page = if page > 0 { page } else { s.page_nums().first().copied().unwrap_or(0) };
    let fields = field_choices(s.free_fields(page));
    ProjectData {
        is_project: s.project().is_some(),
        saved: sidecar.as_ref().map(|p| p.is_file()).unwrap_or(false),
        sidecar: sidecar.map(|p| p.display().to_string()),
        header: s.project_header(),
        header_names: header_names(),
        target_texts: attributes.iter().map(|a| a.target.describe()).collect(),
        warnings: duplicate_targets(&attributes),
        attributes,
        fields,
    }
}

/// The free fields of a sheet as the dialog offers them.
fn field_choices(fields: Vec<kxmodel::form::FreeField>) -> Vec<FieldChoice> {
    fields
        .into_iter()
        .map(|f| {
            let t = Target::Field { rect: f.rect, label: f.label.clone() };
            let describe = if f.text.is_empty() { t.describe() } else { format!("{}  = „{}“", t.describe(), f.text) };
            FieldChoice { rect: f.rect, label: f.label, text: f.text, describe }
        })
        .collect()
}

/// What the dialog shows for a kloxy schematic: its three project texts, then the attributes it keeps, or the defaults
/// from the form of its first sheet while it keeps none. `current` is the sheet the free fields are offered from.
pub fn kloxy_data(texts: &[String; 3], stored: Option<&[AttributeRec]>, first: Option<&kxmodel::Sheet>, current: Option<&kxmodel::Sheet>) -> ProjectData {
    let attributes = match stored {
        Some(rows) => KLOXY_LABELS
            .iter()
            .zip(texts)
            .enumerate()
            .map(|(i, (label, value))| Attribute { label: (*label).into(), value: value.clone(), target: Target::Header(i) })
            .chain(rows.iter().map(|r| Attribute {
                label: r.label.clone(),
                value: r.value.clone(),
                target: r.field.as_ref().map(|f| Target::Field { rect: f.rect, label: f.label.clone() }).unwrap_or_default(),
            }))
            .collect(),
        None => default_attributes(texts, &first.map(kxmodel::form::free_fields).unwrap_or_default(), true),
    };
    ProjectData {
        is_project: true,
        sidecar: None,
        saved: stored.is_some(),
        header: texts.clone(),
        header_names: header_names(),
        target_texts: attributes.iter().map(|a| a.target.describe()).collect(),
        warnings: duplicate_targets(&attributes),
        attributes,
        fields: current.map(|m| field_choices(kxmodel::form::free_fields(m))).unwrap_or_default(),
    }
}

const KLOXY_LABELS: [&str; 3] = ["Projektnummer", "Projektname", "Zusatz / Web"];

/// The three project texts and the other attributes of a kloxy schematic that the attributes of the dialog set.
/// Targets are the project head (three texts), a free field of the forms, or none.
pub fn kloxy_attributes(attrs: &[Attribute]) -> Result<([String; 3], Vec<AttributeRec>), String> {
    let mut texts: [String; 3] = Default::default();
    let mut rows = Vec::new();
    for a in attrs {
        match &a.target {
            Target::Header(i) if *i < texts.len() => texts[*i] = a.value.trim().to_string(),
            Target::Header(_) => return Err(format!("„{}“: der Projektkopf hat nur drei Texte.", a.label)),
            Target::Field { rect, label } => rows.push(AttributeRec { label: a.label.clone(), value: a.value.clone(), field: Some(FieldRec { rect: *rect, label: label.clone() }) }),
            Target::None => rows.push(AttributeRec { label: a.label.clone(), value: a.value.clone(), field: None }),
        }
    }
    Ok((texts, rows))
}

/// Targets the attributes may have: the project header only in projects, and only its three texts.
pub fn check_targets(is_project: bool, attrs: &[Attribute]) -> Result<(), String> {
    if !is_project {
        if let Some(a) = attrs.iter().find(|a| matches!(a.target, Target::Header(_))) {
            return Err(format!("„{}“: den Projektkopf gibt es nur in einem Schema, nicht im Einzelblatt.", a.label));
        }
    }
    if let Some(a) = attrs.iter().find(|a| matches!(&a.target, Target::Header(i) if *i >= HEADER_NAMES.len())) {
        return Err(format!("„{}“: der Projektkopf hat nur drei Texte.", a.label));
    }
    Ok(())
}

/// Attributes as a message line: „label = value; …“ (empty values as „–“).
pub fn attribute_list(attrs: &[Attribute]) -> String {
    attrs.iter().map(|a| format!("{} = {}", a.label, if a.value.trim().is_empty() { "–" } else { a.value.trim() })).collect::<Vec<_>>().join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> [f64; 4] {
        [42.0, 100.0, 58.0, 10.0]
    }

    #[test]
    fn the_attributes_of_the_dialog_split_into_the_three_texts_and_the_rows_a_kloxy_schematic_keeps() {
        let attrs = vec![
            Attribute { label: "Projektnummer".into(), value: " P-1 ".into(), target: Target::Header(0) },
            Attribute { label: "Zusatz / Web".into(), value: "web".into(), target: Target::Header(2) },
            Attribute { label: "Bearbeiter".into(), value: "A. Muster".into(), target: Target::Field { rect: rect(), label: "Bearb.".into() } },
            Attribute { label: "Kunde".into(), value: "Muster AG".into(), target: Target::None },
        ];
        let (texts, rows) = kloxy_attributes(&attrs).unwrap();
        assert_eq!(texts, ["P-1".to_string(), String::new(), "web".to_string()]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].field, Some(FieldRec { rect: rect(), label: "Bearb.".into() }));
        assert_eq!((rows[1].label.as_str(), rows[1].field.clone()), ("Kunde", None));
        let bad = vec![Attribute { label: "Vierter".into(), value: "x".into(), target: Target::Header(3) }];
        assert!(kloxy_attributes(&bad).is_err());
    }

    #[test]
    fn a_kloxy_schematic_shows_its_stored_attributes_after_the_three_texts_and_the_defaults_before_it_keeps_any() {
        let texts = ["P".to_string(), "N".to_string(), "W".to_string()];
        let none = kloxy_data(&texts, None, None, None);
        assert_eq!(none.attributes.iter().take(3).map(|a| a.value.as_str()).collect::<Vec<_>>(), ["P", "N", "W"]);
        assert!(none.attributes.iter().any(|a| a.label == "Kunde"), "the defaults offer the usual attributes");
        let rows = vec![AttributeRec { label: "Bauherr".into(), value: "Gemeinde".into(), field: Some(FieldRec { rect: rect(), label: "Bauherr".into() }) }];
        let kept = kloxy_data(&texts, Some(&rows), None, None);
        assert_eq!(kept.attributes.len(), 4);
        assert_eq!(kept.attributes[3].label, "Bauherr");
        assert!(matches!(&kept.attributes[3].target, Target::Field { label, .. } if label == "Bauherr"));
        assert!(kept.attributes[..3].iter().all(|a| matches!(a.target, Target::Header(_))));
    }
}
