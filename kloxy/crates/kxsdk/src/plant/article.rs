//! Article with connection picture: giving a device its article
//! writes the article type and the terminal labels of the article onto the device.
//!
//! The terminals of the article are in the order of the pins of the electrical symbol (the order of
//! the `sAns` objects of the device). A device with more pins than the article has terminals keeps
//! the labels of the rest; a device with fewer pins takes the first terminals. The result says
//! which of both happened, so that the person sees a symbol that does not fit the article.

pub mod interface;
use kxcatalog::{repository::Articles, Connection, Product, Status};
use kxmodel::edit::{Edit, Schematic};
use kxmodel::ElementId;

/// What [`apply`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    pub refusal: Option<String>,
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
        self.refusal.is_none() && (self.terminals == 0 || self.pins == self.terminals)
    }

    /// A sentence for the status line.
    pub fn text(&self, typ: &str) -> String {
        if let Some(reason) = &self.refusal {
            return reason.clone();
        }
        if !self.found {
            return format!("Artikel {typ}: Gerät nicht gefunden.");
        }
        if self.terminals == 0 {
            return format!("Artikel {typ} gesetzt (der Artikel hat kein Anschlussbild).");
        }
        if self.fits() {
            format!("Artikel {typ} gesetzt, {} Anschlüsse beschriftet.", self.written)
        } else {
            format!(
                "Artikel {typ} gesetzt, {} von {} Anschlüssen beschriftet: das Symbol hat {} Pins, der Artikel {} Anschlüsse.",
                self.written,
                self.pins.max(self.terminals),
                self.pins,
                self.terminals
            )
        }
    }
}

/// Variant records require a named mapping. Never convert their leads to
/// legacy, position-based terminal names on the way into a drawing.
pub fn require_legacy_mapping(product: &Product) -> Result<(), String> {
    if !product.evidence.is_empty() {
        return Err("Produktvariante benötigt eine geprüfte Anschlusszuordnung.".into());
    }
    if product.meta.status == Status::Deprecated {
        return Err("Artikel zurückgezogen.".into());
    }
    Ok(())
}

/// Sets the article type of the device `device` (any part of it) and writes the terminal labels of the article on its
/// pins, on either store. The caller makes the undo step.
pub fn apply<S: Schematic + ?Sized>(s: &mut S, page: i64, device: ElementId, product: &Product) -> Applied {
    if let Err(reason) = require_legacy_mapping(product) {
        return Applied { refusal: Some(reason), ..Default::default() };
    }
    let mut out = Applied::default();
    let pins: Vec<ElementId> = match s.open_sheet(page).and_then(|sheet| s.sheet(sheet)).and_then(|m| m.device_of(device).map(|d| d.pins.iter().map(|p| p.id).collect())) {
        Some(pins) => pins,
        None => return out,
    };
    if crate::ops::apply(s, page, |sheet| Edit::SetArticle { sheet, device, article: product.typ.trim().to_string() }).is_err() {
        return out;
    }
    out.found = true;
    out.pins = pins.len();
    if let Some(c) = product.connection.as_ref().filter(|c| !c.terminals.is_empty()) {
        out.terminals = c.terminals.len();
        for (pin, t) in pins.iter().zip(&c.terminals) {
            if !t.name.trim().is_empty() && crate::ops::set_text(s, page, *pin, t.name.trim()).is_ok() {
                out.written += 1;
            }
        }
    }
    out
}

/// A type label does not identify one of several live products, even if only
/// one has been released. Use the product id to make that choice explicit.
pub fn resolve_type<'a>(cat: &'a dyn Articles, typ: &str) -> Result<Option<&'a Product>, String> {
    let typ = typ.trim();
    if typ.is_empty() {
        return Ok(None);
    }
    let mut hits = cat.products().iter().filter(|p| p.typ.trim().eq_ignore_ascii_case(typ));
    let mut live = hits.clone().filter(|p| p.meta.status != Status::Deprecated);
    let first = live.next();
    if live.next().is_some() {
        return Err(format!("Mehrere Produkte für {typ}. Bitte die Artikelkennung auswählen."));
    }
    if first.is_none() && hits.next().is_some() {
        return Err(format!("Der Artikel {typ} ist zurückgezogen."));
    }
    Ok(first)
}

pub fn find_product<'a>(cat: &'a dyn Articles, typ: &str) -> Option<&'a Product> {
    resolve_type(cat, typ).ok().flatten()
}

/// Products to choose from: those of the aggregate type (all if `aggregate_type` is `None` or has
/// none), the words of `search` in any order in maker, type or article number. Deprecated ones are left out.
pub fn products_for<'a>(cat: &'a dyn Articles, aggregate_type: Option<&str>, search: &str) -> Vec<&'a Product> {
    let words: Vec<String> = search.split_whitespace().map(|w| w.to_lowercase()).collect();
    let of_type = |p: &&Product| aggregate_type.is_none_or(|t| p.aggregate_type == t);
    let mut v: Vec<&Product> = cat
        .products()
        .iter()
        .filter(|p| p.meta.status != Status::Deprecated)
        .filter(of_type)
        .filter(|p| {
            let hay = format!("{} {} {}", p.maker, p.typ, p.article_no).to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .collect();
    // an aggregate type without products: show all, so that the person can still choose
    if v.is_empty() && aggregate_type.is_some() && words.is_empty() {
        v = cat.products().iter().filter(|p| p.meta.status != Status::Deprecated).collect();
    }
    v.sort_by_key(|p| (p.maker.to_lowercase(), p.typ.to_lowercase()));
    v
}

/// The catalog products as articles, so that every place that knows articles (text groups, label
/// templates, the navigator) knows them as well. The group is `katalog:<product id>`; the fields
/// are Signal, Speisung, VA, Messbereich and the technical data of the product.
pub fn as_articles(products: &[Product]) -> Vec<kxmodel::articles::Article> {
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
            kxmodel::articles::Article { group: format!("katalog:{}", p.meta.id), typ: p.typ.clone(), name: format!("{} {}", p.maker, p.typ).trim().to_string(), maker: p.maker.clone(), fields }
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

/// What swapping the article of a device would change.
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
    row(
        "Artikel",
        match old {
            Some(p) => name(p),
            None => dash(old_typ),
        },
        name(new),
    );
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
pub fn pin_texts(d: &kxmodel::Placement) -> Vec<String> {
    d.pins.iter().map(|p| p.name.clone()).collect()
}

#[cfg(test)]
#[path = "article_tests.rs"]
mod tests;
