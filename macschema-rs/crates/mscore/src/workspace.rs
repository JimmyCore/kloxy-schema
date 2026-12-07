//! Das Dokument des Kerns: Session, Blatt-Zwischenspeicher, Auswahl, Rückgängig und Speichern.
//! Entspricht `DocState` aus msedit, ohne Oberfläche (Entscheid E2: ein Besitzer des Zustands).

use crate::base::symbols::{library_paths, SymbolBook};
use crate::draw::tools::ToolState;
use msformat::draw::{doc_items, doc_items_with, Item};
use msformat::library::Article;
use msformat::session::{Delta, Session, Snapshot};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

const UNDO_LIMIT: usize = 80;

/// Pfeiltasten-Schritte, die weniger weit auseinanderliegen, bleiben ein Rückgängig-Schritt (gehaltene Taste).
pub const NUDGE_WINDOW: std::time::Duration = std::time::Duration::from_millis(800);

/// Teile des Sidecars, die zu einem Rückgängig-Schritt gehören (Sperren, Blattarten, Anlagenbezeichnungen, Listenblätter
/// und die Verknüpfungen von Texten und Datenpunkt-Marken mit Prinzip-Symbolen; alles, was an Blatt- und Objektnummern hängt).
#[derive(Clone)]
pub(crate) struct Side {
    locks: msproject::locks::Locks,
    sheet_kinds: std::collections::BTreeMap<i64, msproject::sheetkind::SheetKind>,
    anlagen: std::collections::BTreeMap<String, String>,
    /// Kennbuchstaben-Profil im Sidecar und in der Session
    tag_profile: String,
    profile_id: Option<String>,
    /// Blätter der Listenblätter je Art (`table_pages`)
    table_pages: std::collections::BTreeMap<String, Vec<i64>>,
    /// Textgruppen an Prinzip-Symbolen (Blatt, Symbolnummer) und Datenpunkt-Marken: hängen an Objekten des Schemas
    princ_labels: Vec<msproject::princlabel::PrincipleLabel>,
    dp_marks: Vec<msproject::dpmarks::DpMarks>,
    /// Verweistexte am Elektro-Gerät ins Prinzip (`msproject::xrefs`)
    elec_refs: Vec<msproject::princlabel::PrincipleLabel>,
    /// Kennzeichnungsregel und von Hand fixierte Kennzeichen
    tag_rule: String,
    tag_pattern: String,
    tag_opts: (bool, bool, bool),
    fixed_tags: Vec<kxmodel::DeviceId>,
    /// SPS-Hardware (Stationen, Module, Kanalbelegung)
    plc: msplc::PlcProject,
}

/// Teil eines Rückgängig-Schritts (Etappe E2.3b): offen, solange der Schritt läuft (der Stand davor), danach die
/// Änderung selbst (`Delta`: nur was neu, weg oder anders ist, nach Kennungen).
enum Part {
    Open(Snapshot),
    Closed(Delta),
}

/// Stand vor einer Eingabe oder einem Befehl (`Workspace::rule_guard`): Nummer des letzten Schritts, Zahl der Schritte, die
/// geladenen Blätter.
pub(crate) struct Guard {
    seq: u64,
    made: u64,
    before: Option<msformat::session::Before>,
}

/// Ein Schritt im Rückgängig-Verlauf: seine Teile (mehrere, wenn ein Befehl einen anderen mit eigenem Schritt aufruft),
/// bei Bedarf mit dem Sidecar-Zustand davor.
pub(crate) struct Step {
    id: u64,
    parts: Vec<Part>,
    side: Option<Side>,
}

/// Kurz, was die Teile eines Schritts am Schema getan haben (`kxmodel::op::summary`).
fn step_note(parts: &[Part]) -> String {
    let changes: Vec<kxmodel::op::Change> = parts
        .iter()
        .flat_map(|p| match p {
            Part::Closed(d) => d.changes(),
            Part::Open(_) => Vec::new(),
        })
        .collect();
    let note = kxmodel::op::summary(&changes);
    // viele Blätter auf einmal (Kennzeichen im ganzen Projekt): nur die Zahl
    let pages: usize = parts.iter().map(|p| if let Part::Closed(d) = p { d.page_count() } else { 0 }).sum();
    if note.is_empty() && pages > 1 {
        return format!("{pages} Blätter geändert");
    }
    note
}

#[derive(Serialize, Clone)]
pub struct PageInfo {
    pub num: i64,
    pub title: String,
    pub paper: [f64; 4],
    pub gen: u64,
    /// "prinzip", "elektro" oder "liste": bestimmt den Arbeitsbereich
    pub kind: &'static str,
    /// Spalten des Formulars (Pfadeinteilung): Anfang, Breite, Zahl; `None` ohne Blatt
    pub columns: Option<[f64; 3]>,
}

#[derive(Serialize)]
pub struct WorkspaceInfo {
    pub path: Option<String>,
    pub pages: Vec<PageInfo>,
    pub gen: u64,
    pub open_ms: f64,
    pub error: Option<String>,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub flags: Flags,
}

/// Was die Oberfläche nach jeder Eingabe und jedem Befehl wissen muss.
#[derive(Serialize, Clone, Debug)]
pub struct Flags {
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub grid_snap: bool,
    pub track: bool,
    pub show_grid: bool,
    pub line_mode: &'static str,
    pub tool: crate::draw::tools::Tool,
    /// Auswahl in Einheiten: ein Gerät mit allen Teilen zählt einmal
    pub sel_units: usize,
    /// Kennzeichnung nach Blatt und Pfad eingeschaltet
    pub tag_rule: bool,
    /// Muster der Pfadregel, wie es gilt (Standard eingesetzt)
    pub tag_pattern: String,
}

/// Zwischenspeicher der gesperrten Objekte eines Blatts: Blatt, Stand, Objektmenge.
pub(crate) type LockCache = std::cell::RefCell<Option<(i64, u64, Rc<std::collections::HashSet<kxmodel::ElementId>>)>>;

