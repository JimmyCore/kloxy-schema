//! Fix blocks: the repairs of the findings of the catalogue that need no decision of the planner. A block first makes
//! a proposal, the list of what it would change, and changes nothing; accepting it applies everything in one undo step.
//! The blocks work on the model, so an EWF project and its kloxy copy repair the same findings.

use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace, PROPOSAL_OPEN};
use kxmodel::edit::{Edit, Schematic, SheetEdit};
use kxmodel::form::FieldKey;
use kxmodel::norm::{Finding, RuleId};
use kxmodel::norm_rules::DocKind;
use kxmodel::{CoreColor, ElementId, FormKind};
use kxsdk::devices::DeviceFinding;
use std::collections::HashSet;

/// A fix block: what it repairs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FixBlock {
    /// gives a tag that two devices share to the later one anew
    Renumber,
    /// sets the colour of a conductor to the one its potential needs
    Colours,
    /// fills the title of a sheet whose title field is empty
    TitleBlock,
    /// sets the cross reference places and the contact mirrors to what the register says
    References,
}

impl FixBlock {
    pub const ALL: [FixBlock; 4] = [FixBlock::Renumber, FixBlock::Colours, FixBlock::TitleBlock, FixBlock::References];

    /// The command that applies the block; with the argument `vorschau` it only lists what it would do.
    pub fn command(self) -> &'static str {
        match self {
            FixBlock::Renumber => "fix.renumber",
            FixBlock::Colours => "fix.colours",
            FixBlock::TitleBlock => "fix.titleblock",
            FixBlock::References => "fix.references",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FixBlock::Renumber => "Kennzeichen neu nummerieren",
            FixBlock::Colours => "Leiterfarben setzen",
            FixBlock::TitleBlock => "Schriftfeld füllen",
            FixBlock::References => "Querverweise ergänzen",
        }
    }

    /// The rules whose findings the block repairs.
    pub fn rules(self) -> &'static [RuleId] {
        match self {
            FixBlock::Renumber => &[RuleId::DevTagTwice],
            FixBlock::Colours => &[RuleId::ConnColourPotential],
            FixBlock::TitleBlock => &[RuleId::DocTitleField],
            FixBlock::References => &[RuleId::RefPlaceWrong, RuleId::RefMirrorWrong],
        }
    }

    /// The block behind a command id.
    pub fn of_command(id: &str) -> Option<FixBlock> {
        FixBlock::ALL.into_iter().find(|b| b.command() == id)
    }
}

/// One repair, in words, with the elements it touches.
#[derive(Clone, Debug, PartialEq)]
pub struct FixStep {
    pub page: i64,
    pub objs: Vec<ElementId>,
    pub what: String,
}

/// What one repair does to the schematic.
#[derive(Clone, Debug, PartialEq)]
enum Op {
    Rename { page: i64, device: ElementId, tag: String },
    ConductorColor { page: i64, conductor: ElementId, color: CoreColor },
    SheetTitle { page: i64, title: String },
    FollowReferences,
}

/// What a block would change, and what of its findings it cannot repair.
#[derive(Clone, Debug)]
pub struct FixProposal {
    pub block: FixBlock,
    pub steps: Vec<FixStep>,
    /// findings of the block that stay, each with the reason in words
    pub left: Vec<String>,
    ops: Vec<Op>,
}

impl FixProposal {
    fn new(block: FixBlock) -> FixProposal {
        FixProposal { block, steps: Vec::new(), left: Vec::new(), ops: Vec::new() }
    }

    fn add(&mut self, op: Op, step: FixStep) {
        self.ops.push(op);
        self.steps.push(step);
    }

    /// The sheets the proposal touches, ascending.
    pub fn pages(&self) -> Vec<i64> {
        let mut pages: Vec<i64> = self.steps.iter().map(|s| s.page).filter(|p| *p > 0).collect();
        pages.sort();
        pages.dedup();
        pages
    }
}

