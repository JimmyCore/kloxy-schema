//! The kloxy twin of an EWF project: `<Name>.kxs` beside `<Name>.ewf`. A record in the twin, [`EwfLink`], says which EWF
//! project it belongs to, what every EWF file was at the last sync and which element is which in the two stores.
//! [`open_twin`] makes the twin when there is none and finds out whether the EWF project changed since; [`write_back`]
//! syncs the twin into the EWF project and saves it as EWF saves.

use super::loss::LossList;
use super::plant::{self, Ids};
use super::wide::{logo_into, sidecar_for, with_plc, Wide, WidePrints};
use kxewf::session::{Session, SymbolLookupFn};
use kxkxp::io;
use kxkxp::store::Project;
use kxmodel::edit::{Book, EditError, FormDef, SymbolDef};
use kxmodel::{DeviceId, PlacementId};
use kxsdk::api::sync::{fingerprints, rematch, sync, IdMap, Options, Refusal, Report, Scope};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The file of the link in the folder of the twin.
pub const LINK_FILE: &str = "ewf-link.json";

const LINK_FORMAT: &str = "kloxy-ewf-link";
const LINK_VERSION: u32 = 2;

/// What ties a twin to its EWF project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EwfLink {
    pub format: String,
    pub version: u32,
    /// the EWF project, relative to the folder the twin lies in
    pub ewf: String,
    /// every EWF file (name relative to the project, `main.ewm`, `0102.ewd` …) as it was at the last sync
    pub hashes: BTreeMap<String, String>,
    /// every sheet file of the twin (`sheets/102.jsonl`) as it was at the last sync; a link of the first version has none
    #[serde(default)]
    pub twin_hashes: BTreeMap<String, String>,
    /// what every sheet of the EWF project read like at the last sync, by sheet number (`kxsdk::api::sync::fingerprints`): a
    /// page that EWF only rewrote reads the same and counts as unchanged
    #[serde(default)]
    pub ewf_prints: BTreeMap<i64, String>,
    /// what the elements of the twin (source) and of the EWF project (target) were at the last sync, in pairs; the ids of
    /// EWF follow the place in the file, so the pairs are made again by what the elements are before they are used
    pub ids: IdMap,
    /// the EWF project was copied before the first write; later writes make no copy
    #[serde(default)]
    pub backed_up: bool,
    /// the twin keeps the plant model (`plant.json`) and writes it into the sidecar of the EWF project; a twin made
    /// before that takes the model from the sidecar when it is opened
    #[serde(default)]
    pub plant: bool,
    /// the attributes and the logo as both stores held them at the last sync
    #[serde(default)]
    pub wide: WidePrints,
    /// what the register, the book and the rest of the project file of the twin were at the last sync, record by
    /// record ([`record_prints`]); a link without them syncs every sheet the next time
    #[serde(default)]
    pub twin_records: BTreeMap<String, String>,
}

/// Where the twin of the EWF project at `ewf` lies.
pub fn twin_path(ewf: &Path) -> PathBuf {
    ewf.with_extension("kxs")
}

/// A short hash of bytes (FNV-1a with the length), enough to tell that a file changed.
pub(super) fn hash(bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
    format!("{}-{h:016x}", bytes.len())
}

/// The name the file of the locks has among the hashes of an EWF project.
const LOCKS_FILE: &str = "sperren.json";
/// The name the project file beside an EWF project has among the hashes.
const SIDECAR_FILE: &str = "projekt.json";

