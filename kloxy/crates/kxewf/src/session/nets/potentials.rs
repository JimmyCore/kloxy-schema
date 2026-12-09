//! Potentials of the project: page nets joined across terminals, cable cores and interruption points, cached per state.

use super::check::PageCheck;
use super::*;

/// Potentials of the whole project: page nets joined across objects and pages.
#[derive(Clone, Debug, Default)]
pub struct Potentials {
    /// page nets per page (shared with the cache; a principle schematic has an empty one)
    pub graphs: HashMap<i64, Arc<PageGraph>>,
    /// potential id per (page, page net)
    pub of_net: HashMap<(i64, usize), usize>,
    /// names per potential (connection names of interruption points, e.g. "L1")
    pub names: HashMap<usize, BTreeSet<String>>,
    /// connections of every symbol: sym -> [(page, page net, connection name)]
    pub sym_pins: HashMap<kxmodel::PlacementId, Vec<(i64, usize, String)>>,
    /// symbol kind and master link per sym
    pub kinds: HashMap<kxmodel::PlacementId, String>,
    pub masters: HashMap<kxmodel::PlacementId, kxmodel::PlacementId>,
    /// library name of every symbol ("Schliesser", "Öffner", "Schütz -11" …)
    pub sym_names: HashMap<kxmodel::PlacementId, String>,
}

impl Potentials {
    /// Potential of object `obj` (wire, dot or connection) on page `page`.
    pub fn of_object(&self, page: i64, obj: ElementId) -> Option<usize> {
        let n = *self.graphs.get(&page)?.net_of_obj.get(&obj)?;
        self.of_net.get(&(page, n)).copied()
    }

    /// Wires and dots of potential `pot` on page `page`.
    pub fn objects_on(&self, pot: usize, page: i64) -> Vec<ElementId> {
        let Some(g) = self.graphs.get(&page) else { return vec![] };
        let mut v = Vec::new();
        for (n, net) in g.nets.iter().enumerate() {
            if self.of_net.get(&(page, n)) == Some(&pot) {
                v.extend(net.wires.iter().copied());
                v.extend(net.dots.iter().copied());
            }
        }
        // fixed order (the nets of a page come from a HashMap)
        v.sort_unstable();
        v
    }

    /// Pages that potential `pot` touches.
    pub fn pages_of(&self, pot: usize) -> BTreeSet<i64> {
        self.of_net.iter().filter(|(_, p)| **p == pot).map(|((pg, _), _)| *pg).collect()
    }

    /// Display name: "L1", "L1 / X1:3" … or empty.
    pub fn name(&self, pot: usize) -> String {
        self.names.get(&pot).map(|s| s.iter().cloned().collect::<Vec<_>>().join(" / ")).unwrap_or_default()
    }
}

pub(super) fn conducts_through(kind: &str, pins: usize) -> bool {
    kind.contains("Kle") || (kind.contains("Kab") && pins == 2)
}

/// Connection names that belong to one switching path or coil:
/// 1–2, 3–4, 13–14, 21–22, 95–96, A1–A2 …
pub(super) fn switch_pair(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_ascii_uppercase(), b.trim().to_ascii_uppercase());
    if (a == "A1" && b == "A2") || (a == "A2" && b == "A1") {
        return true;
    }
    match (a.parse::<u32>(), b.parse::<u32>()) {
        (Ok(x), Ok(y)) => {
            let (lo, hi) = (x.min(y), x.max(y));
            hi == lo + 1 && lo % 2 == 1 && lo / 10 == hi / 10
        }
        _ => false,
    }
}

pub(super) fn is_break(kind: &str) -> bool {
    kind.to_ascii_lowercase().starts_with("labb")
}

/// Cache of the nets of a session (`Session::potentials`).
#[derive(Default)]
pub(crate) struct NetCache {
    /// je Blatt: Stand des Blatts, ob es als Prinzipschema gilt, sein Blattnetz
    pub(super) graphs: HashMap<i64, (u64, bool, Arc<PageGraph>)>,
    /// per page: state and whether the content looks like a principle schematic (more symbols without kind than devices)
    pub(super) looks: HashMap<i64, (u64, bool)>,
    /// the potentials and the state they are built from
    pub(super) pot: Option<(NetStamp, Arc<Potentials>)>,
    /// Kanalbericht zu diesen Potentialen (`Session::channel_report`)
    pub(crate) chan: Option<(Arc<Potentials>, Arc<crate::session::chantext::ChanReport>)>,
    /// per page the connection check of its page net
    pub(super) checks: HashMap<i64, (Arc<PageGraph>, Arc<PageCheck>)>,
}

/// State of the project for the nets: per page (number, state, principle schematic) and the state of the project file.
#[derive(PartialEq)]
pub(super) struct NetStamp {
    pages: Vec<(i64, u64, bool)>,
    main: u64,
}

/// Does the content show a principle schematic? At least two symbols without kind and more of them than devices (a single
/// symbol without kind, a logo or a stamp, does not make one).
pub(super) fn looks_principle(doc: &Doc) -> bool {
    let (mut princ, mut dev) = (0, 0);
    for o in doc.objects.iter().filter(|o| o.raw_kind() == "Symb") {
        if o.raw_get("kind").map(|k| k.trim().is_empty()).unwrap_or(true) {
            princ += 1;
        } else {
            dev += 1;
        }
    }
    princ >= 2 && princ > dev
}