/// The tag `tag` gets when another device already has it: the same sheet digits and letters, the next free number.
fn next_free_tag(tag: &str, taken: &[String]) -> Option<String> {
    let bare = tag.trim().trim_start_matches(['-', '=', '+']);
    let lead = bare.find(|c: char| !c.is_ascii_digit()).unwrap_or(bare.len());
    let (digits, rest) = if lead > 0 && bare[lead..].starts_with(|c: char| c.is_alphabetic()) { bare.split_at(lead) } else { ("", bare) };
    let letters: String = rest.chars().take_while(|c| !c.is_ascii_digit()).collect();
    if letters.is_empty() {
        return None;
    }
    let n = kxmodel::placing::next_tag_number(taken.iter().map(String::as_str), &letters);
    Some(format!("-{digits}{letters}{n}"))
}

impl Document {
    /// The findings of the rules of `block`, in the order the rules find them.
    fn block_findings(&mut self, block: FixBlock) -> Result<Vec<Finding>, String> {
        let mut found = Vec::new();
        let mut groups = Vec::new();
        for rule in block.rules() {
            let group = rule.rule().group;
            if !groups.contains(&group) {
                groups.push(group);
                found.extend(self.run_group(group)?.findings);
            }
        }
        found.retain(|f| block.rules().contains(&f.rule));
        Ok(found)
    }

    /// What `block` would change. Nothing changes.
    pub fn fix_proposal(&mut self, block: FixBlock) -> Result<FixProposal, String> {
        if !self.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        let mut p = FixProposal::new(block);
        match block {
            FixBlock::Renumber => self.plan_renumber(&mut p),
            FixBlock::Colours => self.plan_colours(&mut p)?,
            FixBlock::TitleBlock => self.plan_title_block(&mut p)?,
            FixBlock::References => self.plan_references(&mut p)?,
        }
        Ok(p)
    }

    /// Every device that shares its tag with an earlier one gets the next free number of its letters.
    fn plan_renumber(&mut self, p: &mut FixProposal) {
        let devs = self.devices();
        let mut taken: Vec<String> = devs.tagged().map(|t| t.tag().to_string()).collect();
        for f in kxsdk::devices::findings(&devs) {
            let DeviceFinding::TagTwice { tag, views, .. } = f else { continue };
            for view in views.iter().skip(1) {
                let Some(info) = devs.placement(*view) else { continue };
                let (Some(device), Some(symbol)) = (devs.device_of(*view), self.locate_symbol(info.page, *view).first().copied()) else {
                    p.left.push(format!("Kennzeichen {tag} auf Blatt {}: ein Kabel trägt es, das Kabel lässt sich hier nicht umbenennen.", info.page));
                    continue;
                };
                let Some(new) = next_free_tag(&device.tag, &taken) else {
                    p.left.push(format!("Kennzeichen {tag} auf Blatt {}: ohne Kennbuchstaben keine neue Nummer.", info.page));
                    continue;
                };
                taken.push(new.clone());
                let what = format!("{} auf Blatt {} heisst neu {new}.", device.tag.trim(), info.page);
                p.add(Op::Rename { page: info.page, device: symbol, tag: new }, FixStep { page: info.page, objs: vec![symbol], what });
            }
        }
    }