/// The hash of the main file and of every page file of the EWF project at `ewf`, by file name, and of the file of its
/// locks beside it when there is one.
pub fn hash_files(ewf: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    if ewf.is_file() {
        // a sheet file of its own
        let bytes = std::fs::read(ewf).map_err(|e| format!("{}: {e}", ewf.display()))?;
        out.insert(ewf.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), hash(&bytes));
    } else {
        let rd = std::fs::read_dir(ewf).map_err(|e| format!("{}: {e}", ewf.display()))?;
        for entry in rd {
            let e = entry.map_err(|e| format!("{}: {e}", ewf.display()))?;
            let name = e.file_name().to_string_lossy().to_string();
            let ext = e.path().extension().map(|x| x.to_string_lossy().to_ascii_lowercase());
            if matches!(ext.as_deref(), Some("ewm" | "ewd")) {
                let bytes = std::fs::read(e.path()).map_err(|err| format!("{}: {err}", e.path().display()))?;
                out.insert(name, hash(&bytes));
            }
        }
    }
    for (name, path) in [(LOCKS_FILE, kxsdk::api::editing::locks::locks_path(ewf)), (SIDECAR_FILE, kxsdk::api::project::sidecar::sidecar_path(ewf))] {
        match std::fs::read(&path) {
            Ok(bytes) => {
                out.insert(name.into(), hash(&bytes));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Ok(out)
}

/// The hash of every sheet file of the twin in folder `kxs`, by name relative to it.
pub fn hash_twin(kxs: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(rd) = std::fs::read_dir(kxs.join(kxkxp::io::SHEETS)) else { return out };
    for e in rd.flatten() {
        let name = format!("{}/{}", kxkxp::io::SHEETS, e.file_name().to_string_lossy());
        if kxkxp::io::sheet_number(&name).is_some() {
            if let Ok(bytes) = std::fs::read(e.path()) {
                out.insert(name, hash(&bytes));
            }
        }
    }
    out
}

/// The hash of every sheet of the twin as it would be written now, by file name as [`hash_twin`] names them; a sheet not
/// read yet is hashed from its file. Right after the twin was saved this is what [`hash_twin`] reads from the disk.
pub fn hash_twin_sheets(project: &Project) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for s in &project.folder.data.project.sheets {
        let name = io::sheet_file(s.number);
        let h = match project.folder.loaded(s.id) {
            Some(f) => Some(hash(io::sheet_text(f).as_bytes())),
            None => std::fs::read(project.folder.dir().join(&name)).ok().map(|b| hash(&b)),
        };
        if let Some(h) = h {
            out.insert(name, h);
        }
    }
    out
}

/// Keys of [`record_prints`] whose change reaches every sheet: then a write-back syncs all of them.
const WHOLE: [&str; 6] = ["book", "project", "symbols", "forms", "potentials", "plant"];

/// What the project-wide data of the twin read like: the book, the rest of the project file, the symbols, forms,
/// potentials and the plant model one hash each; every device (`d<id>`), cable (`c<id>`) and placement (`p<id>`, with
/// the sheet it lies on after an `@`) one hash each.
pub fn record_prints(data: &kxkxp::file::ProjectData) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut project = data.project.clone();
    let book = std::mem::take(&mut project.sheets);
    // the counters move with every new element and say nothing about what the sheets show
    (project.next_sheet, project.next_placement, project.next_device, project.next_potential) = (0, 0, 0, 0);
    out.insert("book".into(), hash(io::canonical(&book).as_bytes()));
    out.insert("project".into(), hash(io::canonical(&project).as_bytes()));
    out.insert("symbols".into(), hash(io::lines(&data.symbols).as_bytes()));
    for symbol in &data.symbols {
        out.insert(format!("s:{}", symbol.name), hash(io::canonical(symbol).as_bytes()));
    }
    out.insert("forms".into(), hash(io::lines(&data.forms).as_bytes()));
    out.insert("potentials".into(), hash(io::lines(&data.potentials).as_bytes()));
    out.insert("plant".into(), hash(io::canonical(&data.plant).as_bytes()));
    for d in &data.devices {
        out.insert(format!("d{}", d.id), hash(io::canonical(d).as_bytes()));
    }
    for c in &data.cables {
        out.insert(format!("c{}", c.id), hash(io::canonical(c).as_bytes()));
    }
    for p in &data.placements {
        out.insert(format!("p{}", p.id), format!("{}@{}", hash(io::canonical(p).as_bytes()), p.sheet));
    }
    out
}

/// The sheets of the twin that changed since the last sync: the file of the sheet reads differently, or a device, cable
/// or placement on it changed in the register (a placement counts on the sheet it lay on and on the one it lies on).
/// `None` when every sheet has to be synced: the link knows no earlier state, or the book or project-wide data changed.
pub fn changed_sheets(project: &Project, link: &EwfLink) -> Option<Vec<kxmodel::SheetId>> {
    changed_since(project, link, &hash_twin_sheets(project), &record_prints(&project.folder.data))
}

