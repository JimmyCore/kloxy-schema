//! The typed form: sheet, zones, title block, list areas and drawing area. It is read from the model of a sheet (the
//! sheet of a form file, or any sheet drawn on a form), so every store gives the same form for the same drawing. What a
//! form file cannot say (list areas) is kept next to it and put on top.

use super::keys::FieldKey;
use crate::{FormKind, PageHeader, Rect, Sheet};

/// The size, position and frame of the sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct FormSheet {
    /// format as the form calls it (`A3_quer`)
    pub format: String,
    /// x0, y0, x1, y1
    pub paper: Rect,
    pub landscape: bool,
    /// the drawing frame, x0, y0, x1, y1
    pub frame: Rect,
    /// frame inside the paper: left, bottom, right, top
    pub margins: [f64; 4],
}

/// Where the number of a path stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelSide {
    Top,
    Bottom,
}

/// The rows of the grid (A, B, C …), for forms that have them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowZones {
    pub count: u8,
    pub height: f64,
}

/// The grid used by cross references: path columns and, optionally, rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Zones {
    /// number of the first path (0 or 1)
    pub first: i64,
    pub count: i64,
    pub width: f64,
    /// left edge of the first path
    pub x0: f64,
    /// where the numbers stand; `None` when the form has none
    pub label: Option<LabelSide>,
    pub rows: Option<RowZones>,
    /// the fields on the strip of the paths: the numbers and the links to the neighbouring sheets
    pub fields: Vec<FormField>,
}

/// A field of the form: what it shows, where it lies and what the form file holds in it.
#[derive(Clone, Debug, PartialEq)]
pub struct FormField {
    pub key: FieldKey,
    /// x0, y0, x1, y1
    pub rect: Rect,
    pub text: String,
}

/// The title block: its box, the fields the book or the person fills, the texts that name them, the lines and the logo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TitleBlock {
    pub rect: Option<Rect>,
    pub fields: Vec<FormField>,
    /// fixed texts: their box and what they say
    pub texts: Vec<(Rect, String)>,
    /// lines and boxes that divide it
    pub lines: Vec<Rect>,
    pub logo: Option<Rect>,
}

/// Where the rows of a list go on a sheet, and how a row looks.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct ListArea {
    /// x0, y0, x1, y1: the rows lie inside
    pub rect: Rect,
    /// text size of the header and of the rows
    pub header_size: f64,
    pub size: f64,
    /// from the baseline of the header to the first row
    pub header_gap: f64,
    pub row_height: f64,
}

impl ListArea {
    /// The area that fits `drawing`, as lists have always been laid out: 30 pt from the frame at the sides, the header 60
    /// pt below the top of the frame, the rows end 140 pt above its bottom; pulled in where the drawing area is smaller.
    pub fn of_frame(frame: Rect, drawing: Rect) -> ListArea {
        let rect = [(frame[0] + 30.0).max(drawing[0]), (frame[1] + 140.0).max(drawing[1]), (frame[2] - 30.0).min(drawing[2]), (frame[3] - 60.0).min(drawing[3])];
        ListArea { rect, header_size: 10.0, size: 9.0, header_gap: 20.0, row_height: 12.5 }
    }
}

/// A form.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub name: String,
    pub sheet: FormSheet,
    pub zones: Zones,
    pub title_block: TitleBlock,
    /// where lists go; the first is the one a list sheet uses
    pub list_areas: Vec<ListArea>,
    /// where the schematic may lie: the frame without the title block and the strip of the paths
    pub drawing_area: Rect,
}

fn rect_of(h: &PageHeader) -> (Rect, Rect) {
    let p = h.paper;
    let f = h.frame;
    ([p[0], p[1], p[0] + p[2], p[1] + p[3]], [f[0], f[1], f[0] + f[2], f[1] + f[3]])
}

fn area(r: Rect) -> f64 {
    (r[2] - r[0]).max(0.0) * (r[3] - r[1]).max(0.0)
}

fn union(a: Option<Rect>, b: Rect) -> Rect {
    match a {
        None => b,
        Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
    }
}

