//! The picture of a page outside the core thread. After a change the UI reloads the changed pages; draw list and
//! encoding cost 20–25 ms per page. The core only hands out a read copy for it (`Workspace::page_job`), the work runs
//! beside it, and the draw list goes into the cache afterwards (`Workspace::take_page`). So inputs do not wait for the
//! picture. Drawing and encoding are in `kxrender::picture`.

use kxmodel::draw::Item;
use std::sync::Arc;
use std::time::Instant;

/// Revision a draw list is valid for: `page_gen` of the workspace (list pages change with the project too) and the
/// revision of the page (a document counts its own number: another open project never fits).
pub(crate) type ItemsGen = (u64, u64);

/// Job for the picture of a page.
pub struct PageJob {
    /// draw list of a kloxy sheet, computed with the job
    pub(crate) kloxy: Option<Arc<Vec<Item>>>,
    /// grey hints of the empty PLC fields of a kloxy sheet
    pub(crate) kloxy_hints: Vec<Item>,
    pub(crate) num: i64,
    pub(crate) header: kxmodel::PageHeader,
    /// revision at the time of the job
    pub(crate) gen: ItemsGen,
    /// the draw list from the cache if it fits the revision
    pub(crate) items: Option<Arc<Vec<Item>>>,
}

/// Result of a [`PageJob`].
pub struct PageOut {
    /// encoded draw list for the UI
    pub bytes: Vec<u8>,
    /// computing time (µs)
    pub us: u64,
    pub(crate) num: i64,
    pub(crate) gen: ItemsGen,
    /// newly computed draw list (None: it came from the cache)
    pub(crate) built: Option<Arc<Vec<Item>>>,
}

impl PageJob {
    /// The draw list: from the cache or computed anew.
    pub(crate) fn items(&self) -> Arc<Vec<Item>> {
        match (&self.items, &self.kloxy) {
            (Some(it), _) | (None, Some(it)) => it.clone(),
            (None, None) => Arc::new(vec![]),
        }
    }

    /// Computes the picture: draw list, hints of the PLC symbols, encoding.
    pub fn run(self) -> PageOut {
        let t = Instant::now();
        let items = self.items();
        let built = self.items.is_none().then(|| items.clone());
        // empty fields of the PLC symbols: grey hints, on screen only (not in the draw list, so not in the PDF)
        let bytes = kxrender::picture::page_picture(&self.header, &items, self.kloxy_hints);
        PageOut { bytes, us: t.elapsed().as_micros() as u64, num: self.num, gen: self.gen, built }
    }
}