impl Session {
    /// Is this page a principle diagram (pipes, ducts, symbols without a tag), not an electrical
    /// schematic? The person's choice (`sheet_kind_override`) comes first; else a page title with
    /// "Prinzip" says so, else the page shows more symbols without a kind than devices. Nets, the
    /// connection check and the wire lists leave such pages out: a pipe is no wire.
    pub fn is_principle_sheet(&self, num: i64) -> bool {
        if let Some(k) = self.sheet_kind_override.get(&num) {
            return *k;
        }
        let titled = match self.project() {
            Some(p) => p.page_by_num(num).is_some_and(|pg| pg.txt.to_lowercase().contains("prinzip")),
            None => self.title().to_lowercase().contains("prinzip"),
        };
        if titled {
            return true;
        }
        let Some(doc) = self.doc(num) else { return false };
        let mut cache = self.nets_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((gen, looks)) = cache.looks.get(&num) {
            if *gen == doc.gen() {
                return *looks;
            }
        }
        let looks = looks_principle(doc);
        cache.looks.insert(num, (doc.gen(), looks));
        looks
    }

    /// Nets of all pages joined to potentials. Loads all pages. Principle diagrams get an empty graph.
    /// Once per state: without a change since the last question the same potentials; after a change only
    /// changed pages rebuild their net (see the module description).
    pub fn potentials(&mut self) -> std::io::Result<Arc<Potentials>> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let pages: Vec<(i64, u64, bool)> = nums.iter().map(|n| (*n, self.pages[n].doc.gen(), self.is_principle_sheet(*n))).collect();
        let stamp = NetStamp { pages, main: self.main_gen };
        // locked only to look up and store: when a worker computes on a read copy, the core does not wait
        let known = {
            let cache = self.nets_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((st, pot)) = &cache.pot {
                if *st == stamp {
                    return Ok(pot.clone());
                }
            }
            cache.graphs.clone()
        };
        let mut pot = Potentials::default();
        for (n, gen, princ) in &stamp.pages {
            let graph = match known.get(n) {
                Some((g, p, graph)) if g == gen && p == princ => graph.clone(),
                _ => Arc::new(if *princ { PageGraph::default() } else { page_graph(&self.pages[n].doc) }),
            };
            pot.graphs.insert(*n, graph);
        }
        // index all page nets
        let mut keys: Vec<(i64, usize)> = Vec::new();
        for n in &nums {
            for k in 0..pot.graphs[n].nets.len() {
                keys.push((*n, k));
            }
        }
        let index: HashMap<(i64, usize), usize> = keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
        let mut dsu = Dsu::new(keys.len());
        let kinds: HashMap<kxmodel::PlacementId, String> =
            self.project().map(|p| p.symbols().map(|s| (crate::devices::placement_id(rec_index(s)), s.get_str("kind").unwrap_or_default().trim().to_string())).collect()).unwrap_or_default();
        let masters: HashMap<kxmodel::PlacementId, kxmodel::PlacementId> =
            self.project().map(|p| p.symbols().filter_map(|s| Some((crate::devices::placement_id(rec_index(s)), crate::devices::placement_id(master_of(s)?)))).collect()).unwrap_or_default();
        // where each symbol's connections are: sym -> [(page, net, name)]
        let mut sym_pins: HashMap<kxmodel::PlacementId, Vec<(i64, usize, String)>> = HashMap::new();
        for n in &nums {
            for (k, net) in pot.graphs[n].nets.iter().enumerate() {
                for p in &net.pins {
                    sym_pins.entry(p.sym).or_default().push((*n, k, p.name.clone()));
                }
            }
        }
        let mut names: HashMap<usize, BTreeSet<String>> = HashMap::new();
        for (sym, pins) in &sym_pins {
            let kind = kinds.get(sym).map(|s| s.as_str()).unwrap_or("");
            if conducts_through(kind, pins.len()) {
                for w in pins.windows(2) {
                    dsu.union(index[&(w[0].0, w[0].1)], index[&(w[1].0, w[1].1)]);
                }
            }
            if is_break(kind) {
                for (pg, k, name) in pins {
                    if !name.is_empty() {
                        names.entry(index[&(*pg, *k)]).or_default().insert(name.clone());
                    }
                }
                if let Some(other) = masters.get(sym).and_then(|m| sym_pins.get(m)) {
                    if let (Some(a), Some(b)) = (pins.first(), other.first()) {
                        dsu.union(index[&(a.0, a.1)], index[&(b.0, b.1)]);
                    }
                }
            }
        }
        let mut root_names: HashMap<usize, BTreeSet<String>> = HashMap::new();
        for (i, k) in keys.iter().enumerate() {
            let r = dsu.find(i);
            pot.of_net.insert(*k, r);
            if let Some(ns) = names.get(&i) {
                root_names.entry(r).or_default().extend(ns.iter().cloned());
            }
        }
        pot.names = root_names;
        pot.sym_pins = sym_pins;
        pot.kinds = kinds;
        pot.masters = masters;
        pot.sym_names =
            self.project().map(|p| p.symbols().map(|s| (crate::devices::placement_id(rec_index(s)), s.get_str("name").unwrap_or_default().trim().to_string())).collect()).unwrap_or_default();
        let pot = Arc::new(pot);
        let mut cache = self.nets_cache.lock().unwrap_or_else(|e| e.into_inner());
        // keep only the pages of this state (deleted ones drop out)
        cache.graphs = stamp.pages.iter().map(|(n, gen, princ)| (*n, (*gen, *princ, pot.graphs[n].clone()))).collect();
        cache.pot = Some((stamp, pot.clone()));
        Ok(pot)
    }
}
