//! Shared immutable register for repeated reads. Direct changes to public file data
//! must also invalidate it, including a renumbering that leaves placements intact.
use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) struct RegisterView {
    devices: Vec<file::DeviceRec>,
    placements: Vec<file::PlacementRec>,
    cables: Vec<file::CableRec>,
    pages: Vec<(u32, i64)>,
    value: Arc<Devices>,
}

/// Optional ordered trace of connectivity builds around deferred placements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetRead {
    Batch(SheetId),
    Graph(SheetId),
}

/// Keep a full office project hot while bounding retained models on larger books.
/// Worker snapshots get independent recency counters and share immutable sheets.
#[derive(Default, Clone)]
pub(super) struct Models {
    clock: u64,
    entries: HashMap<u32, (u64, Arc<Sheet>)>,
}

impl Models {
    const LIMIT: usize = 512;

    pub fn get(&mut self, id: u32) -> Option<Arc<Sheet>> {
        let (last, sheet) = self.entries.get_mut(&id)?;
        self.clock += 1;
        *last = self.clock;
        Some(sheet.clone())
    }
    pub fn insert(&mut self, id: u32, sheet: Arc<Sheet>) {
        if self.entries.len() >= Self::LIMIT && !self.entries.contains_key(&id) {
            if let Some(oldest) = self.entries.iter().min_by_key(|(_, v)| v.0).map(|(key, _)| *key) {
                self.entries.remove(&oldest);
            }
        }
        self.clock += 1;
        self.entries.insert(id, (self.clock, sheet));
    }
    pub fn clear(&mut self) {
        self.entries.clear();
    }
    pub fn remove(&mut self, id: &u32) {
        self.entries.remove(id);
    }
}

#[test]
fn a_scan_releases_the_oldest_model_and_keeps_the_active_sheet() {
    let mut cache = Models::default();
    let sheet = Arc::new(Sheet::default());
    for id in 0..Models::LIMIT as u32 {
        cache.insert(id, sheet.clone());
    }
    assert!(cache.get(0).is_some());
    cache.insert(0, sheet.clone());
    assert_eq!(cache.entries.len(), Models::LIMIT);
    cache.insert(900, sheet);
    assert_eq!(cache.entries.len(), Models::LIMIT);
    assert!(cache.get(1).is_none());
    assert!(cache.get(0).is_some());
    assert!(cache.get(900).is_some());
}

type PlacementGraph = Mutex<Option<(kxmodel::graph::GraphInput, PageGraph)>>;

#[derive(Default)]
pub(super) struct Reads {
    register: Mutex<Option<Arc<RegisterView>>>,
    models: AtomicU64,
    registers: AtomicU64,
    batches: AtomicU64,
    graphs: Option<HashMap<SheetId, PlacementGraph>>,
    trace: Option<Mutex<Vec<SheetRead>>>,
}
impl Reads {
    pub fn snapshot(&self) -> Self {
        let register = self.register.lock().unwrap_or_else(|e| e.into_inner()).clone();
        Self { register: Mutex::new(register), ..Default::default() }
    }
    pub fn model(&self, id: SheetId, f: &SheetFile, data: &file::ProjectData) -> Sheet {
        self.models.fetch_add(1, Ordering::Relaxed);
        let Some(slot) = self.graphs.as_ref().and_then(|g| g.get(&id)) else {
            self.graph_built(id);
            return model::sheet(f, data);
        };
        // Tags, articles and captions can change repeatedly after placement. Only
        // reuse connectivity when all geometry and pin inputs still agree.
        let input = crate::nets::input(f);
        let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
        if guard.as_ref().is_some_and(|(old, _)| old != &input) {
            *guard = None;
        }
        let (_, graph) = guard.get_or_insert_with(|| {
            self.graph_built(id);
            let graph = PageGraph::build(input.clone());
            (input, graph)
        });
        let mut sheet = model::layout(f);
        crate::nets::apply_graph(&mut sheet, f, data, graph);
        model::infer(sheet)
    }
    fn graph_built(&self, id: SheetId) {
        if let Some(t) = &self.trace {
            t.lock().unwrap().push(SheetRead::Graph(id));
        }
    }
    pub fn batch(&mut self, id: SheetId) {
        if let Some(g) = &mut self.graphs {
            g.entry(id).or_default();
        }
        if let Some(t) = &self.trace {
            t.lock().unwrap().push(SheetRead::Batch(id));
        }
        self.batches.fetch_add(1, Ordering::Relaxed);
    }
    pub fn devices(&self, data: &file::ProjectData) -> Arc<Devices> {
        let mut slot = self.register.lock().unwrap_or_else(|e| e.into_inner());
        let pages = || data.project.sheets.iter().map(|s| (s.id, s.number));
        if let Some(r) = slot.as_ref() {
            if r.devices == data.devices && r.placements == data.placements && r.cables == data.cables && pages().eq(r.pages.iter().copied()) {
                return r.value.clone();
            }
        }
        self.registers.fetch_add(1, Ordering::Relaxed);
        let value = Arc::new(model::devices(data));
        *slot = Some(Arc::new(RegisterView { devices: data.devices.clone(), placements: data.placements.clone(), cables: data.cables.clone(), pages: pages().collect(), value: value.clone() }));
        value
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadCounts {
    pub models: u64,
    pub registers: u64,
    pub placement_batches: u64,
    pub resident_models: usize,
}
impl Project {
    /// Keep graph reuse local to a single editor transaction.
    pub fn begin_placements(&mut self) {
        self.reads.graphs = Some(HashMap::new());
    }
    pub fn end_placements(&mut self) {
        self.reads.graphs = None;
    }
    pub fn trace_sheet_reads(&mut self) {
        self.reads.trace = Some(Mutex::default());
    }
    pub fn take_sheet_reads(&mut self) -> Vec<SheetRead> {
        self.reads.trace.take().map(|t| t.into_inner().unwrap()).unwrap_or_default()
    }
    pub fn read_counts(&self) -> ReadCounts {
        let r = &self.reads;
        ReadCounts {
            models: r.models.load(Ordering::Relaxed),
            registers: r.registers.load(Ordering::Relaxed),
            placement_batches: r.batches.load(Ordering::Relaxed),
            resident_models: self.models.lock().unwrap_or_else(|e| e.into_inner()).entries.len(),
        }
    }
}
