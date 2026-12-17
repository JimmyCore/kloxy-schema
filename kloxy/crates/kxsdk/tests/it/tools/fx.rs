//! The context of a tool call without an open document, and what the tests ask of it.

use kxmodel::library::Library;
use kxmodel::symbol::SymbolDefinition;
use kxsdk::api::tools::{run_tool, Proposal, SymInfo, ToolCtx};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

pub type ToolResult = Result<(Value, String), String>;

/// A tool context with the standard symbol library and no document.
pub struct Fx {
    pub libs: Vec<Library>,
    pub symbols: HashMap<PathBuf, Option<Rc<SymbolDefinition>>>,
    pub index: Option<Rc<Vec<SymInfo>>>,
    pub proposal: Option<Proposal>,
}

impl Fx {
    pub fn new() -> Fx {
        let root = kxtest::vendor("MacSchema_Data/Symbols.ewl");
        assert!(root.join("_index.txt").is_file(), "Symbolbibliothek ohne _index.txt: {}", root.display());
        Fx { libs: vec![Library::open(&root)], symbols: HashMap::new(), index: None, proposal: None }
    }

    pub fn call(&mut self, name: &str, input: Value) -> ToolResult {
        let mut no_kloxy = None;
        let mut ctx = ToolCtx {
            kloxy: &mut no_kloxy,
            gate: None,
            checked: None,
            libs: &self.libs,
            read: crate::read_symbol,
            symbols: &mut self.symbols,
            index: &mut self.index,
            proposal: &mut self.proposal,
            session_id: 1,
            agent: "Zeichner".to_string(),
            page: 10,
            rails: kxsdk::api::wiring::kits::default_rail_sets(),
            grid: 10.0,
            changed: false,
            clear_selection: false,
            switched_page: None,
            standard: None,
            layout: None,
            sheet_forms: Vec::new(),
        };
        run_tool(&mut ctx, name, &input)
    }

    pub fn err(&mut self, name: &str, input: Value) -> String {
        self.call(name, input).err().unwrap_or_else(|| panic!("{name} should fail"))
    }
}
