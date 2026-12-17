//! Task brief: what every agent knows before it draws the first line.
//!
//! An agent used to read the layout of a sheet together itself (get_page, list_typicals,
//! list_field_devices, search_symbols) and often guessed it wrong: motors below the protection instead of down in the
//! field. Now it gets three things ready:
//!
//! - the **sheet layout** of the project (`kxsdk::api::standard::sheet_layout`): at which height rails, protection, PLC channels,
//!   contactors, terminals, cables and field devices lie. Learned once per project from the wiring sheets; without such
//!   sheets the layout of the company standard, else the default. In the system prompt (fixed per conversation).
//! - the **building blocks**: typicals and field devices by name, so `build_typicals` can be the first call.
//! - the **state of the sheet** (rails, used and free paths, terminal strips) with every message of the user.
//!
//! The drawing tools keep the same heights (`ToolCtx::layout`): knowing and enforcing come from one source.

use crate::workspace::Workspace;
use kxsdk::api::standard::sheet_layout::Aufbau;

impl Workspace {
    /// Sheet layout of the project: learned once (around sheet `near`), then from the cache.
    pub(crate) fn sheet_layout(&mut self, near: i64) -> Aufbau {
        let key = self.doc.task_key();
        if let Some((k, a)) = &self.ai.layout {
            if *k == key {
                return a.clone();
            }
        }
        let learned = self.doc.with_schematic(|s| kxsdk::api::standard::sheet_layout::learn(s, near));
        let a = match learned {
            // a project with uniform wiring sheets is its own model
            Some(a) if a.sheets >= 2 && a.is_learned(kxsdk::api::standard::sheet_layout::Band::Terminals) => a,
            // else the layout of the company standard, else what could be learned (or the default)
            other => crate::base::settings::company::layout(&self.doc).or(other).unwrap_or_default(),
        };
        self.ai.layout = Some((key, a.clone()));
        a
    }

    /// Learn the sheet layout again (other project, company standard changed).
    pub fn forget_sheet_layout(&mut self) {
        self.ai.layout = None;
    }

    /// Terminal line and distance of the field device below it for sheet `page`, after the sheet layout.
    pub(crate) fn terminal_line(&mut self, page: i64) -> Option<(f64, f64)> {
        let base = self.sheet_layout(page);
        let m = self.doc.have_page(page).then(|| self.doc.model(page)).flatten()?;
        let a = base.for_page(&m);
        // placed by hand, a package joins the terminal row of the sheet wherever it lies; the AI keeps to the layout
        // of the project (a distorted sheet is no model)
        let h = &m.header;
        if !self.doc.proposal.ai_command {
            if let Some((k, b)) = kxsdk::api::wiring::feeder::layout_of(&m) {
                return Some((k, b.map(|b| b.device).unwrap_or(a.bands_at(h, k).device)));
            }
        }
        let k = a.y(h, kxsdk::api::standard::sheet_layout::Band::Terminals);
        Some((k, a.bands_at(h, k).device))
    }

    /// Height of the protection (insertion point) for sheet `page`, after the sheet layout.
    pub(crate) fn protect_line(&mut self, page: i64) -> Option<f64> {
        let base = self.sheet_layout(page);
        // only a learned height: the default stays 60 pt below the rails of the package
        if !base.is_learned(kxsdk::api::standard::sheet_layout::Band::Protect) {
            return None;
        }
        let m = self.doc.have_page(page).then(|| self.doc.model(page)).flatten()?;
        Some(base.for_page(&m).y(&m.header, kxsdk::api::standard::sheet_layout::Band::Protect))
    }

    /// Text of the task brief for the system prompt of a drawing agent that starts on sheet `page`.
    pub(crate) fn agent_brief(&mut self, si: usize, page: i64) -> String {
        let base = self.sheet_layout(page);
        let mut out = String::new();
        // heights of the project (not of a single sheet): exactly these the tools set on a new sheet. The model
        // sheet only gives the form (frame, zero point), not the cover sheet the user may be on.
        if let Some(model) = self.doc.with_schematic(|s| kxsdk::api::standard::sheet_layout::model_sheet(s, page)) {
            if let Some(h) = self.doc.header(model) {
                out.push_str(&base.brief(&h));
            }
        }
        let typicals = super::typicals::all_in(&super::typicals::company_typicals_dir());
        let devices = self.field_device_names(si);
        if !typicals.is_empty() || !devices.is_empty() {
            let names: Vec<String> = typicals.iter().map(|t| if t.beschreibung.trim().is_empty() { t.name.clone() } else { format!("{} ({})", t.name, t.beschreibung.trim()) }).collect();
            out.push_str(&format!(
                "\nBausteine für build_typicals (du musst sie nicht erst auflisten). Typicals: {}. Feldgeräte, jedes ist auch ein Typical (Klemmen, Kabel, Gerät): {}.",
                names.join("; "),
                devices.join(", ")
            ));
        }
        out
    }

    /// The task brief a drawing task `task` would get for sheet `page`: system prompt part and the line on the
    /// state of the sheet. For looking it up (probe, "what the agent knows" in the UI).
    pub fn ai_brief(&mut self, task: u64, page: i64) -> Option<(String, String)> {
        let i = self.session_index(task)?;
        Some((self.agent_brief(i, page), self.page_state_line(page)))
    }

    /// The sheet layout of the project as the agents get it (for checks from outside, e.g. the benchmark).
    pub fn ai_sheet_layout(&mut self, near: i64) -> Aufbau {
        self.sheet_layout(near)
    }

    /// State of sheet `page` in one line for the context of a message: title, rails, free paths, strips.
    pub(crate) fn page_state_line(&mut self, page: i64) -> String {
        let base = self.sheet_layout(page);
        let title = self.doc.book().and_then(|b| b.sheets().into_iter().find(|p| p.number == page)).map(|p| p.title).unwrap_or_default();
        let Some(m) = self.doc.have_page(page).then(|| self.doc.model(page)).flatten() else { return String::new() };
        let mut line = format!(" Blatt {page} „{}“: {}", title.trim(), kxsdk::api::standard::sheet_layout::page_state(&m));
        // own heights of the sheet where the tools follow them (same source as `for_page` in the tools)
        let h = m.header.clone();
        let own = base.for_page(&m);
        use kxsdk::api::standard::sheet_layout::Band;
        let differ: Vec<String> = [Band::Protect, Band::Switch, Band::Terminals, Band::Cable, Band::Field]
            .into_iter()
            .filter(|b| (own.y(&h, *b) - base.y(&h, *b)).abs() > 0.5)
            .map(|b| format!("{} y {:.0}", b.name(), own.y(&h, b)))
            .collect();
        if !differ.is_empty() {
            line.push_str(&format!(" Auf diesem Blatt setzen die Werkzeuge Neues auf seine eigenen Höhen: {}.", differ.join(", ")));
        }
        // what the agent should notice without searching for it
        if let Some(d) = kxsdk::api::standard::sheet_layout::deviations(&base, &m) {
            line.push_str(&format!(" Auffällig, neben dem Blattaufbau: {d}."));
        }
        line
    }
}
