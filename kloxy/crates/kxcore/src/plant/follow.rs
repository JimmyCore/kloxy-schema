//! Follow-up after every change: texts that derive from something else follow by themselves, in the same undo step as
//! the change.
//!
//! After every command (`commands::exec_arg`) and every pointer input (`Workspace::input`) [`Workspace::follow_after`]
//! looks whether the state changed:
//! * **Change** (new or continued undo step): channel texts the change made wrong (a copied I/O box at another sensor,
//!   a changed device AKS), free texts with a renamed AKS, texts of the label templates, the text groups at principle
//!   symbols, the data point circles and the cross-references (contact mirrors, reference places) are updated. Old
//!   errors and what was typed by hand stay (`ChanBaseline`, `LabelBaseline`).
//! * **Undo, redo, open:** only remember the new state as the base, write nothing.
//!
//! The follow-up creates no step of its own: the snapshot of the step is from before the change, so undo takes back
//! both. While dragging (device, wire grip) it waits for the release.
//!
//! **When**: commands (`exec_arg`) and [`Workspace::input`] run it right afterwards.
//! The UI uses [`Workspace::input_answer`]: the answer to the release comes without follow-up, the core thread catches
//! up as soon as it is free ([`Workspace::follow_due`], [`Workspace::follow_pending`]) and reports the result as an
//! event. If it is still pending, it runs before the next command and before every input except moves
//! ([`Workspace::settle_follow`]): so it belongs to the step of its change, and whoever selects objects sees its state.
//!
//! **Computing ahead**: the reports the follow-up reads (nets, channel report, label report) are computed by a worker
//! thread on a read copy of the project as soon as there is a change ([`Workspace::follow_ahead_job`],
//! [`AheadJob::run`]). The follow-up in the core thread takes them when the project still has the same state and only
//! writes. If the copy comes too late or the state changed, it computes them itself.

use crate::workspace::{Document, Workspace};
use kxmodel::chantext::{aks_text_fixes, apply_text_fixes, ChanBaseline, ChanReport, TextFix};
use kxsdk::api::principle::label::{self, PrincipleTemplate};
use kxsdk::api::symbols::labels::{label_report_with, LabelBaseline, LabelReport, LabelSources, LabelTemplate};
use kxsdk::api::sync::SyncStore;
use std::collections::HashMap;
use std::sync::Arc;

/// What the follow-up saw last.
#[derive(Default)]
pub struct FollowState {
    chan: Option<ChanBaseline>,
    labels: Option<LabelBaseline>,
    /// state (`Workspace::gen`) of the base
    gen: u64,
    /// counter of undo/redo steps (`Workspace::navs`) at the time of the base
    navs: u64,
    /// switched off (for tests that want to see the raw state)
    pub off: bool,
    /// state and undo counter after the last full run (`None`: none since opening)
    ran: Option<(u64, u64)>,
    /// state and undo counter for which a worker computes the reports ahead
    ahead_sent: Option<(u64, u64)>,
    /// what the worker computed ahead
    ahead: Option<Ahead>,
    /// how often the follow-up took what was computed ahead
    ahead_hits: u64,
    /// tags a kloxy project renamed by the path rule inside its edits, until the follow-up reports them
    pub(crate) tag_renames: Vec<(String, String)>,
}

impl FollowState {
    fn reports_current(&self, gen: u64, navs: u64) -> bool {
        self.chan.is_some() && (self.gen, self.navs) == (gen, navs)
    }
}

/// What the follow-up reads besides the project: label templates, catalog (only with principle labels or
/// data point circles), articles for the placeholders.
pub(crate) struct FollowInputs {
    templates: Vec<LabelTemplate>,
    cat: Option<Box<dyn kxcatalog::repository::CatalogView + Send + Sync>>,
    articles: Arc<Vec<kxmodel::articles::Article>>,
}

impl FollowInputs {
    fn load(need_cat: bool) -> FollowInputs {
        let cat = need_cat.then(|| Box::new(crate::plant::principle::open_catalog(None).1) as Box<dyn kxcatalog::repository::CatalogView + Send + Sync>);
        let articles = follow_articles(cat.as_deref());
        FollowInputs { templates: label_templates(), cat, articles }
    }
}

