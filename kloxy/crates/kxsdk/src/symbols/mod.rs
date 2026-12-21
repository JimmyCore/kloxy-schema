//! Symbols: roles, domain groups, families, search, libraries, kinds for the editor, style and label templates.

pub mod family;
pub mod find;
pub mod groups;
pub mod kinds;
pub mod labels;
pub mod libs;
pub mod meaning;
pub mod roles;
pub mod style;

/// Role references follow the company standard. Explicit selection keeps the chosen symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolRef<'a> {
    Role(&'a str),
    Named(&'a str),
}

pub struct PlacementSymbol {
    pub id: String,
    pub name: String,
    pub variants: usize,
}

pub trait SymbolLibrary {
    fn placement_symbol(&mut self, id: &str) -> Option<PlacementSymbol>;
    fn definition(&mut self, reference: SymbolRef<'_>) -> Option<std::rc::Rc<kxmodel::symbol::SymbolDefinition>>;
}
