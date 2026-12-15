//! What the data fields of a form show: facts of the sheet and of the book. Every store fills the fields with these
//! rules after the book changed, so a sheet shows the same on every store.

pub mod keys;
pub mod layout;
pub mod required;
pub mod swap;
pub mod titleblock;
pub mod types;

pub use keys::{DataField, FieldFormat, FieldKey};
pub use types::SheetType;

use crate::{FormKind, PageHeader, Rect, Sheet};

/// The facts of one sheet that its form fields show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetFacts {
    pub number: i64,
    pub title: String,
    /// plant (`=`) and place (`+`) without their sign
    pub plant: String,
    pub place: String,
    /// revision index as written (`-` before the first revision)
    pub index: String,
    /// day the sheet was made, `yyyy-mm-dd`
    pub created: String,
}

/// The facts of the book: the numbers of the sheets in the order of the book and the three project texts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookFacts {
    pub numbers: Vec<i64>,
    pub project: [String; 3],
    /// the values of the project file for data fields; `None`: they keep what they show
    pub data: Option<std::sync::Arc<FieldData>>,
}

/// Values of the field catalog the data fields of the forms show, as text by path: those of the project, of each plant
/// and location by its code, and of the document of each sheet by its number.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldData {
    pub project: Values,
    pub plants: std::collections::BTreeMap<String, Values>,
    pub locations: std::collections::BTreeMap<String, Values>,
    pub documents: std::collections::BTreeMap<i64, Values>,
}

/// Texts by catalog path.
pub type Values = std::collections::BTreeMap<String, String>;

/// The text the data field `path` shows on `sheet`: a field of the sheet itself (`title`), or a field of its plant,
/// location, document or project (`plant.attr.warranty_until`). A value the project does not have is empty; `None`
/// when the path names nothing a sheet leads to.
pub fn data_text(path: &str, sheet: &SheetFacts, data: &FieldData) -> Option<String> {
    let (head, rest) = path.split_once('.').unwrap_or((path, ""));
    let of = |m: Option<&Values>| m.and_then(|m| m.get(rest)).cloned().unwrap_or_default();
    Some(match (head, rest) {
        ("number", "") => sheet.number.to_string(),
        ("title", "") => sheet.title.clone(),
        ("revision", "") => sheet.index.clone(),
        ("created", "") => sheet.created.clone(),
        ("plant", "code") => sheet.plant.clone(),
        ("location", "code") => sheet.place.clone(),
        ("plant", _) => of(data.plants.get(&sheet.plant)),
        ("location", _) => of(data.locations.get(&sheet.place)),
        ("document", _) => of(data.documents.get(&sheet.number)),
        ("project", _) => of(Some(&data.project)),
        _ => return None,
    })
}

/// The text of the data field `key` on `sheet`. `None`: the key is not a fact of the book (the field keeps its text),
/// or the sheet is not in the book.
pub fn field_text(key: &str, sheet: &SheetFacts, book: &BookFacts) -> Option<String> {
    field_value(&FieldKey::parse(key), sheet, book)
}

/// The text of the field `key` on `sheet`; `None` as for [`field_text`].
pub fn field_value(key: &FieldKey, sheet: &SheetFacts, book: &BookFacts) -> Option<String> {
    let nums = &book.numbers;
    let pos = nums.iter().position(|n| *n == sheet.number)?;
    let signed = |sign: char, v: &str| if v.is_empty() { String::new() } else { format!("{sign}{v}") };
    Some(match key {
        FieldKey::SheetNumber => sheet.number.to_string(),
        FieldKey::SheetLast => nums.last().copied().unwrap_or(sheet.number).to_string(),
        FieldKey::SheetNext => nums.get(pos + 1).map(|n| n.to_string()).unwrap_or_default(),
        FieldKey::SheetPrevious => pos.checked_sub(1).and_then(|i| nums.get(i)).map(|n| n.to_string()).unwrap_or_default(),
        FieldKey::SheetTitle(0) => sheet.title.clone(),
        FieldKey::Plant => signed('=', &sheet.plant),
        FieldKey::Place => signed('+', &sheet.place),
        FieldKey::RevisionIndex => sheet.index.clone(),
        FieldKey::Project(n) => book.project.get(usize::from(*n))?.clone(),
        FieldKey::Created(fmt) => format_date(&sheet.created, fmt),
        FieldKey::Data(d) => d.format.apply(&data_text(&d.path, sheet, book.data.as_deref()?)?),
        FieldKey::SheetTitle(_) | FieldKey::Modified(_) | FieldKey::PathLabel | FieldKey::Free | FieldKey::Other(_) => return None,
    })
}

/// A free (user) field of a form.
#[derive(Clone, Debug, PartialEq)]
pub struct FreeField {
    /// x, y, width, height
    pub rect: [f64; 4],
    /// nearest form label (e.g. "Bearb."), empty if none
    pub label: String,
    pub text: String,
}