/// Job for the worker: compute the reports for the follow-up ahead on a read copy of the project.
pub struct AheadJob {
    owner: std::sync::Weak<()>,
    view: Box<crate::workspace::KloxyView>,
    need_cat: bool,
    princ_labels: Vec<label::PrincipleLabel>,
    gen: u64,
    navs: u64,
}

/// Reports computed ahead with what they are computed from.
pub struct Ahead {
    owner: std::sync::Weak<()>,
    gen: u64,
    navs: u64,
    pot: Arc<kxmodel::Potentials>,
    need_cat: bool,
    princ_labels: Vec<label::PrincipleLabel>,
    inputs: FollowInputs,
    chan: Arc<ChanReport>,
    labels: LabelReport,
}

impl AheadJob {
    /// Computes in the worker thread.
    pub fn run(self) -> Option<Ahead> {
        self.run_while(|| true)
    }

    /// A replaced job does not start another expensive phase.
    pub fn run_while(self, current: impl Fn() -> bool) -> Option<Ahead> {
        if !current() {
            return None;
        }
        let inputs = FollowInputs::load(self.need_cat);
        if !current() {
            return None;
        }
        let mut d = self.view.document();
        let (chan, labels) = d.text_reports(&inputs.articles, &inputs.templates)?;
        if !current() {
            return None;
        }
        let pot = d.potentials().ok()?;
        Some(Ahead { owner: self.owner, gen: self.gen, navs: self.navs, pot, need_cat: self.need_cat, princ_labels: self.princ_labels, inputs, chan, labels })
    }
}

/// Result of a follow-up: changed pages and a line for the status bar.
#[derive(Default, Debug)]
pub struct Followed {
    pub pages: Vec<i64>,
    pub message: String,
}

/// Result for the UI (like a command result: reload pages, show the message).
#[derive(serde::Serialize, Clone, Debug)]
pub struct FollowOut {
    pub message: String,
    pub changed: Vec<i64>,
    pub gen: u64,
    pub flags: crate::workspace::Flags,
}

/// Label templates of the company, else the starter templates.
pub(crate) fn label_templates() -> Vec<LabelTemplate> {
    Some(crate::base::settings::SYMBOLS_LABEL_TEMPLATES.value()).filter(|t| !t.is_empty()).unwrap_or_else(kxsdk::api::symbols::labels::starter_templates)
}

fn princ_templates() -> Vec<PrincipleTemplate> {
    crate::plant::plantcmd::princ_templates()
}

/// Reference from the electrical device into the principle schematic: "/3.4" (page.column of the principle symbol, IEC 61082), per AKS.
fn principle_places(devs: &kxmodel::Devices, princ_labels: &[label::PrincipleLabel]) -> HashMap<String, String> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for l in princ_labels.iter().filter(|l| !l.aks.trim().is_empty()) {
        if let Some(lage) = devs.placement(l.sym).map(|p| p.location.clone()).filter(|x| !x.is_empty()) {
            let v = out.entry(l.aks.to_ascii_uppercase()).or_default();
            if !v.contains(&lage) {
                v.push(lage);
            }
        }
    }
    out.into_iter()
        .map(|(k, mut v)| {
            v.sort();
            (k, kxsdk::api::symbols::labels::place_refs(&v))
        })
        .collect()
}

/// What the follow-up of the plant records did.
#[derive(Default)]
pub(crate) struct PlantFollow {
    pub changed: bool,
    /// the reports are out of date after what it wrote
    pub stale: bool,
    pub names: Vec<String>,
    pub note: Option<String>,
}

