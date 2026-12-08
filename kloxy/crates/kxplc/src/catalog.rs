//! All module types: the bundled manufacturer records plus the company's own files, lookup by order
//! code and search.
//!
//! Search: words in any order, case ignored; a word matches the order code, the title, the family,
//! the channel counts (`8 ai`, `16 di`) or a signal (`pt1000`, `4-20ma`). Order code hits rank first.

use crate::data::{expand_file, RawFile};
use crate::model::{Kind, Lifecycle, ModuleKind, ModuleType};
use crate::signal::{IoClass, Signal};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

/// Bundled records (file name, content).
const BUNDLED: &[(&str, &str)] = &[
    ("saia-pcd3.json", include_str!("../data/saia-pcd3.json")),
    ("saia-pcd3-komm.json", include_str!("../data/saia-pcd3-komm.json")),
    ("saia-pcd2.json", include_str!("../data/saia-pcd2.json")),
    ("saia-cpu.json", include_str!("../data/saia-cpu.json")),
    ("saia-eline.json", include_str!("../data/saia-eline.json")),
];

/// A family of modules that fit together (one slot system or one bus).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Family {
    pub id: &'static str,
    pub name: &'static str,
    /// families whose I/O modules fit into this family's slots
    pub io_from: &'static [&'static str],
}

/// Families known to the program. `saia.pcd1` (PCD1.M2) and `saia.pcd2` take PCD2 I/O modules.
pub const FAMILIES: &[Family] = &[
    Family { id: "saia.pcd3", name: "Saia PCD3", io_from: &["saia.pcd3"] },
    Family { id: "saia.pcd2", name: "Saia PCD2", io_from: &["saia.pcd2"] },
    Family { id: "saia.pcd1", name: "Saia PCD1", io_from: &["saia.pcd2"] },
    Family { id: "saia.eline", name: "Saia E-Line", io_from: &[] },
];

pub fn family(id: &str) -> Option<&'static Family> {
    FAMILIES.iter().find(|f| f.id == id)
}

#[derive(Clone, Debug, Default)]
pub struct Catalog {
    modules: Vec<ModuleType>,
    by_typ: HashMap<String, usize>,
    /// lower-case search text per module (same order as `modules`)
    hay: Vec<String>,
}