fn changed_since(project: &Project, link: &EwfLink, sheets: &BTreeMap<String, String>, now: &BTreeMap<String, String>) -> Option<Vec<kxmodel::SheetId>> {
    if link.twin_hashes.is_empty() || link.twin_records.is_empty() {
        return None;
    }

    if WHOLE.iter().filter(|k| **k != "symbols").any(|k| now.get(*k) != link.twin_records.get(*k)) {
        return None;
    }
    let book = &project.folder.data.project.sheets;
    let mut ids: std::collections::BTreeSet<u32> = book.iter().filter(|s| sheets.get(&io::sheet_file(s.number)) != link.twin_hashes.get(&io::sheet_file(s.number))).map(|s| s.id).collect();
    // New library entries affect their users only. Older links, removed definitions and
    // replacements keep the conservative full sync.
    if now.get("symbols") != link.twin_records.get("symbols") {
        let old = link.twin_records.iter().filter(|(k, _)| k.starts_with("s:")).collect::<Vec<_>>();
        if old.is_empty() || old.iter().any(|(k, v)| now.get(*k) != Some(*v)) {
            return None;
        }
        let added: std::collections::HashSet<_> = now.keys().filter(|k| !link.twin_records.contains_key(*k)).filter_map(|k| k.strip_prefix("s:")).collect();
        if added.is_empty() {
            return None;
        }
        ids.extend(project.folder.data.placements.iter().filter(|p| added.contains(p.symbol.as_str())).map(|p| p.sheet));
    }
    // what changed in the register, by device, cable and placement
    let mut owners: std::collections::HashSet<i64> = std::collections::HashSet::new();
    let keys: std::collections::BTreeSet<&String> = now.keys().chain(link.twin_records.keys()).filter(|k| !k.starts_with("s:") && !WHOLE.contains(&k.as_str())).collect();
    for k in keys {
        let (a, b) = (link.twin_records.get(k), now.get(k));
        if a == b {
            continue;
        }
        // Unknown or incomplete records cannot safely narrow the sync to individual sheets.
        let (kind, raw) = k.split_at_checked(1)?;
        let id = raw.parse::<i64>().ok()?;
        match kind {
            "p" => {
                for value in a.into_iter().chain(b) {
                    let (_, number) = value.rsplit_once('@')?;
                    ids.insert(number.parse::<u32>().ok()?);
                }
            }
            "d" | "c" => {
                owners.insert(id);
            }
            _ => return None,
        }
    }
    let placements = &project.folder.data.placements;
    ids.extend(placements.iter().filter(|p| p.device.or(p.cable).is_some_and(|o| owners.contains(&o))).map(|p| p.sheet));
    // a placement on no sheet (0) is on none of the book
    Some(ids.into_iter().filter(|id| book.iter().any(|s| s.id == *id)).map(kxmodel::SheetId::from_u32).collect())
}

impl EwfLink {
    /// The link of a twin whose EWF project is `ewf`: the files as they are now.
    fn new(ewf: &Path, ids: IdMap) -> Result<EwfLink, String> {
        let name = ewf.file_name().ok_or("Das EWF-Schema hat keinen Namen.")?.to_string_lossy().to_string();
        Ok(EwfLink {
            format: LINK_FORMAT.into(),
            version: LINK_VERSION,
            ewf: name,
            hashes: hash_files(ewf)?,
            twin_hashes: BTreeMap::new(),
            ewf_prints: BTreeMap::new(),
            ids,
            backed_up: false,
            plant: true,
            wide: WidePrints::default(),
            twin_records: BTreeMap::new(),
        })
    }

    /// The link kept in the twin folder `kxs`; `None` when the folder has none.
    pub fn read(kxs: &Path) -> Result<Option<EwfLink>, String> {
        let path = kxs.join(LINK_FILE);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let link: EwfLink = serde_json::from_str(text.trim()).map_err(|e| format!("{}: {e}", path.display()))?;
        if link.format != LINK_FORMAT || link.version > LINK_VERSION {
            return Err(format!("{}: Verknüpfung in einem unbekannten Format.", path.display()));
        }
        Ok(Some(link))
    }

