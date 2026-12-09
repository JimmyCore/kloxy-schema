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
    /// PLC: state and undo counter at the last follow (own rhythm: also the first change after opening)
    plc_gen: u64,
    plc_navs: u64,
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

impl Workspace {
    /// Both reports of the open project (`None`: no project or nets not computable). Nets and channel report
    /// come once per state from the session.
    fn text_reports(&mut self, articles: &[kxewf::library::Article], templates: &[LabelTemplate]) -> Option<(Arc<ChanReport>, LabelReport)> {
        let labs = self.doc.princ_labels();
        let s = self.doc.session.as_mut()?;
        let prinz = principle_places(s, &labs);
        s.project()?;
        let pot = s.potentials().ok()?;
        let chan = s.channel_report().ok()?;
        let labels = kxsdk::symbols::labels::label_report_with(s, &pot, &chan, templates, articles, &|aks| prinz.get(&aks.to_ascii_uppercase()).cloned().unwrap_or_default());
        Some((chan, labels))
    }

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

    /// Is a worker computing for the current state and not done yet?
    pub fn ahead_pending(&self) -> bool {
        self.doc.follow.ahead_sent == Some((self.doc.gen, self.doc.navs)) && !self.doc.ahead_ready()
    }

    /// The reports computed ahead, when they fit the current state: the same potentials (so the same pages
    /// and the same project file) and the same principle labels.
    fn ahead_for_now(&mut self) -> Option<Ahead> {
        let a = self.doc.follow.ahead.take()?;
        let (need_cat, labels) = (self.doc.need_cat(), self.doc.princ_labels());
        let pot = self.doc.session.as_mut()?.potentials().ok()?;
        let fits = Arc::ptr_eq(&pot, &a.pot) && a.need_cat == need_cat && a.princ_labels == labels;
        self.doc.follow.ahead_hits += u64::from(fits);
        fits.then_some(a)
    }
}