/// The plant records follow the schematic: data point circles, the text groups at the principle symbols and the
/// reference texts at the electrical devices are written again where their sources changed (`renames`: AKS changed at
/// a device). Text typed by hand stays. The same on either store.
pub(crate) fn follow_plant<S: SyncStore + ?Sized>(
    s: &mut S,
    plant: &mut kxmodel::PlantModel,
    chan: &ChanReport,
    articles: &[kxmodel::articles::Article],
    cat: Option<&(dyn kxcatalog::repository::CatalogView + Send + Sync)>,
    renames: &[(String, String)],
) -> PlantFollow {
    let mut out = PlantFollow::default();
    if !plant.dp_marks.is_empty() {
        let wanted: HashMap<String, Vec<(String, String)>> = match cat {
            Some(c) => plant.dp_marks.iter().map(|m| (m.aks.to_ascii_uppercase(), kxsdk::api::principle::marks::wanted(plant, c, &m.aks))).collect(),
            None => HashMap::new(),
        };
        let rep = kxsdk::api::principle::marks::follow(s, &mut plant.dp_marks, &wanted);
        out.changed |= rep.changed > 0;
        out.stale |= rep.changed > 0;
        out.note = rep.notes.first().cloned();
    }
    if !plant.princ_labels.is_empty() {
        let ptpls = princ_templates();
        let mut labs = std::mem::take(&mut plant.princ_labels);
        let vals = label::collect_values(s, plant, chan, articles, &labs, renames);
        let rep = label::follow(s, &mut labs, &ptpls, &vals, renames);
        if rep.changed > 0 {
            out.changed = true;
            out.stale = true;
            out.names.push("Beschriftung im Prinzipschema".into());
        }
        out.note = rep.notes.first().cloned().or(out.note);
        // reference texts at the electrical device ("/3.4"): one record per linked device, then update
        let links = kxsdk::api::principle::xrefs::links(s, chan, &labs);
        let mut recs = std::mem::take(&mut plant.elec_refs);
        kxsdk::api::principle::xrefs::sync_elec(s, &links, &mut recs);
        let evals = kxsdk::api::principle::xrefs::elec_values(s, &links);
        let rep = label::follow(s, &mut recs, &[kxsdk::api::principle::xrefs::elec_template()], &evals, &[]);
        plant.elec_refs = recs;
        if rep.changed > 0 {
            out.changed = true;
            out.stale = true;
            out.names.push("Verweis ins Prinzip".into());
        }
        plant.princ_labels = labs;
    }
    out
}

impl Workspace {
    /// For the core thread after a change: the job for the worker, when a follow-up is pending and none is under way
    /// for this state yet.
    pub fn follow_ahead_job(&mut self) -> Option<AheadJob> {
        let now = (self.doc.gen, self.doc.navs);
        if !self.follow_due() || self.doc.follow.reports_current(self.doc.gen, self.doc.navs) || self.doc.follow.ahead_sent == Some(now) {
            return None;
        }
        let view = Box::new(self.doc.kloxy_view()?);
        self.doc.follow.ahead_sent = Some(now);
        Some(AheadJob { owner: Arc::downgrade(&self.doc.lists.owner), view, need_cat: self.doc.need_cat(), princ_labels: self.doc.princ_labels(), gen: now.0, navs: now.1 })
    }
}

impl Document {
    /// Both reports of the open project (`None`: no project or nets not computable), Nets and channel report come once
    /// per state.
    fn text_reports(&mut self, articles: &[kxmodel::articles::Article], templates: &[LabelTemplate]) -> Option<(Arc<ChanReport>, LabelReport)> {
        if !self.has_project() {
            return None;
        }
        let labs = self.princ_labels();
        let prinz = principle_places(&self.devices(), &labs);
        let pot = self.potentials().ok()?;
        let chan = self.chan_report().ok()?;
        let texts = self.sym_texts();
        let store = self.store()?;
        let labels =
            label_report_with(&LabelSources { store, texts: &texts, pot: &pot, chan: &chan, templates, articles, prinzip: &|aks| prinz.get(&aks.to_ascii_uppercase()).cloned().unwrap_or_default() });
        Some((chan, labels))
    }

    /// Takes the state before the first change as the base of the follow-up, so that change is followed up like every
    /// later one: what was wrong before stays, what the change made wrong is repaired. Does nothing once there is a base.
    pub(crate) fn ensure_follow_base(&mut self) {
        if self.follow.chan.is_some() || self.follow.off || !self.has_project() {
            return;
        }
        let inputs = FollowInputs::load(self.need_cat());
        let Some((chan, labels)) = self.text_reports(&inputs.articles, &inputs.templates) else { return };
        self.follow.chan = Some(ChanBaseline::new(&chan));
        self.follow.labels = Some(LabelBaseline::new(&labels));
        self.follow.gen = self.gen;
        self.follow.navs = self.navs;
    }

