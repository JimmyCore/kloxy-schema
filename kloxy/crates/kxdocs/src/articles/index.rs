//! A query and result policy shared by article placement and the built-in planner.
//! Only a catalogue snapshot is indexed. Guesses never become a terminal map.
use super::{ArtOrigin, ArticleItem, ArticleTable};
use kxcatalog::{
    equipment::evidence::{Contact, Fact},
    search::fold,
    Product, Status,
};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Fields {
    pub symbol: String,
    pub order: String,
    pub evidence: bool,
    pub duplicate: bool,
    pub terms: Vec<String>,
    pub review: &'static str,
}

impl Fields {
    pub fn product(p: &Product) -> Self {
        let mut f = Fields {
            symbol: p.connection.as_ref().map(|c| c.symbol.trim().into()).unwrap_or_default(),
            order: p.order_number.clone(),
            evidence: !p.evidence.is_empty(),
            review: "unverified",
            ..Default::default()
        };
        if let Some(c) = p.connection.as_ref().filter(|_| p.evidence.is_empty()) {
            f.terms.extend([c.signal.clone(), c.supply.clone()]);
        }
        if let Some(first) = p.evidence.first() {
            let v = &first.observation().variant;
            if p.evidence.iter().any(|r| &r.observation().variant != v) {
                f.review = "multipleRevisions";
                return f;
            }
            f.terms.extend([v.series.clone(), v.market.clone()]);
            let Ok(facts) = p.verified_facts(v) else {
                f.review = "unresolved";
                return f;
            };
            f.review = if p.meta.status == Status::Released { "reviewedFields" } else { "draft" };
            let mut leads = 0;
            for fact in facts {
                match fact {
                    Fact::Supply { millivolts, .. } => f.terms.push(format!("{}V", *millivolts as f64 / 1000.)),
                    Fact::Protocol { name } => f.terms.push(name.clone()),
                    Fact::Endpoint { kind, role, function, .. } => {
                        if *kind == Contact::Lead {
                            leads += 1;
                        }
                        f.terms.push(function.clone());
                        if *role == kxcatalog::ConnRole::SignalIn && function == "Y" {
                            f.terms.push("Stellsignal".into());
                        }
                    }
                    Fact::Signal { code, function } => {
                        f.terms.push(code.clone());
                        if function == "Y" && matches!(code.as_str(), "2-10V" | "0-10V" | "4-20mA") {
                            f.terms.push("stetig".into());
                        }
                    }
                    Fact::Scaling { unit, .. } => f.terms.push(unit.clone()),
                }
            }
            if leads > 0 {
                f.terms.push(format!("{leads} Adern"));
            }
        }
        f
    }
}

fn normalize(s: &str) -> String {
    fold(s).replace(['–', '—', '…'], "-").replace("...", "-").replace(" - ", "-")
}
fn terms(s: &str) -> Vec<String> {
    let s = normalize(s);
    let mut out: Vec<String> = Vec::new();
    for w in s.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')')) {
        if w.is_empty() {
            continue;
        }
        if matches!(w, "v" | "ma" | "kw" | "w") {
            if let Some(last) = out.last_mut().filter(|n| n.ends_with(|c: char| c.is_ascii_digit())) {
                last.push_str(w);
                continue;
            }
        }
        out.push(
            match w {
                "zwei" => "2",
                "drei" => "3",
                "vier" => "4",
                "funf" | "fuenf" => "5",
                "sechs" => "6",
                "ader" | "adrig" => "adern",
                "anschlusse" | "anschluesse" => "anschluss",
                "ruckmeldung" | "rueckmeldung" => "ruckmeldung",
                "stellsig" => "stellsignal",
                "tempfuhler" | "temperaturfuehler" => "temperaturfuhler",
                _ => w,
            }
            .into(),
        );
    }
    out
}

pub struct Match<'a> {
    pub item: &'a ArticleItem,
    pub score: u32,
    pub reason: &'static str,
    pub approximate: bool,
    pub ambiguous: bool,
}
impl Match<'_> {
    pub fn review(&self) -> &'static str {
        self.item.search.review
    }
    pub fn order(&self) -> &str {
        &self.item.search.order
    }
    pub fn clarification(&self) -> &'static str {
        if self.ambiguous {
            "Welcher Hersteller und welche genaue Variante sind vorgesehen?"
        } else if self.approximate {
            "Welche genaue Bestellnummer und Schnittstelle sind vorgesehen?"
        } else if self.item.search.evidence {
            "Sind Speisung, Kanalbereich und Skalierung belegt?"
        } else {
            ""
        }
    }
}

