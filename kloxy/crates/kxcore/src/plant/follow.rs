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
//! thread on a read copy of the session as soon as there is a change ([`Workspace::follow_ahead_job`],
//! [`AheadJob::run`]). The follow-up in the core thread takes them when the session still has the same state (the same
//! potentials) and only writes. If the copy comes too late or the state changed, it computes them itself.

use crate::workspace::{Document, Workspace};
use kxewf::session::chantext::{AksRule, ChanBaseline, ChanReport, TextFix};
use kxsdk::principle::label::{self, PrincipleTemplate};
use kxsdk::symbols::labels::{LabelBaseline, LabelReport, LabelTemplate};
use kxsdk::sync::SyncStore;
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
}

/// What the follow-up reads besides the session: label templates, catalog (only with principle labels or
/// data point circles), articles for the placeholders.
pub(crate) struct FollowInputs {
    templates: Vec<LabelTemplate>,
    cat: Option<kxcatalog::Catalog>,
    articles: Arc<Vec<kxewf::library::Article>>,
}

impl FollowInputs {
    fn load(need_cat: bool) -> FollowInputs {
        let cat = need_cat.then(|| crate::plant::principle::open_catalog(None).1);
        let articles = follow_articles(cat.as_ref());
        FollowInputs { templates: label_templates(), cat, articles }
    }
}

/// Job for the worker: compute the reports for the follow-up ahead on a read copy of the session.
pub struct AheadJob {
    view: kxewf::session::Session,
    need_cat: bool,
    princ_labels: Vec<label::PrincipleLabel>,
    gen: u64,
    navs: u64,
}

/// Reports computed ahead with what they are computed from.
pub struct Ahead {
    gen: u64,
    navs: u64,
    pot: Arc<kxewf::session::nets::Potentials>,
    need_cat: bool,
    princ_labels: Vec<label::PrincipleLabel>,
    inputs: FollowInputs,
    chan: Arc<ChanReport>,
    labels: LabelReport,
}

impl AheadJob {
    /// Computes in the worker thread. On the side the copy fills the session's shared caches (nets,
    /// channel report, page facts, connection check, index): navigator, findings and I/O list find them afterwards.
    pub fn run(self) -> Option<Ahead> {
        let mut s = self.view;
        s.project()?;
        let inputs = FollowInputs::load(self.need_cat);
        let prinz = principle_places(&s, &self.princ_labels);
        let pot = s.potentials().ok()?;
        let chan = s.channel_report().ok()?;
        let labels = kxsdk::symbols::labels::label_report_with(&s, &pot, &chan, &inputs.templates, &inputs.articles, &|aks| prinz.get(&aks.to_ascii_uppercase()).cloned().unwrap_or_default());
        let _ = s.check_connections();
        let _ = s.index();
        Some(Ahead { gen: self.gen, navs: self.navs, pot, need_cat: self.need_cat, princ_labels: self.princ_labels, inputs, chan, labels })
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
    kxsdk::standard::company::CompanyProfile::load(&crate::base::settings::company_dir()).and_then(|c| c.labels).filter(|t| !t.is_empty()).unwrap_or_else(kxsdk::symbols::labels::starter_templates)
}

fn princ_templates() -> Vec<PrincipleTemplate> {
    crate::plant::plantcmd::princ_templates()
}

/// Reference from the electrical device into the principle schematic: "/3.4" (page.column of the principle symbol, IEC 61082), per AKS.
fn principle_places(s: &kxewf::session::Session, princ_labels: &[label::PrincipleLabel]) -> HashMap<String, String> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let devs = s.devices();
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
            (k, kxsdk::symbols::labels::place_refs(&v))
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
    articles: &[kxewf::library::Article],
    cat: Option<&kxcatalog::Catalog>,
    renames: &[(String, String)],
) -> PlantFollow {
    let mut out = PlantFollow::default();
    if !plant.dp_marks.is_empty() {
        let wanted: HashMap<String, Vec<(String, String)>> = match cat {
            Some(c) => plant.dp_marks.iter().map(|m| (m.aks.to_ascii_uppercase(), kxsdk::principle::marks::wanted(plant, c, &m.aks))).collect(),
            None => HashMap::new(),
        };
        let rep = kxsdk::principle::marks::follow(s, &mut plant.dp_marks, &wanted);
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
        let links = kxsdk::principle::xrefs::links(s, chan, &labs);
        let mut recs = std::mem::take(&mut plant.elec_refs);
        kxsdk::principle::xrefs::sync_elec(s, &links, &mut recs);
        let evals = kxsdk::principle::xrefs::elec_values(s, &links);
        let rep = label::follow(s, &mut recs, &[kxsdk::principle::xrefs::elec_template()], &evals, &[]);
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
        if !self.follow_due() || self.doc.follow.ahead_sent == Some(now) {
            return None;
        }
        let s = self.doc.session.as_ref().filter(|s| s.project().is_some())?;
        self.doc.follow.ahead_sent = Some(now);
        Some(AheadJob { view: s.read_view(), need_cat: self.doc.need_cat(), princ_labels: self.doc.princ_labels(), gen: now.0, navs: now.1 })
    }
}

