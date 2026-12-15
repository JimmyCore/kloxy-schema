//! Runs a list definition over the records of its subject: filter, group, sort, cells, total rows.

use super::data::{ListData, RowRef};
use super::def::{Cond, Format, ListDef, SortKey, Test, Total, Value};
use super::edit::ListField;
use kxmodel::PlacementId;
use kxproject::fields::{catalog, Subject};
use std::cmp::Ordering;
use std::collections::HashMap;

/// A value of a record.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Text(String),
    Number(f64),
}

impl Val {
    /// The value as text.
    pub fn text(&self) -> String {
        match self {
            Val::Text(t) => t.clone(),
            Val::Number(n) => n.to_string(),
        }
    }
}

/// One object of a subject as a list reads it: its values by catalog path.
#[derive(Clone, Debug, Default)]
pub struct Record {
    values: HashMap<String, Val>,
    /// the record that speaks for a grouped row (the main symbol of a device)
    pub main: bool,
    /// the symbols the record points at
    pub syms: Vec<PlacementId>,
    /// sheet of the record, 0 when none
    pub page: i64,
    /// the device or cable the record is
    pub tag: Option<kxmodel::TagId>,
    /// the wire pieces of the connection the record is, on its sheet
    pub wires: Vec<kxmodel::ElementId>,
    /// the object of the project file the record is (a project article, a data point)
    pub object: Option<kxproject::ObjectId>,
    /// how many pieces the record stands for when a row counts or sums; none: one
    pub pieces: Option<f64>,
}

impl Record {
    pub fn new(main: bool) -> Record {
        Record { main, ..Default::default() }
    }

    /// How many pieces it counts for.
    pub fn weight(&self) -> f64 {
        self.pieces.unwrap_or(1.0)
    }

    /// Sets a text; an empty text is no value.
    pub fn text(&mut self, path: &str, v: impl Into<String>) -> &mut Record {
        let v = v.into();
        if !v.is_empty() {
            self.values.insert(path.to_string(), Val::Text(v));
        }
        self
    }

    pub fn number(&mut self, path: &str, v: Option<f64>) -> &mut Record {
        if let Some(v) = v {
            self.values.insert(path.to_string(), Val::Number(v));
        }
        self
    }

    /// The paths the record has a value for.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }

    pub fn get(&self, path: &str) -> Option<&Val> {
        self.values.get(path)
    }

    /// Every value as text, by path.
    pub fn texts(&self) -> std::collections::BTreeMap<String, String> {
        self.values.iter().map(|(k, v)| (k.clone(), v.text())).collect()
    }

    fn text_of(&self, path: &str) -> String {
        self.get(path).map(Val::text).unwrap_or_default()
    }

    fn number_of(&self, path: &str) -> Option<f64> {
        match self.get(path)? {
            Val::Number(n) => Some(*n),
            Val::Text(t) => t.trim().parse().ok(),
        }
    }
}

/// The records of one row: the main ones first, then the others, each in their order.
struct Row<'a> {
    records: Vec<&'a Record>,
}

impl Row<'_> {
    fn field(&self, path: &str) -> String {
        self.records.iter().map(|r| r.text_of(path)).find(|t| !t.is_empty()).unwrap_or_default()
    }

    fn passes(&self, c: &Cond) -> bool {
        test(&self.field(&c.path), &c.test)
    }

    /// The value before it is formatted; `pos`: the running number of the row.
    fn raw(&self, v: &Value, pos: usize) -> Raw {
        match v {
            Value::Text(t) => Raw::Text(t.clone()),
            Value::Position => Raw::Text(if pos == 0 { String::new() } else { pos.to_string() }),
            Value::CountIf(c) => match self.records.iter().filter(|r| passes(r, c)).count() {
                0 => Raw::Text(String::new()),
                n => Raw::Text(n.to_string()),
            },
            Value::If(i) => self.raw(if self.passes(&i.when) { &i.then } else { &i.otherwise }, pos),
            Value::Lookup(l) => {
                let v = self.field(&l.path);
                Raw::Text(l.table.get(&v).cloned().unwrap_or(v))
            }
            Value::Field(p) => Raw::Text(self.field(p)),
            Value::First(ps) => Raw::Text(ps.iter().map(|p| self.field(p)).find(|t| !t.is_empty()).unwrap_or_default()),
            Value::Fields(ps) => Raw::Parts(ps.iter().map(|p| self.field(p)).collect()),
            Value::Count => {
                let n: f64 = self.records.iter().map(|r| r.weight()).sum();
                Raw::Text(if n.fract() == 0.0 { format!("{n:.0}") } else { n.to_string() })
            }
            Value::Sum(p) => {
                let nums: Vec<f64> = self.records.iter().filter_map(|r| r.number_of(p).map(|x| x * r.weight())).collect();
                if nums.is_empty() {
                    Raw::Text(String::new())
                } else {
                    Raw::Number(nums.iter().sum::<f64>() + 0.0)
                }
            }
            Value::Join(p) => {
                let mut seen: Vec<String> = Vec::new();
                for r in &self.records {
                    let t = r.text_of(p);
                    if !t.is_empty() && !seen.contains(&t) {
                        seen.push(t);
                    }
                }
                Raw::Many(seen)
            }
        }
    }

    fn key(&self, v: &Value) -> String {
        match self.raw(v, 0) {
            Raw::Text(t) => t,
            Raw::Number(n) => n.to_string(),
            Raw::Parts(ps) | Raw::Many(ps) => ps.join("\u{1f}"),
        }
    }
}

