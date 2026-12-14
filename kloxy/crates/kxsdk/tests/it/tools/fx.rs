//! The context of a tool call on a working copy, and what the tests ask of it.

use kxewf::library::{Library, SymbolFile};
use kxewf::session::Session;
use kxsdk::standard::drawing::Standard;
use kxsdk::standard::sheet_layout::Aufbau;
use kxsdk::tools::{run_tool, Proposal, SymInfo, ToolCtx};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

pub type ToolResult = Result<(Value, String), String>;

/// Document context on a working copy; the copy is removed with it.
pub struct Fx {
    pub base: kxtest::Projekt,
    pub session: Option<Session>,
    pub libs: Vec<Library>,
    pub symbols: HashMap<PathBuf, Option<Rc<SymbolFile>>>,
    pub index: Option<Rc<Vec<SymInfo>>>,
    pub proposal: Option<Proposal>,
    pub page: i64,
    pub changed: bool,
    pub cleared: bool,
    pub standard: Option<Standard>,
    pub layout: Option<Aufbau>,
}

impl Fx {
    /// On a copy of the third-party `Schema_A3` with the standard symbol library, page 10.
    pub fn new_a3(name: &str) -> Fx {
        let src = kxtest::vendor("MacSchema_Package/Inhalt in “Dokumente” bewegen/01_Schemas/01_Elektrotechnik/Schema_A3.ewf");
        let base = kxtest::Projekt::copy_of(&src, &format!("kxsdk-{name}"));
        let root = kxtest::vendor("MacSchema_Data/Symbols.ewl");
        assert!(root.join("_index.txt").is_file(), "Symbolbibliothek ohne _index.txt: {}", root.display());
        let mut s = Session::open(base.path()).unwrap();
        s.ensure_loaded(10).unwrap();
        s.router = Some(std::sync::Arc::new(kxsdk::wiring::follow::Routing));
        Fx { base, session: Some(s), libs: vec![Library::open(&root)], symbols: HashMap::new(), index: None, proposal: None, page: 10, changed: false, cleared: false, standard: None, layout: None }
    }

    /// On a copy of the sample project Mehrzweckhalle Nord, sheet `page`, without a symbol library.
    pub fn sample(name: &str, page: i64) -> Fx {
        let base = kxtest::Projekt::mehrzweckhalle(&format!("kxsdk-{name}"));
        let mut s = Session::open(base.path()).unwrap();
        s.ensure_loaded(page).unwrap();
        s.router = Some(std::sync::Arc::new(kxsdk::wiring::follow::Routing));
        Fx { base, session: Some(s), libs: vec![], symbols: HashMap::new(), index: None, proposal: None, page, changed: false, cleared: false, standard: None, layout: None }
    }

    /// Handle (stable id) of the object at slot `slot` of the page.
    pub fn handle_at(&self, slot: usize) -> u64 {
        kxewf::model::handle_at(self.session.as_ref().unwrap().doc(self.page).unwrap(), slot).unwrap()
    }

    /// Slot of the object with handle `h` on the page.
    pub fn slot(&self, h: u64) -> usize {
        kxewf::model::slot_of_handle(self.session.as_ref().unwrap().doc(self.page).unwrap(), h).unwrap()
    }

    pub fn call_as(&mut self, session_id: u64, agent: &str, name: &str, input: Value) -> ToolResult {
        let mut no_kloxy = None;
        let mut ctx = ToolCtx {
            session: &mut self.session,
            kloxy: &mut no_kloxy,
            gate: None,
            checked: None,
            libs: &self.libs,
            symbols: &mut self.symbols,
            index: &mut self.index,
            proposal: &mut self.proposal,
            session_id,
            agent: agent.to_string(),
            page: self.page,
            rails: kxsdk::wiring::kits::default_rail_sets(),
            grid: 10.0,
            changed: false,
            clear_selection: false,
            switched_page: None,
            hand_tags: Vec::new(),
            standard: self.standard.clone(),
            layout: self.layout.clone(),
            sheet_forms: Vec::new(),
        };
        // as in the program: the change of the tool belongs to the proposal
        let tx = ctx.session.as_ref().map(|s| s.begin());
        let r = run_tool(&mut ctx, name, &input);
        self.changed = ctx.changed;
        self.cleared = ctx.clear_selection;
        if let Some(p) = ctx.switched_page {
            self.page = p;
        }
        if let (Some(tx), Some(p), Some(s)) = (tx, self.proposal.as_mut(), self.session.as_ref()) {
            if p.session_id == session_id {
                p.record(&tx, s);
            }
        }
        r
    }

    pub fn call(&mut self, name: &str, input: Value) -> ToolResult {
        self.call_as(1, "Zeichner", name, input)
    }

    pub fn ok(&mut self, name: &str, input: Value) -> (Value, String) {
        self.call(name, input).unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    pub fn err(&mut self, name: &str, input: Value) -> String {
        self.call(name, input).err().unwrap_or_else(|| panic!("{name} should fail"))
    }

    pub fn objects(&self) -> usize {
        self.session.as_ref().and_then(|s| s.doc(self.page)).map(|d| d.objects.len()).unwrap()
    }
}

/// `Schema_A3` with the company libraries "Firma Elektro" (terminals, cable cores) and the old "Firma Kasten" (field
/// devices as boxes) next to the EWF one, sheet 11 loaded.
pub fn with_kasten_a3(name: &str) -> Fx {
    let mut fx = Fx::new_a3(name);
    let tmp = fx.base.dir().join("kasten");
    let rep = kxsdk::library::boxes::build(&tmp, &fx.libs[0]).unwrap();
    fx.libs.push(Library::open(&rep.root));
    fx.libs.push(Library::open(&kxsdk::library::electrical::create_electro_library(&tmp).unwrap()));
    fx.session.as_mut().unwrap().ensure_loaded(11).unwrap();
    fx.page = 11;
    fx
}
