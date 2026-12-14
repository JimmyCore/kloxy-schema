//! Lossless raw layer for EWF text files.
//!
//! Layout of every text file (`xDoc`, `xPro`, `xSym`):
//!
//! ```text
//! [256 byte header]  00 00 01 00 'xDocv100' ...  zero padded
//! SECTION [n]        upper-case name, optional count
//!   key value        one line per property
//!   Obj Kind         record head ... until "End"
//!   text N           length prefixed payload: N raw bytes follow, then '\n'
//! END
//! ...
//! EOF
//! [tail]             stale bytes after EOF (old file versions), kept verbatim
//! ```
//!
//! Parsing followed by [`RawFile::to_bytes`] reproduces the input byte for
//! byte. Everything above this layer works on these structures.
//!
//! The files come from outside: a reader refuses what is over a limit ([`MAX_FILE_BYTES`], [`MAX_LINES`]) with an
//! error and never panics.

use std::fmt;

/// Size of the binary file header.
pub const HEADER_LEN: usize = 256;

/// Largest file a reader takes, in bytes. The largest real files (pages, symbols, a project file) are some 150 KB;
/// a big project file with pictures stays far below this.
pub const MAX_FILE_BYTES: usize = 128 * 1024 * 1024;

/// Most lines of one file (a payload counts as one line). A real page has a few thousand; the limit keeps a file of
/// empty lines from growing into gigabytes of records.
pub const MAX_LINES: usize = 1_000_000;

/// Reads a file of the format: refused with `InvalidData` before reading when it is over [`MAX_FILE_BYTES`].
pub fn read_limited(path: &std::path::Path) -> std::io::Result<Vec<u8>> {
    read_up_to(path, MAX_FILE_BYTES)
}

fn read_up_to(path: &std::path::Path, limit: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    let refused = |size: u64| std::io::Error::new(std::io::ErrorKind::InvalidData, ParseError::too_large(size, limit));
    if size > limit as u64 {
        return Err(refused(size));
    }
    // a file that grows while it is read is cut at the limit and refused
    let mut data = Vec::with_capacity(size as usize);
    file.take(limit as u64 + 1).read_to_end(&mut data)?;
    if data.len() > limit {
        return Err(refused(data.len() as u64));
    }
    Ok(data)
}

/// One logical line. `text` excludes the terminating `\n`.
/// A length-prefixed line (`text N`, `Text N`, `data N`) carries its payload.
#[derive(Clone, PartialEq, Eq)]
pub struct Line {
    pub text: Vec<u8>,
    pub payload: Option<Vec<u8>>,
}

impl fmt::Debug for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", String::from_utf8_lossy(&self.text))?;
        if let Some(p) = &self.payload {
            write!(f, " +{:?}", String::from_utf8_lossy(p))?;
        }
        Ok(())
    }
}

impl Line {
    pub fn new(text: impl Into<Vec<u8>>) -> Self {
        Line { text: text.into(), payload: None }
    }

    /// `key N` + payload, N = payload byte length.
    pub fn with_payload(key: &str, payload: Vec<u8>) -> Self {
        Line { text: format!("{} {}", key, payload.len()).into_bytes(), payload: Some(payload) }
    }

    /// First token of the line.
    pub fn key(&self) -> &[u8] {
        match self.text.iter().position(|&b| b == b' ') {
            Some(i) => &self.text[..i],
            None => &self.text,
        }
    }

    pub fn key_str(&self) -> &str {
        std::str::from_utf8(self.key()).unwrap_or("")
    }

    /// Everything after the first space (raw).
    pub fn value(&self) -> &[u8] {
        match self.text.iter().position(|&b| b == b' ') {
            Some(i) => &self.text[i + 1..],
            None => &[],
        }
    }

    pub fn value_str(&self) -> String {
        crate::text::decode(self.value())
    }

    pub fn is(&self, s: &str) -> bool {
        self.text == s.as_bytes()
    }

    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.text);
        out.push(b'\n');
        if let Some(p) = &self.payload {
            out.extend_from_slice(p);
            out.push(b'\n');
        }
    }
}

/// `Obj Kind` ... `End`, `Ext 3` ... `End`, `Sym 12` ... `End` and so on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub head: Line,
    pub lines: Vec<Line>,
    /// `None` only if the file was truncated.
    pub end: Option<Line>,
}

impl Record {
    pub fn new(head: impl Into<Vec<u8>>) -> Self {
        Record { head: Line::new(head), lines: Vec::new(), end: Some(Line::new("End")) }
    }