#[derive(Default)]
pub struct Workspace {
    pub session: Option<Session>,
    pub path: Option<PathBuf>,
    pub open_ms: f64,
    pub error: Option<String>,
    /// Änderungszähler: steigt bei jeder Änderung
    pub gen: u64,
    pub(crate) page_gen: HashMap<i64, u64>,
    items: HashMap<i64, (u64, Rc<Vec<Item>>)>,
    /// Trefferraster je Blatt zur Zeichenliste, aus der es gebaut ist (siehe `page_hits`)
    hit_grids: HashMap<i64, (Rc<Vec<Item>>, Rc<kxmodel::Grid>)>,
    /// Fangkandidaten je Blatt und Stand (siehe `draw::snap`)
    pub(crate) snap_cache: crate::draw::snap::SnapCache,
    /// Leitungsgeometrie je Blatt und Stand (Vorschau des Leitungswerkzeugs, Hover; siehe `draw::linetool`)
    pub(crate) geom_cache: crate::draw::linetool::GeomCache,
    pub(crate) hover_cache: crate::draw::linetool::HoverCache,
    /// Netzgraph eines Blatts je Stand (Verbindungsvorschläge, siehe `draw::autoconnect`)
    pub(crate) net_cache: std::cell::RefCell<Option<(i64, u64, Rc<msformat::session::nets::PageGraph>)>>,
    /// Anhaltspunkte der Auswahl je Blatt, Stand und Auswahl (siehe `draw::feedback`)
    pub(crate) grip_cache: crate::draw::feedback::GripCache,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// steigt bei Rückgängig, Wiederholen und Zurückrollen (der Nachlauf unterscheidet so Änderung und Navigation)
    pub(crate) navs: u64,
    /// Nachlauf nach Änderungen (`plant::follow`)
    pub(crate) follow: crate::plant::follow::FollowState,
    /// Ergebnis eines Nachlaufs nach einem Auftrag ohne Befehlsregister, bis die Oberfläche es holt
    pub(crate) followed: Option<crate::plant::follow::FollowOut>,
    /// Zähler für die Nummern der Rückgängig-Schritte (steigt nur)
    step_seq: u64,
    /// Zahl der neuen Schritte (`checkpoint`), anders als `step_seq` ohne Wiederholen: daran sieht `enforce`, ob eine
    /// Eingabe oder ein Befehl etwas geändert hat
    checkpoints: u64,
    /// was der letzte Rückgängig- oder Wiederholen-Schritt getan hat (`take_step_note`)
    step_note: String,
    /// Auswahl auf `sel_page` als feste Kennungen: sie bleibt gültig, wenn davor gelöscht oder eingefügt wird (E2.2).
    /// Plätze für die Schreibwege der Sitzung liefert `sel()`, setzen aus Plätzen `set_sel()`.
    pub selection: Vec<kxmodel::ElementId>,
    pub sel_page: i64,
    pub(crate) tool: ToolState,
    /// redo list set aside by `checkpoint`, handed back by `drop_checkpoint`
    saved_redo: Option<Vec<Step>>,
    /// ein Befehl der KI läuft (`run_command`): er arbeitet im offenen Vorschlag statt gesperrt zu sein
    pub(crate) ai_command: bool,
    /// the page the interface shows (page-wide commands act on it)
    pub(crate) view_page: i64,
    /// Sperren des Nutzers (`<Name>.schemagpt/sperren.json`)
    pub(crate) locks: msproject::locks::Locks,
    pub(crate) lock_cache: LockCache,
    pub(crate) message: String,
    /// Zwischenablage (Kopieren, Ausschneiden, Einfügen)
    pub(crate) clip: Option<crate::draw::clipboard::ClipState>,
    /// Verlauf der besuchten Verweise (Alt+←/→) und die Sprungbitte an die Oberfläche
    pub(crate) xnav: crate::draw::xlink::NavState,
    pub(crate) goto: Option<crate::draw::xlink::Goto>,
    /// Blatt, von dem aus ein Verweis mit mehreren Zielen gewählt wird
    pub(crate) xfrom: i64,
    /// letzter Pfeiltasten-Schritt: Stand, Blatt, Auswahl danach und Zeitpunkt (gehaltene Taste = ein Rückgängig-Schritt,
    /// aber nur innerhalb von `NUDGE_WINDOW`)
    pub(crate) nudged: Option<(u64, i64, Vec<kxmodel::ElementId>, Instant)>,
    pub book: SymbolBook,
    pub ai: crate::ai::AiRuntime,
    /// Anlagenmodell aus dem Sidecar (`<Name>.schemagpt.json`)
    pub kp: Option<msproject::kproject::KProject>,
    pub(crate) nav_cache: Option<(u64, Vec<crate::plant::project::NavInfo>)>,
    pub(crate) io_cache: Option<(u64, Vec<crate::plant::project::IoRow>)>,
    pub(crate) problems_cache: Option<(u64, Vec<crate::plant::project::Problem>)>,
    /// Stand, für den ein Arbeiter die drei Listen rechnet (`plant::project::ListsJob`)
    pub(crate) lists_sent: Option<u64>,
    /// Prüfen, Simulation und Revisionsansicht (Paket D)
    pub(crate) chk: crate::check::checks::CheckRt,
    /// Medientabelle des Rohr-Werkzeugs: wird nur neu gelesen, wenn sich `Medien.json` ändert (nicht bei jeder Mausbewegung)
    media_cache: std::cell::RefCell<Option<MediaCache>>,
    /// Zähler der echten Lesevorgänge der Medientabelle (Prüfhaken für Tests)
    media_loads: std::cell::Cell<u32>,
}

/// Gelesene Medientabelle samt dem Stand der Datei, aus dem sie stammt.
struct MediaCache {
    dir: PathBuf,
    stamp: Option<(std::time::SystemTime, u64)>,
    table: Rc<msproject::media::MediaTable>,
}