fn inside(outer: Rect, r: Rect) -> bool {
    r[0] >= outer[0] - 0.5 && r[1] >= outer[1] - 0.5 && r[2] <= outer[2] + 0.5 && r[3] <= outer[3] + 0.5
}

impl Form {
    /// The form of a form file being edited: there its texts and shapes are free, yet they are the form.
    pub fn of_edited(name: &str, m: &Sheet) -> Form {
        let mut m = m.clone();
        let texts = m.texts.iter().map(|t| {
            let w = t.text.chars().count() as f64 * t.size * 0.6;
            crate::FormItem { id: t.id, kind: FormKind::Other, text: Some(t.text.clone()), bbox: Some([t.at[0], t.at[1], t.at[0] + w, t.at[1] + t.size]) }
        });
        let shapes = m.shapes.iter().map(|s| crate::FormItem { id: s.id, kind: FormKind::Other, text: None, bbox: s.bbox });
        let parts: Vec<_> = texts.chain(shapes).collect();
        m.form_items.extend(parts);
        Form::of(name, &m)
    }

    /// The form of a sheet drawn on it. A sheet without a frame gives a form with the paper as its frame.
    pub fn of(name: &str, m: &Sheet) -> Form {
        let h = &m.header;
        let (paper, frame) = rect_of(h);
        let frame = if h.has_frame() { frame } else { paper };
        let sheet = FormSheet {
            format: h.format.clone(),
            paper,
            landscape: paper[2] - paper[0] >= paper[3] - paper[1],
            frame,
            margins: [frame[0] - paper[0], frame[1] - paper[1], paper[2] - frame[2], paper[3] - frame[3]],
        };
        let item = |f: &crate::FormItem| f.bbox.map(|b| [b[0].min(b[2]), b[1].min(b[3]), b[0].max(b[2]), b[1].max(b[3])]);
        let field = |f: &crate::FormItem, key: &str, r: Rect| FormField { key: FieldKey::parse(key), rect: r, text: f.text.clone().unwrap_or_default() };
        // the strip of the paths: the numbers and the links to the neighbouring sheets
        let mut strip = Vec::new();
        let mut block_fields = Vec::new();
        for f in &m.form_items {
            let (FormKind::Field(key), Some(r)) = (&f.kind, item(f)) else { continue };
            match FieldKey::parse(key) {
                FieldKey::PathLabel | FieldKey::SheetPrevious | FieldKey::SheetNext => strip.push(field(f, key, r)),
                _ => block_fields.push(field(f, key, r)),
            }
        }
        let frame_w = frame[2] - frame[0];
        let covers_frame = |r: Rect| (r[2] - r[0]) >= 0.9 * frame_w && (r[3] - r[1]) >= 0.9 * (frame[3] - frame[1]);
        // the title block: whatever lies in the lower quarter of the frame and is not the frame itself
        let lower = frame[1] + 0.25 * (frame[3] - frame[1]);
        let mut rect: Option<Rect> = None;
        let mut texts = Vec::new();
        let mut lines = Vec::new();
        let mut logo = None;
        for f in &m.form_items {
            let Some(r) = item(f) else { continue };
            if covers_frame(r)
                || r[3] > lower
                || r[1] < frame[1] - 1.0
                || matches!(&f.kind, FormKind::Field(k) if matches!(FieldKey::parse(k), FieldKey::PathLabel | FieldKey::SheetPrevious | FieldKey::SheetNext))
            {
                continue;
            }
            rect = Some(union(rect, r));
            match (&f.kind, &f.text) {
                (FormKind::Logo, _) => logo = Some(r),
                (FormKind::Other, Some(t)) => texts.push((r, t.clone())),
                (FormKind::Other, None) => lines.push(r),
                _ => {}
            }
        }
        for f in &block_fields {
            rect = Some(union(rect, f.rect));
        }
        let title_block = TitleBlock { rect, fields: block_fields, texts, lines, logo };
        let columns = if h.paths[2] > 0.0 { Some(h.columns()) } else { None };
        let label =
            strip
                .iter()
                .filter(|f| f.key == FieldKey::PathLabel)
                .map(|f| (f.rect[1] + f.rect[3]) / 2.0)
                .next()
                .map(|y| if y >= (frame[1] + frame[3]) / 2.0 { LabelSide::Top } else { LabelSide::Bottom });
        let zones = Zones { first: h.first_path(), count: columns.map(|c| c.2).unwrap_or(0), width: h.path_width(), x0: columns.map(|c| c.0).unwrap_or(h.zero[0]), label, rows: None, fields: strip };
        let drawing_area = drawing_area(frame, &title_block, &zones);
        Form { name: name.to_string(), sheet, zones, title_block, list_areas: vec![ListArea::of_frame(frame, drawing_area)], drawing_area }
    }

