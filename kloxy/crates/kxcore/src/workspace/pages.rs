//! Pictures of the pages: draw lists from the cache, hit grids, page jobs for the worker and symbol pictures.

use super::Workspace;
use crate::draw::pagejob::{ItemsGen, PageJob, PageOut};
use kxewf::draw::Item;
use std::rc::Rc;
use std::sync::Arc;

impl Workspace {
    /// The draw list of a page, from the cache while the page has not changed.
    pub fn page_items(&mut self, num: i64) -> Arc<Vec<Item>> {
        let job = self.page_job(num);
        let it = job.items();
        self.take_items(job.num, job.gen, it.clone());
        it
    }

    /// Draw list and its hit grid (`geometry::item_grid`), built once per draw list: hits and nearness
    /// search in buckets instead of all primitives of the page.
    pub(crate) fn page_hits(&mut self, num: i64) -> (Arc<Vec<Item>>, Rc<kxmodel::Grid>) {
        let items = self.page_items(num);
        if let Some((built, grid)) = self.doc.hit_grids.get(&num) {
            if Arc::ptr_eq(built, &items) {
                return (items, grid.clone());
            }
        }
        let grid = Rc::new(crate::base::geometry::item_grid(&items));
        self.doc.hit_grids.insert(num, (items.clone(), grid.clone()));
        (items, grid)
    }

    /// The picture of a page for the UI: draw list with hints, encoded, and the computing time (µs).
    pub fn page_bytes(&mut self, num: i64) -> (Vec<u8>, u64) {
        let out = self.page_job(num).run();
        self.take_page(&out);
        (out.bytes, out.us)
    }

    /// Job for the picture of a page: on a read copy, so it can be computed outside the core
    /// thread. The draw list from the cache goes along if it fits the revision.
    pub fn page_job(&self, num: i64) -> PageJob {
        let gen = self.items_gen(num);
        let items = self.doc.items.get(&num).filter(|(g, _)| *g == gen).map(|(_, it)| it.clone());
        PageJob { view: self.doc.session.as_ref().map(|s| s.read_view()), num, gen, items }
    }

    /// Result of a [`PageJob`]: the newly computed draw list goes into the cache if the page still has the
    /// revision of the job.
    pub fn take_page(&mut self, out: &PageOut) {
        if let Some(it) = &out.built {
            self.take_items(out.num, out.gen, it.clone());
        }
    }

    /// Revision a draw list is valid for (see `PageJob::gen`).
    fn items_gen(&self, num: i64) -> ItemsGen {
        (self.doc.page_gen.get(&num).copied().unwrap_or(0), self.doc.session.as_ref().and_then(|s| s.doc(num)).map_or(0, |d| d.gen()))
    }

    fn take_items(&mut self, num: i64, gen: ItemsGen, it: Arc<Vec<Item>>) {
        if self.items_gen(num) == gen {
            self.doc.items.insert(num, (gen, it));
        }
    }

    /// Page `num` changed: rebuild the draw list, the counter rises.
    pub fn touch(&mut self, num: i64) {
        self.doc.gen += 1;
        self.doc.page_gen.insert(num, self.doc.gen);
    }

    pub(crate) fn touch_all(&mut self) {
        self.doc.gen += 1;
        let nums: Vec<i64> = self.doc.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default();
        for n in nums {
            self.doc.page_gen.insert(n, self.doc.gen);
        }
    }

    /// Draw list of a symbol (preview and ghost) in binary format; paper = frame of the symbol.
    pub fn symbol_bytes(&mut self, id: &str) -> Option<Vec<u8>> {
        let (items, frame) = self.doc.book.items(id)?;
        let h = kxewf::doc::PageHeader { paper: frame, ..Default::default() };
        Some(kxrender::picture::encode_page(&h, &items))
    }

    /// Like `symbol_bytes`, rotated (quarters, 0 to 3) and optionally mirrored: the ghost of the symbol tool.
    pub fn symbol_bytes_rot(&mut self, id: &str, rot: u8, mirror: bool) -> Option<Vec<u8>> {
        let (items, frame) = self.doc.book.items_ops(id, &kxewf::session::ops_of(rot, mirror))?;
        let h = kxewf::doc::PageHeader { paper: frame, ..Default::default() };
        Some(kxrender::picture::encode_page(&h, &items))
    }
}