impl Workspace {
    pub fn open(path: &Path) -> Workspace {
        let mut w = Workspace::default();
        let t = Instant::now();
        match Session::open(path) {
            Ok(mut s) => {
                // Klemmenplan nach Leiste und Nummer; die Projektdatei kann die Reihenfolge von EWF wählen (`load_kproject`)
                s.terminal_order = msformat::session::listrows::TerminalOrder::Strip;
                let nums: Vec<i64> = s.page_list().iter().map(|(n, _)| *n).collect();
                for n in nums {
                    if let Err(e) = s.ensure_loaded(n) {
                        w.error = Some(format!("Blatt {n}: {e}"));
                    }
                }
                // Symbolbibliotheken: Zeichnungen mit Listen und Schaltschrank brauchen sie zum Darstellen
                w.book = SymbolBook::load(&library_paths());
                let libs: Vec<msformat::library::Library> = w.book.libraries().to_vec();
                s.symbol_lookup = Some(Box::new(move |id: &str| libs.iter().find_map(|l| l.find(id)).and_then(|p| msformat::library::SymbolFile::load(&p).ok())));
                w.session = Some(s);
                w.path = Some(path.to_path_buf());
                w.load_kproject(path);
                w.load_locks();
                crate::plant::structure::recent_add(path);
            }
            Err(e) => w.error = Some(format!("{}: {e}", path.display())),
        }
        w.open_ms = t.elapsed().as_secs_f64() * 1000.0;
        w.gen = 1;
        w
    }

    /// Medientabelle des Firmenordners `firma` (`None` = Standardordner), aus dem Zwischenspeicher, solange `Medien.json`
    /// unverändert ist (Änderungszeit und Grösse). Das Rohr-Werkzeug fragt sie bei jeder Mausbewegung.
    pub(crate) fn media_table(&self, firma: Option<&Path>) -> Rc<msproject::media::MediaTable> {
        let dir = firma.map(Path::to_path_buf).unwrap_or_else(crate::base::settings::media_dir);
        let stamp = std::fs::metadata(msproject::media::table_path(&dir)).ok().and_then(|m| m.modified().ok().map(|t| (t, m.len())));
        if let Some(c) = self.media_cache.borrow().as_ref() {
            if c.dir == dir && c.stamp == stamp {
                return c.table.clone();
            }
        }
        self.media_loads.set(self.media_loads.get() + 1);
        let table = Rc::new(msproject::media::MediaTable::load(&dir));
        *self.media_cache.borrow_mut() = Some(MediaCache { dir, stamp, table: table.clone() });
        table
    }

    /// Wie oft die Medientabelle seit dem Start wirklich von der Platte gelesen wurde (Prüfhaken für Tests).
    #[doc(hidden)]
    pub fn media_loads(&self) -> u32 {
        self.media_loads.get()
    }

    pub fn is_open(&self) -> bool {
        self.session.is_some()
    }

    pub fn info(&self) -> WorkspaceInfo {
        let pages = match &self.session {
            Some(s) => s
                .page_list()
                .into_iter()
                .map(|(num, title)| {
                    let doc = s.doc(num);
                    let paper = doc.map(|d| d.header().paper).unwrap_or([0.0, 0.0, 1680.0, 1188.0]);
                    let list = s.model(num).is_some_and(|m| !m.tables.is_empty());
                    let kind = if s.is_principle_sheet(num) {
                        "prinzip"
                    } else if list {
                        "liste"
                    } else {
                        "elektro"
                    };
                    let columns = s.columns(num).map(|c| [c.0, c.1, c.2 as f64]);
                    PageInfo { num, title, paper, gen: self.page_gen.get(&num).copied().unwrap_or(0), kind, columns }
                })
                .collect(),
            None => vec![],
        };
        WorkspaceInfo {
            path: self.path.as_ref().map(|p| p.display().to_string()),
            pages,
            gen: self.gen,
            open_ms: self.open_ms,
            error: self.error.clone(),
            dirty: self.session.as_ref().map(|s| s.is_dirty()).unwrap_or(false),
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            flags: self.flags(),
        }
    }

    // ---------------------------------------------------------------- Zeichenliste

    pub fn page_items(&mut self, num: i64) -> Rc<Vec<Item>> {
        let pg = self.page_gen.get(&num).copied().unwrap_or(0);
        if let Some((g, it)) = self.items.get(&num) {
            if *g == pg {
                return it.clone();
            }
        }
        let built = match &self.session {
            Some(s) => match s.doc(num) {
                Some(d) => {
                    let lists = s.model(num).is_some_and(|m| !m.tables.is_empty());
                    match s.project() {
                        Some(p) if lists => {
                            // Artikeldaten (Bilder und Masse der Schaltschrank-Ansicht) und Symbolbibliotheken (Gehäuse, Geräte)
                            let arts: std::sync::Arc<Vec<Article>> = crate::docs::articles::articles_data(&Default::default());
                            let lookup = |id: &str| s.symbol_lookup.as_ref().and_then(|f| f(id));
                            doc_items_with(d, &s.logos(), &msformat::lists::ProjectLists::new(p, &arts).with_symbols(&lookup))
                        }
                        _ => doc_items(d, &s.logos()),
                    }
                }
                None => vec![],
            },
            None => vec![],
        };
        let it = Rc::new(built);
        self.items.insert(num, (pg, it.clone()));
        it
    }

    /// Zeichenliste und ihr Trefferraster (`geometry::item_grid`), einmal je Zeichenliste gebaut: Treffer und Nähe
    /// suchen in Eimern statt in allen Grundelementen des Blatts.
    pub(crate) fn page_hits(&mut self, num: i64) -> (Rc<Vec<Item>>, Rc<kxmodel::Grid>) {
        let items = self.page_items(num);
        if let Some((built, grid)) = self.hit_grids.get(&num) {
            if Rc::ptr_eq(built, &items) {
                return (items, grid.clone());
            }
        }
        let grid = Rc::new(crate::base::geometry::item_grid(&items));
        self.hit_grids.insert(num, (items.clone(), grid.clone()));
        (items, grid)
    }