    /// A conductor with a colour that does not fit its potential gets the colour the table asks for. Only kloxy projects
    /// keep a colour at a conductor; a core of EWF takes its colour from the cable list by hand.
    fn plan_colours(&mut self, p: &mut FixProposal) -> Result<(), String> {
        let table = self.conductor_colours();
        for f in self.block_findings(FixBlock::Colours)? {
            let model = self.model(f.page);
            let conductor = f.objs.first().and_then(|o| model.as_ref().and_then(|m| m.conductors.iter().find(|c| c.id == *o)));
            let want = conductor.and_then(|c| model.as_ref().and_then(|m| m.nets.get(c.net)).and_then(|n| n.potential.as_ref()).and_then(|pot| table.expected(pot.kind.value)));
            match (conductor, want) {
                (Some(c), Some(color)) if self.kloxy.is_some() => {
                    let what = format!(
                        "Leiter auf Blatt {}: {}",
                        f.page,
                        f.text.split_once(", nach Norm").map(|(_, n)| format!("neu {}", n.trim_end_matches('.'))).unwrap_or_else(|| "Farbe nach Norm".into())
                    );
                    p.add(Op::ConductorColor { page: f.page, conductor: c.id, color }, FixStep { page: f.page, objs: vec![c.id], what });
                }
                _ => p.left.push(format!("{} Die Aderfarbe steht in der Kabelliste und wird von Hand gesetzt.", f.text)),
            }
        }
        Ok(())
    }

    /// An empty sheet title becomes the name of the document kind of the sheet. The other fields (project texts, free
    /// fields) hold data only the planner knows.
    fn plan_title_block(&mut self, p: &mut FixProposal) -> Result<(), String> {
        let profile = self.document_profile();
        let mut done: HashSet<i64> = HashSet::new();
        for f in self.block_findings(FixBlock::TitleBlock)? {
            let model = self.model(f.page);
            let key = model.as_ref().and_then(|m| f.objs.first().and_then(|o| m.form_items.iter().find(|i| i.id == *o))).and_then(|i| match &i.kind {
                FormKind::Field(code) => Some(FieldKey::parse(code)),
                _ => None,
            });
            match (key, model) {
                (Some(FieldKey::SheetTitle(0)), Some(m)) => {
                    if done.insert(f.page) {
                        let kind: DocKind = profile.kind_of(&m, "", self.is_principle_sheet(f.page));
                        let title = kind.name().to_string();
                        let what = format!("Blatt {}: der Blatttitel heisst «{title}».", f.page);
                        p.add(Op::SheetTitle { page: f.page, title }, FixStep { page: f.page, objs: f.objs.clone(), what });
                    }
                }
                _ => p.left.push(format!("{} Der Wert kommt aus den Projektdaten oder vom Planer.", f.text)),
            }
        }
        Ok(())
    }

    /// Cross reference places and contact mirrors are set to what the register says. A mirror that has fewer rows than
    /// its coil has contacts needs a row drawn, which a text fix cannot do.
    fn plan_references(&mut self, p: &mut FixProposal) -> Result<(), String> {
        let devices = self.devices();
        let mut fixable: HashSet<ElementId> = HashSet::new();
        for (_, n, m) in self.sheet_models() {
            fixable.extend(kxmodel::references::cross_reference_fixes(n, &m, &devices).into_iter().map(|x| x.obj));
            fixable.extend(kxmodel::references::contact_mirror_fixes(n, &m, &devices).into_iter().map(|x| x.obj));
        }
        let mut any = false;
        for f in self.block_findings(FixBlock::References)? {
            if f.objs.iter().any(|o| fixable.contains(o)) {
                any = true;
                p.steps.push(FixStep { page: f.page, objs: f.objs.clone(), what: f.text.clone() });
            } else {
                p.left.push(format!("{} Die Zeile muss gezeichnet werden.", f.text));
            }
        }
        if any {
            p.ops.push(Op::FollowReferences);
        }
        Ok(())
    }
}

