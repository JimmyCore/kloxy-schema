//! Articles of the manufacturer data files and the parts list of a cabinet made from them.

/// One article of the manufacturer data files (`Artikeldaten/*.txt`,
/// UTF-8, tab separated, first row = column names).
#[derive(Clone, Debug)]
pub struct Article {
    /// article group, matches the symbol placeholder (`typ <K3L-10>`)
    pub group: String,
    pub typ: String,
    pub name: String,
    pub maker: String,
    /// all columns (name, value)
    pub fields: Vec<(String, String)>,
}

/// Reads all `*.txt` article files of a folder (tab separated, first row the column names, UTF-8 or MacRoman). A file
/// that cannot be read or is over the limit is skipped.
pub fn load_articles(dir: &std::path::Path) -> Vec<Article> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    let mut files: Vec<std::path::PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e.eq_ignore_ascii_case("txt")).unwrap_or(false)).collect();
    files.sort();
    for f in files {
        let Ok(d) = crate::text::read_limited(&f) else { continue };
        let t = crate::text::decode(&d);
        let mut lines = t.split(['\n', '\r']).filter(|l| !l.trim().is_empty());
        let Some(head) = lines.next() else { continue };
        let cols: Vec<String> = head.split('\t').map(|s| s.trim().to_string()).collect();
        let idx = |name: &str| cols.iter().position(|c| c == name);
        let (gi, ti, ni, mi) = (idx("Gruppe"), idx("Typ"), idx("Bezeichnung"), idx("Hersteller"));
        for l in lines {
            let v: Vec<&str> = l.split('\t').collect();
            let get = |i: Option<usize>| i.and_then(|i| v.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
            let typ = get(ti);
            if typ.is_empty() {
                continue;
            }
            out.push(Article { group: get(gi), typ, name: get(ni), maker: get(mi), fields: cols.iter().cloned().zip(v.iter().map(|s| s.trim().to_string())).filter(|(_, x)| !x.is_empty()).collect() });
        }
    }
    out
}

/// Article master entry (company catalog): price per piece, supplier, article number.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PriceEntry {
    pub price: Option<f64>,
    pub supplier: String,
    pub etim: String,
    /// order number of the company (`Artikelnr.`)
    pub article_no: String,
    /// name and maker for types that EWF's article data do not know
    pub name: String,
    pub maker: String,
}

/// Parses "1'250.50", "12,50", "12.5 CHF".
pub fn parse_price(s: &str) -> Option<f64> {
    let t: String = s.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == '-').collect();
    if t.is_empty() {
        return None;
    }
    // decimal comma only if there is no point after it
    let t = if t.contains(',') && !t.contains('.') { t.replace(',', ".") } else { t.replace(',', "") };
    t.parse().ok()
}

/// One line of the parts list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub typ: String,
    pub name: String,
    pub maker: String,
    pub supplier: String,
    pub etim: String,
    pub article_no: String,
    pub qty: usize,
    pub price: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub depth: Option<f64>,
    pub mass: Option<f64>,
    pub mount: String,
    pub tags: Vec<String>,
    /// no article data found for this type
    pub unknown: bool,
}

impl Part {
    pub fn total(&self) -> Option<f64> {
        self.price.map(|p| p * self.qty as f64)
    }
}

/// Parts of one cabinet.
#[derive(Clone, Debug, Default)]
pub struct CabinetParts {
    pub cabinet: String,
    pub parts: Vec<Part>,
}

impl CabinetParts {
    pub fn total_price(&self) -> f64 {
        self.parts.iter().filter_map(|p| p.total()).sum::<f64>() + 0.0
    }
    pub fn total_mass(&self) -> f64 {
        self.parts.iter().filter_map(|p| p.mass.map(|m| m * p.qty as f64)).sum::<f64>() + 0.0
    }
    pub fn total_width(&self) -> f64 {
        self.parts.iter().filter_map(|p| p.width.map(|w| w * p.qty as f64)).sum::<f64>() + 0.0
    }
    pub fn missing_price(&self) -> usize {
        self.parts.iter().filter(|p| p.price.is_none()).count()
    }
}

fn num(a: Option<&Article>, col: &str) -> Option<f64> {
    let v = a?.fields.iter().find(|(k, _)| k == col).map(|(_, v)| v.clone())?;
    parse_price(&v)
}

fn field(a: Option<&Article>, col: &str) -> String {
    a.and_then(|a| a.fields.iter().find(|(k, _)| k == col).map(|(_, v)| v.clone())).unwrap_or_default()
}

/// The data of a part of type `typ` from the article data and the article master, with the symbol name `name` when
/// neither names it; quantity and tags still empty.
pub fn part_data(typ: &str, name: &str, art: Option<&Article>, pe: Option<&PriceEntry>) -> Part {
    Part {
        typ: typ.to_string(),
        name: art.map(|a| a.name.clone()).filter(|n| !n.is_empty()).or_else(|| pe.map(|e| e.name.clone()).filter(|n| !n.is_empty())).unwrap_or_else(|| name.to_string()),
        maker: art.map(|a| a.maker.clone()).filter(|m| !m.is_empty()).or_else(|| pe.map(|e| e.maker.clone())).unwrap_or_default(),
        supplier: pe.map(|e| e.supplier.clone()).filter(|x| !x.is_empty()).unwrap_or_else(|| field(art, "Lieferant")),
        etim: pe.map(|e| e.etim.clone()).filter(|x| !x.is_empty()).unwrap_or_else(|| field(art, "ETIM")),
        article_no: pe.map(|e| e.article_no.clone()).unwrap_or_default(),
        qty: 0,
        price: pe.and_then(|e| e.price).or_else(|| num(art, "Preis")),
        width: num(art, "B [mm]"),
        height: num(art, "H [mm]"),
        depth: num(art, "T [mm]"),
        mass: num(art, "m [kg]"),
        mount: field(art, "Montage"),
        tags: vec![],
        unknown: art.is_none() && !typ.is_empty(),
    }
}