    pub fn page_bytes(&mut self, num: i64) -> (Vec<u8>, u64) {
        let t = Instant::now();
        let items = self.page_items(num);
        let header = self.session.as_ref().and_then(|s| s.doc(num)).map(|d| d.header()).unwrap_or_default();
        // leere Felder der SPS-Symbole: graue Hinweise, nur am Bildschirm (nicht in page_items, also nicht im PDF)
        let hints = crate::plant::plcdraw::hints(self, num);
        let bytes = if hints.is_empty() {
            crate::draw::wire::encode_page(&header, &items)
        } else {
            let mut all = items.as_ref().clone();
            all.extend(hints);
            crate::draw::wire::encode_page(&header, &all)
        };
        (bytes, t.elapsed().as_micros() as u64)
    }

    // ---------------------------------------------------------------- Änderungen

    fn new_step(&mut self, snap: Snapshot) -> Step {
        self.step_seq += 1;
        Step { id: self.step_seq, parts: vec![Part::Open(snap)], side: None }
    }

    /// Der oberste Schritt ist fertig, sein Stand danach ist `end`: den offenen Teil zur Änderung verdichten.
    fn close_top(&mut self, end: &Snapshot) {
        if let Some(step) = self.undo.last_mut() {
            if let Some(part) = step.parts.last_mut() {
                if let Part::Open(base) = part {
                    *part = Part::Closed(Delta::between(base, end));
                }
            }
        }
    }

    /// Den offenen Teil des Schritts mit dem jetzigen Stand schliessen.
    fn close_step(&self, step: &mut Step) {
        let Some(s) = self.session.as_ref() else { return };
        if let Some(part) = step.parts.last_mut() {
            if let Part::Open(base) = part {
                *part = Part::Closed(Delta::between(base, &s.snapshot()));
            }
        }
    }

    /// Nimmt die Schritte zurück, neueste zuerst: die Sitzung ist danach im Stand vor dem ältesten.
    fn unwind(&mut self, steps: Vec<Step>) {
        let Some(s) = self.session.as_mut() else { return };
        for step in steps {
            for part in step.parts.into_iter().rev() {
                match part {
                    Part::Open(snap) => s.restore(snap),
                    Part::Closed(d) => {
                        d.revert(s);
                    }
                }
            }
        }
    }

    /// Ein Rückgängig-Schritt vor einer Änderung. Löscht die Wiederholen-Liste.
    pub fn checkpoint(&mut self) {
        if let Some(snap) = self.session.as_ref().map(|s| s.snapshot()) {
            self.checkpoints += 1;
            self.close_top(&snap);
            let step = self.new_step(snap);
            self.undo.push(step);
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
            // keep the redo list until the step is really made (drop_checkpoint hands it back)
            self.saved_redo = Some(std::mem::take(&mut self.redo));
        }
    }