    /// Reconnect a renamed pair only after the caller selected the matching source.
    /// Preserve all unsynchronised edits and require a fresh backup at the new location.
    pub fn relink(&mut self, kxs: &Path, ewf: &Path) -> Result<(), String> {
        if !ewf.is_dir() || !ewf.extension().is_some_and(|s| s.eq_ignore_ascii_case("ewf")) || twin_path(ewf) != kxs || !kxs.join("project.json").is_file() {
            return Err("Schema und Arbeitskopie gehören nicht zusammen.".into());
        }
        if self.ewf_of(kxs).try_exists().map_err(|e| e.to_string())? {
            return Err("Die bisherige Quelle ist noch vorhanden.".into());
        }
        if self.hashes.is_empty() || hash_files(ewf)? != self.hashes || Self::read(kxs)?.as_ref() != Some(self) {
            return Err("Quelle oder Verknüpfung geändert. Bitte zuerst vergleichen.".into());
        }
        let mut next = self.clone();
        next.ewf = ewf.file_name().and_then(|s| s.to_str()).ok_or("Ungültiger Schemaname.")?.into();
        next.backed_up = false;
        next.write(kxs)?;
        *self = next;
        Ok(())
    }

    /// Writes the link into the twin folder `kxs`.
    pub fn write(&self, kxs: &Path) -> Result<(), String> {
        let mut text = io::canonical(self);
        text.push('\n');
        io::write_if_changed(&kxs.join(LINK_FILE), &text).map(|_| ()).map_err(|e| format!("Die Verknüpfung mit dem EWF-Schema liess sich nicht schreiben: {e}"))
    }

    /// The EWF project of the twin in folder `kxs`.
    pub fn ewf_of(&self, kxs: &Path) -> PathBuf {
        kxs.parent().unwrap_or(Path::new(".")).join(&self.ewf)
    }

    /// Are the EWF files the same as at the last sync?
    pub fn is_current(&self, kxs: &Path) -> bool {
        hash_files(&self.ewf_of(kxs)).is_ok_and(|now| now == self.hashes)
    }
}

/// How an open twin came about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TwinState {
    /// there was none: made from the EWF project
    Made,
    /// there was one and the EWF files are as at the last sync
    Reused,
    /// there was one, but the EWF files changed since the last sync (edited in MacSchema)
    ChangedOutside,
}

/// The kloxy project of an EWF project, opened.
pub struct Twin {
    pub project: Project,
    pub kxs: PathBuf,
    pub link: EwfLink,
    pub state: TwinState,
}

/// Opens the twin of the EWF project at `ewf`. Without a twin the project is converted and the link written (every
/// element paired with the one of the same id); a `.kxs` of that name that is no twin of it is left alone and refused.
pub fn open_twin(ewf: &Path, lookup: Option<SymbolLookupFn>) -> Result<Twin, String> {
    let kxs = twin_path(ewf);
    if !kxs.exists() {
        // every sheet read and the locks beside the project applied, so the twin starts with them
        let mut s = open_session(ewf, lookup.clone())?;
        super::write_kxs(&mut s, &kxs)?;
        let mut project = super::open_kxs(&kxs, lookup)?;
        let mut link = EwfLink::new(ewf, IdMap::identity(&mut project))?;
        link.twin_hashes = hash_twin(&kxs);
        link.ewf_prints = fingerprints(&mut s);
        link.wide = WidePrints::of(&project);
        link.twin_records = record_prints(&project.folder.data);
        link.write(&kxs)?;
        return Ok(Twin { project, kxs, link, state: TwinState::Made });
    }
    let link = EwfLink::read(&kxs)?.filter(|l| Some(std::ffi::OsStr::new(&l.ewf)) == ewf.file_name());
    let Some(link) = link else {
        return Err(format!("{} gibt es schon und gehört nicht zu diesem EWF-Schema.", kxs.display()));
    };
    let state = if link.is_current(&kxs) { TwinState::Reused } else { TwinState::ChangedOutside };
    let mut link = link;
    let mut project = super::open_kxs(&kxs, lookup)?;
    if !link.plant {
        // a twin of the time before it kept the plant model: the sidecar of the EWF project has it
        project.set_plant(super::plant::load(ewf));
        project.folder.save().map_err(|e| format!("{}: {e}", kxs.display()))?;
        link.plant = true;
        link.write(&kxs)?;
    }
    Ok(Twin { project, kxs, link, state })
}