/// The key a free field has.
pub const FREE_FIELD: &str = "0";

/// x, y, width, height of a box x0, y0, x1, y1.
pub fn xywh(b: Rect) -> [f64; 4] {
    [b[0], b[1], b[2] - b[0], b[3] - b[1]]
}

/// Same field position (forms are copied 1:1, small float noise allowed).
pub fn same_rect(a: &[f64; 4], b: &[f64; 4]) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 0.6)
}

/// The free fields of a sheet with a guessed label: a form text left of the field in the same row, otherwise the
/// nearest one above.
pub fn free_fields(m: &Sheet) -> Vec<FreeField> {
    let labels: Vec<([f64; 4], String)> = m
        .form_items
        .iter()
        .filter(|f| f.kind == FormKind::Other)
        .filter_map(|f| {
            let t = f.text.as_deref()?.trim().to_string();
            let b = f.bbox?;
            (t.chars().count() > 1).then(|| (xywh(b), t))
        })
        .collect();
    let mut out = Vec::new();
    for f in &m.form_items {
        if f.kind != FormKind::Field(FREE_FIELD.into()) {
            continue;
        }
        let Some(b) = f.bbox else { continue };
        let r = xywh(b);
        let cy = r[1] + r[3] / 2.0;
        let same_row = labels
            .iter()
            .filter(|(l, _)| (l[1] + l[3] / 2.0 - cy).abs() <= r[3].max(8.0) && l[0] + l[2] <= r[0] + 2.0 && r[0] - (l[0] + l[2]) < 120.0)
            .min_by(|a, b| (r[0] - a.0[0]).total_cmp(&(r[0] - b.0[0])));
        let above = || labels.iter().filter(|(l, _)| l[1] >= r[1] && l[1] - r[1] < 40.0 && (l[0] - r[0]).abs() < 60.0).min_by(|a, b| (a.0[1] - r[1]).total_cmp(&(b.0[1] - r[1])));
        let label = same_row.or_else(above).map(|(_, t)| t.clone()).unwrap_or_default();
        out.push(FreeField { rect: r, label, text: f.text.clone().unwrap_or_default() });
    }
    out
}

/// The free fields of the sheets that take one of `values` (matched by their place) and what each one changes to:
/// sheet number, field and text. Fields that already show the text are left out.
pub fn plan_fields<'a>(sheets: impl IntoIterator<Item = (i64, &'a Sheet)>, values: &[([f64; 4], String)]) -> Vec<(i64, crate::ElementId, String)> {
    let mut out = Vec::new();
    for (number, m) in sheets {
        for f in m.form_items.iter().filter(|f| f.kind == FormKind::Field(FREE_FIELD.into())) {
            let Some(b) = f.bbox else { continue };
            let r = xywh(b);
            let Some((_, v)) = values.iter().find(|(vr, _)| same_rect(vr, &r)) else { continue };
            if f.text.clone().unwrap_or_default() != *v {
                out.push((number, f.id, v.clone()));
            }
        }
    }
    out
}

/// The path number a field above the paths shows: `sheet.path` of the path its middle `x` lies in.
pub fn path_text(number: i64, header: &PageHeader, x: f64) -> String {
    format!("{number}.{}", header.path_at(x))
}