struct Entry<'a> {
    item: &'a ArticleItem,
    name: String,
    typ: String,
    maker: String,
    group: String,
    number: String,
    order: String,
    tokens: HashSet<String>,
    extra: String,
    ambiguous: bool,
}
pub struct Index<'a> {
    entries: Vec<Entry<'a>>,
    codes: HashMap<String, Vec<usize>>,
}

impl<'a> Index<'a> {
    pub fn new(table: &'a ArticleTable) -> Self {
        let mut counts = HashMap::new();
        for row in table.items.iter().filter(|r| r.status != Status::Deprecated) {
            *counts.entry(row.typ.trim().to_ascii_lowercase()).or_insert(0usize) += 1;
        }
        let mut codes = HashMap::<String, Vec<usize>>::new();
        let entries = table
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let search = &item.search;
                let typ = normalize(item.typ.trim());
                let maker = normalize(&item.maker);
                let name = normalize(&item.name);
                let group = normalize(&item.group);
                let number = normalize(&item.article_no);
                let order = normalize(search.order.trim());
                let extra = normalize(&format!("{} {} {} {} {}", item.id, item.supplier, item.etim, item.aggregate, search.terms.join(" ")));
                let tokens = terms(&format!("{typ} {maker} {name} {group} {number} {order} {extra}")).into_iter().collect();
                if !order.is_empty() {
                    codes.entry(order.clone()).or_default().push(i);
                }
                let ambiguous = search.duplicate || counts.get(&item.typ.trim().to_ascii_lowercase()).is_some_and(|n| *n > 1);
                Entry { item, typ, maker, name, group, number, order, extra, tokens, ambiguous }
            })
            .collect();
        Self { entries, codes }
    }

    pub fn query(&self, query: &str) -> Vec<Match<'a>> {
        if query.len() > 1024 {
            return vec![];
        }
        let mut words = terms(query);
        if words.len() > 32 || words.is_empty() && !query.trim().is_empty() {
            return vec![];
        }
        let unspecified = words.iter().any(|w| w == "anschluss") && words.iter().any(|w| w.parse::<u16>().is_ok());
        if unspecified {
            words.retain(|w| w != "mit");
            for w in &mut words {
                if w == "anschluss" {
                    *w = "adern".into();
                }
            }
        }
        // Never silently pick the first of two incompatible order codes.
        let mut codes = words.iter().filter_map(|w| self.codes.get(w));
        let exact = codes.next();
        if codes.any(|ids| Some(ids) != exact) {
            return vec![];
        }
        let mut hits = vec![];
        let mut visit = |e: &Entry<'a>| {
            let mut score = 0;
            let mut approximate = unspecified;
            for word in &words {
                let s = e.score(word);
                if s == 0 {
                    return;
                }
                approximate |= s == 1;
                score += s;
            }
            let reason = if approximate {
                "Ähnliche Schreibweise oder unklare Anschlussart"
            } else if exact.is_some() {
                "Bestellnummer stimmt überein"
            } else if words.is_empty() {
                ""
            } else if words.contains(&e.typ) {
                "Typ stimmt überein"
            } else {
                "Alle Suchbegriffe gefunden"
            };
            hits.push(Match { item: e.item, reason, score, approximate, ambiguous: e.ambiguous });
        };
        if let Some(ids) = exact {
            for i in ids {
                visit(&self.entries[*i]);
            }
        } else {
            for entry in &self.entries {
                visit(entry);
            }
        }
        if exact.is_some() && hits.len() > 1 {
            for hit in &mut hits {
                hit.ambiguous = true;
            }
        }
        hits.sort_by_key(|h| (h.approximate, std::cmp::Reverse(h.score), h.item.origin != ArtOrigin::Katalog));
        hits
    }
}

fn quantity(token: &str) -> bool {
    let Some(value) = token.strip_suffix('v').or_else(|| token.strip_suffix("ma")) else { return false };
    let number = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit() || c == b'.') && s.parse::<f64>().is_ok();
    match value.split_once('-') {
        Some((a, b)) => number(a) && number(b),
        None => number(value),
    }
}

impl Entry<'_> {
    fn score(&self, w: &str) -> u32 {
        if w == self.order {
            return 120;
        }
        if w == self.typ {
            return 100;
        }
        if w == "adern" || w.parse::<u16>().is_ok() && self.tokens.contains("adern") || quantity(w) {
            return if self.tokens.contains(w) { 65 } else { 0 };
        }
        if self.typ.starts_with(w) {
            return 90;
        }
        if self.number.starts_with(w) || self.order.starts_with(w) {
            return 85;
        }
        if self.maker == w {
            return 80;
        }
        if self.maker.starts_with(w) {
            return 70;
        }
        let starts = |s: &str| s.split(|c: char| !c.is_alphanumeric()).any(|x| x.starts_with(w));
        if starts(&self.typ) {
            return 65;
        }
        if starts(&self.name) {
            return 60;
        }
        if starts(&self.group) {
            return 50;
        }
        if self.tokens.contains(w) || [&self.typ, &self.name, &self.maker, &self.number, &self.order, &self.group, &self.extra].iter().any(|s| s.contains(w)) {
            return 40;
        }
        if w.len() >= 5 && w.bytes().all(|c| c.is_ascii_alphabetic()) && self.tokens.iter().any(|s| transposed(s, w)) {
            return 1;
        }
        0
    }
}

