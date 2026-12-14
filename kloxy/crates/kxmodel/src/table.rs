//! A list as a table on sheets: what a list definition gives (header, rows, where a new sheet starts) and how it lies in
//! the list area of a form. Table sheet, PDF and the other outputs read the same layout, so they show the same rows.

use crate::draw::{Color, Item, Prim, Stroke};
use crate::form::layout::ListArea;
use crate::{text_width, P};

/// How the rows of a list are spread over sheets.
#[derive(Clone, Debug, PartialEq)]
pub struct TableOutput {
    /// rows (by place in `TableSpec::rows`) that start a new sheet, ascending; the first row needs none
    pub page_breaks: Vec<usize>,
    /// rows kept free at the end of every sheet
    pub reserve_rows: usize,
    /// the header on every sheet, else on the first only
    pub repeat_header: bool,
}

impl Default for TableOutput {
    fn default() -> Self {
        TableOutput { page_breaks: Vec::new(), reserve_rows: 0, repeat_header: true }
    }
}

/// What goes onto the sheets of a table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableSpec {
    pub title: String,
    pub headers: Vec<String>,
    /// relative column widths
    pub widths: Vec<f64>,
    pub rows: Vec<Vec<String>>,
    pub output: TableOutput,
}

/// A text of a table sheet: its start point (baseline, left), size and weight.
#[derive(Clone, Debug, PartialEq)]
pub struct CellText {
    pub at: P,
    pub text: String,
    pub size: f64,
    pub bold: bool,
}

/// One sheet of a table.
#[derive(Clone, Debug, PartialEq)]
pub struct TablePage {
    /// the title of the sheet: the title of the table, numbered when the table has several sheets
    pub title: String,
    /// the rows of the spec this sheet shows, in order
    pub rows: std::ops::Range<usize>,
    pub texts: Vec<CellText>,
    /// the lines (under the header)
    pub rules: Vec<[P; 2]>,
}

/// The text cut to `width` at `size`, with an ellipsis where it was cut.
pub fn clip(text: &str, size: f64, width: f64) -> String {
    if text_width(text, size) <= width {
        return text.to_string();
    }
    let mut s = String::new();
    for c in text.chars() {
        let t = format!("{s}{c}…");
        if text_width(&t, size) > width {
            break;
        }
        s.push(c);
    }
    format!("{s}…")
}

/// How many rows fit on one sheet of `area`, without the rows kept free.
pub fn rows_per_sheet(area: &ListArea, reserve: usize) -> usize {
    let first_y = area.rect[3] - area.header_size;
    let room = ((first_y - 24.0 - area.rect[1]) / area.row_height).floor().max(0.0) as usize;
    room.max(5).saturating_sub(reserve).max(1)
}

/// The column edges: `n + 1` x values across the list area, wide as `widths` say.
fn column_edges(widths: &[f64], columns: usize, area: &ListArea) -> Vec<f64> {
    let widths: Vec<f64> = (0..columns).map(|c| widths.get(c).copied().unwrap_or(1.0)).collect();
    let total: f64 = widths.iter().sum::<f64>().max(1.0);
    let avail = area.rect[2] - area.rect[0];
    let mut xs = vec![area.rect[0]];
    for w in &widths {
        xs.push(xs.last().copied().unwrap_or(area.rect[0]) + avail * w / total);
    }
    xs
}

/// The sheets of a table in `area`: the rows in runs between the page breaks, each run over as many sheets as it needs.
pub fn layout(spec: &TableSpec, area: &ListArea) -> Vec<TablePage> {
    let per_page = rows_per_sheet(area, spec.output.reserve_rows);
    let mut starts: Vec<usize> = spec.output.page_breaks.iter().copied().filter(|b| *b > 0 && *b < spec.rows.len()).collect();
    starts.sort_unstable();
    starts.dedup();
    starts.insert(0, 0);
    let mut ranges = Vec::new();
    for (k, from) in starts.iter().enumerate() {
        let to = starts.get(k + 1).copied().unwrap_or(spec.rows.len());
        let mut at = *from;
        while at < to {
            ranges.push(at..(at + per_page).min(to));
            at += per_page;
        }
    }
    if ranges.is_empty() {
        ranges.push(0..0);
    }
    let xs = column_edges(&spec.widths, spec.headers.len(), area);
    let first_y = area.rect[3] - area.header_size;
    let count = ranges.len();
    ranges
        .into_iter()
        .enumerate()
        .map(|(k, rows)| {
            let title = if count > 1 { format!("{} ({}/{count})", spec.title, k + 1) } else { spec.title.clone() };
            let mut texts = Vec::new();
            let mut rules = Vec::new();
            let mut y = first_y;
            if k == 0 || spec.output.repeat_header {
                for (c, h) in spec.headers.iter().enumerate() {
                    texts.push(CellText { at: [xs[c], y], text: clip(h, area.header_size, xs[c + 1] - xs[c] - 6.0), size: area.header_size, bold: true });
                }
                rules.push([[area.rect[0], y - 5.0], [area.rect[2], y - 5.0]]);
                y -= area.header_gap;
            }
            for row in &spec.rows[rows.clone()] {
                for (c, cell) in row.iter().enumerate().take(spec.headers.len()) {
                    if !cell.is_empty() {
                        texts.push(CellText { at: [xs[c], y], text: clip(&cell.replace('\n', " "), area.size, xs[c + 1] - xs[c] - 6.0), size: area.size, bold: false });
                    }
                }
                y -= area.row_height;
            }
            TablePage { title, rows, texts, rules }
        })
        .collect()
}