    /// Value of the first line with this key.
    pub fn get(&self, key: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.key() == key.as_bytes())
    }

    pub fn get_str(&self, key: &str) -> Option<String> {
        self.get(key).map(|l| l.value_str())
    }

    pub fn get_all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Line> + 'a {
        self.lines.iter().filter(move |l| l.key() == key.as_bytes())
    }

    /// Replace the first line with `key`, or append one.
    pub fn set(&mut self, key: &str, value: &str) {
        let text = format!("{} {}", key, value).into_bytes();
        match self.lines.iter_mut().find(|l| l.key() == key.as_bytes()) {
            Some(l) => {
                if l.text != text {
                    l.text = text;
                }
            }
            None => self.lines.push(Line::new(text)),
        }
    }

    /// Like [`Record::set`], but a new line is inserted at its place in
    /// `order` (the key order EWF writes) instead of at the end.
    pub fn set_ordered(&mut self, key: &str, value: &str, order: &[&str]) {
        if self.get(key).is_some() {
            self.set(key, value);
            return;
        }
        let rank = |k: &[u8]| order.iter().position(|o| o.as_bytes() == k);
        let my = rank(key.as_bytes()).unwrap_or(usize::MAX);
        let pos = self.lines.iter().position(|l| rank(l.key()).map(|r| r > my).unwrap_or(false)).unwrap_or(self.lines.len());
        self.lines.insert(pos, Line::new(format!("{key} {value}")));
    }

    /// Remaps every numeric reference line with one of `keys` (a record may
    /// hold several, e.g. `sym` inside `que` blocks). `f` returns the new
    /// value or `None` to drop that single line. Returns true if changed.
    pub fn remap_refs(&mut self, keys: &[&str], f: &dyn Fn(i64) -> Option<i64>) -> bool {
        let mut changed = false;
        let mut out = Vec::with_capacity(self.lines.len());
        for l in self.lines.drain(..) {
            let k = l.key_str().to_string();
            if keys.contains(&k.as_str()) {
                if let Ok(v) = l.value_str().trim().parse::<i64>() {
                    match f(v) {
                        Some(n) if n == v => out.push(l),
                        Some(n) => {
                            out.push(Line::new(format!("{k} {n}")));
                            changed = true;
                        }
                        None => changed = true,
                    }
                    continue;
                }
            }
            out.push(l);
        }
        self.lines = out;
        changed
    }

    /// Replace or append a payload line (`text N`).
    pub fn set_payload(&mut self, key: &str, payload: Vec<u8>) {
        let line = Line::with_payload(key, payload);
        match self.lines.iter_mut().find(|l| l.key() == key.as_bytes()) {
            Some(l) => *l = line,
            None => self.lines.push(line),
        }
    }

    pub fn remove(&mut self, key: &str) {
        self.lines.retain(|l| l.key() != key.as_bytes());
    }

    /// Kind after the head keyword (`Obj Line` -> `Line`, `Ext 3` -> `3`).
    pub fn head_value(&self) -> String {
        self.head.value_str()
    }

    /// The record as the file writes it, `End` line included.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.write(&mut out);
        out
    }

    /// The record `bytes` hold (as [`Record::to_bytes`] wrote it); `None` when they are not one record or too big.
    pub fn from_bytes(bytes: &[u8]) -> Option<Record> {
        if bytes.len() > MAX_FILE_BYTES {
            return None;
        }
        let mut lx = Lexer { data: bytes, pos: 0, lines: 0 };
        let mut rec = Record { head: lx.next_line()?, lines: Vec::new(), end: None };
        while let Some(l) = lx.next_line() {
            if lx.lines > MAX_LINES {
                return None;
            }
            if l.is("End") {
                rec.end = Some(l);
                return (lx.at_end()).then_some(rec);
            }
            rec.lines.push(l);
        }
        None
    }

    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        self.head.write(out);
        for l in &self.lines {
            l.write(out);
        }
        if let Some(e) = &self.end {
            e.write(out);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Line(Line),
    Record(Record),
}

/// `NAME [count]` ... `END`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub head: Line,
    pub entries: Vec<Entry>,
    pub end: Option<Line>,
}

impl Section {
    pub fn new(name: &str) -> Self {
        Section { head: Line::new(name), entries: Vec::new(), end: Some(Line::new("END")) }
    }

    pub fn name(&self) -> &str {
        self.head.key_str()
    }

    /// Sets the count after the section name (`OBJECTS 573`).
    pub fn set_count(&mut self, n: usize) {
        let t = format!("{} {}", self.name(), n).into_bytes();
        if self.head.text != t {
            self.head.text = t;
        }
    }