fn transposed(a: &str, b: &str) -> bool {
    if a.len() != b.len() || !a.is_ascii() {
        return false;
    }
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let Some(i) = a.iter().zip(b).position(|(a, b)| a != b) else {
        return false;
    };
    i + 1 < a.len() && a[i] == b[i + 1] && a[i + 1] == b[i] && a[i + 2..] == b[i + 2..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::articles::item_of;
    use kxcatalog::{
        equipment::evidence::{Observation, Variant},
        ConnRole, Current,
    };

    #[test]
    fn unit_suffixes_inside_order_codes_are_not_measurements() {
        assert!(quantity("24v") && quantity("2-10v") && quantity("4-20ma"));
        assert!(!quantity("3rv") && !quantity("zz-firma") && !quantity("1-2-3v"));
    }

    #[test]
    fn order_codes_and_technical_queries_preserve_uncertainty() {
        let temp = kxtest::Temp::new("query-variants");
        let cat = kxcatalog::Catalog::open(temp.path());
        let mut product = Product { maker: "Belimo".into(), typ: "Drehantrieb".into(), order_number: "TEST-A24".into(), ..Default::default() };
        product.meta.status = Status::Released;
        let variant = Variant { maker: product.maker.clone(), series: "Training".into(), order: product.order_number.clone(), market: "CH".into(), revision: "1".into() };
        let mut facts = vec![Fact::Supply { millivolts: 24000, current: Current::AcDc }, Fact::Signal { function: "Y".into(), code: "2-10V".into() }];
        for (name, function, role) in [("1", "G0", ConnRole::Zero), ("2", "G", ConnRole::Plus), ("3", "Y", ConnRole::SignalIn), ("5", "U", ConnRole::SignalOut)] {
            facts.push(Fact::Endpoint { kind: Contact::Lead, name: name.into(), function: function.into(), role });
        }
        for fact in facts {
            let item = Observation { variant: variant.clone(), source: "Synthetic".into(), page: 1, fact };
            product.observe(vec![item.clone()]).unwrap();
            product.review_observation(&item, "Fixture").unwrap();
        }
        let bus = Product { maker: "Belimo".into(), typ: "Drehantrieb Bus".into(), order_number: "TEST-A24-BUS".into(), ..Default::default() };
        let table = ArticleTable { items: vec![item_of(&cat, &product), item_of(&cat, &bus)], ..Default::default() };
        let index = Index::new(&table);
        for q in ["test-a24", "24 V 2–10 V", "4 Adern Stellsig", "Belimo stetig"] {
            let hits = index.query(q);
            assert_eq!(hits.len(), 1, "{q}");
            assert_eq!(hits[0].order(), "TEST-A24");
            assert_eq!(hits[0].review(), "reviewedFields");
        }
        let broad = index.query("Belimo stetig, vier Anschlüsse, mit Stellsignal");
        assert_eq!(broad.len(), 1);
        assert!(broad[0].approximate && !broad[0].clarification().is_empty());
        assert!(index.query("Belmio stetig")[0].approximate);
        for q in ["0–10 V", "230 V", "5 Adern", "TEST-A24-BUS stetig", "TEST-A24 0-10V", "TEST-A25"] {
            assert!(index.query(q).is_empty(), "{q}");
        }
        assert_eq!(index.query("TEST-A24-BUS")[0].review(), "unverified");
        for q in ["TEST-A24-BUS TEST-A24", "TEST-A24 TEST-A24-BUS"] {
            assert!(index.query(q).is_empty());
        }
        let second = Product { maker: "Zweitwerk".into(), typ: "Serie B".into(), order_number: "TEST-A24".into(), ..Default::default() };
        let duplicate = ArticleTable { items: vec![item_of(&cat, &product), item_of(&cat, &second)], ..Default::default() };
        let index = Index::new(&duplicate);
        let hits = index.query("TEST-A24");
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().all(|h| h.reason.contains("Bestellnummer")));
        assert!(hits.iter().all(|h| h.ambiguous && !h.approximate && h.clarification().contains("Hersteller")));
        let narrowed = index.query("Zweitwerk TEST-A24");
        assert_eq!(narrowed.len(), 1);
        assert!(!narrowed[0].ambiguous);
    }
}