    /// Is a worker computing for the current state and not done yet?
    pub fn ahead_pending(&self) -> bool {
        self.follow.ahead_sent == Some((self.gen, self.navs)) && !self.ahead_ready()
    }

    /// The reports computed ahead, when they fit the current state: the same potentials (so the same pages
    /// and the same project file) and the same principle labels.
    fn ahead_for_now(&mut self) -> Option<Ahead> {
        let a = self.follow.ahead.take()?;
        let (need_cat, labels) = (self.need_cat(), self.princ_labels());
        // the counters tell whether the state is the same; what was computed goes into the caches
        let same_state = (a.gen, a.navs) == (self.gen, self.navs);
        let fits = same_state && a.need_cat == need_cat && a.princ_labels == labels;
        self.follow.ahead_hits += u64::from(fits);
        if fits {
            self.chk.potentials = Some((self.gen, a.pot.clone()));
            self.chk.chan = Some((self.gen, a.chan.clone()));
        }
        fits.then_some(a)
    }

    /// Stores the worker's result (outdated ones drop at once).
    pub fn take_ahead(&mut self, a: Ahead) {
        if a.owner.ptr_eq(&Arc::downgrade(&self.lists.owner)) && (a.gen, a.navs) == (self.gen, self.navs) {
            self.follow.ahead = Some(a);
        }
    }

    /// Are reports computed ahead ready for the current state?
    pub fn ahead_ready(&self) -> bool {
        self.follow.ahead.as_ref().is_some_and(|a| (a.gen, a.navs) == (self.gen, self.navs))
    }

    /// How often the follow-up took reports computed ahead (checks and measurement).
    pub fn follow_ahead_hits(&self) -> u64 {
        self.follow.ahead_hits
    }

    pub(crate) fn retain_text_reports(&mut self, page: i64, before: &[kxmodel::plants::PageFunction], previous_navs: u64) {
        // Free text may supply a column title. Only reuse completed reports when
        // neither the title inputs nor the plant labels can change.
        let prior = (self.gen - 1, previous_navs);
        let f = &self.follow;
        if f.off || f.ran != Some(prior) || (f.gen, f.navs) != prior || f.chan.is_none() || f.labels.is_none() || !f.tag_renames.is_empty() {
            return;
        }
        if self.plant_model().is_some_and(|plant| plant.princ_labels.iter().chain(&plant.elec_refs).any(|label| label.page == page) || plant.dp_marks.iter().any(|mark| mark.page == page)) {
            return;
        }
        let Some(k) = self.kloxy.as_ref() else { return };
        if kxsdk::api::plant::sheets::page_functions(k, page) == before {
            self.follow.gen = self.gen;
            self.follow.navs = self.navs;
        }
    }

    fn need_cat(&self) -> bool {
        self.plant_model().is_some_and(|p| !p.princ_labels.is_empty() || !p.dp_marks.is_empty())
    }

    /// The text groups of the principle diagram.
    pub fn princ_labels(&self) -> Vec<label::PrincipleLabel> {
        self.plant_model().map(|p| p.princ_labels.clone()).unwrap_or_default()
    }

    /// Where a reference text principle ↔ electrical points to (page, `Sym`). Empty when the object is none.
    pub fn xref_text_targets(&mut self, page: i64, id: kxmodel::ElementId) -> Vec<(i64, kxmodel::PlacementId)> {
        let has = self.plant_model().is_some_and(|p| !p.princ_labels.is_empty());
        let is_text = self.model(page).is_some_and(|m| m.texts.iter().any(|t| t.id == id && kxsdk::api::principle::xrefs::is_place_text(&t.text)));
        if !has || !is_text {
            return vec![];
        }
        let Ok(chan) = self.chan_report() else { return vec![] };
        let Some(plant) = self.plant_model() else { return vec![] };
        match self.kloxy.as_ref() {
            Some(k) => kxsdk::api::principle::xrefs::text_targets(k, &chan, &plant.princ_labels, &plant.elec_refs, page, id),
            None => vec![],
        }
    }