    /// The form with the list areas a company set (none: the one made from the drawing stays).
    pub fn with_list_areas(mut self, areas: &[ListArea]) -> Form {
        if !areas.is_empty() {
            self.list_areas = areas.to_vec();
        }
        self
    }

    /// The fields of the title block that `key` names.
    pub fn fields_of<'a>(&'a self, key: &'a FieldKey) -> impl Iterator<Item = &'a FormField> {
        self.title_block.fields.iter().filter(move |f| f.key == *key)
    }

    /// The keys of the data fields the form needs the book for, each once.
    pub fn data_keys(&self) -> Vec<FieldKey> {
        let mut out: Vec<FieldKey> = Vec::new();
        for f in self.title_block.fields.iter().chain(&self.zones.fields) {
            if f.key.is_data() && !out.contains(&f.key) {
                out.push(f.key.clone());
            }
        }
        out
    }
}

/// The frame without the strip of the paths and the title block: the larger of the part above the block and the part
/// beside it.
fn drawing_area(frame: Rect, block: &TitleBlock, zones: &Zones) -> Rect {
    let mut a = frame;
    let numbers: Vec<Rect> = zones.fields.iter().filter(|f| f.key == FieldKey::PathLabel).map(|f| f.rect).collect();
    match zones.label {
        Some(LabelSide::Top) => a[3] = numbers.iter().map(|r| r[1]).fold(a[3], f64::min),
        Some(LabelSide::Bottom) => a[1] = numbers.iter().map(|r| r[3]).fold(a[1], f64::max),
        None => {}
    }
    let Some(b) = block.rect else { return a };
    let above = [a[0], a[1].max(b[3]), a[2], a[3]];
    // a block in the right half leaves the part to its left, one in the left half the part to its right
    let beside = if (b[0] + b[2]) / 2.0 > (a[0] + a[2]) / 2.0 { [a[0], a[1], b[0].min(a[2]), a[3]] } else { [b[2].max(a[0]), a[1], a[2], a[3]] };
    if area(above) >= area(beside) {
        above
    } else {
        beside
    }
}