impl Document {
    /// Both reports of the open project (`None`: no project or nets not computable). Nets and channel report
    /// come once per state from the session.
    fn text_reports(&mut self, articles: &[kxewf::library::Article], templates: &[LabelTemplate]) -> Option<(Arc<ChanReport>, LabelReport)> {
        let labs = self.princ_labels();
        let s = self.session.as_mut()?;
        let prinz = principle_places(s, &labs);
        s.project()?;
        let pot = s.potentials().ok()?;
        let chan = s.channel_report().ok()?;
        let labels = kxsdk::symbols::labels::label_report_with(s, &pot, &chan, templates, articles, &|aks| prinz.get(&aks.to_ascii_uppercase()).cloned().unwrap_or_default());
        Some((chan, labels))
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
        let pot = self.session.as_mut()?.potentials().ok()?;
        let fits = Arc::ptr_eq(&pot, &a.pot) && a.need_cat == need_cat && a.princ_labels == labels;
        self.follow.ahead_hits += u64::from(fits);
        fits.then_some(a)
    }

    /// Stores the worker's result (outdated ones drop at once).
    pub fn take_ahead(&mut self, a: Ahead) {
        if (a.gen, a.navs) == (self.gen, self.navs) {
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

    fn need_cat(&self) -> bool {
        self.plant_model().is_some_and(|p| !p.princ_labels.is_empty() || !p.dp_marks.is_empty())
    }

    fn princ_labels(&self) -> Vec<label::PrincipleLabel> {
        self.plant_model().map(|p| p.princ_labels.clone()).unwrap_or_default()
    }

    /// Where a reference text principle ↔ electrical points to (page, `Sym`). Empty when the object is none.
    pub fn xref_text_targets(&mut self, page: i64, id: kxmodel::ElementId) -> Vec<(i64, kxmodel::PlacementId)> {
        let has = self.kp.as_ref().is_some_and(|k| !k.plant.princ_labels.is_empty());
        let is_text = self.model(page).is_some_and(|m| m.texts.iter().any(|t| t.id == id && kxsdk::principle::xrefs::is_place_text(&t.text)));
        if !has || !is_text {
            return vec![];
        }
        let Some(chan) = self.session.as_mut().and_then(|s| s.channel_report().ok()) else { return vec![] };
        let (Some(s), Some(kp)) = (self.session.as_ref(), self.kp.as_ref()) else { return vec![] };
        kxsdk::principle::xrefs::text_targets(s, &chan, &kp.plant.princ_labels, &kp.plant.elec_refs, page, id)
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
        let mut out = HashMap::new();
        if self.kp.as_ref().is_none_or(|k| k.plant.princ_labels.is_empty()) {
            return out;
        }
        let Some(chan) = self.session.as_mut().and_then(|s| s.channel_report().ok()) else { return out };
        let (Some(s), Some(kp)) = (self.session.as_ref(), self.kp.as_ref()) else { return out };
        for &n in nums {
            let v: Vec<([f64; 4], i64, kxmodel::PlacementId)> = kxsdk::principle::xrefs::page_texts(s, &chan, &kp.plant.princ_labels, &kp.plant.elec_refs, n)
                .into_iter()
                .filter_map(|(i, (pg, sym))| {
                    let bb = s.doc(n)?.obj(i)?.bbox()?;
                    Some(([bb[0] - 1.0, bb[1] - 1.0, bb[2] + 1.0, bb[3] + 1.0], pg, sym))
                })
                .collect();
            if !v.is_empty() {
                out.insert(n, v);
            }
        }
        out
    }
}

/// Articles for the placeholders: the makers' article data and, when there is a catalog, its products.
fn follow_articles(cat: Option<&kxcatalog::Catalog>) -> std::sync::Arc<Vec<kxewf::library::Article>> {
    let base = kxdocs::articles::articles_data(&crate::docs::articles::default_paths());
    match cat {
        // an own list only with a catalog (the article data are large, else shared)
        Some(c) if !c.products.is_empty() => {
            let mut v: Vec<kxewf::library::Article> = base.as_ref().clone();
            v.extend(kxsdk::plant::article::as_articles(&c.products));
            std::sync::Arc::new(v)
        }
        _ => base,
    }
}

impl Workspace {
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
    /// of its change. Without a base (before the first run) nothing: the first run only sets it.
    pub fn settle_follow(&mut self) {
        // the first look is the state before the command
        self.follow_device_scopes();
        if self.doc.follow.chan.is_some() && self.follow_due() {
            self.follow_pending();
        }
    }

    /// The follow-up on a kloxy project: the plant records follow the schematic in the step of the change (the tags by
    /// path follow inside every edit). A project without such records has nothing to follow.
    fn follow_kloxy(&mut self) -> Followed {
        let mut res = Followed::default();
        if self.doc.follow.off || self.proposal_open() || self.tool.dragging() {
            return res;
        }
        let have = self.doc.follow.chan.is_some();
        if have && self.doc.follow.gen == self.doc.gen && self.doc.follow.navs == self.doc.navs {
            return res;
        }
        let edit = have && self.doc.follow.navs == self.doc.navs && self.doc.can_undo();
        let Ok(chan) = self.doc.chan_report() else { return res };
        if edit && self.doc.need_cat() {
            let FollowInputs { cat, articles, .. } = FollowInputs::load(true);
            let renames = self.doc.follow.chan.as_ref().map(|b| b.renames(&chan)).unwrap_or_default();
            let page = self.view.sel_page();
            let done = self.doc.edit_plant(page, true, |s, plant| Ok(follow_plant(s, plant, &chan, &articles, cat.as_ref(), &renames)));
            if let Ok(e) = done {
                if e.value.changed {
                    self.doc.touch_all();
                    res.pages = self.doc.all_page_nums();
                    let shown = e.value.names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
                    let more = if e.value.names.len() > 3 { format!(" und {} weitere", e.value.names.len() - 3) } else { String::new() };
                    res.message = format!("Nachgeführt: {shown}{more}");
                }
                if let Some(n) = e.value.note {
                    res.message = n;
                }
            }
        }
        // the report of the state the follow-up leaves
        let chan = self.doc.chan_report().unwrap_or(chan);
        self.doc.follow.chan = Some(ChanBaseline::new(&chan));
        self.doc.follow.gen = self.doc.gen;
        self.doc.follow.navs = self.doc.navs;
        res
    }

    fn follow_texts(&mut self) -> Followed {
        if self.doc.kloxy.is_some() {
            return self.follow_kloxy();
        }
        let mut res = Followed::default();
        if self.doc.follow.off || self.doc.session.as_ref().and_then(|s| s.project()).is_none() || self.proposal_open() {
            return res;
        }
        // only after the release
        if self.tool.dragging() {
            return res;
        }
        let have = self.doc.follow.chan.is_some();
        if have && self.doc.follow.gen == self.doc.gen && self.doc.follow.navs == self.doc.navs {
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
            let mut changed = false;
            let mut names: Vec<String> = Vec::new();
            // tags by page and path (first: references and labels show the new tags afterwards)
            if let Some(rep) = self.doc.apply_tag_rule() {
                if !rep.renamed.is_empty() {
                    changed = true;
                    let shown: Vec<String> = rep.renamed.iter().take(2).map(|(a, b)| format!("{a} → {b}")).collect();
                    names.push(format!("Kennzeichen {}", shown.join(", ")));
                }
            }
            let rule = AksRule::default();
            let (auto, renames) = match self.doc.follow.chan.as_ref() {
                Some(b) => (b.auto(&chan), b.renames(&chan)),
                None => (vec![], vec![]),
            };
            let mut fixes: Vec<TextFix> = auto.iter().filter_map(|i| chan.findings[*i].fix.as_ref()).flat_map(|f| f.1.clone()).collect();
            names.extend(fixes.iter().map(|f| f.text.lines().next().unwrap_or("").to_string()));
            // AKS renamed at the device: free texts with the old AKS follow (label in the principle …)
            if let Some(s) = self.doc.session.as_ref() {
                for (old, new) in &renames {
                    let more = s.aks_text_fixes(old, new, &rule);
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
            if !fixes.is_empty() {
                if let Some(s) = self.doc.session.as_mut() {
                    s.apply_text_fixes(&fixes);
                }
                changed = true;
            }
            // cross-references: contact mirrors and reference places right after moving, not only when saving
            if let Some(s) = self.doc.session.as_mut() {
                let n = s.refresh_cross_refs().unwrap_or(0) + s.refresh_contact_mirror().unwrap_or(0);
                if n > 0 {
                    changed = true;
                    names.push(format!("{n} Verweis{}", if n == 1 { "" } else { "e" }));
                }
            }
            // reports again when something changed; afterwards they are current until the labels change something
            let mut stale = changed;
            if stale {
                if let Some((c, l)) = self.doc.text_reports(&articles, &templates) {
                    chan = c;
                    labels = l;
                }
                stale = false;
            }
            // text groups at the principle symbol, data point circles and reference texts (the plant model): remember the
            // state for undo first
            let mut note: Option<String> = None;
            if self.doc.need_cat() {
                self.doc.mark_side();
                let before = self.doc.kp.as_ref().map(|k| k.plant.clone());
                if let (Some(s), Some(kp)) = (self.doc.session.as_mut(), self.doc.kp.as_mut()) {
                    let f = follow_plant(s, &mut kp.plant, &chan, &articles, cat.as_ref(), &renames);
                    changed |= f.changed;
                    stale |= f.stale;
                    names.extend(f.names);
                    note = f.note;
                }
                if self.doc.kp.as_ref().map(|k| &k.plant) != before.as_ref() {
                    if let Err(e) = crate::plant::io::save_kp(self) {
                        note = Some(e);
                    }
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