    /// The ready result of the last follow-up (once).
    pub fn take_followed(&mut self) -> Option<FollowOut> {
        self.followed.take()
    }

    /// State of the ready result: a new value means notify the UI.
    pub fn followed_gen(&self) -> Option<u64> {
        self.followed.as_ref().map(|f| f.gen)
    }

    /// Reference texts principle ↔ electrical of the pages `nums` with frame and target (for the PDF links).
    pub fn xref_pdf_links(&mut self, nums: &[i64]) -> HashMap<i64, Vec<([f64; 4], i64, kxmodel::PlacementId)>> {
        self.lists.link_reads.clear();
        let mut out = HashMap::new();
        if self.plant_model().is_none_or(|p| p.princ_labels.is_empty()) {
            return out;
        }
        let Ok(chan) = self.chan_report() else { return out };
        let Some(k) = self.kloxy.as_ref() else { return out };
        let targets = {
            let Some(plant) = self.plant_model() else { return out };
            kxsdk::api::principle::xrefs::page_targets(k, &chan, &plant.princ_labels, &plant.elec_refs)
        };
        let mut cache = std::mem::take(&mut self.lists.links);
        cache.retain(|page, _| targets.contains_key(page));
        for &n in nums {
            let Some(deps) = targets.get(&n) else { continue };
            let Some(revision) = self.sheet_revision(n) else { continue };
            if cache.get(&n).is_none_or(|entry| entry.revision != revision || entry.targets != *deps) {
                self.lists.link_reads.push(n);
                let links = deps
                    .texts(k, n)
                    .into_iter()
                    .filter_map(|(i, (pg, sym))| {
                        let r = kxsdk::api::principle::view::text_rect(k, n, i)?;
                        Some(([r[0] - 1., r[1] - 1., r[0] + r[2] + 1., r[1] + r[3] + 1.], pg, sym))
                    })
                    .collect();
                cache.insert(n, super::project::LinkEntry { revision, targets: deps.clone(), links });
            }
            if !cache[&n].links.is_empty() {
                out.insert(n, cache[&n].links.clone());
            }
        }
        self.lists.links = cache;
        out
    }
}

/// Articles for the placeholders: the makers' article data and, when there is a catalog, its products.
fn follow_articles(cat: Option<&(dyn kxcatalog::repository::CatalogView + Send + Sync)>) -> std::sync::Arc<Vec<kxmodel::articles::Article>> {
    let base = kxdocs::articles::articles_data(&crate::docs::articles::default_paths());
    match cat {
        // an own list only with a catalog (the article data are large, else shared)
        Some(c) if !c.products().is_empty() => {
            let mut v: Vec<kxmodel::articles::Article> = base.as_ref().clone();
            v.extend(kxsdk::api::plant::article::as_articles(c.products()));
            std::sync::Arc::new(v)
        }
        _ => base,
    }
}

impl Workspace {
    /// Only the changed pages and message belong to the deferred notification. Tool, undo state
    /// and document revision may already have changed since the core posted it.
    pub fn take_follow_update(&mut self) -> Option<FollowOut> {
        let pending = self.doc.take_followed()?;
        Some(FollowOut { flags: self.flags(), gen: self.doc.gen, ..pending })
    }

    /// Follow-up after an input or a command (see the module description). Changes only when a change (no undo/redo)
    /// happened since the last run.
    pub fn follow_after(&mut self) -> Followed {
        self.follow_device_scopes();
        let auto = self.auto_before_follow();
        let res = self.follow_texts();
        self.keep_auto_after_follow(auto);
        if self.doc.follow.off || self.proposal_open() || self.tool.dragging() {
            return res;
        }
        self.doc.follow.ran = Some((self.doc.gen, self.doc.navs));
        res
    }