/// A value before it is formatted.
enum Raw {
    Text(String),
    Number(f64),
    /// fields one after the other
    Parts(Vec<String>),
    /// distinct values of the records
    Many(Vec<String>),
}

fn number_text(n: f64, f: &Format) -> String {
    match f.decimals {
        Some(d) => format!("{n:.*}", usize::from(d)),
        None => n.to_string(),
    }
}

fn one(t: &str, f: &Format) -> String {
    if t.is_empty() {
        return f.empty.clone();
    }
    let t = match (f.decimals, t.trim().parse::<f64>(), &f.yes_no) {
        (_, _, Some([yes, _])) if t == "true" => yes.clone(),
        (_, _, Some([_, no])) if t == "false" => no.clone(),
        (Some(_), Ok(n), _) => number_text(n, f),
        _ => t.to_string(),
    };
    format!("{}{t}", f.prefix)
}

fn cell(raw: Raw, f: &Format) -> String {
    match raw {
        Raw::Text(t) => one(&t, f),
        Raw::Number(n) => format!("{}{}", f.prefix, number_text(n, f)),
        Raw::Parts(ps) => ps.join(f.sep.as_deref().unwrap_or(" ")),
        Raw::Many(ps) => {
            let joined = ps.iter().map(|p| one(p, &Format { empty: String::new(), ..f.clone() })).collect::<Vec<_>>().join(f.sep.as_deref().unwrap_or(", "));
            if joined.is_empty() {
                f.empty.clone()
            } else {
                joined
            }
        }
    }
}

fn passes(r: &Record, c: &Cond) -> bool {
    test(&r.text_of(&c.path), &c.test)
}

fn test(v: &str, t: &Test) -> bool {
    match t {
        Test::In(xs) => xs.iter().any(|x| x == v),
        Test::NotIn(xs) => !xs.iter().any(|x| x == v),
        Test::Set(want) => v.is_empty() != *want,
    }
}

