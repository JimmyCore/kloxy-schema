//! List definitions: a list is data, not code. A definition names the subject its rows come from, which of them to
//! show, how to group and sort them and what each column shows, all as paths of the field catalog. The lists kloxy
//! ships are definitions of the same kind (`shipped.json`); companies and projects add their own ([`super::library`]).

use kxproject::fields::{catalog, PathError, Subject};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// A list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListDef {
    /// stable key (`geraete`)
    pub id: String,
    pub title: String,
    /// key of the subject the rows come from (`device`, `terminal`)
    pub subject: String,
    /// the project articles count with the devices, under the same paths (article, place, plant), each for its quantity
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub project_articles: bool,
    /// only records that meet every condition
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filter: Vec<Cond>,
    /// one row per distinct combination of these values; empty: one row per record
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group: Vec<Value>,
    /// order of the rows; empty: the order of the subject (groups by their first record)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sort: Vec<SortKey>,
    pub columns: Vec<ColumnDef>,
    /// a total row after the rows that share the first `by` group values
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtotal: Option<Subtotal>,
    /// how the rows go onto sheets (table sheet, PDF)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Output>,
}

/// How a list goes onto sheets: where a new sheet starts, rows kept free, the header and the columns a sheet has room for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Output {
    /// a new sheet starts where this value changes from one row to the next
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_break: Option<Value>,
    /// rows kept free at the end of every sheet
    #[serde(skip_serializing_if = "is_zero")]
    pub reserve_rows: usize,
    /// the header on the first sheet only; otherwise on every sheet
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub header_once: bool,
    /// the columns a sheet shows, in this order; empty: all columns as the list has them
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sheet_columns: Vec<SheetColumn>,
}

/// A column of a table sheet: which column of the list, how wide, and a shorter header where the sheet needs one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetColumn {
    pub column: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    /// relative width
    #[serde(default = "one")]
    pub width: f64,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// What a cell shows, read from the records of its row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    /// a field; in a grouped row the value of the main record, else the first that has one
    Field(String),
    /// the first of these fields that has a value
    First(Vec<String>),
    /// several fields one after the other, separated by `sep` (a blank by default)
    Fields(Vec<String>),
    /// the number of records in the row
    Count,
    /// the sum of a number field over the records of the row; empty when none has one
    Sum(String),
    /// the distinct values of a field over the records of the row, in their order, separated by `sep` (", " by default)
    Join(String),
    /// a fixed text
    Text(String),
    /// the running number of the row, from 1 (total rows do not count)
    Position,
    /// the number of records in the row that meet the condition; empty when none does
    CountIf(Cond),
    /// `then` when the row meets the condition, else `otherwise`
    If(Box<IfValue>),
    /// a field whose value is replaced by its entry in the table; a value without an entry stays
    Lookup(Lookup),
}

/// A value chosen by a condition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IfValue {
    pub when: Cond,
    pub then: Value,
    #[serde(rename = "else", default = "nothing", skip_serializing_if = "is_nothing")]
    pub otherwise: Value,
}

fn nothing() -> Value {
    Value::Text(String::new())
}

fn is_nothing(v: &Value) -> bool {
    *v == nothing()
}

/// A field translated by a table (`BK` → `schwarz`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lookup {
    pub path: String,
    pub table: std::collections::BTreeMap<String, String>,
}

impl Value {
    /// The catalog paths the value reads.
    pub fn paths(&self) -> Vec<&str> {
        match self {
            Value::Field(p) | Value::Sum(p) | Value::Join(p) | Value::Lookup(Lookup { path: p, .. }) | Value::CountIf(Cond { path: p, .. }) => vec![p.as_str()],
            Value::First(ps) | Value::Fields(ps) => ps.iter().map(String::as_str).collect(),
            Value::Count | Value::Text(_) | Value::Position => Vec::new(),
            Value::If(i) => {
                let mut out = vec![i.when.path.as_str()];
                out.extend(i.then.paths());
                out.extend(i.otherwise.paths());
                out
            }
        }
    }
}

