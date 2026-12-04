//! Article with connection picture (plan `docs/cad-kern-plan.md` C2): giving a device its article
//! writes the article type and the terminal labels of the article onto the device.
//!
//! The terminals of the article are in the order of the pins of the electrical symbol (the order of
//! the `sAns` objects of the device). A device with more pins than the article has terminals keeps
//! the labels of the rest; a device with fewer pins takes the first terminals. The result says
//! which of both happened, so that the person sees a symbol that does not fit the article.

use mscatalog::{Catalog, Connection, Product, Status};
use msformat::session::Session;

/// What [`apply`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// the device was found
    pub found: bool,
    /// pins of the symbol
    pub pins: usize,
    /// terminals of the article (0 without connection picture)
    pub terminals: usize,
    /// pin labels written
    pub written: usize,
}

impl Applied {
    /// The symbol has as many pins as the article has terminals.
    pub fn fits(&self) -> bool {
        self.terminals == 0 || self.pins == self.terminals
    }

    /// A sentence for the status line.
    pub fn text(&self, typ: &str) -> String {
        if !self.found {
            return format!("Artikel {typ}: Gerät nicht gefunden.");
        }
        if self.terminals == 0 {
            return format!("Artikel {typ} gesetzt (der Artikel hat kein Anschlussbild).");
        }
        if self.fits() {
            format!("Artikel {typ} gesetzt, {} Anschlüsse beschriftet.", self.written)
        } else {
            format!("Artikel {typ} gesetzt, {} von {} Anschlüssen beschriftet: das Symbol hat {} Pins, der Artikel {} Anschlüsse.", self.written, self.pins.max(self.terminals), self.pins, self.terminals)
        }
    }
}

/// The group (object range) of the device with this symbol number on a page.
fn device_group(s: &Session, page: i64, sym: i64) -> Option<(usize, usize)> {
    let doc = s.doc(page)?;
    doc.groups().into_iter().find(|(a, b)| doc.objects[*a..=*b].iter().any(|o| o.kind() == "Symb" && o.int("sym") == Some(sym)))
}

/// Object indices of the pins (`sAns`) of a device, in the order of the symbol.
pub fn pins_of(s: &Session, page: i64, sym: i64) -> Vec<usize> {
    let (Some(doc), Some((a, b))) = (s.doc(page), device_group(s, page, sym)) else { return vec![] };
    (a..=b).filter(|i| doc.objects[*i].kind() == "sAns").collect()
}

/// Sets the article type of a device and writes the terminal labels of the article on its pins.
/// One call changes the session only; the caller takes the undo point before.
pub fn apply(s: &mut Session, page: i64, sym: i64, product: &Product) -> Applied {
    let mut out = Applied::default();
    let Some((a, b)) = device_group(s, page, sym) else { return out };
    let Some(symb) = s.doc(page).and_then(|d| (a..=b).find(|i| d.objects[*i].kind() == "Symb")) else { return out };
    out.found = true;
    s.set_device_type(page, symb, product.typ.trim());
    let pins = pins_of(s, page, sym);
    out.pins = pins.len();
    if let Some(c) = product.connection.as_ref().filter(|c| !c.terminals.is_empty()) {
        out.terminals = c.terminals.len();
        for (pin, t) in pins.iter().zip(&c.terminals) {
            if !t.name.trim().is_empty() {
                s.set_object_text(page, *pin, t.name.trim());
                out.written += 1;
            }
        }
    }
    out
}

/// The product with this type (case ignored); a released one before a draft.
pub fn find_product<'a>(cat: &'a Catalog, typ: &str) -> Option<&'a Product> {
    let typ = typ.trim();
    if typ.is_empty() {
        return None;
    }
    let rank = |p: &Product| match p.meta.status {
        Status::Released => 0,
        Status::Draft => 1,
        _ => 2,
    };
    cat.products.iter().filter(|p| p.typ.trim().eq_ignore_ascii_case(typ)).min_by_key(|p| rank(p))
}