/// Does the rectangle lie in the drawing area of the form?
pub fn in_drawing_area(form: &Form, r: Rect) -> bool {
    inside(form.drawing_area, r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ElementId, FormItem};

    fn item(id: u32, kind: FormKind, text: &str, bbox: Rect) -> FormItem {
        FormItem { id: ElementId::from_u32(id), kind, text: (!text.is_empty()).then(|| text.to_string()), bbox: Some(bbox) }
    }

    /// An A3 sheet laid out as the company forms are: path numbers on top, a title block over the lower 80 pt.
    fn a3() -> Sheet {
        let field = |k: &str| FormKind::Field(k.into());
        Sheet {
            header: PageHeader {
                format: "A3_quer".into(),
                paper: [0.0, 0.0, 1680.0, 1188.0],
                frame: [40.0, 40.0, 1600.0, 1108.0],
                paths: [-160.0, 94.0, 200.0, 200.0],
                zero: [40.0, 94.0],
                ..Default::default()
            },
            form_items: vec![
                item(1, FormKind::Other, "", [40.0, 39.0, 1640.0, 1148.0]),
                item(2, field("Pge_path"), "1.1", [40.0, 1124.0, 240.0, 1142.0]),
                item(3, field("Pge_path"), "1.2", [240.0, 1124.0, 440.0, 1142.0]),
                item(4, field("Pge_nxt"), "", [1585.0, 1125.0, 1625.0, 1140.0]),
                item(5, FormKind::Other, "", [40.0, 119.0, 1640.0, 119.0]),
                item(6, FormKind::Other, "Bearb.", [385.0, 82.0, 425.0, 94.0]),
                item(7, field("Pge_num"), "1", [1550.0, 41.0, 1610.0, 65.0]),
                item(8, field("0"), "", [70.0, 100.0, 260.0, 115.0]),
                item(9, FormKind::Logo, "", [520.0, 39.0, 680.0, 119.0]),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn a_form_is_read_into_sheet_zones_title_block_and_drawing_area() {
        let f = Form::of("A3", &a3());
        assert_eq!(f.sheet.paper, [0.0, 0.0, 1680.0, 1188.0]);
        assert!(f.sheet.landscape);
        assert_eq!(f.sheet.frame, [40.0, 40.0, 1640.0, 1148.0]);
        assert_eq!(f.sheet.margins, [40.0, 40.0, 40.0, 40.0]);
        assert_eq!((f.zones.first, f.zones.count, f.zones.width, f.zones.x0, f.zones.label), (1, 8, 200.0, 40.0, Some(LabelSide::Top)));
        assert_eq!(f.zones.fields.len(), 3, "two numbers and the link to the next sheet");
        assert_eq!(f.title_block.rect, Some([40.0, 39.0, 1640.0, 119.0]));
        assert_eq!(f.title_block.logo, Some([520.0, 39.0, 680.0, 119.0]));
        assert_eq!(f.title_block.texts.len(), 1);
        let mut edited = a3();
        edited.texts.push(crate::FreeText { id: ElementId::from_u32(90), text: "Gepr.".into(), at: [1300.0, 60.0], size: 8.0, bold: false, font: String::new(), placement: None });
        assert_eq!(Form::of_edited("A3", &edited).title_block.texts.len(), 2, "a free text of a form being edited is the form's");
        assert_eq!(f.title_block.lines.len(), 1);
        assert_eq!(f.title_block.fields.iter().map(|x| x.key.code()).collect::<Vec<_>>(), ["Pge_num", "0"]);
        assert_eq!(f.drawing_area, [40.0, 119.0, 1640.0, 1124.0]);
        assert_eq!(f.data_keys(), vec![FieldKey::SheetNumber, FieldKey::PathLabel, FieldKey::SheetNext]);
    }

    #[test]
    fn the_list_area_keeps_the_old_margins_and_a_company_area_wins() {
        let f = Form::of("A3", &a3());
        assert_eq!(f.list_areas[0].rect, [70.0, 180.0, 1610.0, 1088.0]);
        assert!(in_drawing_area(&f, f.list_areas[0].rect));
        let own = ListArea { rect: [50.0, 200.0, 900.0, 1000.0], ..f.list_areas[0] };
        assert_eq!(f.clone().with_list_areas(&[own]).list_areas, vec![own]);
        assert_eq!(f.clone().with_list_areas(&[]).list_areas, f.list_areas);
    }

    #[test]
    fn a_title_block_in_the_corner_leaves_the_larger_part_as_drawing_area() {
        let mut m = a3();
        m.form_items = vec![
            item(1, FormKind::Other, "", [40.0, 40.0, 1640.0, 1148.0]),
            item(2, FormKind::Other, "", [920.0, 42.0, 1640.0, 202.0]),
            item(3, FormKind::Field("Pge_tit_0".into()), "T", [1084.0, 46.0, 1436.0, 70.0]),
        ];
        let f = Form::of("ISO", &m);
        assert_eq!(f.title_block.rect, Some([920.0, 42.0, 1640.0, 202.0]));
        assert_eq!(f.zones.label, None);
        assert_eq!(f.drawing_area, [40.0, 202.0, 1640.0, 1148.0]);
    }

    #[test]
    fn a_sheet_without_a_frame_takes_the_paper_and_has_no_title_block() {
        let m = Sheet { header: PageHeader { paper: [0.0, 0.0, 600.0, 800.0], ..Default::default() }, ..Default::default() };
        let f = Form::of("leer", &m);
        assert_eq!(f.sheet.frame, [0.0, 0.0, 600.0, 800.0]);
        assert!(!f.sheet.landscape);
        assert_eq!((f.title_block.rect, f.zones.count), (None, 0));
        assert_eq!(f.drawing_area, f.sheet.frame);
    }
}
