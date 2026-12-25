//! Native project transactions. The host owns the KXP and every drawing path.
//! Script edits only change the staged project. Drawings remain immutable inputs.
use super::{local_path, ProjectDraft};
use kxproject::{
    planning::{Action, Authority, Request, Status, Target},
    Delta,
};
use kxsdk::api::tools::context::{self, Query};
use serde::Deserialize;
use serde_json::{json, Value};
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
enum Operation {
    Info {},
    Advice {
        request: Box<crate::jobs::advice::Request>,
    },
    PumpCandidates {
        request: Box<kxproject::planning::selection::PumpSearch>,
    },
    Compare {
        request: Box<kxproject::planning::selection::Lookup>,
    },
    Assess {
        family: super::super::starter::examples::Family,
        #[serde(default)]
        intent: Vec<super::super::starter::examples::Intent>,
    },
    Draw {
        drawing: u32,
        family: super::super::starter::examples::Family,
        #[serde(default)]
        intent: Vec<super::super::starter::examples::Intent>,
        title: String,
        #[serde(default)]
        labels: Vec<super::generation::PortLabel>,
    },
    History {},
    Attach {
        name: String,
    },
    Query {
        request: Query,
    },
    Plan {
        actions: Vec<Action>,
    },
    Rename {
        drawing: u32,
        name: String,
    },
    Detach {
        drawing: u32,
    },
    Undo {},
    Redo {},
}

/// Permissions for a project selected by the host.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NativeAccess {
    Inspect,
    Context,
    History,
    Attach,
    Rename,
    Detach,
    Plan,
    Draw,
    Undo,
    Redo,
    Publish,
    Archive,
}

impl Operation {
    fn access(&self) -> NativeAccess {
        match self {
            Self::Info {} => NativeAccess::Inspect,
            Self::Advice { .. } | Self::Query { .. } | Self::PumpCandidates { .. } | Self::Compare { .. } | Self::Assess { .. } => NativeAccess::Context,
            Self::History {} => NativeAccess::History,
            Self::Attach { .. } => NativeAccess::Attach,
            Self::Rename { .. } => NativeAccess::Rename,
            Self::Detach { .. } => NativeAccess::Detach,
            Self::Plan { .. } => NativeAccess::Plan,
            Self::Draw { .. } => NativeAccess::Draw,
            Self::Undo {} => NativeAccess::Undo,
            Self::Redo {} => NativeAccess::Redo,
        }
    }
}

// The source snapshot belongs to the attachment step, including across undo and redo.
struct Step {
    delta: Delta,
    attachment: Option<(std::path::PathBuf, super::Input)>,
}

/// Only the host can construct or publish a session. History is local to the script.
pub struct NativeJob {
    draft: ProjectDraft,
    base: String,
    attachment: Option<std::path::PathBuf>,
    complete: bool,
    drawing: Option<super::super::starter::examples::Family>,
    review: Option<Value>,
    guard: crate::jobs::advice::Guard,
    past: Vec<Step>,
    future: Vec<Step>,
}

impl ProjectDraft {
    pub fn revision(&self) -> String {
        let mut hash = DefaultHasher::new();
        self.source_text.hash(&mut hash);
        for (relative, input) in &self.inputs {
            relative.hash(&mut hash);
            input.revision.hash(&mut hash);
        }
        format!("{:016x}", hash.finish())
    }
    /// Only compare the saved drawing. A caller cannot supply its own observations.
    pub fn verify_engineering(&self, base: &str, preset: &str) -> Result<Value, String> {
        if self.revision() != base || self.original != self.draft || self.inputs.len() != 1 {
            return Err("Projekt oder Umfang geändert.".into());
        }
        self.check()?;
        let input = self.inputs.values().next().ok_or("Zeichnung fehlt.")?;
        let mut workspace = super::super::Workspace::open(&input.source);
        if workspace.doc.project.as_ref().is_none_or(|p| p.project != self.original) {
            return Err("Quellprojekt geändert.".into());
        }
        let report = crate::ai::evidence::functions::inspect(&mut workspace, preset, base)?;
        self.check()?;
        Ok(report)
    }

    pub fn session(self, base: &str) -> Result<NativeJob, String> {
        if self.original != self.draft || self.revision() != base {
            return Err("Projektstand geändert.".into());
        }
        self.check()?;
        Ok(NativeJob { guard: Default::default(), complete: false, drawing: None, review: None, draft: self, attachment: None, base: base.into(), past: vec![], future: vec![] })
    }
}

