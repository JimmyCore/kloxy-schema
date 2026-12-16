//! Company symbol libraries drawn by the program: electrical, field devices, box style, PLC and principle symbols.

pub mod boxes;
pub mod electrical;
pub mod field;
pub mod plc;
pub mod principle;
pub mod principle_more;

use kxmodel::symbol::SymbolDefinition;

/// The definition of a symbol a builder describes.
pub(crate) fn definition_of_spec(spec: &kxewf::symwrite::SymbolSpec) -> SymbolDefinition {
    let file = kxewf::library::SymbolFile::parse(&kxewf::symwrite::symbol_bytes(spec)).expect("a described symbol reads back");
    kxewf::symdef::definition_of(&file).unwrap_or_else(|e| panic!("a described symbol is a definition: {e}"))
}