impl Document {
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
        self.kp.as_ref().is_some_and(|k| !k.plant.princ_labels.is_empty() || !k.plant.dp_marks.is_empty())
    }

    fn princ_labels(&self) -> Vec<label::PrincipleLabel> {
        self.kp.as_ref().map(|k| k.plant.princ_labels.clone()).unwrap_or_default()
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
    /// happened since the last run. The PLC comes last (after the path rule: tags follow).
    pub fn follow_after(&mut self) -> Followed {
        let mut res = self.follow_texts();
        if self.doc.follow.off || self.proposal_open() || self.tool.dragging() {
            return res;
        }
        // PLC: the data follow the drawing after every change (deleted, pasted, moved, swapped), also
        // the first after opening; not after undo/redo (the step brings its PLC data along)
        if self.doc.follow.plc_gen != self.doc.gen {
            let nav = self.doc.follow.plc_navs != self.doc.navs;
            self.doc.follow.plc_navs = self.doc.navs;
            if !nav && self.doc.can_undo() && crate::plant::plcdraw::follow_drawing(self) > 0 {
                self.doc.touch_all();
                res.pages = self.doc.all_page_nums();
            }
            self.doc.follow.plc_gen = self.doc.gen;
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
        if self.doc.follow.chan.is_some() && self.follow_due() {
            self.follow_pending();
        }
    }

    fn follow_texts(&mut self) -> Followed {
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
        let ahead = self.ahead_for_now();
        let (inputs, reports) = match ahead {
            Some(a) => (a.inputs, Some((a.chan, a.labels))),
            None => (FollowInputs::load(self.doc.need_cat()), None),
        };
        let FollowInputs { templates, cat, articles } = inputs;
        let Some((mut chan, mut labels)) = reports.or_else(|| self.text_reports(&articles, &templates)) else { return res };
        if edit {
            let mut changed = false;
            let mut names: Vec<String> = Vec::new();
            // tags by page and path (first: references and labels show the new tags afterwards)
            if let Some(rep) = self.apply_tag_rule() {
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
                if let Some((c, l)) = self.text_reports(&articles, &templates) {
                    chan = c;
                    labels = l;
                }
                stale = false;
            }
            // text groups at the principle symbol and data point circles (sidecar): remember the state for undo first
            let mut note: Option<String> = None;
            if self.doc.kp.as_ref().is_some_and(|k| !k.plant.princ_labels.is_empty() || !k.plant.dp_marks.is_empty()) {
                self.mark_side();
                let ptpls = princ_templates();
                let mut side_changed = false;
                let wanted: HashMap<String, Vec<(String, String)>> = match (self.doc.kp.as_ref(), cat.as_ref()) {
                    (Some(k), Some(c)) => k.plant.dp_marks.iter().map(|m| (m.aks.to_ascii_uppercase(), kxsdk::principle::marks::wanted(&k.plant, c, &m.aks))).collect(),
                    _ => HashMap::new(),
                };
                if let (Some(s), Some(kp)) = (self.doc.session.as_mut(), self.doc.kp.as_mut()) {
                    if !kp.plant.dp_marks.is_empty() {
                        let before = kp.plant.dp_marks.clone();
                        let rep = kxsdk::principle::marks::follow(s, &mut kp.plant.dp_marks, &wanted);
                        side_changed |= kp.plant.dp_marks != before;
                        changed |= rep.changed > 0;
                        stale |= rep.changed > 0;
                        note = rep.notes.first().cloned();
                    }
                    if !kp.plant.princ_labels.is_empty() {
                        let before = kp.plant.princ_labels.clone();
                        let mut labs = std::mem::take(&mut kp.plant.princ_labels);
                        let vals = label::collect_values(s, &kp.plant, &chan, &articles, &labs, &renames);
                        let rep = label::follow(s, &mut labs, &ptpls, &vals, &renames);
                        side_changed |= labs != before;
                        if rep.changed > 0 {
                            changed = true;
                            stale = true;
                            names.push("Beschriftung im Prinzipschema".into());
                        }
                        note = rep.notes.first().cloned().or(note);
                        // reference texts at the electrical device ("/3.4"): one record per linked device, then update
                        let links = kxsdk::principle::xrefs::links(s, &chan, &labs);
                        let before = kp.plant.elec_refs.clone();
                        let mut recs = std::mem::take(&mut kp.plant.elec_refs);
                        kxsdk::principle::xrefs::sync_elec(s, &links, &mut recs);
                        let evals = kxsdk::principle::xrefs::elec_values(s, &links);
                        let rep = label::follow(s, &mut recs, &[kxsdk::principle::xrefs::elec_template()], &evals, &[]);
                        side_changed |= recs != before;
                        kp.plant.elec_refs = recs;
                        if rep.changed > 0 {
                            changed = true;
                            stale = true;
                            names.push("Verweis ins Prinzip".into());
                        }
                        kp.plant.princ_labels = labs;
                    }
                }
                if side_changed {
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
                if let Some((c, l)) = self.text_reports(&articles, &templates) {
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

    /// Reference texts principle ↔ electrical of the pages `nums` with frame and target (for the PDF links).
    pub(crate) fn xref_pdf_links(&mut self, nums: &[i64]) -> HashMap<i64, Vec<([f64; 4], i64, kxmodel::PlacementId)>> {
        let mut out = HashMap::new();
        if self.doc.kp.as_ref().is_none_or(|k| k.plant.princ_labels.is_empty()) {
            return out;
        }
        let Some(chan) = self.doc.session.as_mut().and_then(|s| s.channel_report().ok()) else { return out };
        let (Some(s), Some(kp)) = (self.doc.session.as_ref(), self.doc.kp.as_ref()) else { return out };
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

impl Document {
    /// Where a reference text principle ↔ electrical points to (page, `Sym`). Empty when the object is none.
    pub(crate) fn xref_text_targets(&mut self, page: i64, id: kxmodel::ElementId) -> Vec<(i64, kxmodel::PlacementId)> {
        let has = self.kp.as_ref().is_some_and(|k| !k.plant.princ_labels.is_empty());
        let is_text = self.session.as_ref().and_then(|s| s.model(page)).is_some_and(|m| m.texts.iter().any(|t| t.id == id && kxsdk::principle::xrefs::is_place_text(&t.text)));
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
}

#[cfg(test)]
mod tests {
    use crate::workspace::Workspace;
    use std::path::PathBuf;

    fn sample_a3() -> Option<Workspace> {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
        if !src.exists() {
            return None;
        }
        let dir = std::env::temp_dir().join(format!("sg-follow-{}-{}", std::process::id(), rand_tag()));
        copy_dir(&src, &dir.join("Schema_A3.ewf"));
        Some(Workspace::open(&dir.join("Schema_A3.ewf")))
    }

    fn rand_tag() -> u128 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    }

    fn copy_dir(a: &std::path::Path, b: &std::path::Path) {
        std::fs::create_dir_all(b).unwrap();
        for e in std::fs::read_dir(a).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                copy_dir(&p, &b.join(e.file_name()));
            } else {
                std::fs::copy(&p, b.join(e.file_name())).unwrap();
            }
        }
    }

    /// Without a change the follow-up writes nothing and stays fast.
    #[test]
    fn follow_without_edit_changes_nothing() {
        let Some(mut w) = sample_a3() else { return };
        let r = w.follow_after();
        assert!(r.pages.is_empty(), "{r:?}");
        let g = w.doc.gen;
        let t = std::time::Instant::now();
        let r = w.follow_after();
        assert!(r.pages.is_empty());
        assert_eq!(w.doc.gen, g);
        assert!(t.elapsed().as_millis() < 5, "zweiter Lauf ohne Änderung muss sofort zurückkehren");
    }

    /// Texts on a page that start with `prefix`.
    fn texts(w: &Workspace, page: i64, prefix: &str) -> Vec<(kxmodel::ElementId, String)> {
        let d = w.doc.session.as_ref().unwrap().doc(page).unwrap();
        d.objects.iter().zip(d.ids()).filter(|(o, _)| o.raw_kind() == "Text").filter_map(|(o, i)| o.text().filter(|t| t.starts_with(prefix)).map(|t| (kxmodel::ElementId::from_u32(i), t))).collect()
    }

    /// Text of the field `kind` (`sKen`, `sLge` …) of a symbol and its object number.
    fn field(w: &Workspace, page: i64, sym: kxmodel::PlacementId, kind: &str) -> Option<(kxmodel::ElementId, String)> {
        let d = w.doc.session.as_ref().unwrap().doc(page).unwrap();
        d.objects
            .iter()
            .zip(d.ids())
            .find(|(o, _)| o.raw_kind() == kind && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(sym))
            .map(|(o, i)| (kxmodel::ElementId::from_u32(i), o.text().unwrap_or_default()))
    }

    /// Linking a principle symbol with -M1 (without AKS), natively like EWF: it becomes a part symbol of -M1 and shows
    /// tag and place in own fields; the device shows the reference into the principle. Both jump to the other side;
    /// after moving -M1 the principle shows the new column. Undo takes everything back, unlinking too.
    #[test]
    fn principle_symbol_linked_to_device_without_aks() {
        let Some(mut w) = sample_a3() else { return };
        let hlk = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz/MacSchema_Data/Bibliotheken/HLK-Technik.ewl");
        if !hlk.exists() {
            return;
        }
        let lib = kxewf::library::Library::open(&hlk);
        let sensor_file = kxewf::library::SymbolFile::load(&lib.find("KTB002").unwrap()).unwrap();
        let sensor = {
            let s = w.doc.session.as_mut().unwrap();
            s.ensure_loaded(12).unwrap();
            let mut doc = s.doc(12).unwrap().clone();
            doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
            s.add_page_doc(50, doc, "Prinzip").unwrap();
            let r = s.place_symbol(50, &sensor_file, [300.0, 800.0], None).unwrap();
            let sym = s.doc(50).unwrap().objs(&r).into_iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")).map(kxewf::devices::placement_id).unwrap();
            w.select_ids(50, r);
            sym
        };
        w.view.set_sel_page(50);
        w.doc.touch_all();
        assert!(crate::plant::io::ensure_kp(&mut w));
        w.follow_after();
        let r = crate::commands::exec_arg(&mut w, "pr.link", Some("bmk=-M1"));
        assert!(r.ok, "{}", r.message);
        // M1 is on page 11, column 4; the principle symbol on page 50
        let (m1, m1_lage) = {
            let s = w.doc.session.as_ref().unwrap();
            let k = crate::plant::principle_marks::ken_for_tag(s, "-M1").unwrap();
            let d = kxsdk::principle::xrefs::syms_of_ken(s, k)[0];
            (d, s.devices().placement(d).unwrap().location.clone())
        };
        // native: part symbol of -M1 (kind LGer, sym, ken), fields tag and place, no free texts
        {
            let s = w.doc.session.as_ref().unwrap();
            let devs = s.devices();
            let p = devs.placement(sensor).unwrap();
            assert_eq!(p.master, Some(m1));
            assert_eq!((p.role, p.class, p.letter.as_str()), (kxmodel::Role::Linked, kxmodel::Class::Equipment, ""), "LGer");
        }
        assert_eq!(field(&w, 50, sensor, "sKen").map(|f| f.1), Some("-M1".to_string()));
        assert_eq!(field(&w, 50, sensor, "sLge").map(|f| f.1), Some(format!("/{m1_lage}")));
        assert!(texts(&w, 50, "-M1").is_empty(), "keine Textgruppe mehr: {:?}", texts(&w, 50, ""));
        let on_dev = texts(&w, 11, "/50.");
        assert_eq!(on_dev.len(), 1, "Verweis am Gerät fehlt: {:?}", texts(&w, 11, "/"));
        // a click on "/50.x" at the device leads to the principle symbol, a click on the place in the principle to the device
        assert_eq!(w.doc.xref_text_targets(11, on_dev[0].0), vec![(50, sensor)]);
        let lge = field(&w, 50, sensor, "sLge").unwrap().0;
        assert!(w.doc.session.as_ref().unwrap().link_targets(50, lge).iter().any(|t| t.page == 11), "Sprung ins Elektro fehlt");
        // linked in the PDF (at the device; the place in the principle is a reference field as for contacts)
        let pdf = w.xref_pdf_links(&[11, 50]);
        assert!(pdf.get(&11).is_some_and(|v| !v.is_empty()), "{pdf:?}");
        // -M1 one column to the right: the principle shows the new place
        let (pg, objs) = {
            let s = w.doc.session.as_mut().unwrap();
            s.locate(m1).unwrap()
        };
        w.checkpoint();
        w.doc.session.as_mut().unwrap().move_objects(pg, &objs, 200.0, 0.0);
        w.doc.touch(pg);
        w.follow_after();
        let moved = field(&w, 50, sensor, "sLge").unwrap().1;
        assert_ne!(moved, format!("/{m1_lage}"), "Prinzip muss die neue Spalte zeigen");
        assert_eq!(texts(&w, 11, "/50.").len(), 1, "Verweis am Gerät wandert mit");
        assert!(w.undo());
        w.follow_after();
        assert_eq!(field(&w, 50, sensor, "sLge").unwrap().1, format!("/{m1_lage}"));
        // unlink: fields empty, no reference at the device, the symbol stays LGer without a device
        let ids = {
            let s = w.doc.session.as_ref().unwrap();
            let i = s.doc(50).unwrap().objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(kxewf::devices::placement_id) == Some(sensor)).unwrap();
            s.expand_groups(50, &[w.doc.id_at(50, i)])
        };
        w.select_ids(50, ids);
        let r = crate::commands::exec_arg(&mut w, "pr.link", Some("aktion=entfernen"));
        assert!(r.ok, "{}", r.message);
        w.follow_after();
        assert_eq!(w.doc.session.as_ref().unwrap().devices().placement(sensor).unwrap().master, None);
        assert_eq!(field(&w, 50, sensor, "sKen").map(|f| f.1), Some(String::new()));
        assert!(texts(&w, 11, "/50.").is_empty(), "Verweis am Gerät muss weg: {:?}", texts(&w, 11, "/"));
        assert!(w.undo());
        w.follow_after();
        assert_eq!(w.doc.session.as_ref().unwrap().devices().placement(sensor).unwrap().master, Some(m1));
        assert_eq!(texts(&w, 11, "/50.").len(), 1);
    }

    /// An old principle page with a free text "-M1" beside the symbol: a suggestion in the check, one click links.
    #[test]
    fn free_tag_text_beside_principle_symbol_is_suggested() {
        let Some(mut w) = sample_a3() else { return };
        let hlk = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz/MacSchema_Data/Bibliotheken/HLK-Technik.ewl");
        if !hlk.exists() {
            return;
        }
        let lib = kxewf::library::Library::open(&hlk);
        let f = kxewf::library::SymbolFile::load(&lib.find("KTB002").unwrap()).unwrap();
        {
            let s = w.doc.session.as_mut().unwrap();
            s.ensure_loaded(12).unwrap();
            let mut doc = s.doc(12).unwrap().clone();
            doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
            s.add_page_doc(50, doc, "Prinzip").unwrap();
            s.place_symbol(50, &f, [300.0, 800.0], None).unwrap();
            s.add_text(50, [330.0, 800.0], "-M1", 9.0).unwrap();
        }
        w.doc.touch_all();
        assert!(crate::plant::io::ensure_kp(&mut w));
        // as in the program: the first job after opening sets the base
        w.follow_pending();
        let r = w.chan_check().unwrap();
        let hit = r.items.iter().find(|f| f.rule == "Verknüpfung vorgeschlagen").unwrap_or_else(|| panic!("{:?}", r.items));
        let o = w.chan_fix(r.gen, Some(hit.idx));
        assert!(o.ok, "{}", o.message);
        // the core thread runs the follow-up after every job
        assert!(w.follow_pending());
        assert!(w.doc.take_followed().is_some_and(|f| f.changed.contains(&11)));
        assert_eq!(texts(&w, 11, "/50.").len(), 1, "nach dem Verknüpfen steht der Verweis am Gerät");
        let r = w.chan_check().unwrap();
        assert!(!r.items.iter().any(|f| f.rule == "Verknüpfung vorgeschlagen"), "{:?}", r.items);
    }

    fn has_tag(w: &Workspace, txt: &str) -> bool {
        w.doc.session.as_ref().unwrap().project().unwrap().kens().any(|r| r.get_str("txt").is_some_and(|t| t.trim() == txt))
    }

    fn sym_with_tag(w: &mut Workspace, txt: &str) -> (i64, Vec<kxmodel::ElementId>) {
        let s = w.doc.session.as_mut().unwrap();
        let k = crate::plant::principle_marks::ken_for_tag(s, txt).unwrap();
        let d = kxsdk::principle::xrefs::syms_of_ken(s, k)[0];
        s.locate(d).unwrap()
    }

    /// Switching tagging by page and path on, undo; moving a device changes its tag;
    /// one set by hand stays.
    #[test]
    fn tag_rule_by_path_live() {
        let Some(mut w) = sample_a3() else { return };
        w.follow_pending();
        assert!(has_tag(&w, "M1"));
        let r = crate::commands::exec_arg(&mut w, "proj.tagrule", Some("pfad"));
        assert!(r.ok, "{}", r.message);
        assert!(has_tag(&w, "11M4") && !has_tag(&w, "M1"), "{}", r.message);
        assert!(w.undo());
        w.follow_pending();
        assert!(has_tag(&w, "M1") && !w.tag_rule_on());
        assert!(w.redo());
        w.follow_pending();
        assert!(has_tag(&w, "11M4") && w.tag_rule_on());
        // 11M4 one column to the right: 11M5
        let (pg, objs) = sym_with_tag(&mut w, "11M4");
        w.checkpoint();
        w.doc.session.as_mut().unwrap().move_objects(pg, &objs, 200.0, 0.0);
        w.doc.touch(pg);
        let f = w.follow_after();
        assert!(has_tag(&w, "11M5"), "{f:?}");
        // "M9" by hand: stays also after moving
        let (pg, objs) = sym_with_tag(&mut w, "11M5");
        w.select_ids(pg, objs);
        let r = crate::commands::exec_arg(&mut w, "dev.tag", Some("-M9"));
        assert!(r.ok, "{}", r.message);
        assert!(has_tag(&w, "M9"));
        let (pg, objs) = sym_with_tag(&mut w, "M9");
        w.checkpoint();
        w.doc.session.as_mut().unwrap().move_objects(pg, &objs, -200.0, 0.0);
        w.doc.touch(pg);
        w.follow_after();
        assert!(has_tag(&w, "M9"), "von Hand gesetzt bleibt");
        // "auto": by path again
        let (pg, objs) = sym_with_tag(&mut w, "M9");
        w.select_ids(pg, objs);
        let r = crate::commands::exec_arg(&mut w, "dev.tag", Some("auto"));
        assert!(r.ok, "{}", r.message);
        assert!(has_tag(&w, "11M4"), "nach „auto“ wieder nach Pfad");
    }

    /// A contact moves into another column: the contact mirror of its coil shows the new place at once, and one
    /// undo takes back both.
    #[test]
    fn moved_contact_updates_mirror_in_same_undo_step() {
        let Some(mut w) = sample_a3() else { return };
        w.follow_after();
        // a contact with a coil: Sym with `sym` (coil) and contact kind
        let (page, sym, coil) = {
            let devs = w.doc.session.as_ref().unwrap().devices();
            let is_contact = |p: &kxmodel::PlacementInfo| matches!(p.class, kxmodel::Class::Switch | kxmodel::Class::Coil | kxmodel::Class::Protection);
            let c = devs.placements().iter().find(|p| p.role == kxmodel::Role::Linked && is_contact(p) && p.master.is_some()).expect("Kontakt im Beispiel");
            (c.page, c.id, c.master.unwrap())
        };
        // the coil's sQue carry no `sym`: find them through the device group
        let mirror = |w: &mut Workspace| -> Vec<String> {
            let s = w.doc.session.as_mut().unwrap();
            let (num, objs) = s.locate(coil).unwrap();
            let d = s.doc(num).unwrap();
            objs.iter().filter_map(|i| d.obj(*i)).filter(|o| o.raw_kind() == "sQue").filter_map(|o| o.text()).collect()
        };
        let before = mirror(&mut w);
        let (_, objs) = w.doc.session.as_mut().unwrap().locate(sym).unwrap();
        w.checkpoint();
        w.doc.session.as_mut().unwrap().move_objects(page, &objs, 400.0, 0.0);
        w.doc.touch(page);
        let t0 = std::time::Instant::now();
        let r = w.follow_after();
        // under 10 ms on the reference project in the optimized build (measured 8 ms), with room for slow machines
        #[cfg(not(debug_assertions))]
        assert!(t0.elapsed().as_millis() < 20, "Nachlauf zu langsam: {:?}", t0.elapsed());
        #[cfg(debug_assertions)]
        let _ = t0;
        let after = mirror(&mut w);
        assert_ne!(before, after, "Kontaktspiegel muss die neue Lage zeigen ({r:?})");
        assert!(w.undo());
        w.follow_after();
        assert_eq!(mirror(&mut w), before);
    }
}