impl Catalog {
    /// The bundled records, expanded once per process.
    pub fn bundled() -> &'static Catalog {
        static CAT: OnceLock<Catalog> = OnceLock::new();
        CAT.get_or_init(|| {
            let mut c = Catalog::default();
            for (name, text) in BUNDLED {
                // the bundled files are checked by the tests; a broken file must not take the program down
                if let Err(e) = c.add_json(text) {
                    eprintln!("kxplc: {name}: {e}");
                }
            }
            c
        })
    }

    /// Bundled records plus the `*.json` files of a company folder (`<Firma>/SPS`). A company record with
    /// the same order code replaces the bundled one. Errors per file are returned, the rest is used.
    pub fn with_company(dir: &Path) -> (Catalog, Vec<String>) {
        let mut c = Catalog::bundled().clone();
        let mut errors = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
            files.sort();
            for p in files {
                match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| c.add_json(&t)) {
                    Ok(()) => {}
                    Err(e) => errors.push(format!("{}: {e}", p.display())),
                }
            }
        }
        (c, errors)
    }

    /// Adds (or replaces) the modules of one data file.
    pub fn add_json(&mut self, text: &str) -> Result<(), String> {
        let raw: RawFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
        for m in expand_file(raw)? {
            self.insert(m);
        }
        Ok(())
    }

    pub fn insert(&mut self, m: ModuleType) {
        let key = m.typ.to_ascii_uppercase();
        let hay = haystack(&m);
        match self.by_typ.get(&key) {
            Some(&i) => {
                self.modules[i] = m;
                self.hay[i] = hay;
            }
            None => {
                self.by_typ.insert(key, self.modules.len());
                self.modules.push(m);
                self.hay.push(hay);
            }
        }
    }

    pub fn get(&self, typ: &str) -> Option<&ModuleType> {
        self.by_typ.get(&typ.trim().to_ascii_uppercase()).map(|&i| &self.modules[i])
    }

    pub fn all(&self) -> &[ModuleType] {
        &self.modules
    }

    pub fn len(&self) -> usize {
        self.modules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    /// CPUs and RIO stations of a family (what a station can be built on).
    pub fn heads(&self, family: &str) -> Vec<&ModuleType> {
        self.modules.iter().filter(|m| m.family == family && matches!(m.kind, ModuleKind::Cpu | ModuleKind::Rio)).collect()
    }

    /// Module holders of a family.
    pub fn holders(&self, family: &str) -> Vec<&ModuleType> {
        self.modules.iter().filter(|m| m.family == family && m.kind == ModuleKind::Holder).collect()
    }

    /// Search with optional filters. Discontinued models only when `with_old` is set.
    pub fn search(&self, query: &str, f: &Filter) -> Vec<&ModuleType> {
        let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
        let mut hits: Vec<(u32, usize)> = Vec::new();
        'm: for (i, m) in self.modules.iter().enumerate() {
            if let Some(fam) = &f.family {
                if &m.family != fam && !family(fam).is_some_and(|x| x.io_from.contains(&m.family.as_str()) && m.kind.slotted()) {
                    continue;
                }
            }
            if let Some(k) = f.kind {
                if m.kind != k {
                    continue;
                }
            }
            if let Some(c) = f.class {
                if m.capacity(c) == 0 {
                    continue;
                }
            }
            if let Some(s) = f.signal {
                if !m.channels.iter().any(|ch| ch.offers(s)) {
                    continue;
                }
            }
            if !f.with_old && matches!(m.lifecycle, Lifecycle::Discontinued { .. }) {
                continue;
            }
            let mut score = 0u32;
            let typ = m.typ.to_lowercase();
            for w in &words {
                if typ == *w {
                    score += 100;
                } else if typ.contains(w.as_str()) {
                    score += 40;
                } else if self.hay[i].contains(w.as_str()) {
                    score += 10;
                } else {
                    continue 'm;
                }
            }
            // active models before running-out ones
            if matches!(m.lifecycle, Lifecycle::Active) {
                score += 1;
            }
            hits.push((score, i));
        }
        hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| self.modules[a.1].typ.cmp(&self.modules[b.1].typ)));
        hits.into_iter().map(|(_, i)| &self.modules[i]).collect()
    }
}

/// Filters of [`Catalog::search`].
#[derive(Clone, Debug, Default)]
pub struct Filter {
    /// only what fits a station of this family (its I/O modules included)
    pub family: Option<String>,
    pub kind: Option<ModuleKind>,
    pub class: Option<IoClass>,
    pub signal: Option<Signal>,
    pub with_old: bool,
}

fn haystack(m: &ModuleType) -> String {
    let mut h = format!("{} {} {} {} ", m.typ, m.title, m.family, m.maker);
    // channel counts in both spellings: "8 ai" and "8ai"
    let mut counts: Vec<(Kind, usize)> = Vec::new();
    for c in &m.channels {
        match counts.iter_mut().find(|(k, _)| *k == c.kind) {
            Some((_, n)) => *n += 1,
            None => counts.push((c.kind, 1)),
        }
    }
    for (k, n) in counts {
        h.push_str(&format!("{n} {k} {n}{k} ", k = k.code()));
        // what the kind can carry, so "do" finds relay modules and "ai" universal inputs
        for c in IoClass::ALL {
            if k.serves(c) {
                h.push_str(&format!("{} ", c.code()));
            }
        }
    }
    let mut sig: Vec<Signal> = m.channels.iter().flat_map(|c| c.signals.iter().copied()).collect();
    sig.sort();
    sig.dedup();
    for s in sig {
        h.push_str(s.code());
        h.push(' ');
        h.push_str(s.label());
        h.push(' ');
    }
    if m.channels.iter().any(|c| c.manual) {
        h.push_str("hand handbedienung manual ");
    }
    h.to_lowercase()
}
