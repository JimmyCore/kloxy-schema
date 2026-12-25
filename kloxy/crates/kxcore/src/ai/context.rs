//! The context of a task's next request (`kxagents::context`): built from the revision of what its last request
//! carried. A sheet that did not change is named, not described again; a changed one says what changed; plant, rules
//! and open items come again only when they differ. A task that goes on after a restart gets its open items and what
//! proves the placed ones.

use crate::workspace::Workspace;
use kxagents::agents::Who;
use kxagents::context::{Context, Part, Seen};
use kxagents::requests::ItemState;
use kxmodel::op::{Act, Elem};
use kxmodel::{ElementId, Sheet};
use std::collections::BTreeSet;

/// At most this many change lines per sheet.
const CHANGE_LINES: usize = 25;
const CONTEXT_PAGES: usize = 16;

fn window(page: i64, mut pages: BTreeSet<i64>) -> (Vec<i64>, usize) {
    pages.remove(&page);
    let omitted = pages.len().saturating_sub(CONTEXT_PAGES - 1);
    let mut selected: Vec<_> = pages.into_iter().take(CONTEXT_PAGES - 1).chain([page]).collect();
    selected.sort_unstable();
    (selected, omitted)
}
/// At most this many citations.
const CITATIONS: usize = 12;

impl Workspace {
    /// The context of the next request of task `i`, whose user is on sheet `page`, and what it carries for the request
    /// after it.
    pub(crate) fn task_context(&mut self, i: usize, page: i64) -> (Context, Seen) {
        self.refresh_requests(i);
        let sid = self.ai.sessions[i].id;
        let prev = self.ai.seen.get(&sid).cloned();
        // the task's sheet, the sheets of its placed items and those its last request read
        let mut pages = BTreeSet::new();
        pages.extend(self.ai.sessions[i].requests.items.iter().filter_map(|r| if let ItemState::Placed { page, .. } = r.state { Some(page) } else { None }));
        if let Some(p) = &prev {
            let numbers: std::collections::HashMap<kxmodel::SheetId, i64> = self.doc.page_nums().into_iter().filter_map(|n| Some((self.doc.sheet_id(n)?, n))).collect();
            pages.extend(p.revision.sheets.iter().filter_map(|(id, _)| numbers.get(id).copied()));
        }
        pages.retain(|n| self.doc.have_page(*n));
        let (mut pages, omitted) = window(page, pages);
        if !self.doc.have_page(page) {
            pages.retain(|n| *n != page);
        }
        let revision = self.doc.revision_of(&pages);
        let mut parts = Vec::new();
        if omitted > 0 {
            parts.push(Part::Omitted(omitted));
        }

        let plant = self.doc.plant_and_place(page).0;
        if !plant.is_empty() && prev.as_ref().is_none_or(|p| p.plant != plant) {
            if let Some(line) = self.plant_line(&plant) {
                parts.push(Part::Plant(line));
            }
        }
        if revision.rules != 0 && prev.as_ref().is_none_or(|p| p.revision.rules != revision.rules) {
            if let Some(s) = self.doc.std_load() {
                parts.push(Part::Rules(format!("„{}“ Version {}", s.name.trim(), s.version)));
            }
        }
        if prev.as_ref().is_some_and(|p| p.revision.catalog != revision.catalog) {
            parts.push(Part::Catalog);
        }

        let mut sheets = std::collections::HashMap::new();
        let mut unchanged = Vec::new();
        for n in &pages {
            let Some(id) = self.doc.sheet_id(*n) else { continue };
            let was = prev.as_ref().and_then(|p| Some((p.revision.sheet(id)?, p.sheets.get(&id)?.clone())));
            if let Some((rev, before)) = &was {
                if revision.sheet(id) == Some(*rev) {
                    unchanged.push(*n);
                    sheets.insert(id, before.clone());
                    continue;
                }
            }
            let Some(now) = self.doc.model(*n) else { continue };
            match was {
                Some((_, before)) => {
                    let ops = kxmodel::op::diff(&before, &now);
                    // a changed device says which of its texts changed and to what
                    let texts: Vec<_> =
                        ops.iter().filter(|o| matches!(o.elem, Elem::Device { .. }) && o.act == Act::Change).flat_map(|o| device_texts(&before, &now, o.id)).take(CHANGE_LINES).collect();
                    let mut lines = kxmodel::op::lines(&[kxmodel::op::Change::Page { page: *n, ops }], CHANGE_LINES);
                    lines.extend(texts.into_iter().take(CHANGE_LINES.saturating_sub(lines.len())));
                    if !lines.is_empty() {
                        parts.push(Part::Changed { page: *n, lines });
                    }
                    if *n == page {
                        parts.push(Part::Sheet { page, state: self.page_state_line(page) });
                    }
                }
                // not seen before: the state of the task's sheet
                None if *n == page => parts.push(Part::Sheet { page, state: self.page_state_line(page) }),
                None => {}
            }
            sheets.insert(id, now);
        }
        if !unchanged.is_empty() {
            parts.push(Part::Unchanged(unchanged));
        }

        let s = &self.ai.sessions[i];
        let open: Vec<String> = s.requests.open().filter_map(|r| r.open_line()).collect();
        if !open.is_empty() && prev.as_ref().is_none_or(|p| p.open != open) {
            parts.push(Part::Outstanding(open.clone()));
        }
        // a task that goes on without its last request known (after a restart) gets what proves its work again
        if prev.is_none() && !s.conversation.is_empty() {
            let mut cited = s.requests.citations();
            for m in s.msgs.iter().filter(|m| m.who == Who::Agent) {
                for src in &m.sources {
                    let line = format!("{} <{}>", src.title.trim(), src.url.trim());
                    if !cited.contains(&line) {
                        cited.push(line);
                    }
                }
            }
            cited.truncate(CITATIONS);
            if !cited.is_empty() {
                parts.push(Part::Evidence(cited));
            }
        }
        let seen = Seen { revision: revision.clone(), sheets, plant, open };
        (Context { revision, parts }, seen)
    }

