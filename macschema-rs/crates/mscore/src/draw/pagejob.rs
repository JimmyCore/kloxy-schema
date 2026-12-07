//! Das Bild eines Blatts ausserhalb des Kern-Threads (Tempo-Plan P2). Nach einer Änderung lädt die Oberfläche die
//! geänderten Blätter neu; Zeichenliste und Kodierung kosten je Blatt 20–25 ms. Der Kern gibt dafür nur eine Lese-Kopie
//! heraus (`Workspace::page_job`), gerechnet wird daneben, und die Zeichenliste kommt danach in den Zwischenspeicher
//! (`Workspace::take_page`). Eingaben warten so nicht auf das Bild.

use msformat::draw::{doc_items, doc_items_with, Item};
use msformat::library::Article;
use msformat::session::Session;
use std::sync::Arc;
use std::time::Instant;

/// Stand, zu dem eine Zeichenliste gilt: `page_gen` des Arbeitsbereichs (Listenblätter ändern sich auch mit dem
/// Projekt) und Stand des Blatts (`Doc::gen`, eindeutig über alle Sitzungen: ein anderes geöffnetes Projekt passt nie).
pub(crate) type ItemsGen = (u64, u64);

/// Auftrag für das Bild eines Blatts.
pub struct PageJob {
    pub(crate) view: Option<Session>,
    pub(crate) num: i64,
    /// Stand beim Auftrag
    pub(crate) gen: ItemsGen,
    /// die Zeichenliste aus dem Zwischenspeicher, wenn sie zum Stand passt
    pub(crate) items: Option<Arc<Vec<Item>>>,
}

/// Ergebnis eines [`PageJob`].
pub struct PageOut {
    /// kodierte Zeichenliste für die Oberfläche
    pub bytes: Vec<u8>,
    /// Rechenzeit (µs)
    pub us: u64,
    pub(crate) num: i64,
    pub(crate) gen: ItemsGen,
    /// neu gerechnete Zeichenliste (None: sie kam aus dem Zwischenspeicher)
    pub(crate) built: Option<Arc<Vec<Item>>>,
}

impl PageJob {
    /// Die Zeichenliste: aus dem Zwischenspeicher oder neu gerechnet.
    pub(crate) fn items(&self) -> Arc<Vec<Item>> {
        match (&self.items, &self.view) {
            (Some(it), _) => it.clone(),
            (None, Some(s)) => Arc::new(items_of(s, self.num)),
            (None, None) => Arc::new(vec![]),
        }
    }

    /// Bild rechnen: Zeichenliste, Hinweise der SPS-Symbole, Kodierung.
    pub fn run(self) -> PageOut {
        let t = Instant::now();
        let items = self.items();
        let built = self.items.is_none().then(|| items.clone());
        let (header, hints) = match &self.view {
            Some(s) => (s.doc(self.num).map(|d| d.header()).unwrap_or_default(), crate::plant::plcdraw::hints(s, self.num)),
            None => (Default::default(), vec![]),
        };
        // leere Felder der SPS-Symbole: graue Hinweise, nur am Bildschirm (nicht in der Zeichenliste, also nicht im PDF)
        let bytes = if hints.is_empty() {
            crate::draw::wire::encode_page(&header, &items)
        } else {
            let mut all = items.as_ref().clone();
            all.extend(hints);
            crate::draw::wire::encode_page(&header, &all)
        };
        PageOut { bytes, us: t.elapsed().as_micros() as u64, num: self.num, gen: self.gen, built }
    }
}

/// Die Zeichenliste eines Blatts; Listenblätter mit Projektlisten, Artikeldaten und Symbolbibliotheken.
fn items_of(s: &Session, num: i64) -> Vec<Item> {
    let Some(d) = s.doc(num) else { return vec![] };
    let lists = s.model(num).is_some_and(|m| !m.tables.is_empty());
    match s.project() {
        Some(p) if lists => {
            // Artikeldaten (Bilder und Masse der Schaltschrank-Ansicht) und Symbolbibliotheken (Gehäuse, Geräte)
            let arts: Arc<Vec<Article>> = crate::docs::articles::articles_data(&Default::default());
            let lookup = |id: &str| s.symbol_lookup.as_ref().and_then(|f| f(id));
            doc_items_with(d, &s.logos(), &msformat::lists::ProjectLists::new(p, &arts).with_symbols(&lookup))
        }
        _ => doc_items(d, &s.logos()),
    }
}