/// Products to choose from: those of the aggregate type (all if `aggregate_type` is `None` or has
/// none), the words of `search` in any order in maker, type or article number. Deprecated ones are left out.
pub fn products_for<'a>(cat: &'a Catalog, aggregate_type: Option<&str>, search: &str) -> Vec<&'a Product> {
    let words: Vec<String> = search.split_whitespace().map(|w| w.to_lowercase()).collect();
    let of_type = |p: &&Product| aggregate_type.is_none_or(|t| p.aggregate_type == t);
    let mut v: Vec<&Product> = cat.products.iter().filter(|p| p.meta.status != Status::Deprecated).filter(of_type).filter(|p| {
        let hay = format!("{} {} {}", p.maker, p.typ, p.article_no).to_lowercase();
        words.iter().all(|w| hay.contains(w))
    }).collect();
    // an aggregate type without products: show all, so that the person can still choose
    if v.is_empty() && aggregate_type.is_some() && words.is_empty() {
        v = cat.products.iter().filter(|p| p.meta.status != Status::Deprecated).collect();
    }
    v.sort_by_key(|p| (p.maker.to_lowercase(), p.typ.to_lowercase()));
    v
}

/// The catalog products as articles, so that every place that knows articles (text groups, label
/// templates, the navigator) knows them as well. The group is `katalog:<product id>`; the fields
/// are Signal, Speisung, VA, Messbereich and the technical data of the product.
pub fn as_articles(products: &[Product]) -> Vec<msformat::library::Article> {
    products
        .iter()
        .filter(|p| p.meta.status != Status::Deprecated)
        .map(|p| {
            let mut fields: Vec<(String, String)> = Vec::new();
            if let Some(c) = &p.connection {
                for (k, v) in [("Signal", c.signal.clone()), ("Speisung", c.supply.clone()), ("VA", c.va.map(|v| v.to_string()).unwrap_or_default()), ("Messbereich", c.range.clone())] {
                    if !v.is_empty() {
                        fields.push((k.to_string(), v));
                    }
                }
            }
            if !p.article_no.is_empty() {
                fields.push(("Artikel-Nr".to_string(), p.article_no.clone()));
            }
            fields.extend(p.data.iter().map(|(k, v)| (k.clone(), v.clone())));
            msformat::library::Article { group: format!("katalog:{}", p.meta.id), typ: p.typ.clone(), name: format!("{} {}", p.maker, p.typ).trim().to_string(), maker: p.maker.clone(), fields }
        })
        .collect()
}

/// What the connection picture says in one line (`Pt1000 · 2 Anschlüsse`), empty without one.
pub fn summary(c: &Connection) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !c.signal.is_empty() {
        parts.push(c.signal.clone());
    }
    if !c.supply.is_empty() {
        parts.push(c.supply.clone());
    }
    if let Some(v) = c.va {
        parts.push(format!("{v} VA"));
    }
    if !c.terminals.is_empty() {
        parts.push(format!("{} Anschlüsse", c.terminals.len()));
    }
    parts.join(", ")
}

/// One line of the comparison before / after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub what: &'static str,
    pub from: String,
    pub to: String,
}

impl Row {
    pub fn changed(&self) -> bool {
        self.from != self.to
    }
}

/// What swapping the article of a device would change (plan C2 "Artikel tauschen mit Plan").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SwapPlan {
    /// article, signal, supply, power, range, price: only the lines where one side has a value
    pub rows: Vec<Row>,
    /// pin number (from 1), label now, label after
    pub pins: Vec<(usize, String, String)>,
    /// the library symbol now and the one the new article names, if they differ
    pub symbol: Option<(String, String)>,
    /// things that need a look after the swap
    pub warnings: Vec<String>,
}

fn dash(s: &str) -> String {
    if s.trim().is_empty() {
        "–".into()
    } else {
        s.trim().to_string()
    }
}