    /// Der übernommene Vorschlag der KI als ein Rückgängig-Schritt: ihre Änderungen, wie sie geschahen (Etappe E2.3c-3).
    /// Was das Übernehmen danach noch nachführt (Kennzeichen nach Pfad), gehört zum selben Schritt.
    pub(crate) fn push_done(&mut self, done: Vec<Delta>) {
        let Some(snap) = self.session.as_ref().map(|s| s.snapshot()) else { return };
        self.close_top(&snap);
        self.step_seq += 1;
        let mut parts: Vec<Part> = done.into_iter().map(Part::Closed).collect();
        parts.push(Part::Open(snap));
        self.undo.push(Step { id: self.step_seq, parts, side: None });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Vor einem Werkzeug der KI (Etappe E2.3c-3): Der laufende Schritt des Nutzers endet hier, damit die Änderung der KI
    /// nicht hineinfällt (Rückgängig nimmt sonst ihre mit). Liefert den Schritt, der danach weiterläuft.
    pub(crate) fn pause_step(&mut self) -> Option<u64> {
        let snap = self.session.as_ref()?.snapshot();
        let top = self.undo.last()?;
        if !matches!(top.parts.last(), Some(Part::Open(_))) {
            return None;
        }
        let id = top.id;
        self.close_top(&snap);
        Some(id)
    }

    /// Nach dem Werkzeug der KI: der Schritt des Nutzers läuft ab dem jetzigen Stand weiter (ein weiterer Teil).
    pub(crate) fn resume_step(&mut self, paused: Option<u64>) {
        let Some(id) = paused else { return };
        let Some(snap) = self.session.as_ref().map(|s| s.snapshot()) else { return };
        if let Some(step) = self.undo.last_mut().filter(|s| s.id == id) {
            step.parts.push(Part::Open(snap));
        }
    }

    fn capture_side(&self) -> Side {
        Side {
            locks: self.locks.clone(),
            sheet_kinds: self.kp.as_ref().map(|k| k.sheet_kinds.clone()).unwrap_or_default(),
            anlagen: self.kp.as_ref().map(|k| k.anlagen.clone()).unwrap_or_default(),
            tag_profile: self.kp.as_ref().map(|k| k.tag_profile.clone()).unwrap_or_default(),
            profile_id: self.session.as_ref().map(|s| s.tag_profile.id().to_string()),
            table_pages: self.kp.as_ref().map(|k| k.table_pages.clone()).unwrap_or_default(),
            princ_labels: self.kp.as_ref().map(|k| k.plant.princ_labels.clone()).unwrap_or_default(),
            dp_marks: self.kp.as_ref().map(|k| k.plant.dp_marks.clone()).unwrap_or_default(),
            elec_refs: self.kp.as_ref().map(|k| k.plant.elec_refs.clone()).unwrap_or_default(),
            tag_rule: self.kp.as_ref().map(|k| k.tag_rule.clone()).unwrap_or_default(),
            tag_pattern: self.kp.as_ref().map(|k| k.tag_pattern.clone()).unwrap_or_default(),
            tag_opts: self.kp.as_ref().map(|k| (k.tag_reorder, k.tag_split_strips, k.tag_cables_serial)).unwrap_or_default(),
            fixed_tags: self.kp.as_ref().map(|k| k.fixed_tags.clone()).unwrap_or_default(),
            plc: self.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default(),
        }
    }

    /// Der letzte Schritt (nach `checkpoint`) ändert auch Sperren, Blattarten, Anlagenbezeichnungen, Listenblätter oder Prinzip-Beschriftungen: den Stand davon
    /// beim Schritt merken, damit Rückgängig und Wiederholen sie mitnehmen. Vor der ersten Änderung dieser Teile aufrufen.
    pub(crate) fn mark_side(&mut self) {
        let side = self.capture_side();
        if let Some(step) = self.undo.last_mut() {
            if step.side.is_none() {
                step.side = Some(side);
            }
        }
    }

    /// Sidecar-Teile eines Schritts wiederherstellen und die Dateien neu schreiben. Fehler kommen in die Meldung.
    fn restore_side(&mut self, side: Side) {
        self.locks = side.locks;
        *self.lock_cache.borrow_mut() = None;
        self.tool.locked_click = None;
        if let Some(kp) = self.kp.as_mut() {
            kp.sheet_kinds = side.sheet_kinds;
            kp.anlagen = side.anlagen;
            kp.tag_profile = side.tag_profile;
            kp.table_pages = side.table_pages;
            kp.plant.princ_labels = side.princ_labels;
            kp.plant.dp_marks = side.dp_marks;
            kp.plant.elec_refs = side.elec_refs;
            kp.tag_rule = side.tag_rule;
            kp.tag_pattern = side.tag_pattern;
            (kp.tag_reorder, kp.tag_split_strips, kp.tag_cables_serial) = side.tag_opts;
            kp.fixed_tags = side.fixed_tags;
            kp.plc = side.plc;
            self.nav_cache = None;
            self.io_cache = None;
            self.problems_cache = None;
            if let Some(s) = self.session.as_mut() {
                msproject::sheetkind::apply(kp, s);
            }
        }
        if let (Some(id), Some(s)) = (side.profile_id.as_deref(), self.session.as_mut()) {
            s.tag_profile = msformat::session::designation::Profile::from_id(id);
        }
        let mut errs: Vec<String> = Vec::new();
        if let Err(e) = self.save_locks() {
            errs.push(format!("Sperren konnten nicht gespeichert werden: {e}"));
        }
        if let Err(e) = crate::docs::projdata::sidecar_save(self) {
            errs.push(e);
        }
        if !errs.is_empty() {
            self.message = errs.join(" ");
        }
    }

    /// Ein Vorschlag der KI ist offen. Er liegt neben der Arbeit des Nutzers: Zeichnen und Rückgängig gehen weiter,
    /// Speichern und Befehle für das ganze Projekt warten, bis er übernommen oder verworfen ist (`commands::exec_core`).
    pub fn proposal_open(&self) -> bool {
        self.ai.proposal.is_some()
    }

    /// Den letzten Schritt in den davor falten: ein Befehl, der einen anderen Befehl mit eigenem Schritt aufruft, bleibt
    /// ein Rückgängig-Schritt (der ältere Schnappschuss gilt).
    pub(crate) fn fold_last_step(&mut self) {
        if self.undo.len() < 2 {
            return;
        }
        let last = self.undo.pop().expect("Länge geprüft");
        if let Some(prev) = self.undo.last_mut() {
            prev.parts.extend(last.parts);
            if prev.side.is_none() {
                prev.side = last.side;
            }
        }
    }

    /// Der letzte Schritt war doch keine Änderung: Schnappschuss wieder wegnehmen.
    pub fn drop_checkpoint(&mut self) {
        self.undo.pop();
        if let Some(r) = self.saved_redo.take() {
            self.redo = r;
        }
    }

    /// Blatt `num` hat sich geändert: Zeichenliste neu bauen, Zähler steigt.
    pub fn touch(&mut self, num: i64) {
        self.gen += 1;
        self.page_gen.insert(num, self.gen);
    }

    /// Der letzte Schritt ist fehlgeschlagen: Zustand vom Schnappschuss wiederherstellen, ohne Wiederholen-Eintrag.
    pub(crate) fn rollback(&mut self) {
        if self.session.is_none() {
            return;
        }
        let Some(mut step) = self.undo.pop() else { return };
        self.navs += 1;
        let side = step.side.take();
        self.unwind(vec![step]);
        if let Some(side) = side {
            self.restore_side(side);
        }
        if let Some(r) = self.saved_redo.take() {
            self.redo = r;
        }
        self.touch_all();
    }

    /// Den letzten Pfeiltasten-Schritt um `by` älter machen (Prüfhaken für Tests, ohne zu warten).
    pub fn age_nudge(&mut self, by: std::time::Duration) {
        if let Some(n) = self.nudged.as_mut() {
            n.3 = n.3.checked_sub(by).unwrap_or(n.3);
        }
    }

    /// Befehl der KI (Z1): die Schritte, die er seit `mark` angelegt hat, gehen im offenen Vorschlag auf (dessen Schnappschuss
    /// deckt sie ab). Hat einer davon Projektdaten neben dem Schema geändert (Sperren, Blattarten …), deckt das der Vorschlag
    /// beim Verwerfen nicht: dann wird alles seit `mark` zurückgenommen und `false` geliefert.
    pub(crate) fn fold_steps_since(&mut self, mark: u64) -> bool {
        let mut popped: Vec<Step> = Vec::new();
        while self.undo.last().map(|s| s.id > mark).unwrap_or(false) {
            popped.extend(self.undo.pop());
        }
        self.saved_redo = None;
        if !popped.iter().any(|s| s.side.is_some()) {
            return true;
        }
        // der früheste gemerkte Stand der Projektdaten (der älteste Schritt ist zuletzt herausgenommen)
        let side = popped.iter_mut().rev().find_map(|s| s.side.take());
        // neueste zuerst zurücknehmen: danach gilt der Stand vor dem Befehl
        self.unwind(popped);
        if let Some(side) = side {
            self.restore_side(side);
        }
        self.touch_all();
        false
    }

    /// Marke für `recover_after_panic`: Nummer des obersten Rückgängig-Schritts vor einem Auftrag.
    pub fn step_mark(&self) -> u64 {
        self.undo.last().map(|s| s.id).unwrap_or(0)
    }

    /// Nach einer Panik mitten in einem Auftrag: Schritte, die der Auftrag seit `mark` angelegt hat, werden zurückgenommen
    /// (die Session geht auf den Stand davor, die Wiederholen-Liste kommt zurück), alle Blätter werden neu gezeichnet.
    /// Liefert `true`, wenn etwas zurückgenommen wurde.
    pub fn recover_after_panic(&mut self, mark: u64) -> bool {
        let rolled = self.take_back_since(mark);
        self.selection.clear();
        self.nav_cache = None;
        self.io_cache = None;
        self.problems_cache = None;
        rolled
    }

    /// Nimmt die Schritte zurück, die nach der Nummer `mark` angelegt wurden: die Session geht auf den Stand davor, die
    /// Wiederholen-Liste kommt zurück, alle Blätter werden neu gezeichnet. `true`, wenn es solche Schritte gab.
    fn take_back_since(&mut self, mark: u64) -> bool {
        // neueste zuerst; der älteste hat den Stand davor
        let mut popped: Vec<Step> = Vec::new();
        while self.undo.last().map(|s| s.id > mark).unwrap_or(false) {
            popped.extend(self.undo.pop());
        }
        let rolled = !popped.is_empty();
        let side = popped.last_mut().and_then(|s| s.side.take());
        self.unwind(popped);
        if let Some(side) = side {
            self.restore_side(side);
        }
        if let Some(r) = self.saved_redo.take() {
            if self.redo.is_empty() {
                self.redo = r;
            }
        }
        self.touch_all();
        rolled
    }

    /// Stand vor einer Eingabe oder einem Befehl, für [`Workspace::enforce`]. Kostet kaum etwas (Zeiger auf die Blätter).
    pub(crate) fn rule_guard(&self) -> Guard {
        Guard { seq: self.step_seq, made: self.checkpoints, before: self.session.as_ref().map(|s| s.before()) }
    }

    /// Regeln an einer Stelle (Etappe E2.3c-2): Hat die Eingabe oder der Befehl seit `g` einen Schritt angelegt, prüft
    /// `msproject::rules` den neuen Stand. Bei einem Verstoss geht alles seit `g` zurück; die Fachmeldung kommt zurück.
    /// Rückgängig und Wiederholen legen keinen Schritt an: sie stellen Stände her, die schon geprüft waren.
    pub(crate) fn enforce(&mut self, g: Guard) -> Option<String> {
        if self.checkpoints == g.made {
            return None;
        }
        let before = g.before?;
        let refusal = msproject::rules::check(self.session.as_ref()?, &before, &self.locks).err()?;
        if !self.take_back_since(g.seq) {
            // der Schritt ist schon wieder weg, die Änderung nicht: nur die Blätter zurück
            if let Some(s) = self.session.as_mut() {
                before.restore_pages(s);
            }
            self.touch_all();
        }
        Some(refusal.text)
    }

    /// Führt `f` aus und fängt eine Panik ab: statt abzustürzen kommt eine Meldung, der halbfertige Schritt wird
    /// zurückgenommen (`recover_after_panic`).
    pub fn run_guarded<R>(&mut self, f: impl FnOnce(&mut Workspace) -> R) -> Result<R, String> {
        let mark = self.step_mark();
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut *self))) {
            Ok(r) => Ok(r),
            Err(p) => {
                let what = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
                let rolled = self.recover_after_panic(mark);
                Err(format!(
                    "Interner Fehler im Kern{}. {}",
                    if what.is_empty() { String::new() } else { format!(": {what}") },
                    if rolled { "Der angefangene Schritt wurde zurückgenommen." } else { "Das Schema wurde nicht verändert, soweit erkennbar." }
                ))
            }
        }
    }

    /// Gibt es einen Rückgängig-Schritt?
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub(crate) fn touch_all(&mut self) {
        self.gen += 1;
        let nums: Vec<i64> = self.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default();
        for n in nums {
            self.page_gen.insert(n, self.gen);
        }
    }

    pub fn undo(&mut self) -> bool {
        if self.session.is_none() {
            return false;
        }
        let Some(mut step) = self.undo.pop() else { return false };
        self.navs += 1;
        let cur_side = step.side.as_ref().map(|_| self.capture_side());
        // der Schritt ist fertig: seine Änderung zurücknehmen, sie wandert in die Wiederholen-Liste
        self.close_step(&mut step);
        let s = self.session.as_mut().expect("Schema offen: undo prüft session weiter oben");
        for part in step.parts.iter().rev() {
            if let Part::Closed(d) = part {
                d.revert(s);
            }
        }
        self.step_note = step_note(&step.parts);
        let side = std::mem::replace(&mut step.side, cur_side);
        self.redo.push(step);
        if let Some(side) = side {
            self.restore_side(side);
        }
        self.selection.clear();
        self.touch_all();
        true
    }

    /// Was der letzte Rückgängig- oder Wiederholen-Schritt getan hat, kurz („Gerät -K1 verschoben“); leer, wenn es
    /// nichts am Schema war (nur Projektdaten).
    pub fn take_step_note(&mut self) -> String {
        std::mem::take(&mut self.step_note)
    }

    /// Wie `undo`, aber der Schritt kommt nicht in die Wiederholen-Liste (er war nie gewollt: der Punkt eines Doppelklicks).
    pub(crate) fn undo_discard(&mut self) -> bool {
        let done = self.undo();
        if done {
            self.redo.pop();
        }
        done
    }

    pub fn redo(&mut self) -> bool {
        if self.session.is_none() {
            return false;
        }
        let Some(mut step) = self.redo.pop() else { return false };
        self.navs += 1;
        let cur_side = step.side.as_ref().map(|_| self.capture_side());
        // der Schritt davor ist fertig (sein Ende ist der jetzige Stand)
        if let Some(snap) = self.session.as_ref().map(|s| s.snapshot()) {
            self.close_top(&snap);
        }
        let s = self.session.as_mut().expect("Schema offen: redo prüft session weiter oben");
        for part in step.parts.iter() {
            if let Part::Closed(d) = part {
                d.apply(s);
            }
        }
        self.step_note = step_note(&step.parts);
        let side = std::mem::replace(&mut step.side, cur_side);
        self.step_seq += 1;
        step.id = self.step_seq;
        self.undo.push(step);
        if let Some(side) = side {
            self.restore_side(side);
        }
        self.selection.clear();
        self.touch_all();
        true
    }

    /// Speichert. Liefert den Pfad der Sicherungskopie des Originals, wenn eine angelegt wurde.
    pub fn save(&mut self) -> Result<Option<PathBuf>, String> {
        let Some(s) = self.session.as_mut() else { return Err("Kein Schema geöffnet".into()) };
        let r = s.save().map_err(|e| e.to_string())?;
        // SPS-Daten nennen Symbole bei ihrer Nummer: nach dem Neunummerieren nachführen
        crate::plant::plcdraw::follow_renumbering(self);
        self.gen += 1;
        Ok(r)
    }

    /// Speichern unter: Kopie des Schemas samt Anlagenmodell und Sperren unter `target` (ein `.ewf`-Ordner, darf nicht
    /// existieren); danach ist die Kopie das offene Schema, das Original bleibt unverändert.
    pub fn save_as(&mut self, target: &Path) -> Result<PathBuf, String> {
        let mut target = target.to_path_buf();
        if self.session.as_ref().map(|s| matches!(s.container, msformat::session::Container::Project(_))).unwrap_or(false) && target.extension().map(|e| !e.eq_ignore_ascii_case("ewf")).unwrap_or(true)
        {
            let mut n = target.as_os_str().to_owned();
            n.push(".ewf");
            target = PathBuf::from(n);
        }
        let old = self.session.as_ref().and_then(msproject::kproject::schema_path).ok_or("Kein Schema geöffnet")?;
        let s = self.session.as_mut().expect("Schema offen: schema_path weiter oben gelesen");
        s.save_as(&target).map_err(|e| e.to_string())?;
        crate::plant::plcdraw::follow_renumbering(self);
        // Ab hier ist die Kopie das offene Schema: Pfad, Anlagenmodell und Sperren zeigen zuerst darauf (was im Speicher
        // steht, ist massgebend); Fehler bei den Zusatzdaten werden zur Warnung, nicht zum Misserfolg.
        let old_key = self.path.as_ref().map(|p| p.to_string_lossy().to_string());
        self.path = Some(target.clone());
        self.lock_cache.replace(None);
        let mut warn: Vec<String> = Vec::new();
        // Projekt-Agenten (und ihre Sitzungen) ziehen mit dem Schema um
        if let Some(old_key) = old_key {
            if let Err(e) = self.agents_follow_project(&old_key, &target.to_string_lossy()) {
                warn.push(e);
            }
        }
        // `<Name>.schemagpt.json` und `<Name>.schemagpt/` teilen sich gleichnamige `.ewd` und `.ewf`: gibt es am Ziel schon
        // die andere Art, bleibt deren Bestand unberührt
        let shared = {
            let other = match target.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
                Some("ewf") => Some("ewd"),
                Some("ewd") => Some("ewf"),
                _ => None,
            };
            other.map(|o| target.with_extension(o).exists()).unwrap_or(false)
        };
        let (so, sn) = (msproject::kproject::sidecar_path(&old), msproject::kproject::sidecar_path(&target));
        let (od, nd) = (msproject::locks::locks_path(&old).parent().map(|p| p.to_path_buf()), msproject::locks::locks_path(&target).parent().map(|p| p.to_path_buf()));
        if shared {
            warn.push("Neben dem Ziel liegt ein gleichnamiges Schema der anderen Art (.ewd/.ewf): dessen Projektdatei und Sperren bleiben unverändert, die Kopie hat keine eigenen.".to_string());
        } else {
            let _ = std::fs::remove_file(&sn);
            if so.is_file() {
                if let Err(e) = std::fs::copy(&so, &sn) {
                    warn.push(format!("Anlagenmodell konnte nicht kopiert werden: {e}"));
                }
            }
            // der Ordner `<Name>.schemagpt/` (Sperren, Projektordner, …) gehört dazu; Altlasten am Ziel verschwinden
            if let (Some(od), Some(nd)) = (od, nd) {
                let _ = std::fs::remove_dir_all(&nd);
                if od.is_dir() {
                    if let Err(e) = msformat::session::copy_dir(&od, &nd) {
                        warn.push(format!("Zusatzdaten konnten nicht kopiert werden: {e}"));
                    }
                }
            }
            // Anlagenmodell und Sperren aus dem Speicher dazuschreiben (falls das Kopieren fehlschlug)
            if self.kp.is_some() {
                if let Err(e) = crate::docs::projdata::sidecar_save(self) {
                    warn.push(e);
                }
            }
            if let Err(e) = self.save_locks() {
                warn.push(format!("Sperren konnten nicht gespeichert werden: {e}"));
            }
        }
        crate::plant::structure::recent_add(&target);
        self.touch_all();
        if !warn.is_empty() {
            self.message = format!("Gespeichert, aber: {}", warn.join(" "));
        }
        Ok(target)
    }

    /// Grund, warum jetzt kein anderes Schema geöffnet werden darf: ein Vorschlag der KI ist offen oder eine KI-Anfrage läuft.
    /// Gilt auch, wenn der Nutzer Ungespeichertes verwerfen will.
    pub fn switch_blocker(&self) -> Option<String> {
        if self.proposal_open() {
            Some("Ein Vorschlag der KI ist noch offen: erst übernehmen oder verwerfen, dann das andere Schema öffnen.".into())
        } else if self.ai_busy() || self.ai.sessions.iter().any(|s| matches!(s.status, crate::ai::agents::Status::Running | crate::ai::agents::Status::Waiting)) {
            Some("Eine KI-Anfrage läuft noch: erst abwarten oder anhalten, dann das andere Schema öffnen.".into())
        } else {
            None
        }
    }

    /// Dieses Dokument durch `new` ersetzen (anderes Schema geöffnet): die Zwischenablage und der Stand der KI (Agenten,
    /// Einstellungen, ruhende Sitzungen) bleiben erhalten, alles, was am alten Schema hing, nicht.
    pub fn replace_with(&mut self, mut new: Workspace) {
        new.clip = self.clip.take();
        let mut ai = std::mem::take(&mut self.ai);
        ai.changed_pages.clear();
        ai.proposal = None;
        ai.bump();
        new.ai = ai;
        *self = new;
    }

    /// Das Blatt, das die Oberfläche gerade zeigt: Befehle ohne Auswahl wirken auf dieses Blatt.
    pub fn set_view_page(&mut self, num: i64) {
        self.view_page = num;
        if self.selection.is_empty() && self.session.as_ref().and_then(|s| s.doc(num)).is_some() {
            self.sel_page = num;
        }
    }

    /// Objekt darf gewählt werden: Formular (Rahmen, Schriftfeld) ist gesperrt.
    pub fn selectable(&self, page: i64) -> impl Fn(kxmodel::ElementId) -> bool + '_ {
        let m = self.session.as_ref().and_then(|s| s.model(page));
        let locked = self.locked_set(page);
        move |o| m.as_ref().is_some_and(|m| m.has(o) && !m.is_form(o)) && !locked.contains(&o)
    }

    /// Zustand fürs Menüband: Ungespeichertes, Rückgängig und Wiederholen möglich.
    pub fn flags(&self) -> Flags {
        Flags {
            dirty: self.session.as_ref().map(|s| s.is_dirty()).unwrap_or(false),
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            grid_snap: self.grid_snap(),
            track: self.track(),
            show_grid: self.show_grid(),
            line_mode: match self.line_mode() {
                msproject::linemode::LineMode::Ortho => "90",
                msproject::linemode::LineMode::Auto => "auto",
                msproject::linemode::LineMode::Deg45 => "45",
                msproject::linemode::LineMode::Free => "frei",
            },
            tool: self.tool(),
            sel_units: self.sel_units(),
            tag_rule: self.tag_rule_on(),
            tag_pattern: self.tag_pattern(),
        }
    }

    /// Plätze der Auswahl in der Objektliste von `sel_page`, in Auswahlreihenfolge; was es nicht mehr gibt, fällt weg.
    /// Nur für Tests, die Objekte über die Objektliste finden; Fachlogik nimmt `sel_ids` (Sperrklinke `raw_access.rs`).
    #[doc(hidden)]
    pub fn sel(&self) -> Vec<usize> {
        use msformat::model::Slot;
        let Some(m) = self.session.as_ref().and_then(|s| s.model(self.sel_page)) else { return Vec::new() };
        self.selection.iter().filter(|id| m.has(**id)).map(|id| id.slot_in(&m)).collect()
    }

    /// Auswahl auf `sel_page` aus Plätzen der Objektliste setzen (zuerst `sel_page`, dann dies). Nur für Tests.
    #[doc(hidden)]
    pub fn set_sel(&mut self, slots: impl IntoIterator<Item = usize>) {
        use msformat::model::Slot;
        let Some(m) = self.session.as_ref().and_then(|s| s.model(self.sel_page)) else {
            self.selection.clear();
            return;
        };
        self.selection = slots.into_iter().filter(|i| m.at_pos(*i).is_some()).map(|i| i.eid(&m)).collect();
    }

    /// Auswahl auf Blatt `page` aus Plätzen setzen. Nur für Tests; Fachlogik nimmt `select_ids`.
    #[doc(hidden)]
    pub fn select(&mut self, page: i64, slots: impl IntoIterator<Item = usize>) {
        self.sel_page = page;
        self.set_sel(slots);
    }

    /// Kennungen der Auswahl, die es auf `sel_page` noch gibt (in der Reihenfolge der Auswahl).
    pub fn sel_ids(&self) -> Vec<kxmodel::ElementId> {
        let Some(m) = self.session.as_ref().and_then(|s| s.model(self.sel_page)) else { return Vec::new() };
        self.selection.iter().copied().filter(|id| m.has(*id)).collect()
    }

    /// Auswahl auf Blatt `page` aus Kennungen setzen; was es dort nicht gibt, fällt weg.
    pub fn select_ids(&mut self, page: i64, ids: impl IntoIterator<Item = kxmodel::ElementId>) {
        self.sel_page = page;
        let m = self.session.as_ref().and_then(|s| s.model(page));
        let mut seen = std::collections::HashSet::new();
        self.selection = ids.into_iter().filter(|id| m.as_ref().is_some_and(|m| m.has(*id)) && seen.insert(*id)).collect();
    }

    /// Kennung des Objekts an Platz `slot` (Tests, die Objekte über die Objektliste finden).
    #[cfg(test)]
    pub(crate) fn id_at(&self, page: i64, slot: usize) -> kxmodel::ElementId {
        self.session.as_ref().and_then(|s| s.model(page)).and_then(|m| m.at_pos(slot)).expect("Objekt auf dem Blatt")
    }

    pub(crate) fn sel_units(&self) -> usize {
        let Some(m) = self.session.as_ref().and_then(|s| s.model(self.sel_page)) else { return self.selection.len() };
        let mut keys = std::collections::BTreeSet::new();
        for i in self.sel_ids() {
            keys.insert(m.group_of(i).map(|g| g.id).unwrap_or(i));
        }
        keys.len()
    }

    /// Zeichenliste eines Symbols (Vorschau und Schattenbild) im Binärformat; Papier = Rahmen des Symbols.
    pub fn symbol_bytes(&mut self, id: &str) -> Option<Vec<u8>> {
        let (items, frame) = self.book.items(id)?;
        let h = msformat::doc::PageHeader { paper: frame, ..Default::default() };
        Some(crate::draw::wire::encode_page(&h, &items))
    }

    /// Wie `symbol_bytes`, gedreht (Viertel, 0 bis 3) und auf Wunsch gespiegelt: das Schattenbild des Symbol-Werkzeugs.
    pub fn symbol_bytes_rot(&mut self, id: &str, rot: u8, mirror: bool) -> Option<Vec<u8>> {
        let (items, frame) = self.book.items_ops(id, &msformat::session::ops_of(rot, mirror))?;
        let h = msformat::doc::PageHeader { paper: frame, ..Default::default() };
        Some(crate::draw::wire::encode_page(&h, &items))
    }

    pub fn set_message(&mut self, m: impl Into<String>) {
        self.message = m.into();
    }

    pub fn take_message(&mut self) -> String {
        std::mem::take(&mut self.message)
    }
}
