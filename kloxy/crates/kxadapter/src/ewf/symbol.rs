//! EWF symbol files and kloxy symbol definitions, both ways.

use kxewf::library::SymbolFile;
use kxmodel::kindcode::KindCode;
use kxmodel::symbol::SymbolDefinition;
use kxmodel::{Family, Role, P};

/// The definition of the symbol file `bytes`; refused with a message when the file is no symbol or has a part a
/// definition cannot hold.
pub fn read_symbol(bytes: &[u8]) -> Result<SymbolDefinition, String> {
    let file = SymbolFile::parse(bytes).map_err(|e| format!("keine Symboldatei: {e}"))?;
    kxewf::symdef::definition_of(&file)
}

/// The EWF symbol file of a definition: the same definition always gives the same bytes.
pub fn write_symbol(def: &SymbolDefinition) -> Vec<u8> {
    kxewf::symdef::definition_bytes(def)
}

/// The definition of an already read symbol file.
pub fn definition_of(file: &SymbolFile) -> Result<SymbolDefinition, String> {
    kxewf::symdef::definition_of(file)
}

/// The picture of a symbol with its insertion point at `at`, turned and mirrored by `ops` around it, with its texts and
/// fields: the preview and the ghost of placing. Empty when the definition has no symbol file.
pub fn symbol_prims(def: &SymbolDefinition, at: kxmodel::P, ops: &[kxmodel::transform::Transform]) -> Vec<kxmodel::draw::Prim> {
    kxewf::symdef::symbol_file_of(def).map(|f| kxewf::draw::symbol_prims_ops(&f, at, ops)).unwrap_or_default()
}

/// What a symbol file says of itself without being read into a definition: a file with a part the model has no type for
/// still shows here, so it can be listed, imported and exported as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolHead {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub family: Family,
    pub pins: Vec<(String, P)>,
}

/// The head of the symbol file `bytes`; refused when the bytes are no symbol file.
pub fn head_of(bytes: &[u8]) -> Result<SymbolHead, String> {
    let file = SymbolFile::parse(bytes).map_err(|e| e.to_string())?;
    let kind = KindCode::parse(&file.kind());
    Ok(SymbolHead { id: file.id(), name: file.name(), role: kind.role, family: kind.family(), pins: file.pins() })
}

/// The same symbol file with the id `id`; everything else stays byte for byte.
pub fn renumbered(bytes: &[u8], id: &str) -> Result<Vec<u8>, String> {
    kxewf::symio::renumber(bytes, id)
}

/// Whether two symbol files show the same symbol (the time they were written aside).
pub fn same_symbol(a: &[u8], b: &[u8]) -> bool {
    kxewf::symio::same_symbol(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxmodel::symbol::{Form, Graphic};

    fn def() -> SymbolDefinition {
        let drawing = vec![Graphic { form: Form::Rect { area: [-10.0, -40.0, 20.0, 30.0] }, radius: None, look: Default::default() }];
        let pin = kxmodel::symbol::SymbolPin { name: "1".into(), at: [0.0, 0.0], lettering: kxmodel::symbol::Lettering { area: [2.0, -13.0, 15.0, 12.0], look: Default::default() } };
        SymbolDefinition {
            id: "FEK001".into(),
            name: "Schütz".into(),
            role: Role::Main,
            family: Family::new("Kon_K"),
            device: true,
            frame: [-12.0, -42.0, 24.0, 44.0],
            drawing,
            pins: vec![pin],
            ..Default::default()
        }
    }

    #[test]
    fn the_head_of_a_symbol_file_names_id_role_family_and_pins() {
        let bytes = write_symbol(&def());
        let head = head_of(&bytes).unwrap();
        assert_eq!((head.id.as_str(), head.name.as_str(), head.role, head.family.as_str()), ("FEK001", "Schütz", Role::Main, "Kon_K"));
        assert_eq!(head.pins, vec![("1".to_string(), [0.0, 0.0])]);
        assert!(head_of(b"no symbol").is_err());
    }

    #[test]
    fn a_renumbered_file_is_the_same_symbol_under_another_id() {
        let bytes = write_symbol(&def());
        let other = renumbered(&bytes, "FEK101").unwrap();
        assert_eq!(head_of(&other).unwrap().id, "FEK101");
        assert!(!same_symbol(&bytes, &other));
        assert!(same_symbol(&renumbered(&other, "FEK001").unwrap(), &bytes));
        assert_eq!(renumbered(&bytes, "FEK001").unwrap(), bytes, "the same id: the same bytes");
    }
}