    /// Is a follow-up pending? Compares states only (cheap, for the core thread after every job). Never while
    /// dragging, with an open AI proposal or with the follow-up switched off: it would not run there anyway.
    pub fn follow_due(&self) -> bool {
        let idle = self.doc.follow.off || self.proposal_open() || self.tool.dragging();
        !idle && self.doc.follow.ran != Some((self.doc.gen, self.doc.navs))
    }

    /// Runs a pending follow-up now (before a command, before click and release), so it belongs to the step
    /// of its change. Before the first run it takes the state as the base, so the first change is followed up too.
    pub fn settle_follow(&mut self) {
        // the first look is the state before the command
        self.follow_device_scopes();
        if self.doc.follow.chan.is_some() {
            if self.follow_due() {
                self.follow_pending();
            }
        } else if !self.proposal_open() && !self.tool.dragging() {
            self.doc.ensure_follow_base();
        }
    }

    /// The follow-up on either store, in the step of the change: the texts the change made wrong (channel texts,
    /// label templates, free texts with a renamed AKS), the cross reference places and contact mirrors, and the plant
    /// records. Old errors and what was typed by hand stay.
    fn follow_texts(&mut self) -> Followed {
        let mut res = Followed::default();
        if self.doc.follow.off || !self.doc.has_project() || self.proposal_open() {
            return res;
        }
        // only after the release
        if self.tool.dragging() {
            return res;
        }
        let have = self.doc.follow.chan.is_some();
        if self.doc.follow.reports_current(self.doc.gen, self.doc.navs) {
            return res;
        }
        let edit = have && self.doc.follow.navs == self.doc.navs && self.doc.can_undo();
        // computed ahead by the worker, else here
        let ahead = self.doc.ahead_for_now();
        let (inputs, reports) = match ahead {
            Some(a) => (a.inputs, Some((a.chan, a.labels))),
            None => (FollowInputs::load(self.doc.need_cat()), None),
        };
        let FollowInputs { templates, cat, articles } = inputs;
        let Some((mut chan, mut labels)) = reports.or_else(|| self.doc.text_reports(&articles, &templates)) else { return res };
        if edit {
            let page = self.view.sel_page();
            let mut changed = false;
            let mut names: Vec<String> = Vec::new();
            // tags by page and path, done inside the edits (first: references and labels show the new tags afterwards)
            let renamed = std::mem::take(&mut self.doc.follow.tag_renames);
            if !renamed.is_empty() {
                changed = true;
                let shown: Vec<String> = renamed.iter().take(2).map(|(a, b)| format!("{a} → {b}")).collect();
                names.push(format!("Kennzeichen {}", shown.join(", ")));
            }
            let (auto, renames) = match self.doc.follow.chan.as_ref() {
                Some(b) => (b.auto(&chan), b.renames(&chan)),
                None => (vec![], vec![]),
            };
            let mut fixes: Vec<TextFix> = auto.iter().filter_map(|i| chan.findings[*i].fix.as_ref()).flat_map(|f| f.1.clone()).collect();
            names.extend(fixes.iter().map(|f| f.text.lines().next().unwrap_or("").to_string()));
            // AKS renamed at the device: free texts with the old AKS follow (label in the principle …)
            if !renames.is_empty() {
                let sheets: Vec<(i64, Arc<kxmodel::Sheet>)> = self.doc.page_nums().into_iter().filter_map(|n| Some((n, self.doc.model(n)?))).collect();
                let rule = crate::base::settings::CHANNELS_AKS.value_in(&self.doc).rule();
                for (old, new) in &renames {
                    let more = aks_text_fixes(sheets.iter().map(|(n, m)| (*n, m.as_ref())), old, new, &rule);
                    if !more.is_empty() {
                        names.push(format!("{old} → {new} ({} Text{})", more.len(), if more.len() == 1 { "" } else { "e" }));
                        fixes.extend(more);
                    }
                }
            }
            // texts of the label templates (a field already set above stays there)
            let lfix = self.doc.follow.labels.as_ref().map(|b| b.auto(&labels)).unwrap_or_default();
            let lfix: Vec<TextFix> = lfix.into_iter().filter(|l| !fixes.iter().any(|f| f.page == l.page && f.obj == l.obj)).collect();
            if !lfix.is_empty() {
                names.push(if lfix.len() == 1 { format!("Beschriftung „{}“", lfix[0].text) } else { format!("{} Beschriftungen", lfix.len()) });
                fixes.extend(lfix);
            }
            // the texts, then cross references and contact mirrors right after moving, not only when saving
            // A no-op joined edit would revert and replay the previous command just to take a mark.
            let pending = if fixes.is_empty() { self.doc.kloxy.as_mut().map(kxmodel::references::reference_fixes) } else { None };
            let mut stale = false;
            if pending.as_ref().is_none_or(|v| !v.is_empty()) {
                let done = self.doc.edit_follow(page, |s| {
                    let set = apply_text_fixes(s, &fixes).applied;
                    let refs = match pending {
                        Some(refs) => apply_text_fixes(s, &refs).applied,
                        None => kxmodel::references::follow_references(s),
                    };
                    Ok((set, refs))
                });
                if let Ok(e) = done {
                    let (set, refs) = e.value;
                    stale = set > 0 || refs > 0;
                    changed |= stale;
                    if refs > 0 {
                        names.push(format!("{refs} Verweis{}", if refs == 1 { "" } else { "e" }));
                    }
                }
            }
            if stale {
                if let Some((c, l)) = self.doc.text_reports(&articles, &templates) {
                    chan = c;
                    labels = l;
                }
                stale = false;
            }
            // text groups at the principle symbol, data point circles and reference texts (the plant model)
            let mut note: Option<String> = None;
            if self.doc.need_cat() {
                // Follow only owns label and mark records. Project aggregates are read-only here.
                let mut plant = self.doc.plant_model().map(std::borrow::Cow::into_owned).unwrap_or_default();
                let done = self.doc.edit_follow(page, |s| {
                    let result = follow_plant(s, &mut plant, &chan, &articles, cat.as_deref(), &renames);
                    plant.aggregates = s.plant().aggregates.clone();
                    s.set_plant(plant);
                    Ok(result)
                });
                if let Ok(e) = done {
                    changed |= e.value.changed;
                    stale |= e.value.stale;
                    names.extend(e.value.names);
                    note = e.value.note;
                }
            }
            if changed {
                self.doc.touch_all();
                res.pages = self.doc.all_page_nums();
            }
            if stale {
                if let Some((c, l)) = self.doc.text_reports(&articles, &templates) {
                    chan = c;
                    labels = l;
                }
            }
            if changed {
                let shown = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
                let more = if names.len() > 3 { format!(" und {} weitere", names.len() - 3) } else { String::new() };
                res.message = format!("Nachgeführt: {shown}{more}");
            }
            if let Some(n) = note {
                res.message = n;
            }
        }
        self.doc.follow.tag_renames.clear();
        self.doc.follow.chan = Some(ChanBaseline::new(&chan));
        self.doc.follow.labels = Some(LabelBaseline::new(&labels));
        self.doc.follow.gen = self.doc.gen;
        self.doc.follow.navs = self.doc.navs;
        res
    }

    /// Follow-up after a UI job that did not run through the command register (fixing a finding,
    /// inspector …): if it changed something, the result is ready ([`Workspace::take_followed`]) and `true` tells the
    /// shell to notify the UI.
    pub fn follow_pending(&mut self) -> bool {
        let f = self.follow_after();
        if f.pages.is_empty() {
            return false;
        }
        // a result the UI has not fetched yet stays: reload the pages of both runs
        let (mut changed, before) = self.doc.followed.take().map(|o| (o.changed, o.message)).unwrap_or_default();
        for p in f.pages {
            if !changed.contains(&p) {
                changed.push(p);
            }
        }
        let message = if f.message.is_empty() { before } else { f.message };
        self.doc.followed = Some(FollowOut { message, changed, gen: self.doc.gen, flags: self.flags() });
        true
    }

    /// Triggers the follow-up by hand (tests): drops the base and sets it again, without writing.
    pub fn follow_reset(&mut self) {
        self.doc.follow.chan = None;
        self.doc.follow.labels = None;
        self.follow_after();
    }
}