impl NativeJob {
    /// Grant access to exactly one standalone KXS, never to a script path.
    pub fn with_attachment(mut self, path: &std::path::Path) -> Self {
        self.attachment = Some(path.to_owned());
        self
    }
    pub(crate) fn pin_history(&mut self) -> Result<Vec<String>, String> {
        let ids = self.draft.history()?;
        self.draft.reviewed_history = Some(ids.clone());
        Ok(ids)
    }
    pub(crate) fn staged_text(&self) -> String {
        format!("{}:{}:{:?}", self.draft.revision(), self.draft.project().to_text(), self.draft.generated.as_ref().map(|g| g.revision))
    }
    pub fn info(&self) -> Value {
        let p = self.draft.project();
        let drawings = p.objects().schematics.iter().map(|(id, d)| json!({"id":id.as_u32(),"name":d.name,"bindings":d.article_mappings.len(),"productPack":d.product_pack})).collect::<Vec<_>>();
        let mut info = json!({"revision":self.base,"number":p.head().number,"name":p.head().name,"profile":p.head().standard_profile,"drawings":drawings,"undo":self.past.len(),"redo":self.future.len(),"changed":p!=&self.draft.original});
        if let Some(g) = &self.draft.generated {
            info["drawing"] = g.result.clone();
            info["changed"] = true.into();
        }
        if let Some(review) = &self.review {
            info["drawingReview"] = review.clone();
        }
        info
    }
    /// Read the same bounded projection as a native job, without executing script code.
    pub fn query(&self, request: Query) -> Result<Value, String> {
        let p = self.draft.project();
        let trace = matches!(&request, Query::Trace { .. });
        let affected = if matches!(&request, Query::Impact { .. }) { Some(self.draft.original.planning_preview(p, Target::Brief).impact.affected.into_iter().collect::<Vec<_>>()) } else { None };
        let mut result = context::query(p, &self.base, request, |_| true, affected.as_deref()).map_err(|_| "Kontext nicht eindeutig oder nicht verfügbar.")?;
        result.staged = p != &self.draft.original;
        if trace {
            for item in &mut result.items {
                let drawing = p
                    .planning()
                    .items()
                    .get(&item.id)
                    .and_then(|row| row.binding)
                    .and_then(|id| match id {
                        kxproject::ObjectId::Aggregate(a) => p.objects().aggregates.get(a),
                        _ => None,
                    })
                    .and_then(|a| p.objects().plants.get(a.plant))
                    .and_then(|plant| plant.schematic)
                    .and_then(|id| p.objects().schematics.get(id));
                if let Some(drawing) = drawing {
                    let input = self.draft.inputs.get(&local_path(&drawing.file())?).ok_or("Zeichnung fehlt.")?;
                    input.check()?;
                    let w = super::super::Workspace::open(&input.source);
                    if w.doc.project.as_ref().is_none_or(|l| l.project != self.draft.original) {
                        return Err("Quellprojekt geändert.".into());
                    }
                    w.engineering_trace(p, item)?;
                } else {
                    item.gaps.push("drawing".into());
                }
            }
        }
        Ok(json!(result))
    }
    fn check_family(&self, family: super::super::starter::examples::Family) -> Result<(), String> {
        use super::super::starter::examples::Family::*;
        let roots: &[&str] = match family {
            Heating => &["H01"],
            Cooling => &["K01"],
            Rooms => &["R01"],
            Ventilation => &["L01"],
            Combined => &["H02", "L02"],
        };
        for root in roots {
            self.guard.check(self.draft.project(), root)?;
        }
        Ok(())
    }
    fn change(&mut self, op: Operation) -> Result<Value, String> {
        if self.complete {
            return Err("Zeichnung bereits abgeschlossen.".into());
        }
        if let Operation::Draw { drawing, family, title, labels, intent } = op {
            family.check_intent(&intent)?;
            self.check_family(family)?;
            if self.past.len() >= 32 {
                return Err("Änderungslimit erreicht.".into());
            }
            let (result, delta) = self.draft.generate(drawing, family, &title, &labels)?;
            self.drawing = Some(family);
            self.complete = self.draft.generated.is_some();
            if !delta.is_empty() {
                self.past.push(Step { delta, attachment: None });
                self.future.clear();
            }
            return Ok(result);
        }
        let p = &mut self.draft.draft;
        match op {
            Operation::Advice { request } => return self.guard.study(p, *request),
            Operation::PumpCandidates { request } => {
                if request.variants.is_empty() || request.variants.len() > 128 {
                    return Err("Pumpenvarianten prüfen.".into());
                }
                return p.planning().pump_candidates(&request);
            }
            Operation::Compare { request } => {
                if request.rows.is_empty() || request.rows.len() > 128 {
                    return Err("Auswahltabelle prüfen.".into());
                }
                return p.planning().lookup_equipment(&request);
            }
            Operation::Assess { family, intent } => {
                let mut result = super::super::starter::examples::assess(p, family, &intent);
                if let Err(e) = self.check_family(family) {
                    result["eligible"] = json!(false);
                    result["reason"] = json!(e);
                }
                return Ok(result);
            }
            Operation::History {} => return Ok(json!(self.draft.history()?)),
            Operation::Info {} => return Ok(self.info()),
            Operation::Query { request } => return self.query(request),
            Operation::Undo {} => {
                let step = self.past.pop().ok_or("Keine Änderung.")?;
                if p.revert(&step.delta).map_err(|e| e.to_string())?.kept != 0 {
                    return Err("Projektkonflikt.".into());
                }
                if let Some((relative, _)) = &step.attachment {
                    self.draft.inputs.remove(relative);
                }
                self.future.push(step);
                return Ok(self.info());
            }
            Operation::Redo {} => {
                let step = self.future.pop().ok_or("Keine Wiederholung.")?;
                if p.reapply(&step.delta).map_err(|e| e.to_string())?.kept != 0 {
                    return Err("Projektkonflikt.".into());
                }
                if let Some((relative, input)) = &step.attachment {
                    input.check()?;
                    self.draft.inputs.insert(relative.clone(), input.clone());
                }
                self.past.push(step);
                return Ok(self.info());
            }
            _ => {}
        }
        if self.past.len() >= 32 {
            return Err("Änderungslimit erreicht.".into());
        }
        let mut attachment = None;
        let delta = match op {
            Operation::Attach { name } => {
                let path = self.attachment.as_deref().ok_or("Keine Zeichnung bereitgestellt.")?;
                let (id, delta) = self.draft.attach_change(path, &name)?;
                let item = self.draft.project().objects().schematics.get(id).ok_or("Zeichnung fehlt.")?;
                let relative = local_path(&item.file())?;
                let input = self.draft.inputs.get(&relative).ok_or("Quelle fehlt.")?;
                attachment = Some((relative, input.clone()));
                delta
            }
            Operation::Plan { actions } => {
                if actions.is_empty() || actions.len() > 256 || !actions.iter().all(|a| matches!(a, Action::Add { .. } | Action::Set { status: Status::Proposed, .. })) {
                    return Err("Nur Planungsvorschläge erlaubt.".into());
                }
                let request = Request { revision: p.planning_revision(), actions, target: Target::Brief };
                let catalog = kxcatalog::store::company(&crate::plant::principle::catalog_dir());
                p.plan_batch(&request, Authority::Proposal, "SDK", None, &catalog, &kxproject::derive::DeriveRules { bacnet_first: None })?
            }
            Operation::Rename { drawing, .. } | Operation::Detach { drawing } => {
                let id = p.objects().schematics.iter().find(|(id, _)| id.as_u32() == drawing).map(|(id, _)| id).ok_or("Zeichnung fehlt.")?;
                if let Operation::Rename { name, .. } = op {
                    self.draft.rename_change(id, &name)?
                } else {
                    self.draft.detach_change(id)?
                }
            }
            _ => unreachable!(),
        };
        if !delta.is_empty() {
            self.past.push(Step { delta, attachment });
            self.future.clear();
        }
        Ok(self.info())
    }
    pub(crate) fn operation(&mut self, input: Value, permit: impl FnOnce(NativeAccess) -> bool) -> Result<Value, String> {
        let op: Operation = serde_json::from_value(input).map_err(|_| "Ungültiger Projektauftrag.")?;
        if !permit(op.access()) {
            return Err("Projektoperation nicht erlaubt.".into());
        }
        self.change(op)
    }
    pub(crate) fn validate(&self) -> Result<(), String> {
        self.draft.check()
    }
    pub(crate) fn review_drawing(&mut self, allowed: impl Fn() -> bool) -> Result<(), String> {
        if let Some(family) = self.drawing {
            self.review = Some(self.draft.review_copy(family, allowed)?);
        }
        Ok(())
    }

    pub(crate) fn publish(self, target: &std::path::Path, history: bool, allowed: impl Fn() -> bool) -> Result<std::path::PathBuf, String> {
        let review = self.drawing.map(|family| self.review.as_ref().map(|v| (family, v)).ok_or("Zeichnungsprüfung fehlt.")).transpose()?;
        self.draft.publish_reviewed(target, history, allowed, review)
    }
}