/// Opens the sheet file `ewd` (a page of its own, no project) as a kloxy project of one sheet in a working folder of its
/// own, the twin of the file: [`write_back`] writes it into the file. The sheet keeps the number 0 it has as a file.
pub fn open_sheet_twin(ewd: &Path, lookup: Option<SymbolLookupFn>) -> Result<Twin, String> {
    let ewd = std::path::absolute(ewd).map_err(|e| format!("{}: {e}", ewd.display()))?;
    let mut s = Session::open(&ewd).map_err(|e| format!("{}: {e}", ewd.display()))?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let name = ewd.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Blatt".into());
    let kxs = std::env::temp_dir().join("kloxy-blaetter").join(format!("{name}-{}-{stamp}.kxs", std::process::id()));
    std::fs::create_dir_all(kxs.parent().unwrap_or(&kxs)).map_err(|e| format!("{}: {e}", kxs.display()))?;
    super::write_kxs(&mut s, &kxs)?;
    let mut project = super::open_kxs(&kxs, lookup)?;
    let mut link = EwfLink::new(&ewd, IdMap::identity(&mut project))?;
    // the folder of the twin is elsewhere: the link names the file whole
    link.ewf = ewd.to_string_lossy().to_string();
    link.twin_hashes = hash_twin(&kxs);
    link.ewf_prints = fingerprints(&mut s);
    link.wide = WidePrints::of(&project);
    link.twin_records = record_prints(&project.folder.data);
    link.write(&kxs)?;
    Ok(Twin { project, kxs, link, state: TwinState::Made })
}

/// What writing the twin back into the EWF project did.
#[derive(Clone, Debug, PartialEq)]
pub enum WriteBack {
    /// the EWF files changed since the last sync: nothing was written
    Outside,
    /// `saved`: the EWF project was written; `sheets`: how many sheets were touched; `losses`: what the EWF project
    /// cannot keep or refused
    Done { saved: bool, sheets: usize, losses: LossList },
}

/// The EWF project at `ewf` opened with every sheet read, the way a sync works on it.
pub(super) fn open_session(ewf: &Path, lookup: Option<SymbolLookupFn>) -> Result<Session, String> {
    let mut s = Session::open(ewf).map_err(|e| format!("{}: {e}", ewf.display()))?;
    s.symbol_lookup = lookup;
    s.router = Some(Arc::new(kxsdk::api::wiring::follow::Routing));
    for n in s.page_nums() {
        s.ensure_loaded(n).map_err(|e| format!("Blatt {n}: {e}"))?;
    }
    s.apply_lock_keys(&super::companions::load_locks(&s).pages);
    Ok(s)
}

/// The symbol of a record for placing in an EWF project: the file of the libraries the project places with when they know
/// the symbol (EWF draws it from the file as it was made, with the lines the file has), else the definition the project keeps.
fn symbol_for(r: &kxkxp::file::SymbolRec, lookup: Option<&SymbolLookupFn>) -> Option<SymbolDef> {
    match lookup.and_then(|f| f(&r.name)) {
        Some(file) => Some(kxewf::session::store::definition(&file, r.library.as_deref())),
        None => r.definition(),
    }
}

/// The symbol a record that is drawn at another size is placed with: its plain size, from the libraries when they know the
/// symbol, else the definition scaled back.
fn plain_symbol_for(r: &kxkxp::file::SymbolRec, lookup: Option<&SymbolLookupFn>) -> Option<SymbolDef> {
    let (base, percent) = kxmodel::scale::split_name(&r.name);
    if let Some(file) = lookup.and_then(|f| f(base)) {
        return Some(kxewf::session::store::definition(&file, r.library.as_deref()));
    }
    let own = r.definition.as_ref()?;
    Some(SymbolDef { name: base.to_string(), library: r.library.clone(), body: kxmodel::edit::SymbolBody::Own(Arc::new(kxmodel::scale::scaled(own, 1.0 / kxmodel::scale::factor(percent)))) })
}