    pub fn records(&self) -> impl Iterator<Item = &Record> {
        self.entries.iter().filter_map(|e| match e {
            Entry::Record(r) => Some(r),
            _ => None,
        })
    }

    pub fn records_mut(&mut self) -> impl Iterator<Item = &mut Record> {
        self.entries.iter_mut().filter_map(|e| match e {
            Entry::Record(r) => Some(r),
            _ => None,
        })
    }

    /// Plain lines (not inside a record).
    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.entries.iter().filter_map(|e| match e {
            Entry::Line(l) => Some(l),
            _ => None,
        })
    }

    /// First plain line with this key.
    pub fn get(&self, key: &str) -> Option<&Line> {
        self.lines().find(|l| l.key() == key.as_bytes())
    }

    pub fn get_str(&self, key: &str) -> Option<String> {
        self.get(key).map(|l| l.value_str())
    }

    /// Replace the first plain line with `key`, or insert it at the end.
    pub fn set(&mut self, key: &str, value: &str) {
        let text = format!("{} {}", key, value).into_bytes();
        for e in self.entries.iter_mut() {
            if let Entry::Line(l) = e {
                if l.key() == key.as_bytes() {
                    if l.text != text {
                        l.text = text;
                    }
                    return;
                }
            }
        }
        self.entries.push(Entry::Line(Line::new(text)));
    }

    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        self.head.write(out);
        for e in &self.entries {
            match e {
                Entry::Line(l) => l.write(out),
                Entry::Record(r) => r.write(out),
            }
        }
        if let Some(e) = &self.end {
            e.write(out);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Line(Line),
    Section(Section),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawFile {
    /// The 256 byte binary header, kept verbatim.
    pub header: Vec<u8>,
    pub items: Vec<Item>,
    /// `EOF` line present?
    pub eof: bool,
    /// Bytes after the `EOF\n` line (stale data in some files).
    pub tail: Vec<u8>,
}

#[derive(Debug)]
pub enum ParseError {
    TooShort,
    NotText(String),
    /// a limit of the reader is exceeded; the text names it
    Limit(String),
}

impl ParseError {
    fn too_large(size: u64, limit: usize) -> ParseError {
        ParseError::Limit(format!("Die Datei ist zu gross: {} MB, erlaubt sind höchstens {} MB.", size.div_ceil(1024 * 1024), limit / (1024 * 1024)))
    }

    fn too_many_lines() -> ParseError {
        ParseError::Limit(format!("Die Datei hat zu viele Zeilen: erlaubt sind höchstens {MAX_LINES}."))
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::TooShort => write!(f, "Datei kürzer als 256 Byte Kopf"),
            ParseError::NotText(m) => write!(f, "kein EWF-Textformat (Kennung {m})"),
            ParseError::Limit(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Kind of file from the header magic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Magic {
    /// `xDocv100`: page / document / form (.ewd, .ewp)
    Doc,
    /// `xProv100`: project database (main.ewm)
    Pro,
    /// `xSymv100`: symbol (.ews)
    Sym,
    /// binary formats (`eArt`, `eClp`, `eDoc`) – not supported
    Binary,
    Unknown,
}

pub fn magic(data: &[u8]) -> Magic {
    if data.len() < 12 {
        return Magic::Unknown;
    }
    match &data[4..8] {
        b"xDoc" => Magic::Doc,
        b"xPro" => Magic::Pro,
        b"xSym" => Magic::Sym,
        m if m[0] == b'e' => Magic::Binary,
        _ => Magic::Unknown,
    }
}

fn is_section_head(text: &[u8]) -> bool {
    let key = match text.iter().position(|&b| b == b' ') {
        Some(i) => &text[..i],
        None => text,
    };
    if key.len() < 3 || key == b"END" || key == b"EOF" {
        return false;
    }
    if !key.iter().all(|b| b.is_ascii_uppercase()) {
        return false;
    }
    // optional count
    match text.iter().position(|&b| b == b' ') {
        Some(i) => text[i + 1..].iter().all(|b| b.is_ascii_alphanumeric() || *b == b' '),
        None => true,
    }
}

/// Record heads: capitalised keyword + value (`Obj Line`, `Ext 3`, `Sym 12`, `Layer 1`).
fn is_record_head(section: &[u8], text: &[u8]) -> bool {
    // These sections hold plain key/value lines or a bare drawing stream.
    if matches!(section, b"HEADER" | b"GRAPHIC" | b"PREVIEW") {
        return false;
    }
    let sp = match text.iter().position(|&b| b == b' ') {
        Some(i) => i,
        None => return false,
    };
    let key = &text[..sp];
    matches!(key, b"Obj" | b"Ext" | b"Pge" | b"Typ" | b"Ken" | b"Sym" | b"Kle" | b"Box" | b"Layer" | b"Con" | b"Kab" | b"Art" | b"Lst" | b"Grp")
}

/// Keys that announce a length prefixed payload.
fn payload_len(text: &[u8]) -> Option<usize> {
    let sp = text.iter().position(|&b| b == b' ')?;
    let key = &text[..sp];
    // `Pict N`: Bild in einem Symbol-Stream (PNG, JPEG oder PDF), wie `data N` mit Länge vorweg
    if !matches!(key, b"text" | b"Text" | b"data" | b"Pict") {
        return None;
    }
    let v = &text[sp + 1..];
    if v.is_empty() || !v.iter().all(|b| b.is_ascii_digit()) {
        return None;
    }
    std::str::from_utf8(v).ok()?.parse().ok()
}

struct Lexer<'a> {
    data: &'a [u8],
    pos: usize,
    /// lines read so far
    lines: usize,
}

impl<'a> Lexer<'a> {
    fn at_end(&self) -> bool {
        self.pos >= self.data.len()
    }

    /// Next line. Returns None at end of data. Lines without trailing '\n'
    /// at EOF are flagged so the writer can reproduce them.
    fn next_line(&mut self) -> Option<Line> {
        if self.at_end() {
            return None;
        }
        let rest = &self.data[self.pos..];
        let (text, adv) = match rest.iter().position(|&b| b == b'\n') {
            Some(i) => (&rest[..i], i + 1),
            None => (rest, rest.len()),
        };
        // A line without newline can only be the last bytes. Treat it as
        // unparseable so it ends up in the tail verbatim.
        if adv == text.len() {
            return None;
        }
        let mut line = Line::new(text.to_vec());
        self.lines += 1;
        let start = self.pos + adv;
        if let Some(n) = payload_len(text) {
            // payload + newline (a length past the end of the file cannot match)
            if start.checked_add(n).is_some_and(|end| end < self.data.len() && self.data[end] == b'\n') {
                line.payload = Some(self.data[start..start + n].to_vec());
                self.pos = start + n + 1;
                return Some(line);
            }
            // Mismatch: keep as plain line (the following bytes are parsed as lines).
        }
        self.pos = start;
        Some(line)
    }
}

impl RawFile {
    pub fn parse(data: &[u8]) -> Result<RawFile, ParseError> {
        if data.len() > MAX_FILE_BYTES {
            return Err(ParseError::too_large(data.len() as u64, MAX_FILE_BYTES));
        }
        if data.len() < HEADER_LEN {
            return Err(ParseError::TooShort);
        }
        match magic(data) {
            Magic::Doc | Magic::Pro | Magic::Sym => {}
            _ => return Err(ParseError::NotText(String::from_utf8_lossy(&data[4..12.min(data.len())]).into())),
        }
        let header = data[..HEADER_LEN].to_vec();
        let mut lx = Lexer { data, pos: HEADER_LEN, lines: 0 };
        let mut items = Vec::new();
        let mut eof = false;

        // Position before each line so an unterminated construct can fall back to tail.
        loop {
            let save = lx.pos;
            let Some(line) = lx.next_line() else {
                lx.pos = save;
                break;
            };
            if lx.lines > MAX_LINES {
                return Err(ParseError::too_many_lines());
            }
            if line.is("EOF") {
                eof = true;
                break;
            }
            if line.payload.is_none() && is_section_head(&line.text) {
                let name = line.key().to_vec();
                let mut sec = Section { head: line, entries: Vec::new(), end: None };
                let mut cur: Option<Record> = None;
                while let Some(l) = lx.next_line() {
                    if lx.lines > MAX_LINES {
                        return Err(ParseError::too_many_lines());
                    }
                    if let Some(r) = cur.as_mut() {
                        if l.is("End") {
                            r.end = Some(l);
                            sec.entries.push(Entry::Record(cur.take().unwrap()));
                        } else if l.is("END") || l.is("EOF") {
                            // unterminated record: close it, then handle END/EOF
                            sec.entries.push(Entry::Record(cur.take().unwrap()));
                            if l.is("END") {
                                sec.end = Some(l);
                                break;
                            }
                            // EOF inside section
                            items.push(Item::Section(sec));
                            return Ok(RawFile { header, items, eof: true, tail: data[lx.pos..].to_vec() });
                        } else {
                            r.lines.push(l);
                        }
                        continue;
                    }
                    if l.is("END") {
                        sec.end = Some(l);
                        break;
                    }
                    if l.is("EOF") && name != b"PREVIEW" {
                        items.push(Item::Section(sec));
                        return Ok(RawFile { header, items, eof: true, tail: data[lx.pos..].to_vec() });
                    }
                    if l.payload.is_none() && is_record_head(&name, &l.text) {
                        cur = Some(Record { head: l, lines: Vec::new(), end: None });
                    } else {
                        sec.entries.push(Entry::Line(l));
                    }
                }
                if let Some(r) = cur.take() {
                    sec.entries.push(Entry::Record(r));
                }
                items.push(Item::Section(sec));
            } else {
                items.push(Item::Line(line));
            }
        }
        let tail = data[lx.pos..].to_vec();
        Ok(RawFile { header, items, eof, tail })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64 * 1024);
        out.extend_from_slice(&self.header);
        for it in &self.items {
            match it {
                Item::Line(l) => l.write(&mut out),
                Item::Section(s) => s.write(&mut out),
            }
        }
        if self.eof {
            out.extend_from_slice(b"EOF\n");
        }
        out.extend_from_slice(&self.tail);
        out
    }

    pub fn magic(&self) -> Magic {
        magic(&self.header)
    }

    pub fn section(&self, name: &str) -> Option<&Section> {
        self.items.iter().find_map(|i| match i {
            Item::Section(s) if s.name() == name => Some(s),
            _ => None,
        })
    }

    pub fn section_mut(&mut self, name: &str) -> Option<&mut Section> {
        self.items.iter_mut().find_map(|i| match i {
            Item::Section(s) if s.name() == name => Some(s),
            _ => None,
        })
    }

    /// Returns the section, creating it before `before` (or at the end).
    pub fn section_or_insert(&mut self, name: &str, before: Option<&str>) -> &mut Section {
        if self.section(name).is_none() {
            let pos = before.and_then(|b| self.items.iter().position(|i| matches!(i, Item::Section(s) if s.name() == b))).unwrap_or(self.items.len());
            self.items.insert(pos, Item::Section(Section::new(name)));
        }
        self.section_mut(name).unwrap()
    }

    /// Header fields as text lines (`xDocv100STRE`, date, number, name, version ...).
    pub fn header_lines(&self) -> Vec<String> {
        let h = &self.header[4..];
        let end = h.iter().position(|&b| b == 0).unwrap_or(h.len());
        String::from_utf8_lossy(&h[..end]).split('\n').map(|s| s.to_string()).collect()
    }

    /// Drop stale bytes after EOF (do this when the file is modified).
    pub fn clear_tail(&mut self) {
        self.tail.clear();
        self.eof = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hdr(magic: &[u8; 8]) -> Vec<u8> {
        let mut h = vec![0u8; HEADER_LEN];
        h[2] = 1;
        h[4..12].copy_from_slice(magic);
        h
    }

    #[test]
    fn a_file_over_the_limit_is_refused_before_it_is_read() {
        let dir = std::env::temp_dir().join(format!("kxewf-limit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.ewd");
        std::fs::write(&p, vec![b'x'; 3 * 1024 * 1024]).unwrap();
        assert_eq!(read_up_to(&p, 3 * 1024 * 1024).unwrap().len(), 3 * 1024 * 1024);
        let e = read_up_to(&p, 2 * 1024 * 1024).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::InvalidData);
        assert!(e.to_string().contains("höchstens 2 MB"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn roundtrip_simple() {
        let mut d = hdr(b"xDocv100");
        d.extend_from_slice(b"PREVIEW pdf\ndata 5\nab\ncd\nEND\nHEADER\nnumber 1\nEND\nOBJECTS 1\nObj Text\nrect 1 2 3 4\ntext 3\nA\nB\nEnd\nEND\nEOF\nstale");
        let f = RawFile::parse(&d).unwrap();
        assert_eq!(f.to_bytes(), d);
        let o = f.section("OBJECTS").unwrap();
        let r = o.records().next().unwrap();
        assert_eq!(r.get("text").unwrap().payload.as_deref(), Some(&b"A\nB"[..]));
        assert_eq!(f.tail, b"stale");
    }

    #[test]
    fn a_record_is_written_and_read_alone() {
        let mut r = Record::new("Ext 3");
        r.lines.push(Line::new("symbol A1"));
        r.lines.push(Line::with_payload("Text", b"Muster\rAG".to_vec()));
        let bytes = r.to_bytes();
        assert_eq!(Record::from_bytes(&bytes), Some(r));
        assert_eq!(Record::from_bytes(b"Ext 1\nsymbol A\n"), None, "no End line");
        assert_eq!(Record::from_bytes(b"Ext 1\nEnd\nExt 2\nEnd\n"), None, "two records");
        assert_eq!(Record::from_bytes(b""), None);
    }
}