    /// The context a message of task `i` on `page` carries beside the conversation, recorded as sent: the next one names
    /// only what changed since.
    pub(crate) fn message_context(&mut self, i: usize, page: i64) -> String {
        if let Err(error) = self.ensure_task_project(i) {
            return error;
        }
        let (c, seen) = self.task_context(i, page);
        let id = self.ai.sessions[i].id;
        self.ai.seen.insert(id, seen);
        let mut text = c.render();
        text.push_str(&self.intake_guidance(i));
        text
    }

    /// [`message_context`](Self::message_context) of the task `session_id`, as a message without a model would send it.
    pub fn ai_message_context(&mut self, session_id: u64, page: i64) -> Option<String> {
        let i = self.session_index(session_id)?;
        self.ensure_task_project(i).ok()?;
        Some(self.message_context(i, page))
    }

    /// One line on plant `code`: its name and type from the project, its sheets and how many devices and points.
    fn plant_line(&self, code: &str) -> Option<String> {
        let a = kxagents::query::plant(&self.doc, code).ok()?;
        if let Some(amb) = a.ambiguous.first() {
            let found: Vec<String> = amb.candidates.iter().map(|r| r.to_string()).collect();
            return Some(format!("={} ist nicht eindeutig: {}", code.trim().trim_start_matches('='), found.join(", ")));
        }
        let p = a.items.first()?;
        let mut line = format!("={}", p.code);
        if !p.name.is_empty() {
            line.push_str(&format!(" {}", p.name));
        }
        if !p.plant_type.is_empty() {
            line.push_str(&format!(" (Typ {})", p.plant_type));
        }
        if let (Some(first), Some(last)) = (p.pages.first(), p.pages.last()) {
            line.push_str(&format!(", Blätter {first}–{last}"));
        }
        line.push_str(&format!(", {} Geräte", p.devices.len()));
        if !p.data_points.is_empty() {
            line.push_str(&format!(", {} Datenpunkte", p.data_points.len()));
        }
        if let Some(r) = p.plant {
            line.push_str(&format!(" [{r}]"));
        }
        Some(line)
    }
}

/// The texts of device `id` that differ between two states of its sheet, as `-104R2 Text 2: „a“ → „b“`.
fn device_texts(before: &Sheet, after: &Sheet, id: ElementId) -> Vec<String> {
    let (Some(b), Some(a)) = (before.devices.iter().find(|d| d.id == id), after.devices.iter().find(|d| d.id == id)) else { return Vec::new() };
    let tag = a.tag();
    let mut out = Vec::new();
    for t in &a.texts {
        let was = b.texts.iter().find(|x| x.id == t.id).map(|x| x.text.as_str());
        if was != Some(t.text.as_str()) {
            let label = kxsdk::api::symbols::kinds::field_label(&t.field);
            out.push(format!("{tag} {label}: „{}“ → „{}“", was.unwrap_or("").trim(), t.text.trim()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_keeps_the_requested_sheet_even_at_the_end_of_a_large_project() {
        let (pages, omitted) = window(500, (1..=500).collect());
        assert_eq!(pages.len(), CONTEXT_PAGES);
        assert_eq!(pages.last(), Some(&500));
        assert_eq!(pages.len() + omitted, 500);
        assert_eq!(window(42, BTreeSet::new()), (vec![42], 0));
        assert!(Context { parts: vec![Part::Omitted(omitted)], ..Default::default() }.render().contains(&omitted.to_string()));
    }
}