/// What a sync needs of the twin besides the stores: the symbols it keeps and its form. `lookup` finds the symbols of the
/// libraries the EWF project places with. A symbol kept at another size is placed at its plain size and scaled after.
pub(super) fn twin_options(project: &Project, lookup: Option<&SymbolLookupFn>) -> Options<'static> {
    let mut symbols: HashMap<String, Arc<SymbolDef>> = HashMap::new();
    for r in &project.folder.data.symbols {
        let (base, percent) = kxmodel::scale::split_name(&r.name);
        let def = if percent == 100 { symbol_for(r, lookup) } else { plain_symbol_for(r, lookup) };
        if let Some(def) = def {
            symbols.entry(base.to_string()).or_insert_with(|| Arc::new(def));
        }
    }
    let form: Option<Arc<FormDef>> = project.folder.data.forms.iter().find_map(|f| f.definition()).map(Arc::new);
    let mut options = Options::new().with_symbols(move |n| symbols.get(n).cloned().map(kxmodel::edit::Symbol::Defined));
    if let Some(f) = form {
        options = options.with_form(f);
    }
    options
}

/// Syncs the twin into the session; the pairs are made again first, the ids of the EWF project do not last. With `only`
/// the sheets are limited to those of the twin named there.
fn sync_into(project: &mut Project, s: &mut Session, hint: &IdMap, only: Option<Vec<kxmodel::SheetId>>) -> (IdMap, Report) {
    let map = rematch(project, s, hint);
    let mut options = twin_options(project, s.symbol_lookup.as_ref());
    if let Some(take) = only {
        options = options.with_scope(Scope { take, drop: Vec::new() });
    }
    let (map, mut report) = sync(project, s, map, &options);
    // the three project texts, which the fields of every sheet show
    for (i, text) in project.project_texts().iter().enumerate() {
        if let Err(e) = s.set_project_header(i, text) {
            report.refused.push(Refusal { sheet: None, edit: "project text".into(), error: EditError::Refused(e.to_string()) });
        }
    }
    report.refused.extend(logo_into(project, s));
    (map, report)
}

/// The list of what `report` says the session cannot keep.
fn losses_of(report: &Report, s: &Session) -> LossList {
    LossList::of(report, |id| s.sheet_num(id))
}

/// The plant model of the twin as the EWF project `s` keeps it, with what that leaves out. `map` pairs the twin with `s`.
fn plant_for(project: &Project, map: &IdMap, s: &Session) -> (kxmodel::PlantModel, Vec<super::loss::Loss>) {
    let (ours, theirs) = (project.devices(), s.devices());
    let sym = |p: PlacementId| map.placements.to_target(p);
    let device = |d: DeviceId| ours.placements_of(d).find_map(|p| map.placements.to_target(p.id)).and_then(|t| theirs.device_of(t)).map(|d| d.id);
    let page = |p: PlacementId| theirs.placement(p).map(|i| i.page);
    plant::for_ewf(project.plant(), &Ids { sym: &sym, device: &device, page: &page })
}

/// Syncs the twin `project` into its EWF project and has EWF save it: only the sheets that changed are written, plus
/// what EWF derives. The link is updated. Nothing is written when the EWF files changed since the last sync.
pub fn write_back(project: &mut Project, link: &mut EwfLink, lookup: Option<SymbolLookupFn>) -> Result<WriteBack, String> {
    write_back_with(project, link, lookup, false)
}