/// Compares the device as it is with what the new article would make of it. `old` is the catalog
/// product of the article type now (unknown for an article that only the manufacturers' files have),
/// `pins_now` the labels of the pins, `sign_now` the id of the library symbol, `wired_channels` the
/// number of I/O boxes that are wired to the device.
pub fn plan(old: Option<&Product>, old_typ: &str, new: &Product, pins_now: &[String], sign_now: &str, wired_channels: usize) -> SwapPlan {
    let mut out = SwapPlan::default();
    let (oc, nc) = (old.and_then(|p| p.connection.as_ref()), new.connection.as_ref());
    let mut row = |what: &'static str, from: String, to: String| {
        if from != "–" || to != "–" {
            out.rows.push(Row { what, from, to });
        }
    };
    let name = |p: &Product| format!("{} {}", p.maker, p.typ).trim().to_string();
    row("Artikel", match old { Some(p) => name(p), None => dash(old_typ) }, name(new));
    row("Signal", dash(oc.map_or("", |c| c.signal.as_str())), dash(nc.map_or("", |c| c.signal.as_str())));
    row("Speisung", dash(oc.map_or("", |c| c.supply.as_str())), dash(nc.map_or("", |c| c.supply.as_str())));
    row("Leistung", oc.and_then(|c| c.va).map_or("–".into(), |v| format!("{v} VA")), nc.and_then(|c| c.va).map_or("–".into(), |v| format!("{v} VA")));
    row("Messbereich", dash(oc.map_or("", |c| c.range.as_str())), dash(nc.map_or("", |c| c.range.as_str())));
    row("Preis", old.and_then(|p| p.price).map_or("–".into(), |v| format!("{v:.2}")), new.price.map_or("–".into(), |v| format!("{v:.2}")));
    // the pins of the symbol get the terminals of the new article
    let terms: Vec<&str> = nc.map(|c| c.terminals.iter().map(|t| t.name.trim()).collect()).unwrap_or_default();
    for (i, now) in pins_now.iter().enumerate() {
        let to = terms.get(i).filter(|t| !t.is_empty()).map(|t| t.to_string()).unwrap_or_else(|| now.clone());
        out.pins.push((i + 1, now.clone(), to));
    }
    if !terms.is_empty() && terms.len() != pins_now.len() {
        out.warnings.push(format!("Das Symbol hat {} Pins, der neue Artikel {} Anschlüsse.", pins_now.len(), terms.len()));
    }
    if let Some(sym) = nc.map(|c| c.symbol.trim()).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case(sign_now.trim())) {
        out.symbol = Some((sign_now.trim().to_string(), sym.to_string()));
    }
    let (so, sn) = (oc.map_or("", |c| c.signal.trim()), nc.map_or("", |c| c.signal.trim()));
    if !so.is_empty() && !sn.is_empty() && so != sn && wired_channels > 0 {
        out.warnings.push(format!("Das Signal ändert sich ({so} → {sn}): der angeschlossene I/O-Kanal muss dazu passen."));
    }
    let (po, pn) = (oc.map_or("", |c| c.supply.trim()), nc.map_or("", |c| c.supply.trim()));
    // only where the old article is known: nothing can be said about an unknown one
    if oc.is_some() && po != pn {
        out.warnings.push("Die Speisung ändert sich: Speiseleitung und Klemmen prüfen.".into());
    }
    out
}

/// Labels of the pins of a device, in the order of the symbol.
pub fn pin_texts(s: &Session, page: i64, sym: i64) -> Vec<String> {
    let Some(doc) = s.doc(page) else { return vec![] };
    pins_of(s, page, sym).iter().map(|i| doc.objects[*i].text().unwrap_or_default()).collect()
}

/// The article type of a device (`typ` of its symbol), empty if it has none.
pub fn typ_of(s: &Session, page: i64, sym: i64) -> String {
    let (Some(doc), Some((a, b))) = (s.doc(page), device_group(s, page, sym)) else { return String::new() };
    doc.objects[a..=b].iter().find(|o| o.kind() == "Symb").and_then(|o| o.get("typ")).map(|t| t.trim().to_string()).unwrap_or_default()
}

/// The library symbol id of a device (`ETR016`).
pub fn sign_of(s: &Session, sym: i64) -> String {
    s.project().and_then(|p| p.sym(sym)).and_then(|r| r.get_str("sign")).map(|v| v.trim().to_string()).unwrap_or_default()
}

/// Swaps the article of a device: with `new_symbol` the device first gets that library symbol
/// ("Symbol tauschen": tag, place, article texts and wires stay), then the article and its terminal
/// labels are written. The caller takes the undo point before. The device keeps its symbol number.
pub fn swap(s: &mut Session, page: i64, sym: i64, new: &Product, new_symbol: Option<&msformat::library::SymbolFile>) -> Result<Applied, String> {
    let mut sym = sym;
    if let Some(f) = new_symbol {
        let (a, b) = device_group(s, page, sym).ok_or("Gerät nicht gefunden.")?;
        let idx = s.doc(page).and_then(|d| (a..=b).find(|i| d.objects[*i].kind() == "Symb")).ok_or("Gerät ohne Symbol.")?;
        let r = s.swap_symbol(page, idx, f)?;
        sym = s.doc(page).and_then(|d| r.clone().find_map(|i| (d.objects[i].kind() == "Symb").then(|| d.objects[i].int("sym")).flatten())).unwrap_or(sym);
    }
    Ok(apply(s, page, sym, new))
}

#[cfg(test)]
#[path = "articleconn_tests.rs"]
mod tests;