/// What a sheet of the table draws: its texts and lines as drawing primitives (for output that does not go through a
/// schematic).
pub fn prims(page: &TablePage) -> Vec<Item> {
    let mut out: Vec<Item> = page
        .rules
        .iter()
        .map(|[a, b]| Item { prim: Prim::Path { pts: vec![*a, *b], closed: false, stroke: Some(Stroke { width: 0.5, color: Color::BLACK, dash: vec![] }), fill: None }, obj: None })
        .collect();
    for t in &page.texts {
        out.push(Item {
            prim: Prim::Text {
                origin: [t.at[0], t.at[1] - t.size * 0.2],
                w: text_width(&t.text, t.size),
                h: t.size * 1.2,
                text: t.text.clone(),
                size: t.size,
                just: 0,
                bold: t.bold,
                italic: false,
                line: t.size * 1.2,
                rotate: 0.0,
                color: Color::BLACK,
                font: String::new(),
                kern: 0.0,
            },
            obj: None,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> ListArea {
        ListArea { rect: [30.0, 140.0, 800.0, 1100.0], header_size: 10.0, header_gap: 20.0, size: 9.0, row_height: 12.5 }
    }

    fn spec(rows: usize) -> TableSpec {
        TableSpec {
            title: "Liste".into(),
            headers: vec!["Nr".into(), "Text".into()],
            widths: vec![1.0, 3.0],
            rows: (0..rows).map(|i| vec![i.to_string(), format!("Zeile {i}")]).collect(),
            output: TableOutput::default(),
        }
    }

    #[test]
    fn rows_fill_the_sheets_in_order_and_the_title_counts_them() {
        let pages = layout(&spec(200), &area());
        let per = rows_per_sheet(&area(), 0);
        assert_eq!(pages.len(), 200usize.div_ceil(per));
        assert_eq!(pages[0].rows, 0..per);
        assert_eq!(pages.last().unwrap().rows.end, 200);
        assert_eq!(pages[1].title, format!("Liste (2/{})", pages.len()));
        assert_eq!(layout(&spec(3), &area())[0].title, "Liste");
        let one = &layout(&spec(3), &area())[0];
        assert_eq!(one.texts.iter().filter(|t| t.bold).count(), 2, "the header");
        assert_eq!(one.texts.len(), 2 + 3 * 2);
    }

    #[test]
    fn a_page_break_starts_a_new_sheet_and_reserve_rows_stay_free() {
        let mut s = spec(10);
        s.output.page_breaks = vec![4, 4, 0, 99];
        let pages = layout(&s, &area());
        assert_eq!(pages.iter().map(|p| p.rows.clone()).collect::<Vec<_>>(), vec![0..4, 4..10]);
        let mut r = spec(200);
        r.output.reserve_rows = 10;
        assert_eq!(rows_per_sheet(&area(), 10) + 10, rows_per_sheet(&area(), 0));
        assert_eq!(layout(&r, &area())[0].rows.len(), rows_per_sheet(&area(), 10));
    }

    #[test]
    fn the_header_repeats_unless_the_list_says_not() {
        let mut s = spec(200);
        let pages = layout(&s, &area());
        assert!(pages.iter().all(|p| p.rules.len() == 1));
        s.output.repeat_header = false;
        let pages = layout(&s, &area());
        assert_eq!(pages[0].rules.len(), 1);
        assert!(pages[1..].iter().all(|p| p.rules.is_empty() && !p.texts.iter().any(|t| t.bold)));
    }

    #[test]
    fn an_empty_table_has_one_sheet_with_its_header() {
        let pages = layout(&spec(0), &area());
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].rows, 0..0);
        assert_eq!(pages[0].texts.len(), 2);
    }

    #[test]
    fn a_long_text_is_cut_with_an_ellipsis() {
        assert_eq!(clip("kurz", 9.0, 100.0), "kurz");
        let c = clip("ein sehr langer Text, der nicht passt", 9.0, 40.0);
        assert!(c.ends_with('…') && text_width(&c, 9.0) <= 40.0);
    }

    #[test]
    fn the_primitives_hold_every_text_and_line() {
        let pages = layout(&spec(2), &area());
        let items = prims(&pages[0]);
        assert_eq!(items.len(), pages[0].texts.len() + pages[0].rules.len());
    }
}