/// As `write_back`; with `plan` the terminal plan of the EWF project is rebuilt from the wiring as well (what the command
/// `term.plan` does there), also when nothing else changed.
pub fn write_back_with(project: &mut Project, link: &mut EwfLink, lookup: Option<SymbolLookupFn>, plan: bool) -> Result<WriteBack, String> {
    let kxs = project.folder.dir().to_path_buf();
    if !link.is_current(&kxs) {
        return Ok(WriteBack::Outside);
    }
    let ewf = link.ewf_of(&kxs);
    let mut s = open_session(&ewf, lookup.clone())?;
    // the attributes are read before the project texts of the twin are set
    let sidecar = sidecar_for(&Wide::of_project(project), &s);
    // the twin as it is now: what the sync is made from and what the link keeps afterwards
    let (twin_sheets, twin_records) = (hash_twin_sheets(project), record_prints(&project.folder.data));
    let only = changed_since(project, link, &twin_sheets, &twin_records);
    let (ids, report) = sync_into(project, &mut s, &link.ids, only);
    let sidecar = with_plc(sidecar, project, &s, &ids);
    if let Some(w) = &sidecar {
        w.set_header(&mut s);
    }
    if plan {
        s.rebuild_terminal_plan().map_err(|e| format!("Der Klemmenplan liess sich nicht aufbauen: {e}"))?;
    }
    let saved = s.is_dirty();
    let mut losses = losses_of(&report, &s);
    if !link.is_current(&kxs) {
        return Ok(WriteBack::Outside);
    }
    link.ids = ids;
    let mut fresh_session = None;
    if saved {
        if link.backed_up {
            s.mark_backed_up();
        }
        s.save().map_err(|e| format!("Das EWF-Schema liess sich nicht speichern: {e}"))?;
        super::companions::save_locks(&s).map_err(|e| format!("Die Sperren liessen sich nicht speichern: {e}"))?;
        link.backed_up = true;
        // saving renumbers what EWF numbers by its place in the file
        let mut fresh = open_session(&ewf, lookup)?;
        link.ids = rematch(project, &mut fresh, &link.ids);
        link.ewf_prints = fingerprints(&mut fresh);
        fresh_session = Some(fresh);
    } else {
        link.ewf_prints = fingerprints(&mut s);
    }
    // The project file beside the EWF project is written after it. When that fails the EWF files stay as they are written,
    // and the link says so: the twin still counts as ahead, so the next save writes the project file again instead of
    // finding the EWF project changed from outside.
    let mut failed = sidecar.as_ref().and_then(|w| w.save().err());
    // the plant model goes with the ids the saved project has
    let target = fresh_session.as_ref().unwrap_or(&s);
    let (model, left) = plant_for(project, &link.ids, target);
    if failed.is_none() {
        failed = plant::save(&ewf, target, model).err();
    }
    losses.extend(left);
    link.hashes = hash_files(&ewf)?;
    if let Some(e) = failed {
        link.write(&kxs)?;
        return Err(e);
    }
    link.plant = true;
    link.twin_hashes = twin_sheets;
    link.twin_records = twin_records;
    link.wide = WidePrints::of(project);
    link.write(&kxs)?;
    Ok(WriteBack::Done { saved, sheets: report.touched.len(), losses })
}

/// Whether rebuilding the terminal plan would change the EWF project if the twin were written now, in memory as it stands.
pub fn terminal_plan_stale(project: &mut Project, link: &EwfLink, lookup: Option<SymbolLookupFn>) -> Result<bool, String> {
    let ewf = link.ewf_of(project.folder.dir());
    let mut s = open_session(&ewf, lookup)?;
    sync_into(project, &mut s, &link.ids, None);
    let changed = s.rebuild_terminal_plan().map_err(|e| format!("Der Klemmenplan liess sich nicht aufbauen: {e}"))?;
    Ok(changed > 0)
}

/// What the EWF project would not keep if the twin were written now, in memory as it stands: the sync runs against a
/// session of the EWF project that is never saved.
pub fn losses(project: &mut Project, link: &EwfLink, lookup: Option<SymbolLookupFn>) -> Result<LossList, String> {
    let ewf = link.ewf_of(project.folder.dir());
    let mut s = open_session(&ewf, lookup)?;
    let (map, report) = sync_into(project, &mut s, &link.ids, None);
    let mut list = losses_of(&report, &s);
    list.extend(plant_for(project, &map, &s).1);
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_tells_files_apart_and_keeps_its_value() {
        assert_eq!(hash(b""), "0-cbf29ce484222325");
        assert_ne!(hash(b"a"), hash(b"b"));
        assert_ne!(hash(b"a"), hash(b"a "));
        assert_eq!(hash(b"abc"), hash(b"abc"));
    }

    #[test]
    fn the_twin_lies_beside_the_project() {
        assert_eq!(twin_path(Path::new("x/Halle.ewf")), Path::new("x/Halle.kxs"));
    }
}