/// Applies the repairs of a proposal; gives how many worked and what did not.
fn apply_ops(s: &mut dyn Schematic, ops: &[Op]) -> (usize, Vec<String>) {
    let (mut done, mut failed) = (0, Vec::new());
    let note = |r: Result<(), String>, done: &mut usize, failed: &mut Vec<String>| match r {
        Ok(()) => *done += 1,
        Err(e) => failed.push(e),
    };
    for op in ops {
        match op {
            Op::Rename { page, device, tag } => {
                let r = kxsdk::ops::apply(s, *page, |sheet| Edit::RenameDevice { sheet, device: *device, tag: tag.clone() }).map(|_| ());
                note(r.map_err(|e| e.to_string()), &mut done, &mut failed);
            }
            Op::ConductorColor { page, conductor, color } => {
                let r = kxsdk::ops::apply(s, *page, |sheet| Edit::SetConductorColor { sheet, conductor: *conductor, color: Some(*color) }).map(|_| ());
                note(r.map_err(|e| e.to_string()), &mut done, &mut failed);
            }
            Op::SheetTitle { page, title } => {
                let r = match s.open_sheet(*page).and_then(|id| s.head(id).map(|h| (id, h))) {
                    Some((sheet, head)) => s.apply_sheet(&SheetEdit::SetHead { sheet, head: kxmodel::edit::HeadData { title: title.clone(), ..head } }).map(|_| ()).map_err(|e| e.to_string()),
                    None => Err(format!("Blatt {page} gibt es nicht.")),
                };
                note(r, &mut done, &mut failed);
            }
            Op::FollowReferences => {
                done += kxmodel::references::follow_references(s);
            }
        }
    }
    (done, failed)
}

impl Workspace {
    /// Applies the proposal of `block` as one undo step.
    pub fn fix_apply(&mut self, block: FixBlock) -> CommandOut {
        if !self.doc.is_open() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if self.doc.proposal.is_open() {
            return out(self, false, PROPOSAL_OPEN, vec![]);
        }
        let proposal = match self.doc.fix_proposal(block) {
            Ok(p) => p,
            Err(e) => return out(self, false, e, vec![]),
        };
        if proposal.ops.is_empty() {
            let rest = left_text(&proposal.left);
            return out(self, true, format!("{}: nichts zu korrigieren.{rest}", block.label()), vec![]);
        }
        let pages = proposal.pages();
        let first = pages.first().copied().unwrap_or_else(|| self.doc.page_nums().first().copied().unwrap_or(0));
        let ops = proposal.ops.clone();
        let done = self.doc.edit(first, |s| Ok(apply_ops(s, &ops)));
        let (n, failed) = match done {
            Ok(e) => e.value,
            Err(e) => return out(self, false, format!("{} gescheitert: {e}", block.label()), vec![]),
        };
        self.doc.touch_all();
        let mut left = proposal.left.clone();
        left.extend(failed);
        let steps = proposal.steps.len();
        let pages = if pages.is_empty() { self.doc.page_nums() } else { pages };
        let msg = format!("{}: {steps} Befunde behoben (ein Rückgängig-Schritt).{}", block.label(), left_text(&left));
        out(self, n > 0, msg, pages)
    }
}

fn left_text(left: &[String]) -> String {
    match left.len() {
        0 => String::new(),
        n => format!(" {n} bleiben: {}{}", left.iter().take(3).cloned().collect::<Vec<_>>().join(" "), if n > 3 { " …" } else { "" }),
    }
}

/// `fix.renumber`, `fix.colours`, `fix.titleblock`, `fix.references`: without an argument the block repairs its findings
/// in one undo step; with `vorschau` it only lists what it would do.
pub fn fix_cmd(w: &mut Workspace, block: FixBlock, arg: Option<&str>) -> CommandOut {
    if !arg.is_some_and(|a| a.trim().eq_ignore_ascii_case("vorschau")) {
        return w.fix_apply(block);
    }
    match w.doc.fix_proposal(block) {
        Err(e) => out(w, false, e, vec![]),
        Ok(p) if p.steps.is_empty() => out(w, true, format!("{}: nichts zu korrigieren.{}", block.label(), left_text(&p.left)), vec![]),
        Ok(p) => {
            let lines: Vec<String> = p.steps.iter().take(8).map(|s| s.what.clone()).collect();
            let more = if p.steps.len() > lines.len() { format!(" … und {} weitere", p.steps.len() - lines.len()) } else { String::new() };
            out(w, true, format!("{} würde ändern: {}{more}.{}", block.label(), lines.join(" "), left_text(&p.left)), vec![])
        }
    }
}