/// Splits text into runs of digits and others, so `X1:10` sorts after `X1:2`.
pub(crate) fn natural_cmp(a: &str, b: &str) -> Ordering {
    fn runs(s: &str) -> Vec<(bool, &str)> {
        let mut out = Vec::new();
        let mut start = 0;
        let mut digit = None;
        for (i, c) in s.char_indices() {
            let d = c.is_ascii_digit();
            if digit.is_some_and(|x| x != d) {
                out.push((digit.unwrap_or(false), &s[start..i]));
                start = i;
            }
            digit = Some(d);
        }
        if start < s.len() {
            out.push((digit.unwrap_or(false), &s[start..]));
        }
        out
    }
    let (ra, rb) = (runs(a), runs(b));
    for (x, y) in ra.iter().zip(rb.iter()) {
        let o = match (x, y) {
            ((true, x), (true, y)) => {
                let (x, y) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                x.len().cmp(&y.len()).then_with(|| x.cmp(y))
            }
            ((_, x), (_, y)) => x.cmp(y),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    ra.len().cmp(&rb.len())
}

fn compare(a: &Row, b: &Row, keys: &[SortKey]) -> Ordering {
    for k in keys {
        let (x, y) = (a.key(&k.value), b.key(&k.value));
        let o = if k.natural { natural_cmp(&x, &y) } else { x.cmp(&y) };
        if o != Ordering::Equal {
            return o;
        }
    }
    Ordering::Equal
}

/// What a column can edit: a field of the row's own object that a table may write, as the list edits it today.
fn editable(subject: Subject, v: &Value) -> Option<ListField> {
    let Value::Field(p) = v else { return None };
    // what names another object or makes the key of a data point
    let article = Subject::Object(kxproject::ObjectKind::ProjectArticle);
    match (subject, p.as_str()) {
        (s, "plant.code") if s == article || s == Subject::DataPoint => return Some(ListField::Plant),
        (s, "cabinet.name") if s == article => return Some(ListField::Cabinet),
        (Subject::DataPoint, "aggregate") => return Some(ListField::Aggregate),
        (Subject::DataPoint, "function") => return Some(ListField::Function),
        (Subject::DataPoint, "code") => return Some(ListField::PointCode),
        _ => {}
    }
    let r = catalog().resolve(subject, p).ok()?;
    if !r.writable() {
        return None;
    }
    match (subject, p.as_str()) {
        (_, "article") => Some(ListField::Typ),
        (Subject::Device | Subject::Cable, "description") => Some(ListField::Bezeichnung),
        (Subject::Terminal, "number") => Some(ListField::Klemme),
        (Subject::Cable, key) => ListField::of_cable_key(key),
        (Subject::Conductor, "cores") => Some(ListField::Core),
        (Subject::Object(kxproject::ObjectKind::ProjectArticle) | Subject::DataPoint, key) => ListField::of_project_key(key),
        _ => None,
    }
}

/// The list of `def` over `records`, in their order.
pub fn run(def: &ListDef, records: &[Record]) -> ListData {
    let subject = def.subject().ok();
    let kept: Vec<&Record> = records.iter().filter(|r| def.filter.iter().all(|c| passes(r, c))).collect();
    let mut rows: Vec<Row> = if def.group.is_empty() {
        kept.into_iter().map(|r| Row { records: vec![r] }).collect()
    } else {
        let mut index: HashMap<Vec<String>, usize> = HashMap::new();
        let mut rows: Vec<Row> = Vec::new();
        for r in kept {
            let one = Row { records: vec![r] };
            let key: Vec<String> = def.group.iter().map(|g| one.key(g)).collect();
            match index.get(&key) {
                Some(i) => rows[*i].records.push(r),
                None => {
                    index.insert(key, rows.len());
                    rows.push(one);
                }
            }
        }
        rows
    };
    for row in &mut rows {
        // the main records speak for the row; the order among each kind stays
        row.records.sort_by_key(|r| !r.main);
    }
    if !def.sort.is_empty() {
        rows.sort_by(|a, b| compare(a, b, &def.sort));
    }
    let mut out = ListData {
        kind: def.id.clone(),
        title: def.title.clone(),
        headers: def.headers(),
        widths: def.columns.iter().map(|c| c.width).collect(),
        edit: def.columns.iter().map(|c| subject.and_then(|s| editable(s, &c.value))).collect(),
        ..Default::default()
    };
    out.output = def.output.clone().unwrap_or_default();
    let with_refs = records.iter().any(|r| !r.syms.is_empty() || r.tag.is_some() || !r.wires.is_empty() || r.object.is_some());
    let break_on = def.output.as_ref().and_then(|o| o.page_break.as_ref());
    let mut last_break: Option<String> = None;
    let mut i = 0;
    let mut pos = 0;
    while i < rows.len() {
        let end = match &def.subtotal {
            Some(t) => {
                let head: Vec<String> = def.group.iter().take(t.by).map(|g| rows[i].key(g)).collect();
                (i..rows.len()).find(|j| def.group.iter().take(t.by).map(|g| rows[*j].key(g)).collect::<Vec<_>>() != head).unwrap_or(rows.len())
            }
            None => rows.len(),
        };
        for row in &rows[i..end] {
            pos += 1;
            if let Some(v) = break_on {
                let key = row.key(v);
                if last_break.as_ref().is_some_and(|k| *k != key) {
                    out.page_breaks.push(out.rows.len());
                }
                last_break = Some(key);
            }
            out.rows.push(def.columns.iter().map(|c| cell(row.raw(&c.value, pos), &c.format)).collect());
            if with_refs {
                let mut syms: Vec<PlacementId> = Vec::new();
                for s in row.records.iter().flat_map(|r| r.syms.iter()) {
                    if !syms.contains(s) {
                        syms.push(*s);
                    }
                }
                let first = row.records.first();
                let wires = first.map(|r| r.wires.clone()).unwrap_or_default();
                let objects = row.records.iter().filter_map(|r| r.object).collect();
                out.refs.push(RowRef { syms, page: first.map(|r| r.page).unwrap_or(0), tag: first.and_then(|r| r.tag), wires, objects });
            }
        }
        if def.subtotal.is_some() {
            out.rows.push(def.columns.iter().map(|c| total_cell(c.total.as_ref(), &c.value, &c.format, &rows[i..end])).collect());
            if with_refs {
                out.refs.push(RowRef::default());
            }
        }
        i = end;
    }
    out
}

fn total_cell(t: Option<&Total>, v: &Value, f: &Format, rows: &[Row]) -> String {
    match t {
        None => String::new(),
        Some(Total::Text(s)) => s.clone(),
        Some(Total::Same) => rows.first().map(|r| cell(r.raw(v, 0), f)).unwrap_or_default(),
        Some(Total::Sum) => {
            let sum: f64 = v.paths().iter().flat_map(|p| rows.iter().flat_map(|r| r.records.iter()).filter_map(move |r| r.number_of(p).map(|x| x * r.weight()))).sum::<f64>() + 0.0;
            number_text(sum, f)
        }
        Some(Total::RowsWithout { path, text }) => {
            let n = rows.iter().filter(|r| r.field(path).is_empty()).count();
            if n == 0 {
                String::new()
            } else {
                text.replace("{}", &n.to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order_counts_numbers() {
        let mut v = vec!["X1:10", "X1:2", "X1:1", "X2:1", "X1:02"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["X1:1", "X1:2", "X1:02", "X1:10", "X2:1"]);
    }
}