/// How a value is written into its cell.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Format {
    /// put before a value that is not empty (`-` for a tag, `+` for a place)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub prefix: String,
    /// shown instead of an empty value
    #[serde(skip_serializing_if = "String::is_empty")]
    pub empty: String,
    /// a number with this many decimals
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u8>,
    /// separator of `fields` and `join`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sep: Option<String>,
    /// a yes/no value written as these two words (`["ja", "nein"]`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yes_no: Option<[String; 2]>,
}

/// A column.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColumnDef {
    pub header: String,
    pub value: Value,
    #[serde(default, skip_serializing_if = "is_default")]
    pub format: Format,
    /// relative width
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub width: f64,
    /// what the column shows in a total row; nothing when absent
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<Total>,
}

fn one() -> f64 {
    1.0
}

fn is_one(w: &f64) -> bool {
    *w == 1.0
}

fn is_default(f: &Format) -> bool {
    *f == Format::default()
}

/// A condition on a field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cond {
    pub path: String,
    #[serde(flatten)]
    pub test: Test,
}

/// What a condition asks of a value (compared as text; a yes/no field is `true` or `false`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Test {
    /// one of these
    In(Vec<String>),
    /// none of these
    NotIn(Vec<String>),
    /// not empty
    Set(bool),
}

/// A sort key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SortKey {
    pub value: Value,
    /// numbers inside the text in their order (`X1:2` before `X1:10`); otherwise character by character
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub natural: bool,
}

/// A total row per run of rows that share the first `by` group values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Subtotal {
    pub by: usize,
}

/// What a column shows in a total row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Total {
    /// the value of the column, as in the rows
    Same,
    Text(String),
    /// the sum of the column's field over all records of the total; 0 when none has one
    Sum,
    /// the number of rows whose field is empty, written into `text` at `{}`; empty when there are none
    RowsWithout {
        path: String,
        text: String,
    },
}

/// The lists kloxy ships.
pub fn shipped() -> &'static [ListDef] {
    static SHIPPED: OnceLock<Vec<ListDef>> = OnceLock::new();
    SHIPPED.get_or_init(|| serde_json::from_str(include_str!("shipped.json")).expect("the shipped list definitions are valid"))
}

/// A shipped list by id.
pub fn shipped_def(id: &str) -> Option<&'static ListDef> {
    shipped().iter().find(|d| d.id == id)
}

/// Why a definition cannot run. German, for the user.
#[derive(Clone, Debug, PartialEq)]
pub enum DefError {
    Subject(String),
    Path(String, PathError),
}

impl std::fmt::Display for DefError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DefError::Subject(s) => write!(f, "Die Liste hat den unbekannten Gegenstand «{s}»."),
            DefError::Path(p, e) => write!(f, "{p}: {e}"),
        }
    }
}

impl ListDef {
    /// The subject of the rows.
    pub fn subject(&self) -> Result<Subject, DefError> {
        Subject::from_key(&self.subject).ok_or_else(|| DefError::Subject(self.subject.clone()))
    }

    /// Every path the definition reads.
    pub fn paths(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self.filter.iter().map(|c| c.path.as_str()).collect();
        out.extend(self.group.iter().flat_map(Value::paths));
        out.extend(self.sort.iter().flat_map(|s| s.value.paths()));
        out.extend(self.output.iter().filter_map(|o| o.page_break.as_ref()).flat_map(Value::paths));
        for c in &self.columns {
            out.extend(c.value.paths());
            if let Some(Total::RowsWithout { path, .. }) = &c.total {
                out.push(path);
            }
        }
        out
    }

    /// Every path that does not resolve in the field catalog, with the reason. A definition is flagged, never cut.
    pub fn unresolved(&self) -> Vec<DefError> {
        let subject = match self.subject() {
            Ok(s) => s,
            Err(e) => return vec![e],
        };
        let c = catalog();
        self.paths().into_iter().filter_map(|p| c.resolve(subject, p).err().map(|e| DefError::Path(p.to_string(), e))).collect()
    }

    /// The headers of the columns.
    pub fn headers(&self) -> Vec<String> {
        self.columns.iter().map(|c| c.header.clone()).collect()
    }
}