/// Today as `yyyy-mm-dd` (UTC), the day a new sheet is made.
pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (y, m, d) = civil_from_days(secs.div_euclid(86400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// Year, month and day of the day `z` days after 1970-01-01.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// A day `yyyy-mm-dd` written after `fmt` (`dd.MM.yyyy`, `d.M.yy` …); anything else stays as it is.
pub fn format_date(iso: &str, fmt: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    if p.len() != 3 {
        return iso.into();
    }
    let (y, m, d) = (p[0], p[1], p[2]);
    let mi: u32 = m.parse().unwrap_or(1);
    let di: u32 = d.parse().unwrap_or(1);
    fmt.replace("yyyy", y).replace("yy", y.get(2..).unwrap_or(y)).replace("dd", &format!("{di:02}")).replace("MM", &format!("{mi:02}")).replace('d', &di.to_string()).replace('M', &mi.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> BookFacts {
        BookFacts { numbers: vec![1, 10, 11, 20], project: ["Mehrzweckhalle".into(), "Nord".into(), String::new()], data: None }
    }

    fn sheet(number: i64) -> SheetFacts {
        SheetFacts { number, title: "Einspeisung".into(), plant: "H12".into(), place: String::new(), index: "-".into(), created: "2026-03-07".into() }
    }

    #[test]
    fn fields_show_the_sheet_its_neighbours_and_the_project() {
        let (b, s) = (book(), sheet(10));
        let f = |k: &str| field_text(k, &s, &b);
        assert_eq!(f("Pge_num").as_deref(), Some("10"));
        assert_eq!(f("Pge_prv").as_deref(), Some("1"));
        assert_eq!(f("Pge_nxt").as_deref(), Some("11"));
        assert_eq!(f("Pge_lst").as_deref(), Some("20"));
        assert_eq!(f("Pge_tit_0").as_deref(), Some("Einspeisung"));
        assert_eq!(f("Pge_anl").as_deref(), Some("=H12"));
        assert_eq!(f("Pge_ort").as_deref(), Some(""), "no place, no sign");
        assert_eq!(f("Pro_1").as_deref(), Some("Nord"));
        assert_eq!(f("Pge_cre_dd.MM.yyyy").as_deref(), Some("07.03.2026"));
        assert_eq!(f("Logo"), None, "not a fact of the book");
        assert_eq!(field_text("Pge_num", &sheet(99), &b), None, "a sheet outside the book");
        assert_eq!(field_text("Pge_prv", &sheet(1), &b).as_deref(), Some(""), "the first has no previous");
    }

    #[test]
    fn data_fields_show_the_project_file_and_keep_their_text_without_one() {
        let s = sheet(10);
        let mut b = book();
        assert_eq!(field_text("kx:project.client.company.name", &s, &b), None, "no project file: the field keeps its text");
        let mut data = FieldData::default();
        data.project.insert("client.company.name".into(), "Gemeinde Musterlingen".into());
        data.plants.insert("H12".into(), Values::from([("attr.warranty_until".into(), "30.06.2028".into())]));
        data.documents.insert(10, Values::from([("dcc".into(), "EFS".into())]));
        b.data = Some(std::sync::Arc::new(data));
        let f = |k: &str| field_text(k, &s, &b);
        assert_eq!(f("kx:project.client.company.name|upper").as_deref(), Some("GEMEINDE MUSTERLINGEN"));
        assert_eq!(f("kx:plant.attr.warranty_until|date:MM/yyyy").as_deref(), Some("06/2028"));
        assert_eq!(f("kx:plant.code").as_deref(), Some("H12"));
        assert_eq!(f("kx:document.dcc").as_deref(), Some("EFS"));
        assert_eq!(f("kx:title").as_deref(), Some("Einspeisung"));
        assert_eq!(f("kx:project.installer.company.name").as_deref(), Some(""), "a value the project lacks is empty");
        assert_eq!(f("kx:location.attr.x").as_deref(), Some(""), "a sheet without a place");
        assert_eq!(f("kx:offer.number"), None, "nothing a sheet leads to");
    }

    #[test]
    fn days_are_counted_from_1970() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20404), (2025, 11, 12));
        assert_eq!(civil_from_days(19782), (2024, 2, 29));
        assert_eq!(today().len(), 10);
    }

    #[test]
    fn dates_follow_their_pattern() {
        assert_eq!(format_date("2026-03-07", "dd.MM.yyyy"), "07.03.2026");
        assert_eq!(format_date("2026-03-07", "d.M.yy"), "7.3.26");
        assert_eq!(format_date("bald", "dd.MM.yyyy"), "bald");
    }

    fn item(id: u32, kind: FormKind, text: &str, bbox: Rect) -> crate::FormItem {
        crate::FormItem { id: crate::ElementId::from_u32(id), kind, text: (!text.is_empty()).then(|| text.to_string()), bbox: Some(bbox) }
    }

    /// A form with the label "Bearb." and a free field to its right, and a free field without a label.
    fn form() -> Sheet {
        let free = || FormKind::Field(FREE_FIELD.into());
        Sheet {
            form_items: vec![
                item(1, FormKind::Other, "Bearb.", [10.0, 100.0, 40.0, 110.0]),
                item(2, free(), "", [42.0, 100.0, 100.0, 110.0]),
                item(3, free(), "x", [300.0, 500.0, 360.0, 510.0]),
                item(4, FormKind::Field("Pro_0".into()), "P", [42.0, 120.0, 100.0, 130.0]),
            ],
            ..Sheet::default()
        }
    }

    #[test]
    fn free_fields_take_the_label_to_their_left_and_leave_data_fields_out() {
        let fields = free_fields(&form());
        assert_eq!(fields.len(), 2);
        assert_eq!((fields[0].label.as_str(), fields[0].rect), ("Bearb.", [42.0, 100.0, 58.0, 10.0]));
        assert_eq!((fields[1].label.as_str(), fields[1].text.as_str()), ("", "x"));
    }

    #[test]
    fn a_field_value_plans_only_the_fields_that_show_something_else() {
        let m = form();
        let rect = free_fields(&m)[0].rect;
        let plan = plan_fields([(5, &m), (6, &m)], &[(rect, "A. Muster".into())]);
        assert_eq!(plan, vec![(5, crate::ElementId::from_u32(2), "A. Muster".to_string()), (6, crate::ElementId::from_u32(2), "A. Muster".to_string())]);
        let same = plan_fields([(5, &m)], &[(free_fields(&m)[1].rect, "x".into())]);
        assert!(same.is_empty(), "already shown");
    }
}
